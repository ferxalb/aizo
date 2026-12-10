//! aizo-shell: AiZO Shell, Profile A (direct KMS/DRM + evdev, software rendered via `aizo-ui`).
//! One process, one event loop: sleeps in poll(2) until input, console output, a Pulse refresh tick
//! (only while Diagnostics is visible), or a DRM event arrives. Zero timers run while idle.
//! Kernel cmdline:
//!   aizo.mode=WxH   aizo.present=flip|dirty   aizo.blur=0|1   aizo.theme=dark|light
//!   aizo.shell.metrics=N   aizo.shell.replay=0|1 (profiling: replay workloads without DRM)
mod draw;
mod drm;
mod input;
mod replay;
mod sys;
mod ui;

use aizo_ui::{BlurPolicy, FontEngine, MaterialEngine, Surface, ThemeMode};
use drm::{Display, PresentMode, Rect};
use std::time::{Duration, Instant};

fn uptime() -> f64 {
    std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse().ok()))
        .unwrap_or(0.0)
}

fn cmdline_arg(key: &str) -> Option<String> {
    let s = std::fs::read_to_string("/proc/cmdline").ok()?;
    s.split_whitespace()
        .find_map(|t| t.strip_prefix(&format!("{key}=")).map(str::to_string))
}

#[derive(Default)]
struct Timing {
    frame_us: Vec<u32>,
    latency_us: Vec<u32>,
    compose_us: u64,
    present_us: u64,
    composed_pixels: u64,
    drag_cache_peak: usize,
}

fn pct(v: &[u32], p: f64) -> u32 {
    if v.is_empty() {
        return 0;
    }
    let mut s = v.to_vec();
    s.sort_unstable();
    s[((s.len() - 1) as f64 * p).round() as usize]
}

impl Timing {
    fn summary(&self) -> String {
        let mean = |v: &[u32]| {
            if v.is_empty() {
                0
            } else {
                (v.iter().map(|x| *x as u64).sum::<u64>() / v.len() as u64) as u32
            }
        };
        format!(
            "frames={} frame_us_mean={} frame_us_p95={} frame_us_max={} inputs={} latency_us_mean={} latency_us_p95={} latency_us_max={}",
            self.frame_us.len(),
            mean(&self.frame_us),
            pct(&self.frame_us, 0.95),
            self.frame_us.iter().max().copied().unwrap_or(0),
            self.latency_us.len(),
            mean(&self.latency_us),
            pct(&self.latency_us, 0.95),
            self.latency_us.iter().max().copied().unwrap_or(0)
        )
    }
}

fn guest_cpu() -> (u64, u64) {
    let st = std::fs::read_to_string("/proc/stat").unwrap_or_default();
    let v: Vec<u64> = st
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .skip(1)
        .filter_map(|x| x.parse().ok())
        .collect();
    if v.len() < 8 {
        return (0, 0);
    }
    let busy = v[0] + v[1] + v[2] + v[5] + v[6];
    (busy, busy + v[3] + v[4] + v[7])
}

fn self_metrics((cpu_busy, cpu_total): (u64, u64)) -> String {
    let st = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let ticks = st.rfind(')').and_then(|i| {
        let f: Vec<&str> = st[i + 1..].split_whitespace().collect();
        Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
    });
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = |k: &str| {
        status.lines().find_map(|l| {
            l.strip_prefix(k)?
                .split_whitespace()
                .next()?
                .parse::<u64>()
                .ok()
        })
    };
    let mem = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let m = |k: &str| {
        mem.lines()
            .find_map(|l| {
                l.strip_prefix(k)?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
            .unwrap_or(0)
    };
    let ppid = pulse_pid();
    let pst = ppid
        .and_then(|p| std::fs::read_to_string(format!("/proc/{p}/stat")).ok())
        .unwrap_or_default();
    let pticks = pst.rfind(')').and_then(|i| {
        let f: Vec<&str> = pst[i + 1..].split_whitespace().collect();
        Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
    });
    let prss = ppid
        .and_then(|p| std::fs::read_to_string(format!("/proc/{p}/status")).ok())
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("VmRSS:")?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
        });
    let smaps = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let pss = smaps.lines().find_map(|line| {
        line.strip_prefix("Pss:")?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
    });
    format!(
        "guest_cpu_busy={} guest_cpu_total={} pulse_running={} pulse_rss_kb={} pulse_cpu_ticks={} uptime={:.3} mem_total_kb={} mem_available_kb={} shell_rss_kb={} shell_hwm_kb={} shell_cpu_ticks={} shell_ctxt_vol={} shell_pss_kb={}",
        cpu_busy,
        cpu_total,
        ppid.is_some() && pticks.is_some(),
        prss.unwrap_or(0),
        pticks.unwrap_or(0),
        uptime(),
        m("MemTotal:"),
        m("MemAvailable:"),
        kb("VmRSS:").unwrap_or(0),
        kb("VmHWM:").unwrap_or(0),
        ticks.unwrap_or(0),
        kb("voluntary_ctxt_switches:").unwrap_or(0),
        pss.map_or_else(|| "unavailable".into(), |value| value.to_string())
    )
}

fn marker(msg: &str) {
    println!("AIZO-SHELL {msg}");
}

fn write_state(
    ui: &ui::Ui,
    ready: bool,
    d: &Display,
    frames: u64,
    wakeups: u64,
    blur_enabled: bool,
) {
    let v = ui.state_json(
        ready,
        frames,
        d.flips,
        d.bytes_copied,
        d.full_frame_bytes,
        wakeups,
        blur_enabled,
    );
    let _ = std::fs::create_dir_all("/run/aizo");
    let tmp = "/run/aizo/shell.json.tmp";
    if std::fs::write(tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(tmp, "/run/aizo/shell.json");
    }
}

fn pulse_pid() -> Option<i32> {
    std::fs::read_to_string("/run/aizo/pulse.pid")
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Optional host-side headless desktop preview generator:
/// `aizo-shell --render-preview <out_dir>` renders real 1024x768 PPM frames using the exact shell UI.
fn maybe_render_preview() -> bool {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--render-preview") {
        return false;
    }
    let out_dir = args
        .next()
        .unwrap_or_else(|| "/tmp/aizo-shell-preview".into());
    let _ = std::fs::create_dir_all(&out_dir);
    let (w, h) = (1024, 768);
    let mut fonts = FontEngine::load_system();
    let mut mats = MaterialEngine::new(BlurPolicy::default());
    let facts = ui::Facts {
        kernel: "6.18.67-aizo-m001".into(),
        arch: "x86_64".into(),
        res: (w, h),
        mode_name: "1024x768".into(),
        present: "flip".into(),
    };
    let mut ui = ui::Ui::new(w, h, facts, -1, ThemeMode::Dark, true);
    ui.boot_secs = Some(2.91);
    ui.set_pulse(Some(serde_json::json!({
        "runtime_state": "running",
        "mem_used_kb": 30720,
        "mem_total_kb": 241664,
        "cpu_pct": 1.8,
        "procs": 36,
        "spaces_active": 0,
        "pulse": { "rss_kb": 460, "cpu_pct_lifetime": 0.42 }
    })));
    let mut surf = Surface::new(w, h, ui.theme.colors.canvas);

    let save = |name: &str, surf: &Surface| {
        let p = format!("{out_dir}/{name}.ppm");
        std::fs::write(&p, surf.to_ppm()).expect("write preview ppm");
        println!("preview: {p}");
    };

    // 1. Desktop Ready
    ui.render(&mut surf, &mut fonts, &mut mats);
    save("desktop-01-ready", &surf);

    // 2. Launcher Open
    ui.toggle_launcher(true);
    ui.render(&mut surf, &mut fonts, &mut mats);
    save("desktop-02-launcher", &surf);
    ui.toggle_launcher(false);

    // 3. Multi-window: Console + Files + Diagnostics
    ui.open(ui::Kind::Console);
    ui.note("$ uname -sr".into());
    ui.note("Linux 6.18.67-aizo-m001".into());
    ui.open(ui::Kind::Diag);
    ui.open(ui::Kind::Files);
    ui.damage = Rect::new(0, 0, w, h);
    ui.render(&mut surf, &mut fonts, &mut mats);
    save("desktop-03-apps", &surf);

    // 4. UI Kit Gallery window inside desktop
    ui.open(ui::Kind::Gallery);
    ui.damage = Rect::new(0, 0, w, h);
    ui.render(&mut surf, &mut fonts, &mut mats);
    save("desktop-04-gallery", &surf);

    true
}

fn main() {
    if maybe_render_preview() {
        return;
    }
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--replay") {
        let blur = args.next().as_deref() != Some("0");
        let repeats = args.next().and_then(|v| v.parse().ok()).unwrap_or(1);
        replay::run(blur, repeats);
        return;
    }
    // Profiling boot: replay the benchmark drags in the guest instead of
    // driving the display, print the results, then stay idle.
    if let Some(blur) = cmdline_arg("aizo.shell.replay") {
        replay::run(blur != "0", 3);
        marker("replay done");
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }

    let want = cmdline_arg("aizo.mode").and_then(|m| {
        let (w, h) = m.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    });
    let present = match cmdline_arg("aizo.present").as_deref() {
        Some("dirty") => PresentMode::Dirty,
        _ => PresentMode::Flip,
    };
    let blur_enabled = !matches!(
        cmdline_arg("aizo.blur").as_deref(),
        Some("0" | "off" | "false")
    );
    let theme_mode = match cmdline_arg("aizo.theme").as_deref() {
        Some("light") => ThemeMode::Light,
        _ => ThemeMode::Dark,
    };

    let mut disp = None;
    for _ in 0..50 {
        match Display::open(want, present) {
            Ok(d) => {
                disp = Some(d);
                break;
            }
            Err(e) => {
                if std::path::Path::new("/dev/dri").exists() {
                    marker(&format!("drm-open-failed {e}"));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    let Some(mut disp) = disp else {
        marker("fatal no usable DRM device");
        std::process::exit(1);
    };
    let (w, h) = (disp.width as i32, disp.height as i32);
    let mut input = input::Input::open((w, h));
    for _ in 0..25 {
        if !input.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
        input = input::Input::open((w, h));
    }
    let (wake_r, wake_w) = sys::pipe().unwrap_or((-1, -1));
    let (kernel, arch) = sys::uname();
    let facts = ui::Facts {
        kernel,
        arch,
        res: (w, h),
        mode_name: disp.mode_name.clone(),
        present: format!("{:?}", disp.mode).to_lowercase(),
    };
    let mut ui = ui::Ui::new(w, h, facts, wake_w, theme_mode, blur_enabled);
    let mut fonts = FontEngine::load_system();
    let mut mats = MaterialEngine::new(BlurPolicy {
        enabled: blur_enabled,
        ..Default::default()
    });
    let mut surf = Surface::new(w, h, ui.theme.colors.canvas);
    let mut cursor = Rect::new(w / 2, h / 2, draw::CURSOR_W, draw::CURSOR_H);
    let mut frames = 0u64;
    let mut wakeups = 0u64;
    let (sw, sh) = (w, h);

    let mut timing = Timing::default();
    let present_now = |ui: &mut ui::Ui,
                       disp: &mut Display,
                       surf: &mut Surface,
                       fonts: &mut FontEngine,
                       mats: &mut MaterialEngine,
                       cursor: &Rect,
                       cursor_damage: Rect,
                       frames: &mut u64,
                       timing: &mut Timing| {
        if ui.damage.is_empty() && cursor_damage.is_empty() {
            return;
        }
        let t0 = Instant::now();
        let (composed, pixels) = ui.render(surf, fonts, mats);
        let after_compose = Instant::now();
        timing.compose_us += after_compose.duration_since(t0).as_micros() as u64;
        timing.composed_pixels += pixels;
        timing.drag_cache_peak = timing.drag_cache_peak.max(ui.drag_cache_bytes());
        let dmg = composed.union(cursor_damage);
        let (cx, cy) = (cursor.x0, cursor.y0);
        let r = disp.present(&surf.px, dmg, &mut |buf, pitch| {
            draw::paint_cursor(buf, pitch, sw, sh, cx, cy)
        });
        if let Err(e) = r {
            marker(&format!("present-failed {e}"));
        }
        let end = Instant::now();
        timing.present_us += end.duration_since(after_compose).as_micros() as u64;
        ui.damage = Rect::default();
        *frames += 1;
        if timing.frame_us.len() < 200_000 {
            timing
                .frame_us
                .push(end.duration_since(t0).as_micros().min(u32::MAX as u128) as u32);
        }
    };

    // First frame -> desktop ready.
    present_now(
        &mut ui,
        &mut disp,
        &mut surf,
        &mut fonts,
        &mut mats,
        &cursor,
        Rect::default(),
        &mut frames,
        &mut timing,
    );
    ui.boot_secs = Some(uptime());
    let crtc = disp.crtc_size();
    marker(&format!(
        "ready uptime={:.3} res={}x{} mode={} crtc={:?} present={:?} blur={} fonts={} buffers={} input_devices={:?} guest_cpu_busy={} guest_cpu_total={} modes={}",
        uptime(),
        w,
        h,
        disp.mode_name,
        crtc,
        disp.mode,
        mats.policy.enabled,
        fonts.loaded_count,
        if disp.mode == PresentMode::Flip { 2 } else { 1 },
        input.names(),
        guest_cpu().0,
        guest_cpu().1,
        disp.connector_modes.len()
    ));
    write_state(&ui, true, &disp, frames, wakeups, mats.policy.enabled);
    if let Some(p) = pulse_pid() {
        sys::kill(p, libc::SIGUSR1);
    }

    let metrics_after: Option<u64> = cmdline_arg("aizo.shell.metrics").and_then(|v| v.parse().ok());
    let ready_at = Instant::now();
    let mut metrics_done = metrics_after.is_none();
    timing = Timing::default();
    let mut last_pulse_poke = Instant::now() - Duration::from_secs(5);
    let mut shutting_down = false;

    let mut evs = Vec::new();
    let mut fds = input.fds();
    let n_in = fds.len();
    fds.push(wake_r);
    loop {
        let mut timeout = if ui.has_diag() { 1000 } else { -1 };
        if let (false, Some(n)) = (metrics_done, metrics_after) {
            let left = (n * 1000).saturating_sub(ready_at.elapsed().as_millis() as u64) as i32;
            timeout = if timeout < 0 { left } else { timeout.min(left) };
        }
        let ready = sys::poll(&fds, timeout);
        wakeups += 1;
        for &i in &ready {
            if i < n_in {
                input.read(i, &mut evs);
            } else {
                let mut b = [0u8; 64];
                let _ = sys::read(wake_r, &mut b);
                ui.drain_console();
            }
        }
        let mut action = ui::Action::None;
        for ev in evs.drain(..) {
            let a = ui.handle(ev);
            if a != ui::Action::None {
                action = a;
            }
        }
        let next_cursor = Rect::new(ui.pointer.0, ui.pointer.1, draw::CURSOR_W, draw::CURSOR_H);
        let cursor_damage = if next_cursor == cursor {
            Rect::default()
        } else {
            cursor.union(next_cursor).clip(w, h)
        };
        cursor = next_cursor;
        if ui.blur_toggle_requested {
            ui.blur_toggle_requested = false;
            mats.policy.enabled = !mats.policy.enabled;
            mats.clear_cache();
            marker(&format!(
                "event blur {}",
                if mats.policy.enabled { "on" } else { "off" }
            ));
        }
        if ui.has_diag() && last_pulse_poke.elapsed() >= Duration::from_millis(900) {
            last_pulse_poke = Instant::now();
            if let Some(p) = pulse_pid() {
                sys::kill(p, libc::SIGUSR1);
            }
            let v = std::fs::read_to_string("/run/aizo/pulse.json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok());
            ui.set_pulse(v);
        }
        for e in ui.events.drain(..) {
            marker(&format!("event {e}"));
        }
        let had_damage = !ui.damage.is_empty() || !cursor_damage.is_empty();
        let in_ts = input.take_ts();
        present_now(
            &mut ui,
            &mut disp,
            &mut surf,
            &mut fonts,
            &mut mats,
            &cursor,
            cursor_damage,
            &mut frames,
            &mut timing,
        );
        if let (Some(ts), true) = (in_ts, had_damage) {
            let now = sys::monotonic_ns();
            if now >= ts && timing.latency_us.len() < 200_000 {
                timing
                    .latency_us
                    .push(((now - ts) / 1000).min(u32::MAX as u64) as u32);
            }
        }
        if !metrics_done && ready_at.elapsed().as_secs() >= metrics_after.unwrap_or(0) {
            metrics_done = true;
            marker(&format!(
                "metrics idle_after={}s wakeups={wakeups} blur={} blur_hits={} blur_misses={} blur_fallbacks={} blur_cache_bytes={} blur_scratch_bytes={} wallpaper_cache_bytes={} blur_buffer_allocations={} sampled_pixels={} filtered_texels={} glyph_hits={} glyph_misses={} glyph_cache_bytes={} {} {}",
                metrics_after.unwrap_or(0),
                mats.policy.enabled,
                mats.blur_hits,
                mats.blur_misses,
                mats.blur_fallbacks,
                mats.cache_bytes(),
                mats.scratch_bytes(),
                surf.wallpaper_cache_bytes(),
                mats.buffer_allocations,
                mats.sampled_pixels,
                mats.filtered_texels,
                fonts.glyph_hits,
                fonts.glyph_misses,
                fonts.glyph_cache_bytes(),
                self_metrics(guest_cpu()),
                timing.summary()
            ));
        }
        if ui.stats_requested {
            ui.stats_requested = false;
            let (cpu_busy, cpu_total) = guest_cpu();
            let line = format!(
                "{} guest_cpu_busy={cpu_busy} guest_cpu_total={cpu_total} wakeups={wakeups} page_flips={} bytes_copied={} full_frame_bytes={} blur={} blur_hits={} blur_misses={} blur_fallbacks={} blur_reduced_4x={} last_blur_us={} compose_us={} present_us={} composed_pixels={} drag_cache_peak_bytes={} blur_cache_bytes={} blur_scratch_bytes={} wallpaper_cache_bytes={} blur_buffer_allocations={} sampled_pixels={} filtered_texels={} glyph_hits={} glyph_misses={} glyph_cache_bytes={} {}",
                timing.summary(),
                disp.flips,
                disp.bytes_copied,
                disp.full_frame_bytes,
                mats.policy.enabled,
                mats.blur_hits,
                mats.blur_misses,
                mats.blur_fallbacks,
                mats.reduced_4x,
                mats.last_blur_us,
                timing.compose_us,
                timing.present_us,
                timing.composed_pixels,
                timing.drag_cache_peak,
                mats.cache_bytes(),
                mats.scratch_bytes(),
                surf.wallpaper_cache_bytes(),
                mats.buffer_allocations,
                mats.sampled_pixels,
                mats.filtered_texels,
                fonts.glyph_hits,
                fonts.glyph_misses,
                fonts.glyph_cache_bytes(),
                self_metrics((cpu_busy, cpu_total))
            );
            marker(&format!("stats {line}"));
            if let Some((original, _)) = line.split_once(" compose_us=") {
                ui.note(format!("stats: {original}"));
            }
            timing = Timing::default();
        }
        if had_damage {
            write_state(&ui, true, &disp, frames, wakeups, mats.policy.enabled);
        }
        if action == ui::Action::Shutdown && !shutting_down {
            shutting_down = true;
            marker(&format!(
                "shutdown requested uptime={:.3} frames={frames}",
                uptime()
            ));
            sys::kill(1, libc::SIGUSR2);
        }
    }
}
