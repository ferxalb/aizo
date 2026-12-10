//! `aizo-app --smoke`: end-to-end acceptance run of the *bundled* payload without a window.
//! Boots the real graphical guest, proves the desktop rendered (QMP screendump), exercises the input
//! path, samples host resources, shuts down and checks that no process is left behind.
use crate::bundle::{Bundle, StateDirs};
use crate::launch::{self, Mode, Presenter, Session};
use crate::{metrics, sys};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// Number of distinct RGB values in a sparse sample of a binary PPM; a booted desktop has many,
/// a blank/black scanout has 1.
pub fn ppm_distinct_colours(b: &[u8]) -> Result<(usize, usize, usize), String> {
    let mut pos = 0;
    let mut tok = || {
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let s = pos;
        while pos < b.len() && !b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        String::from_utf8_lossy(&b[s..pos]).into_owned()
    };
    if tok() != "P6" {
        return Err("not a P6 PPM".into());
    }
    let w: usize = tok().parse().map_err(|_| "bad width")?;
    let h: usize = tok().parse().map_err(|_| "bad height")?;
    if tok() != "255" {
        return Err("unsupported maxval".into());
    }
    let data = &b[pos + 1..];
    if w == 0 || h == 0 || data.len() < w * h * 3 {
        return Err("truncated pixel data".into());
    }
    let mut set = HashSet::new();
    let mut i = 0;
    while i < w * h {
        let o = i * 3;
        set.insert((data[o], data[o + 1], data[o + 2]));
        i += 37; // sparse but covers every row/column phase
    }
    Ok((w, h, set.len()))
}

fn qmp_ok(r: Result<Value, aizo_runtime::vm::VmError>) -> bool {
    matches!(r, Ok(v) if v.get("return").is_some())
}

pub struct Report {
    pub json: Value,
    pub ok: bool,
}

pub fn run(
    bundle: &Bundle,
    dirs: &StateDirs,
    mode: Mode,
    idle_secs: f64,
) -> Result<Report, String> {
    launch::verify_bundle(bundle)?;
    let host = launch::detect_host(bundle);
    let cfg = launch::build_config(bundle, dirs, mode, Presenter::Headless)?;
    let mut s = Session::start(&cfg, &host).map_err(|e| crate::app::explain(&e))?;
    let pid = s.vm.pid();
    let accel = s.vm.accel();
    let boot_ms = s.boot.as_secs_f64() * 1000.0;

    // Wait for the desktop (aizo-shell) to paint: > 8 distinct colours in the scanout.
    let shot = s.vm.run_dir().join("smoke.ppm");
    let t0 = Instant::now();
    let mut colours = (0, 0, 0);
    let mut rendered = false;
    while t0.elapsed() < Duration::from_secs(60) {
        let r =
            s.vm.qmp(&json!({"execute":"screendump","arguments":{"filename":shot,"format":"ppm"}}));
        if qmp_ok(r)
            && let Ok(b) = std::fs::read(&shot)
            && let Ok(c) = ppm_distinct_colours(&b)
        {
            colours = c;
            if c.2 > 8 {
                rendered = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let render_ms = boot_ms + t0.elapsed().as_secs_f64() * 1000.0;

    // Input path: absolute pointer + button + keystroke through the same virtio devices a presenter forwards to.
    let mv = qmp_ok(s.vm.qmp(&json!({"execute":"input-send-event","arguments":{"events":[
        {"type":"abs","data":{"axis":"x","value":16000}},{"type":"abs","data":{"axis":"y","value":16000}}]}})));
    let clk = qmp_ok(
        s.vm.qmp(&json!({"execute":"input-send-event","arguments":{"events":[
        {"type":"btn","data":{"button":"left","down":true}}]}})),
    ) && qmp_ok(
        s.vm.qmp(&json!({"execute":"input-send-event","arguments":{"events":[
        {"type":"btn","data":{"button":"left","down":false}}]}})),
    );
    let key = qmp_ok(s.vm.qmp(
        &json!({"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"shift"}]}}),
    ));

    // Resources: idle window on the whole process tree (QEMU + supervisor + reaper), host-labelled.
    std::thread::sleep(Duration::from_millis(1000));
    let (q0, a0) = (metrics::sample(pid), metrics::sample(std::process::id()));
    let t1 = Instant::now();
    std::thread::sleep(Duration::from_secs_f64(idle_secs));
    let wall = t1.elapsed().as_secs_f64();
    let (q1, a1) = (metrics::sample(pid), metrics::sample(std::process::id()));
    let cpu_pct_of_one = match (q0, q1, a0, a1) {
        (Some(x0), Some(x1), Some(y0), Some(y1)) => {
            Some(100.0 * ((x1.cpu_secs - x0.cpu_secs) + (y1.cpu_secs - y0.cpu_secs)) / wall)
        }
        _ => None,
    };
    let logical = host.logical_cpus.max(1) as f64;

    let run_dir = s.vm.run_dir().to_path_buf();
    let sd = s.vm.shutdown().map_err(|e| e.to_string())?;
    let clean = s.finish();
    let orphan = sys::pid_alive(pid);
    let _ = std::fs::remove_dir_all(&run_dir);
    let ok = rendered
        && mv
        && clk
        && key
        && sd.clean()
        && clean
        && !orphan
        && (mode == Mode::CompatTcg || accel.is_hardware());
    let json = json!({
        "mode": format!("{mode:?}"),
        "accel": accel.qemu_name(), "hardware_accel": accel.is_hardware(),
        "host": {"os": host.os, "arch": host.arch, "cpu": host.cpu_model, "logical_cpus": host.logical_cpus,
                 "mem_total_mib": host.mem_total_mib, "hvf_usable": host.hvf_usable},
        "qemu": host.qemu.as_ref().map(|q| json!({"version": q.version, "accelerators": q.accelerators})),
        "boot_to_ready_ms": boot_ms, "boot_to_desktop_ms": rendered.then_some(render_ms),
        "scanout": {"width": colours.0, "height": colours.1, "distinct_colours_sampled": colours.2, "desktop_rendered": rendered},
        "input": {"pointer_move": mv, "button": clk, "key": key},
        "resources": {
            "qemu_rss_kb": q1.map(|x| x.rss_kb), "supervisor_rss_kb": a1.map(|x| x.rss_kb),
            "idle_window_s": wall,
            "idle_cpu_pct_of_one_cpu": cpu_pct_of_one,
            "idle_cpu_pct_of_total": cpu_pct_of_one.map(|p| p / logical),
            "guest_memory_mib": cfg.vm.memory_mib, "guest_vcpus": cfg.vm.vcpus,
        },
        "shutdown": {"graceful": sd.graceful, "ms": sd.elapsed.as_secs_f64() * 1000.0, "exit_ok": sd.exit_ok,
                     "timed_out": sd.timed_out, "request_error": sd.request_error},
        "cleanup": {"helpers_exited": clean, "qemu_pid_still_alive": orphan},
        "pass": ok,
    });
    Ok(Report { json, ok })
}

pub fn main_smoke(bundle: &Bundle, dirs: &StateDirs, mode: Mode, idle: f64) -> ExitCode {
    sys::install_term_handlers();
    match run(bundle, dirs, mode, idle) {
        Ok(r) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&r.json).unwrap_or_default()
            );
            if r.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("aizo-app --smoke: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ppm(w: usize, h: usize, f: impl Fn(usize) -> [u8; 3]) -> Vec<u8> {
        let mut v = format!("P6\n{w} {h}\n255\n").into_bytes();
        for i in 0..w * h {
            v.extend(f(i));
        }
        v
    }
    #[test]
    fn blank_vs_painted() {
        assert_eq!(
            ppm_distinct_colours(&ppm(64, 64, |_| [0, 0, 0])).unwrap().2,
            1
        );
        let painted = ppm(64, 64, |i| [(i % 251) as u8, (i / 7 % 255) as u8, 9]);
        assert!(ppm_distinct_colours(&painted).unwrap().2 > 8);
        assert!(ppm_distinct_colours(b"P5\n1 1\n255\n\0").is_err());
        assert!(ppm_distinct_colours(b"P6\n4 4\n255\nxx").is_err());
    }
}
