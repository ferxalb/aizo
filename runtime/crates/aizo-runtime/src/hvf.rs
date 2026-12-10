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
    /// Operational probe: did `qemu -accel hvf -S` actually create a VM (hv_vm_create succeeded)? `None` = not probed.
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
        } else if f.hvf_probe_ok.is_none() && b.is_empty() {
            w.push(
                "HVF was not probed operationally; 'ready' only reflects advertised support".into(),
            );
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
    HvfReport {
        ready: b.is_empty(),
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

/// Classify a finished/unfinished probe. `exit` = `None` while QEMU is still running after the grace period
/// (paused by `-S` with a live VM = success); `Some(success)` if it terminated on its own (= VM creation failed).
pub fn classify_probe(exit: Option<bool>, stderr: &str) -> (bool, Option<String>) {
    match exit {
        None => (true, None),
        Some(_) => {
            let msg = stderr.lines().map(str::trim).find(|l| !l.is_empty());
            (
                false,
                Some(msg.unwrap_or("QEMU exited without output").to_string()),
            )
        }
    }
}

/// Start `qemu -accel hvf -S` with the smallest possible machine and see whether it survives initialisation.
/// Never touches disks, network or the display; killed immediately afterwards.
pub fn probe(qemu_bin: &str) -> (bool, Option<String>) {
    use std::io::Read;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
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
            "-S",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let Ok(mut child) = child else {
        return (false, Some(format!("could not spawn {qemu_bin}")));
    };
    let deadline = Instant::now() + Duration::from_millis(800);
    let exit = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st.success()),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => break None,
        }
    };
    if exit.is_none() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let mut err = String::new();
    if exit.is_some()
        && let Some(mut e) = child.stderr.take()
    {
        let _ = e.read_to_string(&mut err);
    }
    classify_probe(exit, &err)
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
            let (ok, err) = probe(qemu_bin);
            f.hvf_probe_ok = Some(ok);
            f.hvf_probe_error = err;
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
    }

    #[test]
    fn probe_failure_reports_qemu_error_and_unprobed_warns() {
        let r = assess(HvfFacts {
            hvf_probe_ok: Some(false),
            hvf_probe_error: Some("HV_ERROR (0xfae94001)".into()),
            ..mac_ok()
        });
        assert!(!r.ready && r.blockers.iter().any(|b| b.contains("0xfae94001")));
        let r = assess(HvfFacts {
            hvf_probe_ok: None,
            ..mac_ok()
        });
        assert!(r.ready && r.warnings.iter().any(|w| w.contains("not probed")));
    }

    #[test]
    fn classify_probe_cases() {
        assert_eq!(classify_probe(None, ""), (true, None));
        let (ok, e) = classify_probe(Some(false), "\nqemu: Error: ret = HV_ERROR (0xfae94001)\n");
        assert!(!ok && e.unwrap().contains("HV_ERROR"));
        assert!(!classify_probe(Some(true), "").0);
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
