//! Window manager, panel, launcher and the four built-in apps (Console, Files, Diagnostics, About).
//! Everything is opaque and event-driven: nothing animates, and `Ui::damage` collects exactly what must be redrawn.
use crate::draw::*;
use crate::drm::Rect;
use crate::input::{self, Ev};
use crate::sys;
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const PANEL_H: i32 = 28;
const TITLE_H: i32 = 24;
const ROW: i32 = 18;
const MENU_W: i32 = 200;
const MENU_ROW: i32 = 28;
const LAUNCH_W: i32 = 72;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Console,
    Files,
    Diag,
    About,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Console => "Console",
            Kind::Files => "Files",
            Kind::Diag => "Diagnostics",
            Kind::About => "About",
        }
    }
}

const MENU: [(&str, Option<Kind>); 5] = [
    ("Console", Some(Kind::Console)),
    ("Files", Some(Kind::Files)),
    ("Diagnostics", Some(Kind::Diag)),
    ("About", Some(Kind::About)),
    ("Shutdown", None),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    None,
    Shutdown,
}

#[derive(Default)]
struct Console {
    lines: Vec<String>,
    input: String,
    inbox: Arc<Mutex<Vec<String>>>,
    busy: Arc<AtomicBool>,
}

struct Files {
    path: String,
    entries: Vec<(String, bool, u64)>,
    scroll: usize,
    status: String,
}

pub struct Window {
    pub id: u32,
    pub kind: Kind,
    pub r: Rect,
    con: Console,
    files: Files,
}

pub struct Facts {
    pub kernel: String,
    pub arch: String,
    pub res: (i32, i32),
    pub mode_name: String,
    pub present: String,
}

pub struct Ui {
    pub w: i32,
    pub h: i32,
    pub windows: Vec<Window>,
    pub focus: Option<u32>,
    pub launcher: bool,
    next_id: u32,
    drag: Option<(u32, i32, i32)>,
    pub pointer: (i32, i32),
    pub damage: Rect,
    pub keys: u64,
    pub clicks: u64,
    shift: bool,
    pub pulse: Option<serde_json::Value>,
    pub facts: Facts,
    pub boot_secs: Option<f64>,
    wake_fd: i32,
    pub events: Vec<String>,
    /// Set when the user ran the built-in `stats` command; main() prints and then calls `note`.
    pub stats_requested: bool,
}

fn build_entries(path: &str) -> Result<Vec<(String, bool, u64)>, String> {
    let rd = std::fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut v: Vec<(String, bool, u64)> = rd
        .flatten()
        .map(|e| {
            let md = e.metadata().ok();
            (
                e.file_name().to_string_lossy().into_owned(),
                md.as_ref().is_some_and(|m| m.is_dir()),
                md.map_or(0, |m| m.len()),
            )
        })
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(v)
}

impl Files {
    fn new() -> Self {
        let mut f = Files {
            path: "/".into(),
            entries: vec![],
            scroll: 0,
            status: String::new(),
        };
        f.reload();
        f
    }
    fn reload(&mut self) {
        match build_entries(&self.path) {
            Ok(v) => {
                self.status = format!("{} entries", v.len());
                self.entries = v;
            }
            Err(e) => {
                self.status = e;
                self.entries.clear();
            }
        }
        self.scroll = 0;
    }
    fn up(&mut self) {
        if self.path != "/" {
            let p = std::path::Path::new(&self.path)
                .parent()
                .map_or("/".to_string(), |p| p.to_string_lossy().into_owned());
            self.path = if p.is_empty() { "/".into() } else { p };
            self.reload();
        }
    }
    fn enter(&mut self, name: &str) {
        self.path = if self.path == "/" {
            format!("/{name}")
        } else {
            format!("{}/{name}", self.path)
        };
        self.reload();
    }
}

impl Console {
    fn run(&mut self, cmd: String, wake_fd: i32) {
        self.lines.push(format!("$ {cmd}"));
        match cmd.trim() {
            "" => {}
            "clear" => self.lines.clear(),
            "help" => self
                .lines
                .push("runs /bin/sh -c <line>; built-ins: help, clear".into()),
            c => {
                let (inbox, busy) = (self.inbox.clone(), self.busy.clone());
                let c = c.to_string();
                busy.store(true, Ordering::SeqCst);
                std::thread::spawn(move || {
                    let out = std::process::Command::new("/bin/sh")
                        .arg("-c")
                        .arg(format!("exec 2>&1; {c}"))
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::piped())
                        .spawn();
                    match out {
                        Ok(mut ch) => {
                            if let Some(so) = ch.stdout.take() {
                                for l in std::io::BufReader::new(so).lines().map_while(Result::ok) {
                                    if let Ok(mut g) = inbox.lock() {
                                        g.push(l);
                                    }
                                    sys::write_byte(wake_fd);
                                }
                            }
                            let _ = ch.wait();
                        }
                        Err(e) => {
                            if let Ok(mut g) = inbox.lock() {
                                g.push(format!("cannot run /bin/sh: {e}"));
                            }
                        }
                    }
                    busy.store(false, Ordering::SeqCst);
                    sys::write_byte(wake_fd);
                });
            }
        }
    }
}

impl Ui {
    pub fn new(w: i32, h: i32, facts: Facts, wake_fd: i32) -> Self {
        Self {
            w,
            h,
            windows: vec![],
            focus: None,
            launcher: false,
            next_id: 1,
            drag: None,
            pointer: (w / 2, h / 2),
            damage: Rect::new(0, 0, w, h),
            keys: 0,
            clicks: 0,
            shift: false,
            pulse: None,
            facts,
            boot_secs: None,
            wake_fd,
            events: vec![],
            stats_requested: false,
        }
    }

    fn dmg(&mut self, r: Rect) {
        self.damage = self.damage.union(r.clip(self.w, self.h));
    }

    fn menu_rect(&self) -> Rect {
        Rect::new(0, PANEL_H, MENU_W, MENU.len() as i32 * MENU_ROW + 2)
    }

    pub fn has_diag(&self) -> bool {
        self.windows.iter().any(|w| w.kind == Kind::Diag)
    }

    pub fn open(&mut self, kind: Kind) {
        let (mut ww, mut wh) = match kind {
            Kind::Console => (560, 320),
            Kind::Files => (480, 360),
            Kind::Diag => (520, 300),
            Kind::About => (400, 200),
        };
        ww = ww.min(self.w - 8);
        wh = wh.min(self.h - PANEL_H - 8);
        let n = self.windows.len() as i32;
        let x = (40 + n * 28).min(self.w - ww - 4).max(2);
        let y = (PANEL_H + 24 + n * 28)
            .min(self.h - wh - 4)
            .max(PANEL_H + 2);
        let id = self.next_id;
        self.next_id += 1;
        let mut con = Console::default();
        if kind == Kind::Console {
            con.lines.push(
                "AiZO console runner. Type a command, Enter runs it with /bin/sh. 'help' for info."
                    .into(),
            );
        }
        self.windows.push(Window {
            id,
            kind,
            r: Rect::new(x, y, ww, wh),
            con,
            files: Files::new(),
        });
        self.set_focus(Some(id));
        self.dmg(Rect::new(x, y, ww, wh));
        self.events
            .push(format!("window-open {} id={id}", kind.title()));
    }

    fn close(&mut self, id: u32) {
        if let Some(i) = self.windows.iter().position(|w| w.id == id) {
            let w = self.windows.remove(i);
            self.dmg(w.r);
            self.events
                .push(format!("window-close {} id={id}", w.kind.title()));
            if self.focus == Some(id) {
                let nf = self.windows.last().map(|w| w.id);
                self.set_focus(nf);
            }
        }
        self.dmg(Rect::new(0, 0, self.w, PANEL_H));
    }

    fn set_focus(&mut self, id: Option<u32>) {
        if let Some(i) = id {
            if let Some(pos) = self.windows.iter().position(|w| w.id == i) {
                let w = self.windows.remove(pos);
                self.dmg(w.r);
                self.windows.push(w);
            }
        }
        if self.focus != id {
            for w in &self.windows {
                if Some(w.id) == self.focus || Some(w.id) == id {
                    self.damage = self.damage.union(w.r);
                }
            }
            self.focus = id;
        }
        self.dmg(Rect::new(0, 0, self.w, PANEL_H));
    }

    fn toggle_launcher(&mut self, on: bool) {
        if self.launcher != on {
            self.launcher = on;
            let r = Rect {
                y1: self.menu_rect().y1 + 2,
                ..Rect::new(0, 0, MENU_W + 2, PANEL_H)
            };
            self.dmg(r);
            self.dmg(self.menu_rect());
            self.events
                .push(format!("launcher {}", if on { "open" } else { "closed" }));
        }
    }

    fn win_at(&self, x: i32, y: i32) -> Option<usize> {
        self.windows.iter().rposition(|w| w.r.contains(x, y))
    }

    pub fn handle(&mut self, ev: Ev) -> Action {
        match ev {
            Ev::MoveTo { x, y } => self.move_to(x, y),
            Ev::Rel { dx, dy, wheel } => {
                if wheel != 0 {
                    self.scroll(wheel);
                }
                if dx != 0 || dy != 0 {
                    self.move_to(
                        (self.pointer.0 + dx).clamp(0, self.w - 1),
                        (self.pointer.1 + dy).clamp(0, self.h - 1),
                    );
                }
            }
            Ev::Button { code, down } if code == input::BTN_LEFT => {
                if down {
                    self.clicks += 1;
                    return self.press(self.pointer.0, self.pointer.1);
                }
                self.drag = None;
            }
            Ev::Button { .. } => {}
            Ev::Key { code, down } => return self.key(code, down),
        }
        Action::None
    }

    fn move_to(&mut self, x: i32, y: i32) {
        self.pointer = (x, y);
        if let Some((id, ox, oy)) = self.drag {
            let (sw, sh) = (self.w, self.h);
            if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                let old = w.r;
                let (ww, wh) = (old.x1 - old.x0, old.y1 - old.y0);
                let nx = (x - ox).clamp(-(ww - 40), sw - 40);
                let ny = (y - oy).clamp(PANEL_H, sh - TITLE_H);
                w.r = Rect::new(nx, ny, ww, wh);
                let u = old.union(w.r);
                self.dmg(u);
            }
        }
    }

    fn scroll(&mut self, wheel: i32) {
        let (px, py) = self.pointer;
        if let Some(i) = self.win_at(px, py) {
            if self.windows[i].kind == Kind::Files {
                let f = &mut self.windows[i].files;
                f.scroll = (f.scroll as i32 - wheel).clamp(0, f.entries.len() as i32) as usize;
                let r = self.windows[i].r;
                self.dmg(r);
            }
        }
    }

    fn press(&mut self, x: i32, y: i32) -> Action {
        if self.launcher {
            let m = self.menu_rect();
            if m.contains(x, y) {
                let idx = ((y - m.y0 - 1) / MENU_ROW) as usize;
                self.toggle_launcher(false);
                if let Some((name, kind)) = MENU.get(idx) {
                    self.events.push(format!("launcher-select {name}"));
                    match kind {
                        Some(k) => self.open(*k),
                        None => return Action::Shutdown,
                    }
                }
                return Action::None;
            }
            self.toggle_launcher(false);
            if Rect::new(0, 0, LAUNCH_W, PANEL_H).contains(x, y) {
                return Action::None;
            }
        }
        if Rect::new(0, 0, LAUNCH_W, PANEL_H).contains(x, y) {
            self.toggle_launcher(true);
            return Action::None;
        }
        // panel window tabs
        if y < PANEL_H {
            let mut tx = LAUNCH_W + 8;
            let ids: Vec<(u32, &str)> = self
                .windows
                .iter()
                .map(|w| (w.id, w.kind.title()))
                .collect();
            for (id, t) in ids {
                let tw = text_width(t, 1) + 16;
                if x >= tx && x < tx + tw {
                    self.set_focus(Some(id));
                    return Action::None;
                }
                tx += tw + 4;
            }
            return Action::None;
        }
        if let Some(i) = self.win_at(x, y) {
            let id = self.windows[i].id;
            self.set_focus(Some(id));
            let w = self
                .windows
                .last()
                .map(|w| (w.r, w.kind, w.id))
                .unwrap_or_default_win();
            let (r, kind, id) = w;
            if x >= r.x1 - TITLE_H && y < r.y0 + TITLE_H {
                self.close(id);
            } else if y < r.y0 + TITLE_H {
                self.drag = Some((id, x - r.x0, y - r.y0));
            } else if kind == Kind::Files {
                let ry = y - (r.y0 + TITLE_H + 6 + ROW + 4);
                if ry >= 0 {
                    let row = (ry / ROW) as usize;
                    let w = self.windows.last_mut().expect("focused window exists");
                    let base = w.files.scroll;
                    // row 0 is the ".." entry
                    if row == 0 {
                        w.files.up();
                    } else if let Some((name, is_dir, size)) =
                        w.files.entries.get(base + row - 1).cloned()
                    {
                        if is_dir {
                            w.files.enter(&name);
                        } else {
                            w.files.status = format!("{name}: {size} bytes");
                        }
                    }
                    self.dmg(r);
                }
            }
        } else {
            self.set_focus(None);
        }
        Action::None
    }

    fn key(&mut self, code: u16, down: bool) -> Action {
        if code == input::KEY_LSHIFT || code == input::KEY_RSHIFT {
            self.shift = down;
            return Action::None;
        }
        if !down {
            return Action::None;
        }
        if code == input::KEY_F12 {
            // Global hotkey for benchmarks/diagnostics: print + reset frame/latency statistics.
            self.stats_requested = true;
            return Action::None;
        }
        self.keys += 1;
        if code == input::KEY_LMETA {
            self.toggle_launcher(!self.launcher);
            return Action::None;
        }
        if code == input::KEY_ESC && self.launcher {
            self.toggle_launcher(false);
            return Action::None;
        }
        let wake = self.wake_fd;
        let Some(fid) = self.focus else {
            return Action::None;
        };
        let Some(w) = self.windows.iter_mut().find(|w| w.id == fid) else {
            return Action::None;
        };
        let r = w.r;
        let mut redraw = false;
        match w.kind {
            Kind::Console => {
                if code == input::KEY_ENTER {
                    let cmd = std::mem::take(&mut w.con.input);
                    self.events.push(format!("console-run {cmd}"));
                    if cmd.trim() == "stats" {
                        self.stats_requested = true;
                    }
                    w.con.run(cmd, wake);
                    redraw = true;
                } else if code == input::KEY_BACKSPACE {
                    redraw = w.con.input.pop().is_some();
                } else if let Some(c) = input::keychar(code, self.shift) {
                    if w.con.input.len() < 200 {
                        w.con.input.push(c);
                        redraw = true;
                    }
                }
            }
            Kind::Files => {
                if code == input::KEY_BACKSPACE {
                    w.files.up();
                    redraw = true;
                } else if code == input::KEY_PAGEDOWN || code == input::KEY_PAGEUP {
                    let n = w.files.entries.len();
                    w.files.scroll = if code == input::KEY_PAGEDOWN {
                        (w.files.scroll + 10).min(n)
                    } else {
                        w.files.scroll.saturating_sub(10)
                    };
                    redraw = true;
                }
            }
            _ => {}
        }
        if redraw {
            self.dmg(r);
        }
        Action::None
    }

    /// Pull command output produced by background threads into the console windows.
    pub fn drain_console(&mut self) {
        let mut dirty = vec![];
        for w in &mut self.windows {
            if let Ok(mut g) = w.con.inbox.lock() {
                if !g.is_empty() {
                    // Mirror the first lines of each burst to the event log so hosts/agents can observe command output.
                    for l in g.iter().take(40) {
                        self.events.push(format!("console-out {l}"));
                    }
                    w.con.lines.append(&mut g);
                    let n = w.con.lines.len();
                    if n > 500 {
                        w.con.lines.drain(..n - 500);
                    }
                    dirty.push(w.r);
                }
            }
        }
        for r in dirty {
            self.dmg(r);
        }
    }

    /// Append a line to the focused console window (or the topmost one).
    pub fn note(&mut self, line: String) {
        let id = self.focus;
        let target = self
            .windows
            .iter_mut()
            .rev()
            .find(|w| w.kind == Kind::Console && (id.is_none() || Some(w.id) == id));
        if let Some(w) = target {
            w.con.lines.push(line);
            let r = w.r;
            self.dmg(r);
        }
    }

    pub fn set_pulse(&mut self, v: Option<serde_json::Value>) {
        if v != self.pulse {
            self.pulse = v;
            let r = self
                .windows
                .iter()
                .find(|w| w.kind == Kind::Diag)
                .map(|w| w.r);
            if let Some(r) = r {
                self.dmg(r);
            }
        }
    }

    // ---------------------------------------------------------------- rendering

    pub fn render(&self, c: &mut Canvas) {
        c.clip = self.damage.clip(self.w, self.h);
        c.fill(Rect::new(0, 0, self.w, self.h), VOID);
        c.text(self.w - 8 * 4 - 12, self.h - 24, "AiZO", STEEL_DIM, 1);
        for w in &self.windows {
            if w.r.union(c.clip) != c.clip && !overlaps(w.r, c.clip) {
                continue;
            }
            self.draw_window(c, w, Some(w.id) == self.focus);
        }
        self.draw_panel(c);
        if self.launcher {
            self.draw_menu(c);
        }
    }

    fn draw_panel(&self, c: &mut Canvas) {
        c.fill(Rect::new(0, 0, self.w, PANEL_H), CARBON);
        c.fill(Rect::new(0, PANEL_H - 1, self.w, 1), STEEL);
        let lb = Rect::new(0, 0, LAUNCH_W, PANEL_H - 1);
        c.fill(lb, if self.launcher { STEEL } else { CARBON_HI });
        c.text(14, 6, "AiZO", PULSE, 1);
        let mut tx = LAUNCH_W + 8;
        for w in &self.windows {
            let t = w.kind.title();
            let tw = text_width(t, 1) + 16;
            let focused = Some(w.id) == self.focus;
            c.fill(
                Rect::new(tx, 4, tw, PANEL_H - 9),
                if focused { STEEL_DIM } else { CARBON_HI },
            );
            c.text(tx + 8, 6, t, if focused { LIGHT } else { STEEL }, 1);
            tx += tw + 4;
        }
        let status = format!(
            "{} {} {}x{}",
            self.facts.kernel, self.facts.arch, self.w, self.h
        );
        c.text(self.w - text_width(&status, 1) - 10, 6, &status, STEEL, 1);
    }

    fn draw_menu(&self, c: &mut Canvas) {
        let m = self.menu_rect();
        c.fill(m, CARBON);
        c.border(m, STEEL);
        for (i, (name, kind)) in MENU.iter().enumerate() {
            let y = m.y0 + 1 + i as i32 * MENU_ROW;
            let hot = Rect::new(m.x0 + 1, y, MENU_W - 2, MENU_ROW)
                .contains(self.pointer.0, self.pointer.1);
            if hot {
                c.fill(Rect::new(m.x0 + 1, y, MENU_W - 2, MENU_ROW), STEEL_DIM);
            }
            if kind.is_none() {
                c.fill(Rect::new(m.x0 + 1, y, MENU_W - 2, 1), STEEL);
            }
            c.text(
                m.x0 + 14,
                y + 6,
                name,
                if kind.is_none() { PULSE } else { LIGHT },
                1,
            );
        }
    }

    fn draw_window(&self, c: &mut Canvas, w: &Window, focused: bool) {
        let r = w.r;
        c.fill(r, CARBON);
        c.fill(
            Rect::new(r.x0, r.y0, r.x1 - r.x0, TITLE_H),
            if focused { STEEL_DIM } else { CARBON_HI },
        );
        c.border(r, if focused { PULSE } else { STEEL });
        c.text(
            r.x0 + 8,
            r.y0 + 4,
            w.kind.title(),
            if focused { LIGHT } else { STEEL },
            1,
        );
        c.text(r.x1 - TITLE_H + 8, r.y0 + 4, "x", LIGHT, 1);
        let (cx, cy) = (r.x0 + 8, r.y0 + TITLE_H + 6);
        let rows = ((r.y1 - cy - 6) / ROW).max(0) as usize;
        let cols = ((r.x1 - r.x0 - 16) / 8).max(1) as usize;
        match w.kind {
            Kind::Console => {
                let mut all: Vec<&str> = w.con.lines.iter().map(String::as_str).collect();
                let prompt = format!("$ {}{}", w.con.input, if focused { "_" } else { "" });
                all.push(&prompt);
                let start = all.len().saturating_sub(rows);
                for (i, l) in all[start..].iter().enumerate() {
                    let clipped: String = l.chars().take(cols).collect();
                    c.text(
                        cx,
                        cy + i as i32 * ROW,
                        &clipped,
                        if i + start == all.len() - 1 {
                            PULSE
                        } else {
                            LIGHT
                        },
                        1,
                    );
                }
            }
            Kind::Files => {
                let head: String = format!("{}   ({})", w.files.path, w.files.status)
                    .chars()
                    .take(cols)
                    .collect();
                c.text(cx, cy, &head, PULSE, 1);
                let list_y = cy + ROW + 4;
                c.fill(Rect::new(r.x0 + 1, list_y - 3, r.x1 - r.x0 - 2, 1), STEEL);
                let mut line = |i: usize, s: String, col: u32| {
                    let t: String = s.chars().take(cols).collect();
                    c.text(cx, list_y + i as i32 * ROW, &t, col, 1);
                };
                line(0, "..".to_string(), STEEL);
                for (i, (name, dir, size)) in w
                    .files
                    .entries
                    .iter()
                    .skip(w.files.scroll)
                    .take(rows.saturating_sub(3))
                    .enumerate()
                {
                    let s = if *dir {
                        format!("{name}/")
                    } else {
                        format!("{name}  {size}")
                    };
                    line(i + 1, s, if *dir { LIGHT } else { STEEL });
                }
            }
            Kind::Diag => {
                for (i, (k, v)) in self.diag_lines().iter().enumerate() {
                    if i as i32 * ROW > r.y1 - cy - 16 {
                        break;
                    }
                    c.text(cx, cy + i as i32 * ROW, k, STEEL, 1);
                    c.text(cx + 17 * 8, cy + i as i32 * ROW, v, LIGHT, 1);
                }
            }
            Kind::About => {
                let lines = [
                    "AiZO OS  (experimental, pre-alpha)".to_string(),
                    format!("Kernel      {}", self.facts.kernel),
                    format!("Arch        {}", self.facts.arch),
                    "Shell       aizo-shell, Profile A".to_string(),
                    "Graphics    direct KMS/DRM, software".to_string(),
                    "AI          none (outside the kernel)".to_string(),
                ];
                for (i, l) in lines.iter().enumerate() {
                    c.text(
                        cx,
                        cy + i as i32 * ROW,
                        l,
                        if i == 0 { PULSE } else { LIGHT },
                        1,
                    );
                }
            }
        }
    }

    /// Rows for the Diagnostics window: static facts + the latest Pulse snapshot (never invented).
    pub fn diag_lines(&self) -> Vec<(String, String)> {
        let f = &self.facts;
        let mut v = vec![
            ("Kernel".to_string(), f.kernel.clone()),
            ("Architecture".into(), f.arch.clone()),
            (
                "Display".into(),
                format!("{}x{} ({})", f.res.0, f.res.1, f.mode_name),
            ),
            (
                "Compositor".into(),
                format!("aizo-shell: ready, KMS {}", f.present),
            ),
            (
                "Boot to desktop".into(),
                self.boot_secs
                    .map_or("n/a".into(), |s| format!("{s:.2} s uptime")),
            ),
        ];
        match &self.pulse {
            None => v.push(("Pulse".into(), "not running".into())),
            Some(p) => {
                let n = |k: &str| p[k].as_u64().unwrap_or(0);
                v.push((
                    "Runtime state".into(),
                    p["runtime_state"].as_str().unwrap_or("?").to_string(),
                ));
                v.push((
                    "Guest memory".into(),
                    format!(
                        "{} / {} MiB used",
                        n("mem_used_kb") / 1024,
                        n("mem_total_kb") / 1024
                    ),
                ));
                v.push((
                    "Guest CPU".into(),
                    format!("{:.1} %", p["cpu_pct"].as_f64().unwrap_or(0.0)),
                ));
                v.push(("Processes".into(), n("procs").to_string()));
                v.push(("Active Spaces".into(), n("spaces_active").to_string()));
                let pu = &p["pulse"];
                v.push((
                    "Pulse overhead".into(),
                    format!(
                        "{} kB RSS, {:.2} % CPU",
                        pu["rss_kb"].as_u64().unwrap_or(0),
                        pu["cpu_pct_lifetime"].as_f64().unwrap_or(0.0)
                    ),
                ));
            }
        }
        v
    }

    /// JSON for /run/aizo/shell.json (structured application state for a future observing agent).
    pub fn state_json(
        &self,
        ready: bool,
        frames: u64,
        flips: u64,
        bytes_copied: u64,
        full_frame_bytes: u64,
        wakeups: u64,
    ) -> serde_json::Value {
        serde_json::json!({
            "schema": 1,
            "name": "aizo-shell",
            "pid": sys::getpid(),
            "state": if ready { "ready" } else { "starting" },
            "width": self.w, "height": self.h, "mode": self.facts.mode_name, "present": self.facts.present,
            "boot_secs": self.boot_secs,
            "frames": frames, "page_flips": flips, "bytes_copied": bytes_copied, "full_frame_bytes": full_frame_bytes, "wakeups": wakeups,
            "launcher_open": self.launcher, "pointer": [self.pointer.0, self.pointer.1],
            "keys": self.keys, "clicks": self.clicks, "focus": self.focus,
            "windows": self.windows.iter().map(|w| serde_json::json!({
                "id": w.id, "kind": w.kind.title(), "x": w.r.x0, "y": w.r.y0, "w": w.r.x1 - w.r.x0, "h": w.r.y1 - w.r.y0,
                "focused": Some(w.id) == self.focus,
            })).collect::<Vec<_>>(),
        })
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// Helper so `press` can unwrap the focused window tuple without a panic path.
trait OrDefaultWin {
    fn unwrap_or_default_win(self) -> (Rect, Kind, u32);
}
impl OrDefaultWin for Option<(Rect, Kind, u32)> {
    fn unwrap_or_default_win(self) -> (Rect, Kind, u32) {
        self.unwrap_or((Rect::default(), Kind::About, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui() -> Ui {
        Ui::new(
            1024,
            768,
            Facts {
                kernel: "6.18.67-aizo-m001".into(),
                arch: "x86_64".into(),
                res: (1024, 768),
                mode_name: "1024x768".into(),
                present: "flip".into(),
            },
            -1,
        )
    }

    #[test]
    fn launcher_opens_window_and_closes_menu() {
        let mut u = ui();
        u.handle(Ev::MoveTo { x: 10, y: 10 });
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: true,
        });
        assert!(u.launcher);
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: false,
        });
        // click the "Files" entry
        u.handle(Ev::MoveTo {
            x: 20,
            y: PANEL_H + 1 + MENU_ROW + 5,
        });
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: true,
        });
        assert!(!u.launcher);
        assert_eq!(u.windows.len(), 1);
        assert_eq!(u.windows[0].kind, Kind::Files);
    }

    #[test]
    fn shutdown_item_returns_action() {
        let mut u = ui();
        u.toggle_launcher(true);
        u.handle(Ev::MoveTo {
            x: 20,
            y: PANEL_H + 1 + 4 * MENU_ROW + 5,
        });
        assert_eq!(
            u.handle(Ev::Button {
                code: input::BTN_LEFT,
                down: true
            }),
            Action::Shutdown
        );
    }

    #[test]
    fn drag_moves_window_and_damages_union() {
        let mut u = ui();
        u.open(Kind::About);
        let r0 = u.windows[0].r;
        u.damage = Rect::default();
        u.handle(Ev::MoveTo {
            x: r0.x0 + 20,
            y: r0.y0 + 5,
        });
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: true,
        });
        u.handle(Ev::MoveTo {
            x: r0.x0 + 70,
            y: r0.y0 + 45,
        });
        assert_eq!(u.windows[0].r.x0, r0.x0 + 50);
        assert!(u.damage.area() > r0.area());
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: false,
        });
        u.handle(Ev::MoveTo { x: 0, y: 500 });
        assert_eq!(u.windows[0].r.x0, r0.x0 + 50, "no drag after release");
    }

    #[test]
    fn close_button_removes_window() {
        let mut u = ui();
        u.open(Kind::About);
        let r = u.windows[0].r;
        u.handle(Ev::MoveTo {
            x: r.x1 - 5,
            y: r.y0 + 5,
        });
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: true,
        });
        assert!(u.windows.is_empty());
    }

    #[test]
    fn console_typing_builds_input() {
        let mut u = ui();
        u.open(Kind::Console);
        for k in [35u16, 23] {
            u.handle(Ev::Key {
                code: k,
                down: true,
            }); // h, i
        }
        assert_eq!(u.windows[0].con.input, "hi");
        u.handle(Ev::Key {
            code: input::KEY_BACKSPACE,
            down: true,
        });
        assert_eq!(u.windows[0].con.input, "h");
        assert_eq!(u.keys, 3);
    }

    #[test]
    fn diag_lines_never_invent_pulse_data() {
        let u = ui();
        let l = u.diag_lines();
        assert!(l.iter().any(|(k, v)| k == "Pulse" && v == "not running"));
        assert!(!l.iter().any(|(k, _)| k == "Guest memory"));
    }

    #[test]
    fn render_only_draws_inside_damage() {
        let mut u = ui();
        u.open(Kind::About);
        let mut c = Canvas::new(1024, 768);
        c.px.fill(0x00123456);
        u.damage = Rect::new(900, 600, 50, 50);
        u.render(&mut c);
        assert_eq!(
            c.px[0], 0x00123456,
            "outside the damage rect stays untouched"
        );
        assert_eq!(c.px[(620 * 1024 + 920) as usize], VOID);
    }
}
