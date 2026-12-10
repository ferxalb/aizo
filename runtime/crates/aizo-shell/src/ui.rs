//! AiZO Desktop Shell UI: window manager, minimal top system bar, compact searchable launcher,
//! and native apps (Console, Files, Diagnostics, UI Kit Gallery, About) built on `aizo-ui`.
//!
//! Event-driven desktop composition with shadow-aware damage and backdrop support.

use crate::input::{self, Ev};
use crate::sys;
use aizo_ui::{
    draw_captured_popover, draw_card, draw_icon, draw_icon_button, draw_list_item, draw_scrollbar,
    draw_separator, draw_text_input, draw_window_frame, DrawCtx, Elevation, FontEngine,
    GalleryEvent, GalleryState, Icon, Insets, Material, MaterialDepth, MaterialEngine, Radius,
    Rect, Spacing, SplitPane, Surface, TextStyle, Theme, ThemeMode, TypeScale, VStack, WidgetState,
    WindowChromeLayout, WINDOW_TITLE_H,
};
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const PANEL_H: i32 = 32;
pub const MENU_W: i32 = 248;
pub const MENU_ROW_H: i32 = 30;
pub const LAUNCH_RECT: Rect = Rect::new(6, 4, 64, 24);
const SHADOW_PAD: i32 = Elevation::WINDOW_ACTIVE.spread + Elevation::WINDOW_ACTIVE.offset_y;
const MIN_WIN_W: i32 = 320;
const MIN_WIN_H: i32 = 220;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Console,
    Files,
    Diag,
    Gallery,
    About,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Console => "Console",
            Kind::Files => "Files",
            Kind::Diag => "Diagnostics",
            Kind::Gallery => "UI Kit Gallery",
            Kind::About => "About",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Kind::Console => Icon::Terminal,
            Kind::Files => Icon::Folder,
            Kind::Diag => Icon::Diagnostics,
            Kind::Gallery => Icon::Gallery,
            Kind::About => Icon::About,
        }
    }
}

struct MenuItem {
    name: &'static str,
    icon: Icon,
    kind: Option<Kind>,
}

const MENU: [MenuItem; 6] = [
    MenuItem {
        name: "Console",
        icon: Icon::Terminal,
        kind: Some(Kind::Console),
    },
    MenuItem {
        name: "Files",
        icon: Icon::Folder,
        kind: Some(Kind::Files),
    },
    MenuItem {
        name: "Diagnostics",
        icon: Icon::Diagnostics,
        kind: Some(Kind::Diag),
    },
    MenuItem {
        name: "UI Kit Gallery",
        icon: Icon::Gallery,
        kind: Some(Kind::Gallery),
    },
    MenuItem {
        name: "About",
        icon: Icon::About,
        kind: Some(Kind::About),
    },
    MenuItem {
        name: "Shutdown",
        icon: Icon::Power,
        kind: None,
    },
];

const FILE_LOCATIONS: [(&str, &str, Icon); 7] = [
    ("Root", "/", Icon::Home),
    ("etc", "/etc", Icon::System),
    ("proc", "/proc", Icon::Diagnostics),
    ("run", "/run", Icon::System),
    ("tmp", "/tmp", Icon::Folder),
    ("var", "/var", Icon::Folder),
    ("persist", "/persist", Icon::Folder),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    None,
    Shutdown,
}

#[derive(Clone, Copy, Debug)]
enum DragMode {
    Move {
        id: u32,
        ox: i32,
        oy: i32,
    },
    Resize {
        id: u32,
        orig: Rect,
        sx: i32,
        sy: i32,
    },
}

#[derive(Default)]
struct Console {
    lines: Vec<String>,
    input: String,
    inbox: Arc<Mutex<Vec<String>>>,
    busy: Arc<AtomicBool>,
    scroll: usize,
}

struct Files {
    path: String,
    entries: Vec<(String, bool, u64)>,
    scroll: usize,
    selected: Option<usize>,
    status: String,
}

pub struct Window {
    pub id: u32,
    pub kind: Kind,
    pub r: Rect,
    pub minimized: bool,
    pub maximized: bool,
    saved_rect: Option<Rect>,
    con: Console,
    files: Files,
    gallery: GalleryState,
}

pub struct Facts {
    pub kernel: String,
    pub arch: String,
    pub res: (i32, i32),
    pub mode_name: String,
    pub present: String,
}

const DRAG_CONTENT_BYTES: u64 = 1024 * 1024;

struct DragContent {
    id: u32,
    theme: ThemeMode,
    pixels: Surface,
}

pub struct Ui {
    pub w: i32,
    pub h: i32,
    pub windows: Vec<Window>,
    pub focus: Option<u32>,
    pub launcher: bool,
    pub launcher_query: String,
    next_id: u32,
    drag: Option<DragMode>,
    drag_content: Option<DragContent>,
    /// Panel pixels kept across a partial panel repaint (two halo-wide strips).
    panel_margins: Vec<u32>,
    pub pointer: (i32, i32),
    pub damage: Rect,
    pub keys: u64,
    pub clicks: u64,
    shift: bool,
    ctrl: bool,
    pub theme: Theme,
    pub pulse: Option<serde_json::Value>,
    pub facts: Facts,
    pub boot_secs: Option<f64>,
    wake_fd: i32,
    pub events: Vec<String>,
    /// Set when the user ran the built-in `stats` command; main() prints and then calls `note`.
    pub stats_requested: bool,
    /// Pending blur toggle requested by UI chrome or Gallery.
    pub blur_toggle_requested: bool,
    pub blur_enabled_mirror: bool,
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

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

impl Files {
    fn new() -> Self {
        let mut f = Files {
            path: "/".into(),
            entries: vec![],
            scroll: 0,
            selected: None,
            status: String::new(),
        };
        f.reload();
        f
    }

    fn reload(&mut self) {
        match build_entries(&self.path) {
            Ok(v) => {
                self.status = format!("{} items", v.len());
                self.entries = v;
            }
            Err(e) => {
                self.status = e;
                self.entries.clear();
            }
        }
        self.scroll = 0;
        self.selected = None;
    }

    fn navigate(&mut self, path: &str) {
        self.path = path.to_string();
        self.reload();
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
        self.scroll = 0;
        match cmd.trim() {
            "" => {}
            "clear" => self.lines.clear(),
            "help" => self
                .lines
                .push("runs /bin/sh -c <line>; built-ins: help, clear, stats".into()),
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
    pub fn new(w: i32, h: i32, facts: Facts, wake_fd: i32, mode: ThemeMode, blur: bool) -> Self {
        Self {
            w,
            h,
            windows: vec![],
            focus: None,
            launcher: false,
            launcher_query: String::new(),
            next_id: 1,
            drag: None,
            drag_content: None,
            panel_margins: Vec::new(),
            pointer: (w / 2, h / 2),
            damage: Rect::new(0, 0, w, h),
            keys: 0,
            clicks: 0,
            shift: false,
            ctrl: false,
            theme: Theme::new(mode),
            pulse: None,
            facts,
            boot_secs: None,
            wake_fd,
            events: vec![],
            stats_requested: false,
            blur_toggle_requested: false,
            blur_enabled_mirror: blur,
        }
    }

    fn dmg(&mut self, r: Rect) {
        self.damage = self.damage.union(r.clip(self.w, self.h));
    }

    fn dmg_window(&mut self, r: Rect) {
        self.dmg(r.expand(SHADOW_PAD));
    }

    fn dmg_all(&mut self) {
        self.dmg(Rect::new(0, 0, self.w, self.h));
    }

    fn theme_btn_rect(&self) -> Rect {
        Rect::new(self.w - 34, 4, 26, 24)
    }

    fn blur_btn_rect(&self) -> Rect {
        Rect::new(self.w - 64, 4, 26, 24)
    }

    fn filtered_menu(&self) -> Vec<usize> {
        let q = self.launcher_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return (0..MENU.len()).collect();
        }
        MENU.iter()
            .enumerate()
            .filter(|(_, m)| m.name.to_ascii_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn menu_rect(&self) -> Rect {
        let n = self.filtered_menu().len().max(1) as i32;
        // Search box (32) + padding (16) + items + separator gap
        let h = 52 + n * MENU_ROW_H + 14;
        Rect::new(8, PANEL_H + 6, MENU_W, h)
    }

    pub fn has_diag(&self) -> bool {
        self.windows
            .iter()
            .any(|w| w.kind == Kind::Diag && !w.minimized)
    }

    pub fn set_theme(&mut self, mode: ThemeMode) {
        if self.theme.mode != mode {
            self.theme = Theme::new(mode);
            self.events
                .push(format!("theme {}", mode.label().to_lowercase()));
            self.dmg_all();
        }
    }

    pub fn open(&mut self, kind: Kind) {
        let (mut ww, mut wh) = match kind {
            Kind::Console => (580, 350),
            Kind::Files => (600, 400),
            Kind::Diag => (540, 390),
            Kind::Gallery => (720, 560),
            Kind::About => (420, 240),
        };
        ww = ww.min(self.w - 16);
        wh = wh.min(self.h - PANEL_H - 16);
        let n = self.windows.len() as i32;
        let x = (44 + n * 28).min(self.w - ww - 8).max(8);
        let y = (PANEL_H + 22 + n * 28)
            .min(self.h - wh - 8)
            .max(PANEL_H + 8);
        let id = self.next_id;
        self.next_id += 1;
        let mut con = Console::default();
        if kind == Kind::Console {
            con.lines.push(
                "AiZO console. Type a command and press Enter (/bin/sh). 'help' for built-ins."
                    .into(),
            );
        }
        let r = Rect::new(x, y, ww, wh);
        self.windows.push(Window {
            id,
            kind,
            r,
            minimized: false,
            maximized: false,
            saved_rect: None,
            con,
            files: Files::new(),
            gallery: GalleryState::default(),
        });
        self.set_focus(Some(id));
        self.dmg_window(r);
        self.events
            .push(format!("window-open {} id={id}", kind.title()));
    }

    fn close(&mut self, id: u32) {
        if let Some(i) = self.windows.iter().position(|w| w.id == id) {
            let w = self.windows.remove(i);
            self.dmg_window(w.r);
            self.events
                .push(format!("window-close {} id={id}", w.kind.title()));
            if self.focus == Some(id) {
                let nf = self
                    .windows
                    .iter()
                    .rev()
                    .find(|w| !w.minimized)
                    .map(|w| w.id);
                self.set_focus(nf);
            }
        }
        self.dmg(Rect::new(0, 0, self.w, PANEL_H + 2));
    }

    fn minimize(&mut self, id: u32) {
        let mut dmg_r = None;
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            w.minimized = true;
            dmg_r = Some(w.r);
        }
        if let Some(r) = dmg_r {
            self.dmg_window(r);
            if self.focus == Some(id) {
                let nf = self
                    .windows
                    .iter()
                    .rev()
                    .find(|w| !w.minimized)
                    .map(|w| w.id);
                self.set_focus(nf);
            }
            self.dmg(Rect::new(0, 0, self.w, PANEL_H + 2));
        }
    }

    fn toggle_maximize(&mut self, id: u32) {
        let work = Rect::new(8, PANEL_H + 8, self.w - 16, self.h - PANEL_H - 16);
        let mut dmg_r = None;
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            let old = w.r;
            if w.maximized {
                if let Some(prev) = w.saved_rect.take() {
                    w.r = prev;
                }
                w.maximized = false;
            } else {
                w.saved_rect = Some(w.r);
                w.r = work;
                w.maximized = true;
            }
            dmg_r = Some(old.union(w.r));
        }
        if let Some(r) = dmg_r {
            self.dmg_window(r);
        }
    }

    fn set_focus(&mut self, id: Option<u32>) {
        if self.focus == id
            && (id.is_none()
                || self
                    .windows
                    .last()
                    .is_some_and(|w| Some(w.id) == id && !w.minimized))
        {
            return;
        }
        if let Some(i) = id {
            if let Some(pos) = self.windows.iter().position(|w| w.id == i) {
                let mut w = self.windows.remove(pos);
                w.minimized = false;
                let wr = w.r;
                self.windows.push(w);
                self.dmg_window(wr);
            }
        }
        if self.focus != id {
            let rects: Vec<Rect> = self
                .windows
                .iter()
                .filter(|w| Some(w.id) == self.focus || Some(w.id) == id)
                .map(|w| w.r)
                .collect();
            for r in rects {
                self.dmg_window(r);
            }
            self.focus = id;
        }
        self.dmg(Rect::new(0, 0, self.w, PANEL_H + 2));
    }

    pub fn toggle_launcher(&mut self, on: bool) {
        if self.launcher != on {
            let old_r = self.menu_rect();
            self.launcher = on;
            if !on {
                self.launcher_query.clear();
            }
            let new_r = self.menu_rect();
            self.dmg(old_r.union(new_r).expand(SHADOW_PAD));
            self.dmg(Rect::new(0, 0, self.w, PANEL_H + 2));
            self.events
                .push(format!("launcher {}", if on { "open" } else { "closed" }));
        }
    }

    fn win_at(&self, x: i32, y: i32) -> Option<usize> {
        self.windows
            .iter()
            .rposition(|w| !w.minimized && w.r.contains(x, y))
    }

    pub fn handle(&mut self, ev: Ev) -> Action {
        if !matches!(ev, Ev::MoveTo { .. } | Ev::Rel { wheel: 0, .. }) {
            self.drag_content = None;
        }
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
        let prev = self.pointer;
        self.pointer = (x, y);
        if let Some(mode) = self.drag {
            let (sw, sh) = (self.w, self.h);
            match mode {
                DragMode::Move { id, ox, oy } => {
                    let mut u = None;
                    if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                        let old = w.r;
                        let (ww, wh) = (old.width(), old.height());
                        let nx = (x - ox).clamp(-(ww - 60), sw - 60);
                        let ny = (y - oy).clamp(PANEL_H, sh - WINDOW_TITLE_H);
                        w.r = Rect::new(nx, ny, ww, wh);
                        w.maximized = false;
                        u = Some(old.union(w.r));
                    }
                    if let Some(u) = u {
                        self.dmg_window(u);
                    }
                }
                DragMode::Resize { id, orig, sx, sy } => {
                    let mut u = None;
                    if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                        let old = w.r;
                        let nw = (orig.width() + (x - sx)).clamp(MIN_WIN_W, sw - orig.x0 - 4);
                        let nh = (orig.height() + (y - sy)).clamp(MIN_WIN_H, sh - orig.y0 - 4);
                        w.r = Rect::new(orig.x0, orig.y0, nw, nh);
                        w.maximized = false;
                        u = Some(old.union(w.r));
                    }
                    if let Some(u) = u {
                        self.dmg_window(u);
                    }
                }
            }
            return;
        }
        let old_hover = self.hover_damage(prev);
        let new_hover = self.hover_damage(self.pointer);
        if prev != self.pointer && (!old_hover.is_empty() || !new_hover.is_empty()) {
            self.dmg(old_hover.union(new_hover));
        }
    }

    fn hover_damage(&self, (x, y): (i32, i32)) -> Rect {
        if y < PANEL_H {
            // Keep launcher, theme/blur toggles and task buttons current.
            return Rect::new(0, 0, self.w, PANEL_H);
        }
        if self.launcher {
            let menu = self.menu_rect();
            if menu.contains(x, y) {
                return Rect::new(
                    menu.x0,
                    y / 4 * 4 - MENU_ROW_H,
                    menu.width(),
                    MENU_ROW_H * 2,
                )
                .intersect(menu);
            }
        }
        let mut damage = Rect::default();
        for win in &self.windows {
            if win.minimized || !win.r.contains(x, y) {
                continue;
            }
            let layout = WindowChromeLayout::compute(win.r);
            for rect in [layout.btn_close, layout.btn_minimize, layout.btn_maximize] {
                if rect.contains(x, y) {
                    damage = damage.union(rect);
                }
            }
            if layout.content.contains(x, y) {
                match win.kind {
                    Kind::Files => {
                        // Hover treatments paint the entire row or button.
                        damage = damage.union(
                            Rect::new(
                                layout.content.x0,
                                y / 4 * 4 - 26,
                                layout.content.width(),
                                56,
                            )
                            .intersect(layout.content),
                        );
                    }
                    Kind::Gallery => {
                        damage = damage.union(layout.content);
                    }
                    _ => {}
                }
            }
        }
        damage
    }

    fn scroll(&mut self, wheel: i32) {
        let (px, py) = self.pointer;
        if let Some(i) = self.win_at(px, py) {
            let r = self.windows[i].r;
            let content_h = WindowChromeLayout::compute(r).content.height();
            let mut changed = false;
            match self.windows[i].kind {
                Kind::Files => {
                    let f = &mut self.windows[i].files;
                    let next =
                        (f.scroll as i32 - wheel * 2).clamp(0, f.entries.len() as i32) as usize;
                    if next != f.scroll {
                        f.scroll = next;
                        changed = true;
                    }
                }
                Kind::Gallery => {
                    changed = self.windows[i].gallery.scroll_by(-wheel * 36, content_h);
                }
                Kind::Console => {
                    let c = &mut self.windows[i].con;
                    let max_s = c.lines.len();
                    let next = (c.scroll as i32 + wheel * 2).clamp(0, max_s as i32) as usize;
                    if next != c.scroll {
                        c.scroll = next;
                        changed = true;
                    }
                }
                _ => {}
            }
            if changed {
                let damage = if self.windows[i].kind == Kind::Files {
                    let pane =
                        SplitPane::horizontal(WindowChromeLayout::compute(r).content, 148).content;
                    Rect::from_edges(pane.x0, pane.y0 + 36 + 5, pane.x1, pane.y1)
                } else {
                    r
                };
                self.dmg(damage);
            }
        }
    }

    fn press(&mut self, x: i32, y: i32) -> Action {
        if self.launcher {
            let m = self.menu_rect();
            if m.contains(x, y) {
                // Click inside search field keeps launcher open
                let search_r = Rect::new(m.x0 + 10, m.y0 + 10, m.width() - 20, 30);
                if search_r.contains(x, y) {
                    return Action::None;
                }
                let list_y0 = m.y0 + 50;
                let items = self.filtered_menu();
                let mut cur_y = list_y0;
                for idx in items {
                    let item = &MENU[idx];
                    if item.kind.is_none() {
                        cur_y += 9; // separator gap
                    }
                    let row_r = Rect::new(m.x0 + 8, cur_y, m.width() - 16, MENU_ROW_H);
                    if row_r.contains(x, y) {
                        self.toggle_launcher(false);
                        self.events.push(format!("launcher-select {}", item.name));
                        return match item.kind {
                            Some(k) => {
                                self.open(k);
                                Action::None
                            }
                            None => Action::Shutdown,
                        };
                    }
                    cur_y += MENU_ROW_H;
                }
                return Action::None;
            }
            self.toggle_launcher(false);
            if LAUNCH_RECT.contains(x, y) {
                return Action::None;
            }
        }

        // Top system bar hits
        if y < PANEL_H {
            if LAUNCH_RECT.contains(x, y) {
                self.toggle_launcher(true);
                return Action::None;
            }
            if self.theme_btn_rect().contains(x, y) {
                self.set_theme(self.theme.mode.toggle());
                return Action::None;
            }
            if self.blur_btn_rect().contains(x, y) {
                self.blur_toggle_requested = true;
                self.dmg_all();
                return Action::None;
            }
            // Window tabs
            let mut tx = LAUNCH_RECT.x1 + 10;
            let tabs: Vec<(u32, String)> = self
                .windows
                .iter()
                .map(|w| (w.id, w.kind.title().to_string()))
                .collect();
            for (id, t) in tabs {
                let tw = (t.len() as i32 * 7 + 34).clamp(76, 150);
                let tr = Rect::new(tx, 4, tw, PANEL_H - 8);
                if tr.contains(x, y) {
                    self.set_focus(Some(id));
                    return Action::None;
                }
                tx += tw + 6;
            }
            return Action::None;
        }

        // Window hit-testing (topmost non-minimized)
        if let Some(i) = self.win_at(x, y) {
            let id = self.windows[i].id;
            self.set_focus(Some(id));
            let Some((r, kind)) = self.windows.last().map(|w| (w.r, w.kind)) else {
                return Action::None;
            };
            let chrome = WindowChromeLayout::compute(r);
            if chrome.btn_close.contains(x, y) {
                self.close(id);
                return Action::None;
            }
            if chrome.btn_minimize.contains(x, y) {
                self.minimize(id);
                return Action::None;
            }
            if chrome.btn_maximize.contains(x, y) {
                self.toggle_maximize(id);
                return Action::None;
            }
            if chrome.titlebar.contains(x, y) {
                self.drag = Some(DragMode::Move {
                    id,
                    ox: x - r.x0,
                    oy: y - r.y0,
                });
                return Action::None;
            }
            if chrome.resize_grip.contains(x, y) {
                self.drag = Some(DragMode::Resize {
                    id,
                    orig: r,
                    sx: x,
                    sy: y,
                });
                return Action::None;
            }

            // In-window component interactions
            match kind {
                Kind::Files => self.press_files(chrome.content, x, y),
                Kind::Gallery => {
                    let ev = if let Some(w) = self.windows.last_mut() {
                        w.gallery.click(x, y)
                    } else {
                        GalleryEvent::None
                    };
                    match ev {
                        GalleryEvent::None => {}
                        GalleryEvent::Redraw => {
                            self.events.push("gallery-interact".into());
                            self.dmg(r);
                        }
                        GalleryEvent::SetTheme(mode) => self.set_theme(mode),
                        GalleryEvent::ToggleBlur => {
                            self.blur_toggle_requested = true;
                            self.dmg_all();
                        }
                    }
                }
                _ => {}
            }
        } else {
            self.set_focus(None);
        }
        Action::None
    }

    fn press_files(&mut self, content: Rect, x: i32, y: i32) {
        let split = SplitPane::horizontal(content, 148);
        let Some(w) = self.windows.last_mut() else {
            return;
        };
        // Sidebar location clicks
        if split.sidebar.contains(x, y) {
            let mut sbs = VStack::padded(split.sidebar, Insets::all(Spacing::SM), Spacing::XS);
            let _hdr = sbs.take(18);
            for &(_, path, _) in &FILE_LOCATIONS {
                let row = sbs.take(26);
                if row.contains(x, y) {
                    w.files.navigate(path);
                    self.dmg(content);
                    return;
                }
            }
            return;
        }
        // Main pane: toolbar (36px) + separator (1px) + list rows (26px)
        let toolbar = Rect::new(
            split.content.x0,
            split.content.y0,
            split.content.width(),
            36,
        );
        let up_btn = Rect::new(toolbar.x0 + Spacing::SM, toolbar.y0 + 5, 26, 26);
        if up_btn.contains(x, y) {
            w.files.up();
            self.dmg(content);
            return;
        }
        let list_y0 = toolbar.y1 + 5;
        if y >= list_y0 && x >= split.content.x0 && x < split.content.x1 - 10 {
            let row = ((y - list_y0) / 26) as usize;
            let base = w.files.scroll;
            if row == 0 {
                w.files.up();
            } else if let Some((name, is_dir, size)) = w.files.entries.get(base + row - 1).cloned()
            {
                w.files.selected = Some(base + row - 1);
                if is_dir {
                    w.files.enter(&name);
                } else {
                    w.files.status = format!("{name} · {}", format_size(size));
                }
            }
            self.dmg(content);
        }
    }

    fn key(&mut self, code: u16, down: bool) -> Action {
        if code == input::KEY_LSHIFT || code == input::KEY_RSHIFT {
            self.shift = down;
            return Action::None;
        }
        if code == input::KEY_LCTRL || code == input::KEY_RCTRL {
            self.ctrl = down;
            return Action::None;
        }
        if !down {
            return Action::None;
        }
        if code == input::KEY_F12 {
            self.stats_requested = true;
            return Action::None;
        }
        if self.ctrl && code == input::KEY_K {
            self.toggle_launcher(!self.launcher);
            return Action::None;
        }
        self.keys += 1;
        if code == input::KEY_LMETA {
            self.toggle_launcher(!self.launcher);
            return Action::None;
        }
        if self.launcher {
            if code == input::KEY_ESC {
                self.toggle_launcher(false);
                return Action::None;
            }
            if code == input::KEY_ENTER {
                let items = self.filtered_menu();
                if let Some(&idx) = items.first() {
                    let item = &MENU[idx];
                    self.toggle_launcher(false);
                    self.events.push(format!("launcher-select {}", item.name));
                    return match item.kind {
                        Some(k) => {
                            self.open(k);
                            Action::None
                        }
                        None => Action::Shutdown,
                    };
                }
                return Action::None;
            }
            if code == input::KEY_BACKSPACE {
                if self.launcher_query.pop().is_some() {
                    let mr = self.menu_rect();
                    self.dmg(mr.expand(SHADOW_PAD));
                }
                return Action::None;
            }
            if let Some(c) = input::keychar(code, self.shift) {
                if self.launcher_query.len() < 32 {
                    let old_r = self.menu_rect();
                    self.launcher_query.push(c);
                    let new_r = self.menu_rect();
                    self.dmg(old_r.union(new_r).expand(SHADOW_PAD));
                }
            }
            return Action::None;
        }

        let wake = self.wake_fd;
        let Some(fid) = self.focus else {
            return Action::None;
        };
        let Some(w) = self
            .windows
            .iter_mut()
            .find(|w| w.id == fid && !w.minimized)
        else {
            return Action::None;
        };
        let content = WindowChromeLayout::compute(w.r).content;
        let content_h = content.height();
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
            Kind::Gallery => {
                if code == input::KEY_PAGEDOWN {
                    redraw = w.gallery.scroll_by(140, content_h);
                } else if code == input::KEY_PAGEUP {
                    redraw = w.gallery.scroll_by(-140, content_h);
                } else if code == input::KEY_BACKSPACE {
                    redraw = w.gallery.backspace();
                } else if let Some(c) = input::keychar(code, self.shift) {
                    redraw = w.gallery.type_char(c);
                }
            }
            _ => {}
        }
        if redraw {
            self.dmg(content);
        }
        Action::None
    }

    pub fn drain_console(&mut self) {
        let mut dirty = Rect::default();
        for w in &mut self.windows {
            if let Ok(mut g) = w.con.inbox.lock() {
                if !g.is_empty() {
                    for l in g.iter().take(40) {
                        self.events.push(format!("console-out {l}"));
                    }
                    w.con.lines.append(&mut g);
                    if self
                        .drag_content
                        .as_ref()
                        .is_some_and(|entry| entry.id == w.id)
                    {
                        self.drag_content = None;
                    }
                    let n = w.con.lines.len();
                    if n > 500 {
                        w.con.lines.drain(..n - 500);
                    }
                    if !w.minimized {
                        dirty = dirty.union(WindowChromeLayout::compute(w.r).content);
                    }
                }
            }
        }
        self.dmg(dirty);
    }

    pub fn note(&mut self, line: String) {
        let id = self.focus;
        let target = self
            .windows
            .iter_mut()
            .rev()
            .find(|w| w.kind == Kind::Console && (id.is_none() || Some(w.id) == id));
        if let Some(w) = target {
            w.con.lines.push(line);
            if self
                .drag_content
                .as_ref()
                .is_some_and(|entry| entry.id == w.id)
            {
                self.drag_content = None;
            }
            let r = WindowChromeLayout::compute(w.r).content;
            self.dmg(r);
        }
    }

    pub fn set_pulse(&mut self, v: Option<serde_json::Value>) {
        if v != self.pulse {
            self.pulse = v;
            let r = self
                .windows
                .iter()
                .find(|w| w.kind == Kind::Diag && !w.minimized)
                .map(|w| w.r);
            if let Some(r) = r {
                self.dmg(r);
            }
        }
    }

    // ---------------------------------------------------------------- rendering

    pub fn drag_cache_bytes(&self) -> usize {
        self.drag_content
            .as_ref()
            .map_or(0, |cache| cache.pixels.px.capacity() * size_of::<u32>())
    }

    fn panel_material(&self) -> Material {
        MaterialDepth::Regular.tinted(
            self.theme.colors.surface,
            self.theme.chrome_blur_tint_alpha(),
        )
    }

    fn panel_support(&self) -> Rect {
        MaterialEngine::support(
            Rect::new(0, 0, self.w, PANEL_H),
            self.panel_material(),
            Rect::new(0, 0, self.w, self.h),
        )
    }

    fn composition_damage(&self, blur: bool) -> Rect {
        let screen = Rect::new(0, 0, self.w, self.h);
        let mut clip = self.damage.intersect(screen);
        if !blur || clip.is_empty() {
            return clip;
        }
        let panel = self.panel_support();
        let menu = self
            .launcher
            .then(|| MaterialEngine::support(self.menu_rect(), self.panel_material(), screen));
        // A bounding union may touch more layers. Close over their support
        // before drawing any pixels, using stable screen/layer boundaries.
        loop {
            let previous = clip;
            for support in [Some(panel), menu].into_iter().flatten() {
                if support.overlaps(clip) {
                    clip = clip.union(support);
                }
            }
            for win in &self.windows {
                if win.kind == Kind::Gallery && !win.minimized {
                    let content = WindowChromeLayout::compute(win.r).content.intersect(screen);
                    if content.overlaps(clip) {
                        clip = clip.union(content);
                    }
                }
            }
            if clip == previous {
                return clip;
            }
        }
    }

    pub fn render(
        &mut self,
        surf: &mut Surface,
        fonts: &mut FontEngine,
        materials: &mut MaterialEngine,
    ) -> (Rect, u64) {
        self.blur_enabled_mirror = materials.policy.enabled;
        let mut clip = self.composition_damage(materials.policy.enabled);
        if clip.is_empty() {
            return (clip, 0);
        }
        let damage = self.damage.intersect(surf.bounds());
        let panel = self.panel_support();
        let split_panel = materials.policy.enabled
            && panel.overlaps(damage)
            && damage.width() < self.w
            && !self.launcher
            && !self
                .windows
                .iter()
                .any(|w| w.kind == Kind::Gallery && !w.minimized);
        let mut split = split_panel;
        let mut pixels = 0;
        loop {
            let quality = materials.admission_cost();
            // Only panel columns within one filter halo of the damage can
            // change. Their support is recomposed; the panel pixels of that
            // support outside those columns are restored afterwards.
            let local = split.then(|| {
                let bar = Rect::new(0, 0, self.w, PANEL_H);
                let screen = Rect::new(0, 0, self.w, self.h);
                let affected = MaterialEngine::affected(bar, damage, self.panel_material());
                let support =
                    MaterialEngine::local_support(bar, affected, self.panel_material(), screen);
                (affected, support)
            });
            if let Some((affected, support)) = local {
                clip = damage.union(support);
                self.save_panel_margins(surf, affected, support);
                self.compose_layers(surf, fonts, materials, support);
                let below =
                    Rect::from_edges(damage.x0, damage.y0.max(support.y1), damage.x1, damage.y1);
                if !below.is_empty() {
                    self.compose_layers(surf, fonts, materials, below);
                }
                pixels += support.area() + below.area();
            } else {
                self.compose_layers(surf, fonts, materials, clip);
                pixels += clip.area();
            }
            surf.clip = clip;
            self.compose_chrome(surf, fonts, materials, local);
            if let Some((affected, support)) = local {
                self.restore_panel_margins(surf, affected, support);
            }
            if quality == materials.admission_cost() {
                return (clip, pixels);
            }
            // Refresh all surfaces after calibration changes their admission.
            clip = surf.bounds();
            split = false;
        }
    }

    /// Panel rows of `support` left and right of the repainted columns.
    fn panel_margins(&self, affected: Rect, support: Rect) -> [Rect; 2] {
        let rows = Rect::new(0, 0, self.w, PANEL_H).intersect(support);
        [
            Rect::from_edges(rows.x0, rows.y0, affected.x0.min(rows.x1), rows.y1),
            Rect::from_edges(affected.x1.max(rows.x0), rows.y0, rows.x1, rows.y1),
        ]
    }

    fn save_panel_margins(&mut self, surf: &Surface, affected: Rect, support: Rect) {
        self.panel_margins.clear();
        for margin in self.panel_margins(affected, support) {
            for y in margin.y0..margin.y1 {
                let row = (y * surf.w) as usize;
                let span =
                    &surf.px[row + margin.x0.max(0) as usize..row + margin.x1.max(0) as usize];
                self.panel_margins.extend_from_slice(span);
            }
        }
    }

    fn restore_panel_margins(&mut self, surf: &mut Surface, affected: Rect, support: Rect) {
        let mut saved = self.panel_margins.as_slice();
        for margin in self.panel_margins(affected, support) {
            for y in margin.y0..margin.y1 {
                let row = (y * surf.w) as usize;
                let span =
                    &mut surf.px[row + margin.x0.max(0) as usize..row + margin.x1.max(0) as usize];
                let (head, rest) = saved.split_at(span.len());
                span.copy_from_slice(head);
                saved = rest;
            }
        }
    }

    fn compose_layers(
        &mut self,
        surf: &mut Surface,
        fonts: &mut FontEngine,
        materials: &mut MaterialEngine,
        clip: Rect,
    ) {
        surf.clip = clip;
        let opaque = self.windows.iter().rposition(|win| {
            if win.minimized {
                return false;
            }
            let body = win.r.inset(Insets::all(Radius::LG));
            clip.intersect(body) == clip
                || clip.intersect(WindowChromeLayout::compute(win.r).content) == clip
        });
        // Rows of each visible window between its rounded corners are opaque
        // across its full width, so lower layers are not drawn there.
        let covers: Vec<Option<Rect>> = self
            .windows
            .iter()
            .map(|win| (!win.minimized).then(|| win.r.inset(Insets::xy(0, Radius::LG))))
            .collect();
        if opaque.is_none() {
            // 1. Monochromatic Sequoia-inspired desktop wallpaper (clipped to damage)
            for exposed in uncovered(clip, covers.iter().flatten()) {
                surf.with_clip(exposed, |s| s.draw_wallpaper(&self.theme));
            }

            // Subtle bottom-right watermark
            let wm = "AiZO";
            let wm_style = TextStyle::mono_semibold(TypeScale::CAPTION);
            let wm_w = fonts.measure(wm, wm_style);
            fonts.draw_text(
                surf,
                self.w - wm_w - 16,
                self.h - 24,
                wm,
                wm_style,
                self.theme.colors.text_muted,
            );
        }

        let focus = self.focus;
        let pointer = self.pointer;
        let theme = self.theme;
        let diag_lines = self.windows[opaque.unwrap_or(0)..]
            .iter()
            .any(|win| win.kind == Kind::Diag && !win.minimized && win.r.overlaps(clip))
            .then(|| self.diag_lines());
        let facts = &self.facts;

        // Lower layers are redundant when an opaque body covers the entire
        // composition clip, including any filter support.
        let first = opaque.unwrap_or(0);
        for (index, w) in self.windows.iter_mut().enumerate().skip(first) {
            if w.minimized {
                continue;
            }
            if !w.r.expand(SHADOW_PAD).overlaps(clip) {
                continue;
            }
            // A Gallery samples its own content for materials, so it is
            // composed over the whole clip; other windows skip covered rows.
            let pieces = if w.kind == Kind::Gallery {
                vec![clip]
            } else {
                uncovered(clip, covers[index + 1..].iter().flatten())
            };
            for piece in pieces {
                surf.clip = piece;
                if !w.r.expand(SHADOW_PAD).overlaps(piece) {
                    continue;
                }
                let active = Some(w.id) == focus;
                let mut ctx = DrawCtx {
                    surf,
                    fonts,
                    materials,
                    theme: &theme,
                };
                let chrome = draw_window_frame(
                    &mut ctx,
                    w.r,
                    w.kind.icon(),
                    w.kind.title(),
                    active,
                    pointer,
                );
                let prev_clip = ctx.surf.clip;
                ctx.surf.clip = prev_clip
                    .intersect(chrome.content)
                    .clip(ctx.surf.w, ctx.surf.h);
                if !ctx.surf.clip.is_empty() {
                    match w.kind {
                        Kind::Files | Kind::Console
                            if active
                                && !w.con.busy.load(Ordering::Relaxed)
                                && matches!(self.drag, Some(DragMode::Move { id, .. }) if id == w.id)
                                && !chrome.content.contains(pointer.0, pointer.1)
                                && w.r.area() * 4 <= DRAG_CONTENT_BYTES =>
                        {
                            draw_drag_content(&mut ctx, w, &mut self.drag_content);
                        }
                        Kind::Console => draw_console(&mut ctx, chrome.content, &w.con, active),
                        Kind::Files => draw_files(&mut ctx, chrome.content, &w.files, pointer),
                        Kind::Diag => draw_diagnostics(
                            &mut ctx,
                            chrome.content,
                            diag_lines.as_deref().unwrap_or(&[]),
                        ),
                        Kind::Gallery => w.gallery.render(&mut ctx, chrome.content, pointer),
                        Kind::About => draw_about(
                            &mut ctx,
                            chrome.content,
                            &facts.kernel,
                            &facts.arch,
                            &facts.present,
                            facts.res,
                        ),
                    }
                }
            }
        }
        surf.clip = clip;
    }

    /// `local` is (affected panel columns, their recomposed support) when
    /// only part of the panel is repainted.
    fn compose_chrome(
        &self,
        surf: &mut Surface,
        fonts: &mut FontEngine,
        materials: &mut MaterialEngine,
        local: Option<(Rect, Rect)>,
    ) {
        // 3. Top system bar (material / optional backdrop blur)
        let mut ctx = DrawCtx {
            surf,
            fonts,
            materials,
            theme: &self.theme,
        };
        if self.launcher {
            let support =
                MaterialEngine::support(self.menu_rect(), self.panel_material(), ctx.surf.bounds());
            ctx.materials.capture_backdrop(ctx.surf, support);
        }
        let bar = Rect::new(0, 0, self.w, PANEL_H);
        let screen = Rect::new(0, 0, self.w, self.h);
        if let Some((affected, support)) = local {
            let clip = ctx.surf.clip;
            ctx.surf.clip = clip.intersect(affected);
            ctx.materials
                .paint_local(ctx.surf, bar, 0, self.panel_material(), (screen, support));
            self.draw_panel_foreground(&mut ctx);
            ctx.surf.clip = clip;
            return;
        }
        ctx.materials
            .paint_in_domain(ctx.surf, bar, 0, self.panel_material(), screen);

        if self.launcher {
            self.draw_menu(&mut ctx);
        }
        self.draw_panel_foreground(&mut ctx);
    }

    fn draw_panel_foreground(&self, ctx: &mut DrawCtx<'_>) {
        let bar = Rect::new(0, 0, self.w, PANEL_H);
        if !bar.overlaps(ctx.surf.clip) {
            return;
        }
        let c = ctx.theme.colors;
        ctx.surf
            .fill_rect(Rect::new(0, PANEL_H - 1, self.w, 1), c.separator);

        // Left: AiZO launcher button
        let l_hot = LAUNCH_RECT.contains(self.pointer.0, self.pointer.1);
        let l_bg = if self.launcher {
            Some(c.accent_subtle)
        } else if l_hot {
            Some(c.hover_fill)
        } else {
            None
        };
        if let Some(bg) = l_bg {
            ctx.surf.fill_rounded_rect(LAUNCH_RECT, Radius::SM, bg, 255);
        }
        let l_fg = if self.launcher {
            c.accent
        } else {
            c.text_primary
        };
        ctx.fonts.draw_text_vcenter(
            ctx.surf,
            LAUNCH_RECT.x0 + 12,
            LAUNCH_RECT,
            "AiZO",
            TextStyle::mono_semibold(TypeScale::UI),
            l_fg,
        );

        // Contextual window pills
        let mut tx = LAUNCH_RECT.x1 + 10;
        let right_guard = self.blur_btn_rect().x0 - 12;
        for w in &self.windows {
            let t = w.kind.title();
            let tw = (t.len() as i32 * 7 + 34).clamp(76, 150);
            if tx + tw > right_guard {
                break;
            }
            let tr = Rect::new(tx, 4, tw, PANEL_H - 8);
            let focused = Some(w.id) == self.focus && !w.minimized;
            let hot = tr.contains(self.pointer.0, self.pointer.1);
            if focused {
                ctx.surf.fill_rounded_rect(tr, Radius::SM, c.elevated, 255);
                ctx.surf
                    .stroke_rounded_rect(tr, Radius::SM, c.border_subtle, 255);
            } else if hot {
                ctx.surf
                    .fill_rounded_rect(tr, Radius::SM, c.hover_fill, 160);
            }
            let ic_r = Rect::new(tr.x0 + 8, tr.y0 + 5, 13, 13);
            draw_icon(
                ctx.surf,
                w.kind.icon(),
                ic_r,
                if focused { c.accent } else { c.text_muted },
            );
            let style = TextStyle::mono(TypeScale::LABEL);
            let shown = ctx.fonts.truncate(t, style, tw - 32);
            ctx.fonts.draw_text_vcenter(
                ctx.surf,
                tr.x0 + 26,
                tr,
                &shown,
                style,
                if focused {
                    c.text_primary
                } else {
                    c.text_secondary
                },
            );
            tx += tw + 6;
        }

        // Right: Blur toggle + Theme toggle (clean, minimal chrome)
        let br = self.blur_btn_rect();
        let b_state = if br.contains(self.pointer.0, self.pointer.1) {
            WidgetState::Hover
        } else if ctx.materials.policy.enabled {
            WidgetState::Selected
        } else {
            WidgetState::Normal
        };
        draw_icon_button(ctx, br, Icon::Sparkle, b_state, false);

        let tr = self.theme_btn_rect();
        let t_state = if tr.contains(self.pointer.0, self.pointer.1) {
            WidgetState::Hover
        } else {
            WidgetState::Normal
        };
        let t_icon = match ctx.theme.mode {
            ThemeMode::Dark => Icon::Moon,
            ThemeMode::Light => Icon::Sun,
        };
        draw_icon_button(ctx, tr, t_icon, t_state, false);
    }

    fn draw_menu(&self, ctx: &mut DrawCtx<'_>) {
        let m = self.menu_rect();
        if !m.expand(SHADOW_PAD).overlaps(ctx.surf.clip) {
            return;
        }
        draw_captured_popover(ctx, m, Radius::LG);

        // Search input at top of launcher
        let search_r = Rect::new(m.x0 + 10, m.y0 + 10, m.width() - 20, 30);
        draw_text_input(
            ctx,
            search_r,
            &self.launcher_query,
            "Search apps...",
            Some(Icon::Search),
            Some("Ctrl K"),
            WidgetState::Focused,
        );

        let items = self.filtered_menu();
        let mut cur_y = m.y0 + 50;
        for (pos, idx) in items.iter().enumerate() {
            let item = &MENU[*idx];
            if item.kind.is_none() {
                draw_separator(ctx, Rect::new(m.x0 + 10, cur_y + 3, m.width() - 20, 1));
                cur_y += 9;
            }
            let row = Rect::new(m.x0 + 8, cur_y, m.width() - 16, MENU_ROW_H);
            let hot = row.contains(self.pointer.0, self.pointer.1);
            let st = if hot {
                WidgetState::Hover
            } else if pos == 0 && !self.launcher_query.is_empty() {
                WidgetState::Selected
            } else {
                WidgetState::Normal
            };
            draw_list_item(
                ctx,
                row,
                Some(item.icon),
                item.name,
                None,
                st,
                item.kind.is_none(),
            );
            cur_y += MENU_ROW_H;
        }
    }

    /// Rows for the Diagnostics window: static facts + latest Pulse snapshot (never invented).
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
                format!(
                    "aizo-shell · KMS {} · blur {}",
                    f.present,
                    if self.blur_enabled_mirror {
                        "on"
                    } else {
                        "off"
                    }
                ),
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

    #[allow(clippy::too_many_arguments)]
    pub fn state_json(
        &self,
        ready: bool,
        frames: u64,
        flips: u64,
        bytes_copied: u64,
        full_frame_bytes: u64,
        wakeups: u64,
        blur_enabled: bool,
    ) -> serde_json::Value {
        serde_json::json!({
            "schema": 1,
            "name": "aizo-shell",
            "pid": sys::getpid(),
            "state": if ready { "ready" } else { "starting" },
            "theme": self.theme.mode.label().to_lowercase(),
            "blur_enabled": blur_enabled,
            "width": self.w, "height": self.h, "mode": self.facts.mode_name, "present": self.facts.present,
            "boot_secs": self.boot_secs,
            "frames": frames, "page_flips": flips, "bytes_copied": bytes_copied, "full_frame_bytes": full_frame_bytes, "wakeups": wakeups,
            "launcher_open": self.launcher, "pointer": [self.pointer.0, self.pointer.1],
            "keys": self.keys, "clicks": self.clicks, "focus": self.focus,
            "windows": self.windows.iter().map(|w| serde_json::json!({
                "id": w.id, "kind": w.kind.title(), "x": w.r.x0, "y": w.r.y0, "w": w.r.width(), "h": w.r.height(),
                "focused": Some(w.id) == self.focus,
                "minimized": w.minimized,
                "maximized": w.maximized,
            })).collect::<Vec<_>>(),
        })
    }
}

// ---------------------------------------------------------------- migrated native apps

/// Parts of `clip` outside every cover, as disjoint rectangles. Past
/// `MAX_PIECES` the remaining covers are ignored, which only draws more.
fn uncovered<'a>(clip: Rect, covers: impl Iterator<Item = &'a Rect>) -> Vec<Rect> {
    const MAX_PIECES: usize = 8;
    let mut pieces = vec![clip];
    for &cover in covers {
        if pieces.len() > MAX_PIECES {
            break;
        }
        pieces = pieces
            .into_iter()
            .flat_map(|piece| piece.subtract(cover))
            .filter(|piece| !piece.is_empty())
            .collect();
    }
    pieces
}

fn draw_console(ctx: &mut DrawCtx<'_>, content: Rect, con: &Console, active: bool) {
    let c = ctx.theme.colors;
    ctx.surf.fill_rect(content, c.canvas);
    let inner = content.inset(Insets::all(Spacing::MD));
    let style = TextStyle::mono(TypeScale::MONO);
    let line_h = ctx.fonts.line_metrics(style).line_height.max(18);
    let max_rows = (inner.height() / line_h).max(1) as usize;

    let total = con.lines.len() + 1;
    let end = total.saturating_sub(con.scroll);
    let start = end.saturating_sub(max_rows);

    for index in start..end {
        let y = inner.y0 + (index - start) as i32 * line_h;
        if y >= ctx.surf.clip.y1 || y + line_h + 4 < ctx.surf.clip.y0 {
            continue;
        }
        let is_prompt = index == con.lines.len();
        let prompt;
        let line = if is_prompt {
            prompt = format!("$ {}", con.input);
            &prompt
        } else {
            &con.lines[index]
        };
        let shown = ctx.fonts.truncate(line, style, inner.width() - 10);
        let fg = if is_prompt {
            c.text_primary
        } else if line.starts_with("$ ") {
            c.accent
        } else {
            c.text_secondary
        };
        let end_x = ctx
            .fonts
            .draw_text(ctx.surf, inner.x0, y, &shown, style, fg);
        if is_prompt && active {
            ctx.surf
                .fill_rect(Rect::new(end_x + 2, y + 2, 7, line_h - 5), c.accent);
        }
    }
}

fn draw_drag_content(ctx: &mut DrawCtx<'_>, win: &Window, cached: &mut Option<DragContent>) {
    let local = Rect::new(0, 0, win.r.width(), win.r.height());
    if let Some(entry) = cached.as_ref() {
        if entry.id != win.id || entry.theme != ctx.theme.mode || entry.pixels.bounds() != local {
            *cached = None;
        }
    }
    let entry = cached.get_or_insert_with(|| {
        let mut pixels = Surface::new(local.width(), local.height(), ctx.theme.colors.surface);
        let mut draw = DrawCtx {
            surf: &mut pixels,
            fonts: ctx.fonts,
            materials: ctx.materials,
            theme: ctx.theme,
        };
        let pointer = (-1, -1);
        let chrome = draw_window_frame(
            &mut draw,
            local,
            win.kind.icon(),
            win.kind.title(),
            true,
            pointer,
        );
        draw.surf.clip = chrome.content;
        if win.kind == Kind::Files {
            draw_files(&mut draw, chrome.content, &win.files, pointer);
        } else {
            draw_console(&mut draw, chrome.content, &win.con, true);
        }
        DragContent {
            id: win.id,
            theme: ctx.theme.mode,
            pixels,
        }
    });
    let scratch = &entry.pixels;
    let vis = ctx.surf.clip;
    let size = vis.width() as usize;
    for y in vis.y0..vis.y1 {
        let src = ((y - win.r.y0) * scratch.w + vis.x0 - win.r.x0) as usize;
        let dst = (y * ctx.surf.w + vis.x0) as usize;
        ctx.surf.px[dst..dst + size].copy_from_slice(&scratch.px[src..src + size]);
    }
}

fn draw_files(ctx: &mut DrawCtx<'_>, content: Rect, files: &Files, pointer: (i32, i32)) {
    let c = ctx.theme.colors;
    let split = SplitPane::horizontal(content, 148);
    // Sidebar
    ctx.surf.fill_rect(split.sidebar, c.surface_subtle);
    ctx.surf.fill_rect(split.divider, c.separator);
    let mut sbs = VStack::padded(split.sidebar, Insets::all(Spacing::SM), Spacing::XS);
    let hdr = sbs.take(18);
    ctx.fonts.draw_text(
        ctx.surf,
        hdr.x0 + 6,
        hdr.y0,
        "Locations",
        TextStyle::sans_semibold(TypeScale::CAPTION),
        c.text_muted,
    );
    for &(name, path, ic) in &FILE_LOCATIONS {
        let row = sbs.take(26);
        let st = if files.path == path {
            WidgetState::Selected
        } else if row.contains(pointer.0, pointer.1) {
            WidgetState::Hover
        } else {
            WidgetState::Normal
        };
        draw_list_item(ctx, row, Some(ic), name, None, st, false);
    }

    // Main pane toolbar
    let toolbar = Rect::new(
        split.content.x0,
        split.content.y0,
        split.content.width(),
        36,
    );
    ctx.surf.fill_rect(toolbar, c.surface);
    let up_btn = Rect::new(toolbar.x0 + Spacing::SM, toolbar.y0 + 5, 26, 26);
    let up_state = if files.path == "/" {
        WidgetState::Disabled
    } else if up_btn.contains(pointer.0, pointer.1) {
        WidgetState::Hover
    } else {
        WidgetState::Normal
    };
    draw_icon_button(ctx, up_btn, Icon::ChevronLeft, up_state, true);

    let st_style = TextStyle::mono(TypeScale::CAPTION);
    let st_w = ctx.fonts.measure(&files.status, st_style);
    ctx.fonts.draw_text_vcenter(
        ctx.surf,
        toolbar.x1 - st_w - Spacing::MD,
        toolbar,
        &files.status,
        st_style,
        c.text_muted,
    );
    let path_style = TextStyle::mono_semibold(TypeScale::UI);
    let path_max = (toolbar.x1 - st_w - Spacing::LG - (up_btn.x1 + Spacing::SM)).max(0);
    let shown_path = ctx.fonts.truncate(&files.path, path_style, path_max);
    ctx.fonts.draw_text_vcenter(
        ctx.surf,
        up_btn.x1 + Spacing::SM,
        toolbar,
        &shown_path,
        path_style,
        c.text_primary,
    );
    draw_separator(ctx, Rect::new(toolbar.x0, toolbar.y1, toolbar.width(), 1));

    // Scrollable file list
    let list_y0 = toolbar.y1 + 5;
    let list_area = Rect::from_edges(
        split.content.x0 + Spacing::SM,
        list_y0,
        split.content.x1 - 12,
        split.content.y1 - Spacing::SM,
    );
    let track = Rect::from_edges(
        split.content.x1 - 10,
        list_y0,
        split.content.x1 - 3,
        split.content.y1 - Spacing::SM,
    );
    let row_h = 26;
    let visible = (list_area.height() / row_h).max(1) as usize;

    // Row 0: parent directory ".."
    let r0 = Rect::new(list_area.x0, list_area.y0, list_area.width(), row_h);
    let st0 = if r0.contains(pointer.0, pointer.1) {
        WidgetState::Hover
    } else {
        WidgetState::Normal
    };
    draw_list_item(
        ctx,
        r0,
        Some(Icon::Folder),
        "..",
        Some("parent"),
        st0,
        false,
    );

    for (i, (name, is_dir, size)) in files
        .entries
        .iter()
        .skip(files.scroll)
        .take(visible.saturating_sub(1))
        .enumerate()
    {
        let idx = files.scroll + i;
        let rr = Rect::new(
            list_area.x0,
            list_area.y0 + (i as i32 + 1) * row_h,
            list_area.width(),
            row_h,
        );
        if !rr.expand(4).overlaps(ctx.surf.clip) {
            continue;
        }
        let st = if files.selected == Some(idx) {
            WidgetState::Selected
        } else if rr.contains(pointer.0, pointer.1) {
            WidgetState::Hover
        } else {
            WidgetState::Normal
        };
        let det = if *is_dir {
            "dir".to_string()
        } else {
            format_size(*size)
        };
        draw_list_item(
            ctx,
            rr,
            Some(if *is_dir {
                Icon::FolderFilled
            } else {
                Icon::File
            }),
            name,
            Some(&det),
            st,
            false,
        );
    }

    draw_scrollbar(ctx, track, files.entries.len() + 1, visible, files.scroll);
}

fn draw_diagnostics(ctx: &mut DrawCtx<'_>, content: Rect, lines: &[(String, String)]) {
    let c = ctx.theme.colors;
    let mut vs = VStack::padded(content, Insets::all(Spacing::MD), Spacing::MD);

    // Split into System & Display (first 5) and Pulse Telemetry (remaining)
    let split_at = lines.len().min(5);
    let sections = [
        ("SYSTEM & DISPLAY", &lines[..split_at]),
        ("PULSE TELEMETRY", &lines[split_at..]),
    ];

    for (title, rows) in sections {
        let card_h = 30 + rows.len() as i32 * 24 + 8;
        let card_r = vs.take(card_h);
        if card_r.y0 >= content.y1 {
            break;
        }
        draw_card(
            ctx,
            card_r,
            Radius::MD,
            Material::Opaque(c.surface_subtle),
            Some(c.border_subtle),
        );
        ctx.fonts.draw_text(
            ctx.surf,
            card_r.x0 + Spacing::MD,
            card_r.y0 + Spacing::SM,
            title,
            TextStyle::mono_semibold(TypeScale::CAPTION),
            c.text_muted,
        );
        draw_separator(
            ctx,
            Rect::new(card_r.x0 + 1, card_r.y0 + 26, card_r.width() - 2, 1),
        );
        let key_style = TextStyle::mono(TypeScale::LABEL);
        let val_style = TextStyle::mono_semibold(TypeScale::LABEL);
        for (i, (k, v)) in rows.iter().enumerate() {
            let ry = card_r.y0 + 32 + i as i32 * 24;
            let row_r = Rect::new(
                card_r.x0 + Spacing::MD,
                ry,
                card_r.width() - Spacing::XXL,
                22,
            );
            ctx.fonts
                .draw_text_vcenter(ctx.surf, row_r.x0, row_r, k, key_style, c.text_secondary);
            let max_vw = (row_r.width() - 150).max(40);
            let shown_v = ctx.fonts.truncate(v, val_style, max_vw);
            ctx.fonts.draw_text_vcenter(
                ctx.surf,
                row_r.x0 + 148,
                row_r,
                &shown_v,
                val_style,
                c.text_primary,
            );
        }
    }
}

fn draw_about(
    ctx: &mut DrawCtx<'_>,
    content: Rect,
    kernel: &str,
    arch: &str,
    present: &str,
    res: (i32, i32),
) {
    let c = ctx.theme.colors;
    let inner = content.inset(Insets::all(Spacing::LG));
    draw_card(
        ctx,
        inner,
        Radius::MD,
        Material::Opaque(c.surface_subtle),
        Some(c.border_subtle),
    );
    let mut vs = VStack::padded(inner, Insets::all(Spacing::LG), Spacing::SM);
    let h_r = vs.take(26);
    ctx.fonts.draw_text(
        ctx.surf,
        h_r.x0,
        h_r.y0,
        "AiZO Operating System",
        TextStyle::sans_semibold(TypeScale::TITLE),
        c.text_primary,
    );
    let sub_r = vs.take(18);
    ctx.fonts.draw_text(
        ctx.surf,
        sub_r.x0,
        sub_r.y0,
        "Native UI Kit · OpenMono + Inter · Direct KMS/DRM",
        TextStyle::sans(TypeScale::LABEL),
        c.text_secondary,
    );
    draw_separator(ctx, vs.take(1));
    let meta = [
        ("Kernel", kernel.to_string()),
        ("Architecture", arch.to_string()),
        ("Display", format!("{}x{} (KMS {present})", res.0, res.1)),
        ("AI Policy", "Outside the kernel (disabled)".to_string()),
    ];
    for (k, v) in meta {
        let row = vs.take(20);
        ctx.fonts.draw_text(
            ctx.surf,
            row.x0,
            row.y0,
            k,
            TextStyle::mono(TypeScale::LABEL),
            c.text_muted,
        );
        ctx.fonts.draw_text(
            ctx.surf,
            row.x0 + 110,
            row.y0,
            &v,
            TextStyle::mono_semibold(TypeScale::LABEL),
            c.text_primary,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aizo_ui::{BlurPolicy, Color};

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
            ThemeMode::Dark,
            true,
        )
    }

    #[test]
    fn launcher_opens_window_and_closes_menu() {
        let mut u = ui();
        u.handle(Ev::MoveTo { x: 36, y: 14 });
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: true,
        });
        assert!(u.launcher);
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: false,
        });
        // Click "Files" (second item in MENU: y = menu.y0 + 50 + MENU_ROW_H + 10)
        let m = u.menu_rect();
        u.handle(Ev::MoveTo {
            x: m.x0 + 40,
            y: m.y0 + 50 + MENU_ROW_H + 10,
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
        let m = u.menu_rect();
        // Shutdown is item 5 (after 5 apps + 9px separator gap)
        u.handle(Ev::MoveTo {
            x: m.x0 + 40,
            y: m.y0 + 50 + 5 * MENU_ROW_H + 9 + 10,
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
    fn drag_moves_and_resizes_window() {
        let mut u = ui();
        u.open(Kind::About);
        let r0 = u.windows[0].r;
        u.damage = Rect::default();
        u.handle(Ev::MoveTo {
            x: r0.x0 + 20,
            y: r0.y0 + 10,
        });
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: true,
        });
        u.handle(Ev::MoveTo {
            x: r0.x0 + 70,
            y: r0.y0 + 50,
        });
        assert_eq!(u.windows[0].r.x0, r0.x0 + 50);
        assert!(u.damage.area() > r0.area());
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: false,
        });

        // Resize via bottom-right grip
        let r1 = u.windows[0].r;
        u.handle(Ev::MoveTo {
            x: r1.x1 - 4,
            y: r1.y1 - 4,
        });
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: true,
        });
        u.handle(Ev::MoveTo {
            x: r1.x1 + 36,
            y: r1.y1 + 26,
        });
        assert_eq!(u.windows[0].r.width(), r1.width() + 40);
        assert_eq!(u.windows[0].r.height(), r1.height() + 30);
    }

    #[test]
    fn close_button_removes_window() {
        let mut u = ui();
        u.open(Kind::About);
        let chrome = WindowChromeLayout::compute(u.windows[0].r);
        u.handle(Ev::MoveTo {
            x: chrome.btn_close.x0 + 8,
            y: chrome.btn_close.y0 + 8,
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
            });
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
        let mut surf = Surface::new(1024, 768, Color::hex(0x0012_3456));
        let mut fonts = FontEngine::bitmap_only();
        let mut mats = MaterialEngine::new(BlurPolicy::default());
        u.damage = Rect::new(900, 600, 50, 50);
        u.render(&mut surf, &mut fonts, &mut mats);
        assert_eq!(
            surf.px[0], 0x0012_3456,
            "outside the damage rect stays untouched"
        );
        assert_ne!(surf.px[(620 * 1024 + 920) as usize], 0x0012_3456);
    }

    fn check_partial(
        u: &mut Ui,
        partial: &mut Surface,
        fonts: &mut FontEngine,
        mats: &mut MaterialEngine,
    ) {
        let damage = u.render(partial, fonts, mats);
        let mut full = Surface::new(u.w, u.h, Color::hex(0xff00ff));
        u.damage = Rect::new(0, 0, u.w, u.h);
        let mut reference = MaterialEngine::new(mats.policy);
        let drag = u.drag.take();
        u.render(&mut full, fonts, &mut reference);
        u.drag = drag;
        if let Some(i) = partial.px.iter().zip(&full.px).position(|(a, b)| a != b) {
            panic!(
                "partial mismatch at ({}, {}) for {damage:?}: {:06x} != {:06x}",
                i % u.w as usize,
                i / u.w as usize,
                partial.px[i],
                full.px[i]
            );
        }
        u.damage = Rect::default();
    }

    #[test]
    fn partial_composition_matches_full_through_material_halos_and_layer_changes() {
        let mut u = ui();
        let mut partial = Surface::new(u.w, u.h, Color::hex(0));
        let mut fonts = FontEngine::load_system();
        let mut mats = MaterialEngine::new(BlurPolicy {
            budget_us: 1_000_000,
            ..Default::default()
        });
        u.open(Kind::Files);
        u.open(Kind::About);
        u.windows[0].r = Rect::new(-29, PANEL_H + 8, 620, 395);
        u.windows[1].r = Rect::new(70, 96, 520, 350);
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);

        u.toggle_launcher(true);
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
        u.move_to(73, 142);
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);

        let old = u.windows[0].r;
        u.windows[0].r = old.translate(17, 7);
        u.dmg_window(old.union(u.windows[0].r));
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
        u.toggle_launcher(false);
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
        assert!(mats.blur_hits > 0 && mats.blur_misses > 1);
        assert_eq!(mats.blur_fallbacks, 0);
    }

    #[test]
    fn partial_gallery_composition_keeps_sampling_domain_when_scrolled() {
        let mut u = ui();
        let mut partial = Surface::new(u.w, u.h, Color::hex(0));
        let mut fonts = FontEngine::load_system();
        let mut mats = MaterialEngine::new(BlurPolicy {
            budget_us: 1_000_000,
            ..Default::default()
        });
        u.open(Kind::Gallery);
        u.windows[0].gallery.scroll = 350;
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
        let misses = mats.blur_misses;
        let content = WindowChromeLayout::compute(u.windows[0].r).content;
        u.dmg(Rect::new(content.x0 + 22, content.y0 + 180, 3, 3));
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
        assert!(misses > 1 && mats.blur_hits > 0);
    }
    #[test]
    fn render_stress_drag_matches_full_render_every_frame() {
        // Occluded lower layers, local panel repaints, drag snapshots and
        // blur cache reuse along the benchmark's render_workload path.
        for blur in [true, false] {
            let mut u = ui();
            let mut partial = Surface::new(u.w, u.h, Color::hex(0));
            let mut fonts = FontEngine::load_system();
            let mut mats = MaterialEngine::new(BlurPolicy {
                enabled: blur,
                budget_us: 1_000_000,
                ..Default::default()
            });
            u.open(Kind::Console);
            for _ in 0..30 {
                u.note("aizo".into());
            }
            u.windows[0].r = Rect::new(-20, PANEL_H, 580, 350);
            u.open(Kind::Files);
            check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
            u.handle(Ev::MoveTo { x: 240, y: 100 });
            u.handle(Ev::Button {
                code: input::BTN_LEFT,
                down: true,
            });
            for i in 0..24i32 {
                let s = if (i / 4) % 2 == 0 { 1 } else { -1 };
                let k = (i % 4) + 1;
                u.handle(Ev::MoveTo {
                    x: 240 + (s * 200 * k).div_euclid(4),
                    y: 100 + (s * 140 * k).div_euclid(4),
                });
                check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
            }
            u.handle(Ev::Button {
                code: input::BTN_LEFT,
                down: false,
            });
            check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
            if blur {
                assert!(mats.blur_hits > 0 && mats.blur_misses > 0);
                assert_eq!(mats.blur_fallbacks, 0);
            }
        }
    }

    #[test]
    fn occluded_layers_and_gallery_beneath_windows_match_full_render() {
        let mut u = ui();
        let mut partial = Surface::new(u.w, u.h, Color::hex(0));
        let mut fonts = FontEngine::load_system();
        let mut mats = MaterialEngine::new(BlurPolicy {
            budget_us: 1_000_000,
            ..Default::default()
        });
        // More covers than the piece limit, a Gallery underneath, odd edges.
        u.open(Kind::Gallery);
        for kind in [
            Kind::About,
            Kind::Console,
            Kind::Diag,
            Kind::About,
            Kind::Files,
        ] {
            u.open(kind);
        }
        let rects = [
            Rect::new(30, 40, 720, 560),
            Rect::new(100, 120, 420, 240),
            Rect::new(-40, 300, 580, 350),
            Rect::new(600, 60, 540, 390),
            Rect::new(250, 500, 420, 240),
            Rect::new(380, 200, 600, 400),
        ];
        for (win, r) in u.windows.iter_mut().zip(rects) {
            win.r = r;
        }
        u.damage = Rect::new(0, 0, u.w, u.h);
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
        for (i, damage) in [
            Rect::new(0, 0, 1024, 60),
            Rect::new(90, 110, 500, 400),
            Rect::new(370, 190, 640, 420),
            Rect::new(5, 290, 300, 300),
        ]
        .into_iter()
        .enumerate()
        {
            let old = u.windows[1 + i % 4].r;
            u.windows[1 + i % 4].r = old.translate(13, -7);
            u.dmg_window(old.union(old.translate(13, -7)));
            u.dmg(damage);
            check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
        }
        assert_eq!(mats.blur_fallbacks, 0);
    }

    #[test]
    fn dragged_file_content_matches_uncached_render_after_move() {
        let mut u = ui();
        let mut partial = Surface::new(u.w, u.h, Color::hex(0));
        let mut fonts = FontEngine::load_system();
        let mut mats = MaterialEngine::new(BlurPolicy {
            budget_us: 1_000_000,
            ..Default::default()
        });
        u.open(Kind::Console);
        u.open(Kind::Files);
        check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
        let file = u.windows.last().unwrap().r;
        u.handle(Ev::MoveTo {
            x: file.x0 + 110,
            y: file.y0 + 12,
        });
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: true,
        });
        for (dx, dy) in [(35, -24), (111, 90), (-145, 35)] {
            u.handle(Ev::MoveTo {
                x: file.x0 + 110 + dx,
                y: file.y0 + 12 + dy,
            });
            check_partial(&mut u, &mut partial, &mut fonts, &mut mats);
            assert!(u.drag_content.is_some());
        }
        u.handle(Ev::Button {
            code: input::BTN_LEFT,
            down: false,
        });
        assert!(u.drag_content.is_none());
    }
}
