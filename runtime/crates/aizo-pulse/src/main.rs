//! aizo-pulse: writes a guest telemetry snapshot to /run/aizo/pulse.json.
//! Event-driven: sleeps in poll(2) until the heartbeat interval elapses or SIGUSR1 requests an immediate sample
//! (the shell sends it only while the Diagnostics window is visible). Never samples faster than 1 Hz.
//! Usage: aizo-pulse [--interval SECS (default 5)] [--out PATH] [--console] [--once]
use aizo_pulse::{SNAPSHOT_PATH, Sampler, sys};
use std::io::Write;

fn write_atomic(path: &str, data: &str) -> std::io::Result<()> {
    let tmp = format!("{path}.tmp");
    std::fs::File::create(&tmp)?.write_all(data.as_bytes())?;
    std::fs::rename(tmp, path)
}

fn main() {
    let mut interval = 5u64;
    let mut out = SNAPSHOT_PATH.to_string();
    let (mut console, mut once) = (false, false);
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--interval" => interval = a.next().and_then(|v| v.parse().ok()).unwrap_or(5).max(1),
            "--out" => out = a.next().unwrap_or(out),
            "--console" => console = true,
            "--once" => once = true,
            _ => {
                eprintln!("usage: aizo-pulse [--interval SECS] [--out PATH] [--console] [--once]");
                std::process::exit(2);
            }
        }
    }
    if let Some(dir) = std::path::Path::new(&out).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Advertise our pid so the shell can request an immediate sample with SIGUSR1.
    let _ = std::fs::write("/run/aizo/pulse.pid", std::process::id().to_string());
    let mut sampler = Sampler::new();
    let sfd = sys::signal_fd().ok();
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(10);
    loop {
        let snap = sampler.sample();
        let json = serde_json::to_string(&snap).unwrap_or_default();
        if let Err(e) = write_atomic(&out, &json) {
            eprintln!("aizo-pulse: write {out}: {e}");
        }
        if console {
            println!("AIZO-PULSE {json}");
        }
        last = last.max(std::time::Instant::now());
        if once {
            return;
        }
        let Some(fd) = sfd else {
            std::thread::sleep(std::time::Duration::from_secs(interval));
            continue;
        };
        // Wait for heartbeat or a signal; rate-limit signal-triggered samples to 1 Hz.
        let sig = sys::wait_signal(fd, (interval * 1000) as i32);
        if matches!(sig, Some(libc::SIGTERM) | Some(libc::SIGINT)) {
            return;
        }
        if sig.is_some() {
            let el = last.elapsed();
            if el < std::time::Duration::from_secs(1) {
                std::thread::sleep(std::time::Duration::from_secs(1) - el);
            }
        }
    }
}
