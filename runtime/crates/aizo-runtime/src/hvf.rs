//! Intel-macOS Hypervisor.framework (HVF) readiness assessment. Pure `assess()` over collected facts so the decision
//! logic is unit-testable on any host; `collect()` gathers the facts with sysctl/sw_vers/codesign/system_profiler (macOS only).
//! The verdict is never "ready" unless every prerequisite was actually observed, and a non-macOS host is always "blocked".
use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct HvfFacts {
    pub os: String,
    pub macos_version: Option<String>,
    pub cpu_model: Option<String>,
    pub cpu_has_vmx: Option<bool>,
    /// `sysctl kern.hv_support` (1 = Hypervisor.framework usable on this CPU/OS)
    pub kern_hv_support: Option<bool>,
    /// `sysctl kern.hv_vmm_present` (1 = we already run inside a VM; nested HVF is generally unavailable)
    pub kern_hv_vmm_present: Option<bool>,
    pub host_mem_mib: Option<u64>,
    pub qemu_path: Option<String>,
    pub qemu_version: Option<String>,
    pub qemu_lists_hvf: Option<bool>,
    /// codesign entitlement `com.apple.security.hypervisor` present on the QEMU binary
    pub qemu_entitled: Option<bool>,
    /// Operational probe: did `qemu -accel hvf -S` actually create a VM (hv_vm_create succeeded)?
    /// `None` = not probed or inconclusive (then `hvf_probe_error` says why); `None` is never "ready".
    /// Advertised support (sysctl, accel list, entitlement) is necessary but not sufficient; only this is observed.
    pub hvf_probe_ok: Option<bool>,
    /// QEMU's own stderr when the probe failed (e.g. `HV_ERROR (0xfae94001)`).
    pub hvf_probe_error: Option<String>,
    pub qemu_display_backends: Vec<String>,
    pub gpus: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct HvfReport {
    pub facts: HvfFacts,
    pub ready: bool,
    /// "ready" | "blocked" (a prerequisite observed missing) | "unverified" (nothing missing, but HVF was not
    /// observed to work). Only "ready" exits 0.
    pub verdict: &'static str,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn parse_entitlement(codesign_out: &str) -> bool {
    codesign_out.contains("com.apple.security.hypervisor")
}

pub fn parse_display_help(s: &str) -> Vec<String> {
    s.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.contains(' ') && !l.contains(':'))
        .map(str::to_string)
        .collect()
}

pub fn parse_gpus(system_profiler: &str) -> Vec<String> {
    system_profiler
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Chipset Model:"))
        .map(|s| s.trim().to_string())
        .collect()
}

/// macOS marketing version -> major number ("14.5" -> 14).
fn major(v: &str) -> Option<u32> {
    v.split('.').next()?.parse().ok()
}

pub fn assess(f: HvfFacts) -> HvfReport {
    let (mut b, mut w) = (Vec::new(), Vec::new());
    if f.os != "macos" {
        b.push(format!(
            "host OS is '{}', not macOS: Hypervisor.framework does not exist here (this report can only be 'ready' on the Intel Mac)",
            f.os
        ));
    } else {
        match f.kern_hv_support {
            Some(true) => {}
            Some(false) => b.push(
                "sysctl kern.hv_support = 0: Hypervisor.framework is not usable on this Mac".into(),
            ),
            None => b.push("could not read sysctl kern.hv_support".into()),
        }
        if f.kern_hv_vmm_present == Some(true) {
            b.push("sysctl kern.hv_vmm_present = 1: running inside a VM; nested HVF is generally unavailable".into());
        }
        if f.cpu_has_vmx == Some(false) {
            b.push("CPU does not report VMX".into());
        }
        match &f.qemu_path {
            None => b.push("qemu-system-x86_64 not found (brew install qemu)".into()),
            Some(_) => {
                if f.qemu_lists_hvf != Some(true) {
                    b.push("this QEMU build does not list the 'hvf' accelerator (qemu-system-x86_64 -accel help)".into());
                }
                match f.qemu_entitled {
                    Some(true) => {}
                    Some(false) => b.push(
                        "QEMU binary lacks the com.apple.security.hypervisor entitlement; HVF will fail with 'hv_vm_create failed'. Fix: codesign --force --sign - --entitlements <plist> <qemu>".into(),
                    ),
                    None => w.push("could not inspect QEMU entitlements (codesign missing?)".into()),
                }
            }
        }
        if f.hvf_probe_ok == Some(false) {
            b.push(format!(
                "operational probe failed: QEMU could not create an HVF VM ({}). Advertised support is not usable on this host (check VT-x in firmware, other hypervisors, OS/boot configuration)",
                f.hvf_probe_error.as_deref().unwrap_or("no error output")
            ));
        }
        if f.macos_version
            .as_deref()
            .and_then(major)
            .is_some_and(|m| m < 11)
        {
            w.push("macOS older than 11: untested; HVF support in QEMU assumes a recent Hypervisor.framework".into());
        }
        if f.host_mem_mib.is_some_and(|m| m < 8192) {
            w.push(
                "less than 8 GiB host RAM: the desktop benchmark matrix may swap the host".into(),
            );
        }
        if f.qemu_display_backends.is_empty() {
            w.push("no QEMU display backends listed; AiZO tests use -display none + QMP screendump, which does not need one".into());
        }
    }
    // Advertised support is necessary, not sufficient: without an observed successful probe the host is
    // "unverified", never "ready" (pre-R003 this was a warning and the verdict read READY).
    let unverified = f.os == "macos" && b.is_empty() && f.hvf_probe_ok != Some(true);
    if unverified {
        b.push(format!(
            "HVF not observed to work: operational probe {}",
            match &f.hvf_probe_error {
                Some(e) => format!("inconclusive ({e})"),
                None => "not run".into(),
            }
        ));
    }
    let verdict = if b.is_empty() {
        "ready"
    } else if unverified {
        "unverified"
    } else {
        "blocked"
    };
    HvfReport {
        ready: b.is_empty(),
        verdict,
        facts: f,
        blockers: b,
        warnings: w,
    }
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).output().ok()?;
    let mut s = String::from_utf8_lossy(&o.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&o.stderr));
    o.status.success().then_some(s)
}

/// Result of the operational probe. Only `Ready` is evidence that `hv_vm_create` succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// QEMU sent its QMP greeting (emitted only after accelerator + machine initialisation) and was still alive.
    Ready,
    /// QEMU terminated before the greeting: accelerator/VM creation failed. Carries QEMU's first stderr line.
    Failed(String),
    /// Neither: spawn error, timeout without a greeting, or an unparseable greeting. Never treated as success.
    Inconclusive(String),
}

/// Pure classifier. `greeting` = first stdout line (None if none arrived before the deadline);
/// `exited` = whether QEMU had already terminated when we looked; `stderr` = its diagnostics.
/// Before R003 a QEMU process that was merely *still running* after 800 ms counted as success, so a slow failure
/// (or a hang before accelerator init) classified a broken host as HVF-ready.
pub fn classify_probe(greeting: Option<&str>, exited: bool, stderr: &str) -> ProbeOutcome {
    let first_err = stderr
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string);
    match (greeting, exited) {
        (Some(g), false) if g.contains("\"QMP\"") => ProbeOutcome::Ready,
        (_, true) => {
            ProbeOutcome::Failed(first_err.unwrap_or_else(|| "QEMU exited without output".into()))
        }
        (Some(g), false) => ProbeOutcome::Inconclusive(format!(
            "unexpected first QMP line: {}",
            g.chars().take(120).collect::<String>()
        )),
        (None, false) => ProbeOutcome::Inconclusive(
            first_err.unwrap_or_else(|| "no QMP greeting before the deadline".into()),
        ),
    }
}

/// Start `qemu -accel hvf -S -qmp stdio` with the smallest possible machine and wait for the QMP greeting.
/// Never touches disks, network or the display; killed immediately afterwards.
pub fn probe(qemu_bin: &str) -> ProbeOutcome {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::Duration;
    let child = Command::new(qemu_bin)
        .args([
            "-nodefaults",
            "-no-user-config",
            "-display",
            "none",
            "-machine",
            "pc,accel=hvf",
            "-cpu",
            "host",
            "-m",
            "16",
            "-nic",
            "none",
            "-monitor",
            "none",
            "-qmp",
            "stdio",
            "-S",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return ProbeOutcome::Inconclusive(format!("could not spawn {qemu_bin}: {e}")),
    };
    let (tx, rx) = mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(out).read_line(&mut line);
            let _ = tx.send(line);
        });
    }
    // A greeting or EOF (QEMU died) ends the wait; 10 s bounds a hung QEMU.
    let greeting = rx
        .recv_timeout(Duration::from_secs(10))
        .ok()
        .filter(|l| !l.is_empty());
    let exited = matches!(child.try_wait(), Ok(Some(_)))
        || (greeting.is_none() && {
            std::thread::sleep(Duration::from_millis(100));
            matches!(child.try_wait(), Ok(Some(_)))
        });
    if !exited {
        let _ = child.kill();
    }
    let _ = child.wait();
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    classify_probe(greeting.as_deref(), exited, &err)
}

fn sysctl_bool(name: &str) -> Option<bool> {
    run("sysctl", &["-n", name]).map(|s| s.trim() == "1")
}

pub fn collect(qemu_bin: &str) -> HvfFacts {
    let mut f = HvfFacts {
        os: std::env::consts::OS.into(),
        ..Default::default()
    };
    let q = run(qemu_bin, &["--version"]);
    f.qemu_version = q.as_deref().map(crate::host::parse_qemu_version);
    f.qemu_lists_hvf = run(qemu_bin, &["-accel", "help"])
        .map(|s| crate::host::parse_accel_help(&s).iter().any(|a| a == "hvf"));
    f.qemu_display_backends = run(qemu_bin, &["-display", "help"])
        .map(|s| parse_display_help(&s))
        .unwrap_or_default();
    if q.is_some() {
        // `which` equivalent without a dependency
        f.qemu_path = std::env::var("PATH").ok().and_then(|p| {
            p.split(':')
                .map(|d| format!("{d}/{qemu_bin}"))
                .find(|c| std::path::Path::new(c).is_file())
        });
    }
    if cfg!(target_os = "macos") {
        f.macos_version = run("sw_vers", &["-productVersion"]).map(|s| s.trim().to_string());
        f.cpu_model =
            run("sysctl", &["-n", "machdep.cpu.brand_string"]).map(|s| s.trim().to_string());
        f.cpu_has_vmx = run("sysctl", &["-n", "machdep.cpu.features"])
            .map(|s| s.split_whitespace().any(|t| t == "VMX"));
        f.kern_hv_support = sysctl_bool("kern.hv_support");
        f.kern_hv_vmm_present = sysctl_bool("kern.hv_vmm_present");
        f.host_mem_mib = run("sysctl", &["-n", "hw.memsize"])
            .and_then(|s| s.trim().parse::<u64>().ok())
            .map(|b| b >> 20);
        if let Some(p) = &f.qemu_path {
            f.qemu_entitled =
                run("codesign", &["-d", "--entitlements", "-", p]).map(|s| parse_entitlement(&s));
        }
        if f.qemu_path.is_some() && f.qemu_lists_hvf == Some(true) && f.qemu_entitled != Some(false)
        {
            match probe(qemu_bin) {
                ProbeOutcome::Ready => f.hvf_probe_ok = Some(true),
                ProbeOutcome::Failed(e) => {
                    f.hvf_probe_ok = Some(false);
                    f.hvf_probe_error = Some(e);
                }
                ProbeOutcome::Inconclusive(e) => f.hvf_probe_error = Some(e),
            }
        }
        f.gpus = run("system_profiler", &["SPDisplaysDataType"])
            .map(|s| parse_gpus(&s))
            .unwrap_or_default();
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mac_ok() -> HvfFacts {
        HvfFacts {
            os: "macos".into(),
            macos_version: Some("14.5".into()),
            cpu_has_vmx: Some(true),
            kern_hv_support: Some(true),
            kern_hv_vmm_present: Some(false),
            host_mem_mib: Some(16384),
            qemu_path: Some("/usr/local/bin/qemu-system-x86_64".into()),
            qemu_lists_hvf: Some(true),
            qemu_entitled: Some(true),
            hvf_probe_ok: Some(true),
            qemu_display_backends: vec!["cocoa".into()],
            ..Default::default()
        }
    }

    #[test]
    fn complete_mac_is_ready() {
        let r = assess(mac_ok());
        assert!(r.ready, "{:?}", r.blockers);
        assert!(r.blockers.is_empty());
    }

    #[test]
    fn linux_host_is_always_blocked() {
        let r = assess(HvfFacts {
            os: "linux".into(),
            ..mac_ok()
        });
        assert!(!r.ready);
        assert!(r.blockers[0].contains("not macOS"));
    }

    #[test]
    fn each_missing_prerequisite_blocks() {
        for (name, f) in [
            (
                "hv_support",
                HvfFacts {
                    kern_hv_support: Some(false),
                    ..mac_ok()
                },
            ),
            (
                "hv_unreadable",
                HvfFacts {
                    kern_hv_support: None,
                    ..mac_ok()
                },
            ),
            (
                "nested",
                HvfFacts {
                    kern_hv_vmm_present: Some(true),
                    ..mac_ok()
                },
            ),
            (
                "no_vmx",
                HvfFacts {
                    cpu_has_vmx: Some(false),
                    ..mac_ok()
                },
            ),
            (
                "no_qemu",
                HvfFacts {
                    qemu_path: None,
                    ..mac_ok()
                },
            ),
            (
                "no_hvf_accel",
                HvfFacts {
                    qemu_lists_hvf: Some(false),
                    ..mac_ok()
                },
            ),
            (
                "probe_failed",
                HvfFacts {
                    hvf_probe_ok: Some(false),
                    hvf_probe_error: Some("HV_ERROR (0xfae94001)".into()),
                    ..mac_ok()
                },
            ),
            (
                "not_entitled",
                HvfFacts {
                    qemu_entitled: Some(false),
                    ..mac_ok()
                },
            ),
        ] {
            assert!(!assess(f).ready, "{name} must block");
        }
    }

    #[test]
    fn unknown_entitlement_warns_but_does_not_block() {
        let r = assess(HvfFacts {
            qemu_entitled: None,
            ..mac_ok()
        });
        assert!(r.ready && !r.warnings.is_empty());
        assert_eq!(r.verdict, "ready");
    }

    #[test]
    fn probe_failure_reports_qemu_error_and_unprobed_warns() {
        let r = assess(HvfFacts {
            hvf_probe_ok: Some(false),
            hvf_probe_error: Some("HV_ERROR (0xfae94001)".into()),
            ..mac_ok()
        });
        assert!(!r.ready && r.blockers.iter().any(|b| b.contains("0xfae94001")));
        assert_eq!(r.verdict, "blocked");
        let r = assess(HvfFacts {
            hvf_probe_ok: None,
            ..mac_ok()
        });
        assert!(!r.ready, "unprobed must not be ready");
        assert_eq!(r.verdict, "unverified");
        let r = assess(HvfFacts {
            hvf_probe_ok: None,
            hvf_probe_error: Some("no QMP greeting before the deadline".into()),
            ..mac_ok()
        });
        assert!(!r.ready && r.blockers[0].contains("inconclusive"));
    }

    #[test]
    fn classify_probe_cases() {
        let g = r#"{"QMP": {"version": {"qemu": {"major": 11}}, "capabilities": []}}"#;
        assert_eq!(classify_probe(Some(g), false, ""), ProbeOutcome::Ready);
        // A slow failure: QEMU exits after printing the HVF error. Pre-R003 a >800 ms failure was "success".
        assert!(matches!(
            classify_probe(None, true, "\nqemu: Error: ret = HV_ERROR (0xfae94001)\n"),
            ProbeOutcome::Failed(e) if e.contains("HV_ERROR")
        ));
        // Alive but silent (hung before accelerator init): inconclusive, never ready.
        assert!(matches!(
            classify_probe(None, false, ""),
            ProbeOutcome::Inconclusive(_)
        ));
        // Greeting printed but process already gone: failure.
        assert!(matches!(
            classify_probe(Some(g), true, ""),
            ProbeOutcome::Failed(_)
        ));
        assert!(matches!(
            classify_probe(Some("garbage"), false, ""),
            ProbeOutcome::Inconclusive(_)
        ));
    }

    #[test]
    fn non_macos_verdict_is_blocked() {
        assert_eq!(
            assess(HvfFacts {
                os: "linux".into(),
                ..mac_ok()
            })
            .verdict,
            "blocked"
        );
    }

    #[test]
    fn parsers() {
        assert!(parse_entitlement(
            "<key>com.apple.security.hypervisor</key><true/>"
        ));
        assert!(!parse_entitlement("<dict/>"));
        assert_eq!(
            parse_display_help("Available display backend types:\ncocoa\ncurses\nnone\n"),
            ["cocoa", "curses", "none"]
        );
        assert_eq!(
            parse_gpus(
                "Graphics/Displays:\n    Intel Iris Pro:\n      Chipset Model: Intel Iris Pro\n"
            ),
            ["Intel Iris Pro"]
        );
    }
}
