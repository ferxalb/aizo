//! `aizo`: command-line front end of the AiZO Runtime.
mod gfx;

use aizo_protocol::{Event, Request};
use aizo_runtime::RuntimeConfig;
use aizo_runtime::host::{self, HostInfo};
use aizo_runtime::vm::{Vm, VmError, clk_tck, host_proc_stats};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: aizo <command> [options]
  doctor [--json]                      check host + build artifacts; non-zero exit on blockers
  host                                 print detected host capabilities (JSON)
  validate <config.toml>               validate a runtime configuration (incl. file existence)
  boot <config.toml> [--json] [--keep] boot, wait for structured readiness, shut down
  test <config.toml> <space|status|ping|crash|killvm>  boot, run a guest self-test, shut down; exit code = result
  gfx-test <config.toml>               graphical smoke test (virtio-gpu, QMP screendump, pixel check)
  bench <config.toml> [--runs N] [--idle-secs S] [--out FILE]
                                       repeated boots; one JSON object per run (JSONL)
exit codes: 0 ok | 1 test/boot failure | 2 usage or configuration error | 3 environment blocker";

fn fail(code: u8, msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("aizo: {msg}");
    ExitCode::from(code)
}

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}
fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(|s| s.as_str())
}

fn load(args: &[String]) -> Result<(RuntimeConfig, HostInfo), ExitCode> {
    let p = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .ok_or_else(|| fail(2, "missing <config.toml>"))?;
    let cfg = RuntimeConfig::load(Path::new(p)).map_err(|e| fail(2, e))?;
    let h = host::detect(&cfg.vm.qemu);
    Ok((cfg, h))
}

fn vm_err(e: VmError) -> ExitCode {
    let code = if matches!(e, VmError::Accel(_)) { 3 } else { 1 };
    fail(code, e)
}

/// `aizo hvf-check [--json]`: Intel-macOS HVF readiness. Exit 0 = every prerequisite observed, 3 = blocked (never a silent pass).
fn cmd_hvf_check(args: &[String]) -> ExitCode {
    let r = aizo_runtime::hvf::assess(aizo_runtime::hvf::collect("qemu-system-x86_64"));
    if flag(args, "--json") {
        println!("{}", json!(r));
    } else {
        let f = &r.facts;
        println!(
            "os              : {} {}",
            f.os,
            f.macos_version.as_deref().unwrap_or("-")
        );
        println!(
            "cpu             : {} (VMX: {:?})",
            f.cpu_model.as_deref().unwrap_or("-"),
            f.cpu_has_vmx
        );
        println!(
            "kern.hv_support : {:?}   kern.hv_vmm_present: {:?}",
            f.kern_hv_support, f.kern_hv_vmm_present
        );
        println!("host memory     : {:?} MiB", f.host_mem_mib);
        println!(
            "qemu            : {} {} (hvf listed: {:?}, entitled: {:?})",
            f.qemu_path.as_deref().unwrap_or("-"),
            f.qemu_version.as_deref().unwrap_or("-"),
            f.qemu_lists_hvf,
            f.qemu_entitled
        );
        println!("display backends: {}", f.qemu_display_backends.join(" "));
        println!("gpus            : {}", f.gpus.join("; "));
        for w in &r.warnings {
            println!("warning         : {w}");
        }
        for b in &r.blockers {
            println!("BLOCKER         : {b}");
        }
        println!(
            "HVF verdict     : {}",
            match r.verdict {
                "ready" =>
                    "READY (VM creation observed; a smoke boot is still required before any claim)",
                "unverified" => "UNVERIFIED (nothing missing, but HVF was not observed to work)",
                _ => "BLOCKED",
            }
        );
    }
    if r.ready {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

fn cmd_doctor(args: &[String]) -> ExitCode {
    let h = host::detect("qemu-system-x86_64");
    let mut problems: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    match &h.qemu {
        None => problems.push("qemu-system-x86_64 not found".into()),
        Some(q) => {
            if !q.accelerators.iter().any(|a| a == "tcg") {
                problems.push("QEMU lacks TCG".into());
            }
        }
    }
    let hw = h.kvm_usable || h.hvf_usable;
    if let Some(e) = &h.hvf_error
        && h.os == "macos"
    {
        notes.push(format!("hvf: {e}"));
    }
    if !hw {
        notes.push("no hardware accelerator usable: only TCG (emulation) results possible; performance numbers are NOT comparable to HVF/KVM".into());
    }
    if h.arch != "x86_64" {
        notes.push(format!(
            "host arch is {}: x86-64 guests run under emulation only",
            h.arch
        ));
    }
    if h.cpu_flags.iter().any(|f| f == "avx2") {
        notes.push(
            "host has AVX2, but AiZO guest builds target generic x86-64 (no AVX2 requirement)"
                .into(),
        );
    }
    for (n, p) in [
        ("kernel", "artifacts/bzImage-min"),
        ("initramfs", "artifacts/initramfs-min.cpio.zst"),
    ] {
        if !Path::new(p).is_file() {
            notes.push(format!("artifact missing: {p} (run `make build`; {n})"));
        }
    }
    if flag(args, "--json") {
        println!(
            "{}",
            json!({"host": h, "hardware_accel": hw, "problems": problems, "notes": notes})
        );
    } else {
        println!(
            "host      : {} {} | {} | {} logical CPUs | {} MiB RAM",
            h.os, h.arch, h.cpu_model, h.logical_cpus, h.mem_total_mib
        );
        println!("cpu flags : {}", h.cpu_flags.join(" "));
        println!("kvm       : {}   hvf: {}", h.kvm_usable, h.hvf_usable);
        match &h.qemu {
            Some(q) => println!(
                "qemu      : {} ({}) accelerators: {}",
                q.version,
                q.path,
                q.accelerators.join(",")
            ),
            None => println!("qemu      : MISSING"),
        }
        for n in &notes {
            println!("note      : {n}");
        }
        for p in &problems {
            println!("PROBLEM   : {p}");
        }
    }
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

/// Boot, wait for readiness; returns (vm, ready_ms, guest_uptime_ms).
fn boot(
    cfg: &RuntimeConfig,
    h: &HostInfo,
) -> Result<(Vm, f64, u64, aizo_protocol::Ready), VmError> {
    let mut vm = Vm::start(cfg, h)?;
    let (ready, took) = vm.wait_ready()?;
    Ok((vm, took.as_secs_f64() * 1000.0, ready.uptime_ms, ready))
}

fn cleanup(vm: &Vm, keep: bool) {
    if !keep {
        let _ = std::fs::remove_dir_all(vm.run_dir());
    }
}

fn cmd_boot(args: &[String]) -> ExitCode {
    let (cfg, h) = match load(args) {
        Ok(x) => x,
        Err(c) => return c,
    };
    let (mut vm, ms, up, ready) = match boot(&cfg, &h) {
        Ok(x) => x,
        Err(e) => return vm_err(e),
    };
    let sd = vm.shutdown();
    let ok = matches!(&sd, Ok(s) if s.clean());
    let out = json!({
        "accel": vm.accel().qemu_name(), "hardware_accel": vm.accel().is_hardware(),
        "boot_to_ready_ms": ms, "guest_uptime_ms_at_ready": up, "kernel": ready.kernel_release, "pid1": ready.pid1,
        "checks": ready.checks, "shutdown_graceful": ok,
        "shutdown_error": sd.as_ref().err().map(|e| e.to_string()).or_else(|| sd.as_ref().ok().and_then(|s| s.request_error.clone())),
        "shutdown_ms": sd.as_ref().map(|s| s.elapsed.as_secs_f64() * 1000.0).ok(), "serial_log": vm.serial_log(),
    });
    if flag(args, "--json") {
        println!("{out}");
    } else {
        println!(
            "accel={} ready after {ms:.0} ms (guest uptime {up} ms) kernel={} pid1={} shutdown_graceful={ok}",
            vm.accel().qemu_name(),
            ready.kernel_release,
            ready.pid1
        );
    }
    cleanup(&vm, flag(args, "--keep") || !ok);
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn cmd_test(args: &[String]) -> ExitCode {
    let (cfg, h) = match load(args) {
        Ok(x) => x,
        Err(c) => return c,
    };
    let which = args.get(1).map(|s| s.as_str()).unwrap_or("");
    if which == "crash" || which == "killvm" {
        return cmd_fault(&cfg, &h, which);
    }
    let req = match which {
        "space" => Request::SpaceTest,
        "status" => Request::Status,
        "ping" => Request::Ping,
        _ => return fail(2, "test kind must be space|status|ping"),
    };
    let (mut vm, ..) = match boot(&cfg, &h) {
        Ok(x) => x,
        Err(e) => return vm_err(e),
    };
    let ev = vm.request(&req, Duration::from_secs(120));
    let _ = vm.shutdown();
    let code = match ev {
        Ok(Event::Report(r)) => {
            for c in &r.checks {
                println!(
                    "{} {}: {}",
                    if c.ok { "PASS" } else { "FAIL" },
                    c.name,
                    c.detail
                );
            }
            for (k, v) in &r.timings_us {
                println!("TIME {k} = {v} us");
            }
            println!("{}: {} passed, {} failed", r.name, r.passed, r.failed);
            if r.ok() { 0 } else { 1 }
        }
        Ok(Event::Status(s)) => {
            println!("{}", serde_json::to_string(&s).unwrap());
            0
        }
        Ok(Event::Pong) => {
            println!("pong");
            0
        }
        Ok(other) => {
            eprintln!("unexpected reply: {other:?}");
            1
        }
        Err(e) => {
            eprintln!("aizo: {e}");
            1
        }
    };
    cleanup(&vm, code != 0);
    ExitCode::from(code)
}

/// Fault-injection tests: `crash` kills the guest agent (supervisor must restart it);
/// `killvm` kills QEMU (host must detect the termination promptly instead of hanging).
fn cmd_fault(cfg: &RuntimeConfig, h: &HostInfo, which: &str) -> ExitCode {
    let (mut vm, ..) = match boot(cfg, h) {
        Ok(x) => x,
        Err(e) => return vm_err(e),
    };
    let ok = if which == "killvm" {
        vm.kill();
        let t = Instant::now();
        let r = vm.request(&Request::Ping, Duration::from_secs(10));
        let fast = t.elapsed() < Duration::from_secs(2);
        println!(
            "request after kill: {} in {} ms",
            r.as_ref().map(|_| "reply".to_string()).unwrap_or_else(|e| e
                .to_string()
                .lines()
                .next()
                .unwrap_or("")
                .to_string()),
            t.elapsed().as_millis()
        );
        matches!(r, Err(VmError::Exited { .. })) && fast
    } else {
        // The abort kills the agent before it can answer; the guest supervisor must bring it back.
        let r = vm.request(&Request::Abort, Duration::from_secs(3));
        println!(
            "abort request: {}",
            r.map(|_| "answered".to_string())
                .unwrap_or_else(|e| e.to_string())
        );
        let t = Instant::now();
        let mut back = false;
        while t.elapsed() < Duration::from_secs(20) {
            if let Ok(Event::Ready(r)) = vm.request(&Request::Hello, Duration::from_millis(500)) {
                back = r.ready;
                break;
            }
        }
        println!(
            "agent recovered by supervisor: {back} after {} ms",
            t.elapsed().as_millis()
        );
        back
    };
    let _ = vm.shutdown();
    cleanup(&vm, !ok);
    println!("{which}: {}", if ok { "PASS" } else { "FAIL" });
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn cmd_gfx(args: &[String]) -> ExitCode {
    let (mut cfg, h) = match load(args) {
        Ok(x) => x,
        Err(c) => return c,
    };
    cfg.devices.graphics = true;
    let (mut vm, ..) = match boot(&cfg, &h) {
        Ok(x) => x,
        Err(e) => return vm_err(e),
    };
    let rep = vm.request(&Request::GfxTest, Duration::from_secs(60));
    let mut ok = false;
    match rep {
        Ok(Event::Report(r)) => {
            for c in &r.checks {
                println!(
                    "{} {}: {}",
                    if c.ok { "PASS" } else { "FAIL" },
                    c.name,
                    c.detail
                );
            }
            if r.ok() {
                // virtio-gpu flushes fbdev writes asynchronously (deferred I/O): retry the screendump.
                let shot = vm.run_dir().join("screen.ppm");
                let t = Instant::now();
                let mut last = String::from("no screendump attempted");
                while t.elapsed() < Duration::from_secs(10) {
                    std::thread::sleep(Duration::from_millis(500));
                    match vm.qmp(&json!({"execute":"screendump","arguments":{"filename": shot}})) {
                        Ok(v) if v.get("return").is_some() => match gfx::verify_ppm(&shot) {
                            Ok(msg) => {
                                println!(
                                    "PASS host_screendump: {msg} (after {} ms)",
                                    t.elapsed().as_millis()
                                );
                                ok = true;
                                break;
                            }
                            Err(e) => last = e,
                        },
                        other => last = format!("QMP: {other:?}"),
                    }
                }
                if !ok {
                    println!("FAIL host_screendump: {last}");
                }
                if ok {
                    let _ = std::fs::copy(&shot, "artifacts/gfx-smoke.ppm");
                }
            }
        }
        other => println!("FAIL gfx request: {other:?}"),
    }
    let _ = vm.shutdown();
    cleanup(&vm, !ok);
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn cmd_bench(args: &[String]) -> ExitCode {
    let (cfg, h) = match load(args) {
        Ok(x) => x,
        Err(c) => return c,
    };
    let runs: u32 = opt(args, "--runs")
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);
    let idle: f64 = opt(args, "--idle-secs")
        .and_then(|s| s.parse().ok())
        .unwrap_or(5.0);
    let out: Option<PathBuf> = opt(args, "--out").map(PathBuf::from);
    let mut lines = Vec::new();
    let mut failures = 0;
    for i in 0..runs {
        let (mut vm, ms, up, ready) = match boot(&cfg, &h) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("run {i}: {e}");
                failures += 1;
                continue;
            }
        };
        // Settle, then take the idle window: host qemu CPU ticks / wall / logical CPUs.
        std::thread::sleep(Duration::from_millis(1000));
        let s0 = host_proc_stats(vm.pid());
        let t0 = Instant::now();
        std::thread::sleep(Duration::from_secs_f64(idle));
        let s1 = host_proc_stats(vm.pid());
        let wall = t0.elapsed().as_secs_f64();
        let host_cpu_pct_of_one = match (s0, s1) {
            (Some(a), Some(b)) => {
                Some(100.0 * (b.cpu_ticks - a.cpu_ticks) as f64 / clk_tck() as f64 / wall)
            }
            _ => None,
        };
        let host_cpu_pct_total = host_cpu_pct_of_one.map(|p| p / h.logical_cpus as f64);
        let st = match vm.request(&Request::Status, Duration::from_secs(10)) {
            Ok(Event::Status(s)) => Some(s),
            _ => None,
        };
        let host_after = host_proc_stats(vm.pid());
        let sd = vm.shutdown();
        let rec = json!({
            "run": i, "config_vm": {"memory_mib": cfg.vm.memory_mib, "vcpus": cfg.vm.vcpus, "init": format!("{:?}", cfg.vm.init)},
            "accel": vm.accel().qemu_name(), "hardware_accel": vm.accel().is_hardware(),
            "kernel_release": ready.kernel_release, "pid1": ready.pid1,
            "boot_to_ready_ms": ms, "guest_uptime_ms_at_ready": up, "host_overhead_ms": ms - up as f64,
            "guest": st.as_ref().map(|s| json!({"mem_total_kb": s.mem_total_kb, "mem_used_kb": s.mem_used_kb, "mem_available_kb": s.mem_available_kb, "cpu_busy_pct": s.cpu_busy_pct, "nr_procs": s.nr_procs})),
            "host_process": host_after.map(|s| json!({"rss_kb": s.rss_kb, "peak_rss_kb": s.hwm_kb})),
            "host_idle_cpu_pct_of_total": host_cpu_pct_total, "host_idle_cpu_pct_of_one_cpu": host_cpu_pct_of_one, "idle_window_s": wall,
            "shutdown_ms": sd.as_ref().map(|s| s.elapsed.as_secs_f64() * 1000.0).ok(), "shutdown_graceful": sd.as_ref().map(|s| s.graceful).unwrap_or(false),
            "shutdown_clean": sd.as_ref().map(|s| s.clean()).unwrap_or(false),
            "shutdown_exit_ok": sd.as_ref().map(|s| s.exit_ok).unwrap_or(false),
            "shutdown_error": sd.as_ref().err().map(|e| e.to_string()).or_else(|| sd.as_ref().ok().and_then(|s| s.request_error.clone())),
            "ok": sd.as_ref().map(|s| s.clean()).unwrap_or(false),
        });
        // A run whose QEMU was killed or exited non-zero is a failed run (pre-R003 it was recorded as a sample).
        if !sd.as_ref().map(|s| s.clean()).unwrap_or(false) {
            failures += 1;
        }
        println!("{rec}");
        lines.push(rec);
        cleanup(&vm, false);
    }
    if let Some(p) = out {
        let body: String = lines.iter().map(|l: &Value| format!("{l}\n")).collect();
        if let Err(e) = std::fs::write(&p, body) {
            return fail(1, format!("{}: {e}", p.display()));
        }
    }
    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((cmd, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match cmd.as_str() {
        "doctor" => cmd_doctor(rest),
        "hvf-check" => cmd_hvf_check(rest),
        "host" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&host::detect("qemu-system-x86_64")).unwrap()
            );
            ExitCode::SUCCESS
        }
        "validate" => match load(rest) {
            Ok((c, _)) => match c.check_files() {
                Ok(()) => {
                    println!("ok");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(2, e),
            },
            Err(c) => c,
        },
        "boot" => cmd_boot(rest),
        "test" => cmd_test(rest),
        "gfx-test" => cmd_gfx(rest),
        "bench" => cmd_bench(rest),
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
