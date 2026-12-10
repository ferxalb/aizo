//! Deterministic replay of the graphics benchmark's pointer workloads without
//! DRM or evdev, for profiling the composition and scanout-copy path.
//!
//! `aizo-shell --replay <blur 0|1> [repeats]` follows the window_move and
//! render_workload drags of `benchmarks/scripts/gfx_bench.py` with one frame
//! per pointer event. Scanout copies use the shell's own `copy_rect` into two
//! page-flip buffers with the same stale-region bookkeeping as `drm.rs`.
//! Output is one JSON object per phase on stdout. No number is estimated.

use crate::draw;
use crate::drm::{self, Rect};
use crate::input::{Ev, BTN_LEFT};
use crate::ui::{Facts, Kind, Ui};
use aizo_ui::{BlurPolicy, FontEngine, MaterialEngine, Surface, ThemeMode};
use std::time::Instant;

struct Scanout {
    bufs: [Vec<u32>; 2],
    stale: [Rect; 2],
    front: usize,
    pitch: usize,
    w: i32,
    h: i32,
}

impl Scanout {
    fn new(w: i32, h: i32) -> Self {
        let pitch = w as usize * 4;
        let len = w as usize * h as usize;
        Self {
            bufs: [vec![0; len], vec![0; len]],
            stale: [Rect::default(); 2],
            front: 0,
            pitch,
            w,
            h,
        }
    }

    /// Mirror of `Display::present` in flip mode, without the ioctl.
    fn present(&mut self, canvas: &[u32], damage: Rect, cursor: (i32, i32)) -> u64 {
        let damage = damage.clip(self.w, self.h);
        let back = 1 - self.front;
        let region = self.stale[back].union(damage).clip(self.w, self.h);
        let bytes = drm::copy_rect(
            canvas,
            self.w as usize,
            &mut self.bufs[back],
            self.pitch / 4,
            region,
        );
        draw::paint_cursor(
            &mut self.bufs[back],
            self.pitch / 4,
            self.w,
            self.h,
            cursor.0,
            cursor.1,
        );
        self.stale[self.front] = damage;
        self.stale[back] = Rect::default();
        self.front = back;
        bytes
    }
}

#[derive(Default)]
struct Phase {
    compose_us: Vec<u64>,
    filter_us: Vec<u64>,
    present_us: Vec<u64>,
    pixels: u64,
    bytes: u64,
}

impl Phase {
    fn json(&self, name: &str, mats: &MaterialEngine) -> String {
        let total: Vec<u64> = self
            .compose_us
            .iter()
            .zip(&self.present_us)
            .map(|(a, b)| a + b)
            .collect();
        let stat = |v: &[u64]| {
            let mut s = v.to_vec();
            s.sort_unstable();
            let mean = s.iter().sum::<u64>() as f64 / s.len().max(1) as f64;
            let p95 = s
                .get(((s.len().max(1) - 1) as f64 * 0.95).round() as usize)
                .copied()
                .unwrap_or(0);
            format!("{{\"mean\":{mean:.1},\"p95\":{p95}}}")
        };
        let per_frame = if std::env::var_os("AIZO_REPLAY_FRAMES").is_some() {
            format!(
                ",\"compose_list\":{:?},\"filter_list\":{:?}",
                self.compose_us, self.filter_us
            )
        } else {
            String::new()
        };
        format!(
            "{{\"phase\":\"{name}\",\"frames\":{},\"compose_us\":{},\"present_copy_us\":{},\"frame_us\":{},\"composed_pixels\":{},\"copied_bytes\":{},\"blur_hits\":{},\"blur_misses\":{},\"blur_fallbacks\":{},\"reduced_4x\":{},\"sampled_pixels\":{},\"filtered_texels\":{}{per_frame}}}",
            self.compose_us.len(),
            stat(&self.compose_us),
            stat(&self.present_us),
            stat(&total),
            self.pixels,
            self.bytes,
            mats.blur_hits,
            mats.blur_misses,
            mats.blur_fallbacks,
            mats.reduced_4x,
            mats.sampled_pixels,
            mats.filtered_texels,
        )
    }
}

struct Rig {
    ui: Ui,
    surf: Surface,
    fonts: FontEngine,
    mats: MaterialEngine,
    out: Scanout,
    cursor: Rect,
}

impl Rig {
    fn frame(&mut self, phase: &mut Phase) {
        let next = Rect::new(
            self.ui.pointer.0,
            self.ui.pointer.1,
            draw::CURSOR_W,
            draw::CURSOR_H,
        );
        let cursor_damage = if next == self.cursor {
            Rect::default()
        } else {
            self.cursor.union(next).clip(self.ui.w, self.ui.h)
        };
        self.cursor = next;
        if self.ui.damage.is_empty() && cursor_damage.is_empty() {
            return;
        }
        let filter = self.mats.filter_us;
        let t0 = Instant::now();
        let (composed, pixels) = self
            .ui
            .render(&mut self.surf, &mut self.fonts, &mut self.mats);
        let t1 = Instant::now();
        phase.bytes += self.out.present(
            &self.surf.px,
            composed.union(cursor_damage),
            self.ui.pointer,
        );
        let t2 = Instant::now();
        self.ui.damage = Rect::default();
        phase.pixels += pixels;
        phase
            .compose_us
            .push(t1.duration_since(t0).as_micros() as u64);
        phase
            .present_us
            .push(t2.duration_since(t1).as_micros() as u64);
        phase.filter_us.push(self.mats.filter_us - filter);
    }

    fn event(&mut self, ev: Ev, phase: &mut Phase) {
        self.ui.handle(ev);
        self.frame(phase);
    }

    /// Same pointer path as `drag()` in gfx_bench.py.
    fn drag(&mut self, (x0, y0): (i32, i32), (dx, dy): (i32, i32), steps: i32) -> Phase {
        let mut phase = Phase::default();
        let button = |down| Ev::Button {
            code: BTN_LEFT,
            down,
        };
        self.event(Ev::MoveTo { x: x0, y: y0 }, &mut phase);
        self.event(button(true), &mut phase);
        for i in 0..steps {
            let s = if (i / 4) % 2 == 0 { 1 } else { -1 };
            let k = (i % 4) + 1;
            self.event(
                Ev::MoveTo {
                    x: x0 + (s * dx * k).div_euclid(4),
                    y: y0 + (s * dy * k).div_euclid(4),
                },
                &mut phase,
            );
        }
        self.event(button(false), &mut phase);
        phase
    }
}

pub fn run(blur: bool, repeats: usize) {
    let (w, h) = (1024, 768);
    let facts = Facts {
        kernel: "replay".into(),
        arch: std::env::consts::ARCH.into(),
        res: (w, h),
        mode_name: "1024x768".into(),
        present: "replay".into(),
    };
    let ui = Ui::new(w, h, facts, -1, ThemeMode::Dark, blur);
    let surf = Surface::new(w, h, ui.theme.colors.canvas);
    let mut rig = Rig {
        ui,
        surf,
        fonts: FontEngine::load_system(),
        mats: MaterialEngine::new(BlurPolicy {
            enabled: blur,
            ..Default::default()
        }),
        out: Scanout::new(w, h),
        cursor: Rect::new(w / 2, h / 2, draw::CURSOR_W, draw::CURSOR_H),
    };
    let mut boot = Phase::default();
    rig.frame(&mut boot);
    rig.ui.open(Kind::Console);
    rig.frame(&mut boot);
    let phase = rig.drag((200, 70), (120, 80), 24);
    println!("{}", phase.json("window_move", &rig.mats));
    // Terminal phase result: the command line and its 600 output lines.
    rig.ui.note("$ yes aizo | head -n 600".into());
    for _ in 0..600 {
        rig.ui.note("aizo".into());
    }
    rig.frame(&mut boot);
    rig.ui.open(Kind::Files);
    rig.frame(&mut boot);
    let start = rig.ui.windows.last().map(|win| win.r).unwrap_or_default();
    for _ in 0..repeats.max(1) {
        // Each repetition starts from the window position the benchmark uses.
        if let Some(win) = rig.ui.windows.last_mut() {
            win.r = start;
        }
        rig.ui.damage = Rect::new(0, 0, w, h);
        rig.frame(&mut Phase::default());
        let phase = rig.drag((240, 100), (200, 140), 160);
        println!("{}", phase.json("render_workload", &rig.mats));
    }
    // Material-heavy phase: Gallery in front, its material band in view, the
    // pointer sweeping the band so every card's backdrop changes.
    rig.ui.open(Kind::Gallery);
    rig.frame(&mut Phase::default());
    let gallery = rig.ui.windows.last().map(|win| win.r).unwrap_or_default();
    let (gx, gy) = (gallery.x0 + 360, gallery.y0 + 240);
    rig.event(Ev::MoveTo { x: gx, y: gy }, &mut Phase::default());
    for _ in 0..10 {
        rig.event(
            Ev::Rel {
                dx: 0,
                dy: 0,
                wheel: -1,
            },
            &mut Phase::default(),
        );
    }
    let mut phase = Phase::default();
    for i in 0..60 {
        let x = gallery.x0 + 40 + (i * 11) % (gallery.width() - 80);
        rig.event(Ev::MoveTo { x, y: gy }, &mut phase);
    }
    println!("{}", phase.json("gallery_materials", &rig.mats));
    if let Some(path) = std::env::var_os("AIZO_REPLAY_PPM") {
        let _ = std::fs::write(path, rig.surf.to_ppm());
    }
    eprintln!(
        "blur_cache_bytes={} blur_scratch_bytes={} wallpaper_cache_bytes={} drag_cache_bytes={}",
        rig.mats.cache_bytes(),
        rig.mats.scratch_bytes(),
        rig.surf.wallpaper_cache_bytes(),
        rig.ui.drag_cache_bytes()
    );
}
