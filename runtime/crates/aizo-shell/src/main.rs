//! aizo-shell: AiZO Shell, Profile A (direct KMS/DRM + evdev, software rendered, no compositor/toolkit dependencies).
//! One process, one event loop: it sleeps in poll(2) until input, console output, a Pulse refresh tick (only while the
//! Diagnostics window is open) or a DRM event arrives. No timers run while the desktop is idle.
//! Kernel cmdline: aizo.mode=WxH  aizo.present=flip|dirty  aizo.shell.autotest=1 (emit extra markers)
mod draw;
mod drm;
mod font;
mod input;
mod sys;
mod ui;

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

/// Collected per-frame and input->present timings (microseconds).
#[derive(Default)]
struct Timing {
    frame_us: Vec<u32>,
    latency_us: Vec<u32>,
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

/// Cumulative guest CPU ticks (busy, total) from /proc/stat; benchmarks difference two markers to get utilisation per phase.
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

/// Guest-side resource snapshot used by the idle-metrics marker (independent of aizo-pulse).
fn self_metrics() -> String {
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
    // Pulse's own overhead, if it runs (pid from /run/aizo/pulse.pid): lets benchmarks cost Pulse without trusting its self-report.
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
    format!(
        "guest_cpu_busy={} guest_cpu_total={} pulse_running={} pulse_rss_kb={} pulse_cpu_ticks={} uptime={:.3} mem_total_kb={} mem_available_kb={} shell_rss_kb={} shell_hwm_kb={} shell_cpu_ticks={} shell_ctxt_vol={}",
        guest_cpu().0,
        guest_cpu().1,
        ppid.is_some() && pticks.is_some(),
        prss.unwrap_or(0),
        pticks.unwrap_or(0),
        uptime(),
        m("MemTotal:"),
        m("MemAvailable:"),
        kb("VmRSS:").unwrap_or(0),
        kb("VmHWM:").unwrap_or(0),
        ticks.unwrap_or(0),
        kb("voluntary_ctxt_switches:").unwrap_or(0)
    )
}

fn marker(msg: &str) {
    println!("AIZO-SHELL {msg}");
}

fn write_state(ui: &ui::Ui, ready: bool, d: &Display, frames: u64, wakeups: u64) {
    let v = ui.state_json(
        ready,
        frames,
        d.flips,
        d.bytes_copied,
        d.full_frame_bytes,
        wakeups,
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

fn main() {
    let want = cmdline_arg("aizo.mode").and_then(|m| {
        let (w, h) = m.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    });
    let present = match cmdline_arg("aizo.present").as_deref() {
        Some("dirty") => PresentMode::Dirty,
        _ => PresentMode::Flip,
    };
    // virtio-gpu probes asynchronously relative to PID 1 start; retry briefly instead of failing the desktop.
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
    let mut ui = ui::Ui::new(w, h, facts, wake_w);
    let mut canvas = draw::Canvas::new(w, h);
    let mut cursor = Rect::new(w / 2, h / 2, draw::CURSOR_W, draw::CURSOR_H);
    let mut frames = 0u64;
    let mut wakeups = 0u64;
    let (sw, sh) = (w, h);

    let mut timing = Timing::default();
    let present_now = |ui: &mut ui::Ui,
                       disp: &mut Display,
                       canvas: &mut draw::Canvas,
                       cursor: &Rect,
                       frames: &mut u64,
                       timing: &mut Timing| {
        let dmg = ui.damage;
        if dmg.is_empty() {
            return;
        }
        let t0 = Instant::now();
        ui.render(canvas);
        let (cx, cy) = (cursor.x0, cursor.y0);
        let r = disp.present(&canvas.px, dmg, &mut |buf, pitch| {
            draw::paint_cursor(buf, pitch, sw, sh, cx, cy)
        });
        if let Err(e) = r {
            marker(&format!("present-failed {e}"));
        }
        ui.damage = Rect::default();
        *frames += 1;
        if timing.frame_us.len() < 200_000 {
            timing
                .frame_us
                .push(t0.elapsed().as_micros().min(u32::MAX as u128) as u32);
        }
    };

    // First frame (full screen) -> desktop ready.
    present_now(
        &mut ui,
        &mut disp,
        &mut canvas,
        &cursor,
        &mut frames,
        &mut timing,
    );
    ui.boot_secs = Some(uptime());
    let crtc = disp.crtc_size();
    marker(&format!(
        "ready uptime={:.3} res={}x{} mode={} crtc={:?} present={:?} buffers={} input_devices={:?} guest_cpu_busy={} guest_cpu_total={} modes={}",
        uptime(),
        w,
        h,
        disp.mode_name,
        crtc,
        disp.mode,
        if disp.mode == PresentMode::Flip { 2 } else { 1 },
        input.names(),
        guest_cpu().0,
        guest_cpu().1,
        disp.connector_modes.len()
    ));
    write_state(&ui, true, &disp, frames, wakeups);
    // Pulse needs a fresh shell.json to report compositor status: poke it once ready.
    if let Some(p) = pulse_pid() {
        sys::kill(p, libc::SIGUSR1);
    }

    // Optional idle-metrics marker N seconds after ready (benchmarks): aizo.shell.metrics=N
    let metrics_after: Option<u64> = cmdline_arg("aizo.shell.metrics").and_then(|v| v.parse().ok());
    let ready_at = Instant::now();
    let mut metrics_done = metrics_after.is_none();
    timing = Timing::default();
    let mut last_pulse_poke = Instant::now() - Duration::from_secs(5);
    let mut shutting_down = false;
    loop {
        let mut fds = input.fds();
        let n_in = fds.len();
        fds.push(wake_r);
        let mut timeout = if ui.has_diag() { 1000 } else { -1 };
        if let (false, Some(n)) = (metrics_done, metrics_after) {
            let left = (n * 1000).saturating_sub(ready_at.elapsed().as_millis() as u64) as i32;
            timeout = if timeout < 0 { left } else { timeout.min(left) };
        }
        let ready = sys::poll(&fds, timeout);
        wakeups += 1;
        let mut evs = Vec::new();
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
        for ev in evs {
            let before = ui.pointer;
            let a = ui.handle(ev);
            if ui.pointer != before {
                let old = cursor;
                cursor = Rect::new(ui.pointer.0, ui.pointer.1, draw::CURSOR_W, draw::CURSOR_H);
                ui.damage = ui.damage.union(old.union(cursor).clip(w, h));
            }
            if a != ui::Action::None {
                action = a;
            }
        }
        // While Diagnostics is visible refresh Pulse at <= 1 Hz (ask the daemon, then re-read its file).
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
        let had_damage = !ui.damage.is_empty();
        let in_ts = input.take_ts();
        present_now(
            &mut ui,
            &mut disp,
            &mut canvas,
            &cursor,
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
                "metrics idle_after={}s wakeups={wakeups} {} {}",
                metrics_after.unwrap_or(0),
                self_metrics(),
                timing.summary()
            ));
        }
        if ui.stats_requested {
            ui.stats_requested = false;
            let (cpu_busy, cpu_total) = guest_cpu();
            let line = format!(
                "{} guest_cpu_busy={cpu_busy} guest_cpu_total={cpu_total} wakeups={wakeups} page_flips={} bytes_copied={} full_frame_bytes={}",
                timing.summary(),
                disp.flips,
                disp.bytes_copied,
                disp.full_frame_bytes
            );
            marker(&format!("stats {line}"));
            ui.note(format!("stats: {line}"));
            timing = Timing::default();
        }
        if had_damage {
            write_state(&ui, true, &disp, frames, wakeups);
        }
        if action == ui::Action::Shutdown && !shutting_down {
            shutting_down = true;
            marker(&format!(
                "shutdown requested uptime={:.3} frames={frames}",
                uptime()
            ));
            // PID 1 (aizo-init or BusyBox init) powers off gracefully on SIGUSR2.
            sys::kill(1, libc::SIGUSR2);
        }
    }
}
