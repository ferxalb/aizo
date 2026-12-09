//! AiZO guest agent: validates the guest, announces readiness and serves a closed set of
//! structured requests over a virtio-console port. Single-threaded by design (see sys::fork).
mod checks;
mod gfx;
mod space;
mod sys;

use aizo_protocol::{decode, encode, Event, GuestStatus, Request, READY_MARKER};
use aizo_resource::SpaceLimits;
use aizo_telemetry::{cpu_busy_pct, CpuTimes, MemInfo};
use std::io::{Read, Write};
use std::time::Duration;

fn status() -> GuestStatus {
    let rd = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let c0 = CpuTimes::parse(&rd("/proc/stat")).unwrap_or_default();
    std::thread::sleep(Duration::from_millis(500));
    let c1 = CpuTimes::parse(&rd("/proc/stat")).unwrap_or_default();
    let m = MemInfo::parse(&rd("/proc/meminfo")).unwrap_or_default();
    let nr = std::fs::read_dir("/proc")
        .map(|d| {
            d.flatten()
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .bytes()
                        .all(|b| b.is_ascii_digit())
                })
                .count()
        })
        .unwrap_or(0);
    GuestStatus {
        uptime_ms: checks::uptime_ms(),
        mem_total_kb: m.total_kb,
        mem_available_kb: m.available_kb,
        mem_used_kb: m.used_kb(),
        cpu_busy_pct: cpu_busy_pct(c0, c1),
        cpu_sample_ms: 500,
        nr_procs: nr as u32,
    }
}

fn debug_enabled() -> bool {
    std::fs::read_to_string("/proc/cmdline")
        .map(|s| s.split_whitespace().any(|w| w == "aizo.debug=1"))
        .unwrap_or(false)
}

fn handle(req: Request) -> Event {
    match req {
        Request::Hello => Event::Ready(checks::ready_report()),
        Request::Ping => Event::Pong,
        Request::Status => Event::Status(status()),
        Request::SpaceTest => Event::Report(space::run(SpaceLimits::default())),
        Request::GfxTest => Event::Report(gfx::run()),
        Request::Shutdown => {
            let _ = std::io::stdout().flush();
            match sys::power_off() {
                Ok(()) => Event::Ack,
                Err(e) => Event::Error {
                    message: format!("power-off request to PID 1 failed: {e}"),
                },
            }
        }
        Request::Abort if debug_enabled() => std::process::abort(),
        Request::Abort => Event::Error {
            message: "abort is only honoured with aizo.debug=1".into(),
        },
    }
}

fn wait_port() -> Option<std::fs::File> {
    for _ in 0..250 {
        if let Some(p) = checks::find_port() {
            if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(&p) {
                return Some(f);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn main() {
    sys::reset_sigmask();
    let ready = checks::ready_report();
    if ready.ready {
        println!(
            "{READY_MARKER} uptime_ms={} kernel={} pid1={}",
            ready.uptime_ms, ready.kernel_release, ready.pid1
        );
    } else {
        let bad: Vec<&str> = ready
            .checks
            .iter()
            .filter(|c| !c.ok)
            .map(|c| c.name.as_str())
            .collect();
        println!("AIZO_NOT_READY failed={}", bad.join(","));
    }
    let Some(mut port) = wait_port() else {
        println!("AIZO_FATAL no agent port");
        std::process::exit(1);
    };
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let mut tmp = [0u8; 4096];
        match port.read(&mut tmp) {
            // 0 / error: host side not connected (yet). Poll slowly; no busy loop.
            Ok(0) | Err(_) => std::thread::sleep(Duration::from_millis(20)),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
        }
        while let Some(i) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=i).collect();
            let ev = match std::str::from_utf8(&line)
                .map_err(|e| e.to_string())
                .and_then(|s| decode::<Request>(s).map_err(|e| e.to_string()))
            {
                Ok(r) => handle(r),
                Err(m) => Event::Error { message: m },
            };
            let _ = port.write_all(encode(&ev).as_bytes());
        }
        if buf.len() > aizo_protocol::MAX_LINE {
            buf.clear();
            let _ = port.write_all(
                encode(&Event::Error {
                    message: "line too long".into(),
                })
                .as_bytes(),
            );
        }
    }
}
