//! Interactive launch: what happens when the user double-clicks AiZO.app.
use crate::bundle::{Bundle, StateDirs};
use crate::launch::{self, Mode, Presenter, Session};
use crate::sys::{self, Button};
use aizo_runtime::host::AccelError;
use aizo_runtime::vm::VmError;
use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;

pub fn log(dirs: &StateDirs, line: &str) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    eprintln!("aizo-app: {line}");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dirs.logs.join("aizo-app.log"))
    {
        let _ = writeln!(f, "[{secs}] {line}");
    }
}

fn open_path(p: &Path) {
    let _ = Command::new("open").arg(p).status();
}

fn fail_dialog(dirs: &StateDirs, title: &str, msg: &str) {
    log(dirs, &format!("{title}: {msg}"));
    if sys::alert(title, msg, "OK", Some("Show Logs")) == Button::Alternate {
        open_path(&dirs.logs);
    }
}

/// Human-oriented explanation + next step for each failure class.
pub fn explain(e: &VmError) -> String {
    match e {
        VmError::Accel(AccelError::Unsupported(a, why)) => format!(
            "This Mac cannot run AiZO with hardware acceleration ({}: {why}).\n\nAiZO requires an Intel Mac with Hypervisor.framework support.",
            a.qemu_name()
        ),
        VmError::BootTimeout { secs, serial_tail } => {
            format!(
                "The AiZO guest did not become ready within {secs} s.\n\nLast guest output:\n{serial_tail}"
            )
        }
        VmError::Exited {
            status,
            serial_tail,
        } => {
            format!("The AiZO virtual machine stopped during start-up ({status}).\n\n{serial_tail}")
        }
        other => other.to_string(),
    }
}

/// True when the accelerated start failed because HVF itself is unusable: either detected up front, or QEMU aborted
/// in its HVF accelerator (e.g. `hv_vm_create` returning HV_ERROR although `kern.hv_support` reports 1).
pub fn hvf_failed(e: &VmError) -> bool {
    match e {
        VmError::Accel(_) => true,
        VmError::Exited { serial_tail, .. } => {
            serial_tail.contains("accel/hvf")
                || serial_tail.contains("HV_ERROR")
                || serial_tail.contains("Could not access HVF")
        }
        _ => false,
    }
}

pub fn run(bundle: &Bundle, dirs: &StateDirs, force_compat: bool) -> ExitCode {
    sys::install_term_handlers();
    launch::sweep_stale_runs(&dirs.runs);
    if let Err(msg) = launch::verify_bundle(bundle) {
        fail_dialog(dirs, "AiZO cannot start", &msg);
        return ExitCode::from(1);
    }
    let host = launch::detect_host(bundle);
    let mut mode = if force_compat {
        Mode::CompatTcg
    } else {
        Mode::Accelerated
    };
    loop {
        let cfg = match launch::build_config(bundle, dirs, mode, Presenter::Cocoa) {
            Ok(c) => c,
            Err(e) => {
                fail_dialog(dirs, "AiZO cannot start", &e);
                return ExitCode::from(2);
            }
        };
        log(
            dirs,
            &format!(
                "starting guest, mode={mode:?}, qemu={}",
                bundle.qemu().display()
            ),
        );
        match Session::start(&cfg, &host) {
            Ok(s) => return supervise(s, dirs, mode),
            Err(e) if mode == Mode::Accelerated && hvf_failed(&e) => {
                let why = match &e {
                    VmError::Accel(a) => a.to_string(),
                    _ => "Hypervisor.framework refused to create a virtual machine on this Mac"
                        .into(),
                };
                let msg = format!(
                    "{why}\n\nAiZO normally runs with hardware virtualization. You can instead start Compatibility Mode, which uses software emulation and is much slower."
                );
                log(dirs, &format!("accelerator unavailable: {e}"));
                if sys::alert(
                    "Hardware acceleration unavailable",
                    &msg,
                    "Quit",
                    Some("Use Compatibility Mode"),
                ) == Button::Alternate
                {
                    mode = Mode::CompatTcg;
                    continue;
                }
                return ExitCode::from(3);
            }
            Err(e) => {
                fail_dialog(dirs, "AiZO cannot start", &explain(&e));
                return ExitCode::from(1);
            }
        }
    }
}

fn supervise(mut s: Session, dirs: &StateDirs, mode: Mode) -> ExitCode {
    log(
        dirs,
        &format!(
            "guest ready in {:.1}s, accel={} pid={}",
            s.boot.as_secs_f64(),
            s.vm.accel().qemu_name(),
            s.vm.pid()
        ),
    );
    let status = loop {
        if sys::term_requested() {
            log(dirs, "termination requested: shutting the guest down");
            let r = s.vm.shutdown();
            log(dirs, &format!("shutdown: {r:?}"));
            break None;
        }
        if let Some(st) = s.vm.wait_exit(Duration::from_millis(200)) {
            break Some(st);
        }
    };
    let serial = s.vm.serial_log();
    let run_dir = s.vm.run_dir().to_path_buf();
    let _ = std::fs::copy(&serial, dirs.logs.join("last-guest-serial.log"));
    let clean = s.finish();
    if !clean {
        log(
            dirs,
            "WARNING: a helper process did not exit and was killed",
        );
    }
    match status {
        Some(st) if !st.success() => {
            let msg = format!(
                "The AiZO virtual machine ended unexpectedly ({st}, mode {mode:?}).\n\nDiagnostics were kept in:\n{}",
                run_dir.display()
            );
            fail_dialog(dirs, "AiZO stopped", &msg);
            ExitCode::from(1)
        }
        _ => {
            let _ = std::fs::remove_dir_all(&run_dir);
            log(dirs, "AiZO closed normally");
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
mod hvf_tests {
    use super::*;
    #[test]
    fn qemu_hvf_abort_offers_compat_mode() {
        let e = VmError::Exited {
            status: "signal: 6 (SIGABRT)".into(),
            serial_tail: "[qemu stderr] qemu-system-x86_64: Error: ret = HV_ERROR (0xfae94001, at ../src/qemu-11.1.4/accel/hvf/hvf-all.c:221)".into(),
        };
        assert!(hvf_failed(&e));
        let other = VmError::Exited {
            status: "exit status: 1".into(),
            serial_tail: "kernel panic".into(),
        };
        assert!(!hvf_failed(&other));
    }
}
