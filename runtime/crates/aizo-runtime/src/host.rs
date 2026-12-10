//! Host capability detection. Collects only non-identifying facts: OS, arch, CPU model string,
//! CPU feature flags, memory size, accelerator availability. No serials, hostnames or user data.
use crate::config::Accel;
use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct QemuInfo {
    pub path: String,
    pub version: String,
    pub accelerators: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HostInfo {
    pub os: String,
    pub arch: String,
    pub cpu_model: String,
    pub logical_cpus: usize,
    pub mem_total_mib: u64,
    /// Subset of CPU flags relevant to AiZO baseline decisions.
    pub cpu_flags: Vec<String>,
    pub kvm_usable: bool,
    pub hvf_usable: bool,
    /// Why HVF is not usable (probe stderr, sysctl value). Kept so callers report the real cause.
    pub hvf_error: Option<String>,
    pub qemu: Option<QemuInfo>,
}

const FLAGS_OF_INTEREST: &[&str] = &[
    "vmx",
    "svm",
    "ept",
    "vpid",
    "unrestricted_guest",
    "sse4_2",
    "popcnt",
    "avx",
    "avx2",
    "avx512f",
    "aes",
    "pclmulqdq",
];

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).output().ok()?;
    if !o.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn parse_cpuinfo(s: &str) -> (String, Vec<String>) {
    let model = s
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split(':').nth(1))
        .unwrap_or("unknown")
        .trim()
        .to_string();
    let flags: Vec<&str> = s
        .lines()
        .find(|l| l.starts_with("flags"))
        .and_then(|l| l.split(':').nth(1))
        .unwrap_or("")
        .split_whitespace()
        .collect();
    let found = FLAGS_OF_INTEREST
        .iter()
        .filter(|f| flags.contains(f))
        .map(|f| f.to_string())
        .collect();
    (model, found)
}

/// Parse `qemu-system-x86_64 -accel help` output ("Accelerators supported in QEMU binary:\ntcg\nkvm\n").
pub fn parse_accel_help(s: &str) -> Vec<String> {
    s.lines()
        .skip(1)
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.contains(' '))
        .collect()
}

pub fn parse_qemu_version(s: &str) -> String {
    s.lines()
        .next()
        .unwrap_or("")
        .trim_start_matches("QEMU emulator version ")
        .split_whitespace()
        .next()
        .unwrap_or("unknown")
        .to_string()
}

pub fn detect_qemu(bin: &str) -> Option<QemuInfo> {
    let v = run(bin, &["--version"])?;
    let acc = run(bin, &["-accel", "help"])
        .map(|s| parse_accel_help(&s))
        .unwrap_or_default();
    Some(QemuInfo {
        path: bin.to_string(),
        version: parse_qemu_version(&v),
        accelerators: acc,
    })
}

fn kvm_usable() -> bool {
    use std::fs::OpenOptions;
    cfg!(target_os = "linux")
        && OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/kvm")
            .is_ok()
}

/// Operational, not advertised: `kern.hv_support` is only a precondition (it reads 1 on hosts where `hv_vm_create`
/// still fails, e.g. patched/Hackintosh setups); the verdict comes from actually creating a VM with the given QEMU.
fn hvf_usable(qemu_bin: &str) -> (bool, Option<String>) {
    use crate::hvf::ProbeOutcome;
    if !cfg!(target_os = "macos") {
        return (false, Some("not a macOS host".into()));
    }
    match run("sysctl", &["-n", "kern.hv_support"]).map(|s| s.trim().to_string()) {
        Some(v) if v == "1" => {}
        Some(v) => return (false, Some(format!("kern.hv_support = {v}"))),
        None => return (false, Some("could not read kern.hv_support".into())),
    }
    match crate::hvf::probe(qemu_bin) {
        ProbeOutcome::Ready => (true, None),
        ProbeOutcome::Failed(e) => (false, Some(format!("HVF probe failed: {e}"))),
        ProbeOutcome::Inconclusive(e) => (false, Some(format!("HVF probe inconclusive: {e}"))),
    }
}

pub fn detect(qemu_bin: &str) -> HostInfo {
    let (model, flags, mem_mib) = if cfg!(target_os = "macos") {
        let model = run("sysctl", &["-n", "machdep.cpu.brand_string"])
            .unwrap_or_default()
            .trim()
            .to_string();
        let feats = run(
            "sysctl",
            &["-n", "machdep.cpu.features", "machdep.cpu.leaf7_features"],
        )
        .unwrap_or_default()
        .to_lowercase();
        let toks: Vec<&str> = feats.split_whitespace().collect();
        let found = FLAGS_OF_INTEREST
            .iter()
            .filter(|f| toks.contains(f))
            .map(|f| f.to_string())
            .collect();
        let mem = run("sysctl", &["-n", "hw.memsize"])
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0)
            >> 20;
        (model, found, mem)
    } else {
        let ci = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let (m, f) = parse_cpuinfo(&ci);
        let mem = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|s| aizo_telemetry::MemInfo::parse(&s))
            .map(|m| m.total_kb >> 10)
            .unwrap_or(0);
        (m, f, mem)
    };
    let hvf = hvf_usable(qemu_bin);
    HostInfo {
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        cpu_model: model,
        logical_cpus: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        mem_total_mib: mem_mib,
        cpu_flags: flags,
        kvm_usable: kvm_usable(),
        hvf_usable: hvf.0,
        hvf_error: hvf.1,
        qemu: detect_qemu(qemu_bin),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum AccelError {
    NoQemu,
    Unsupported(Accel, String),
    NoHardware,
}
impl std::fmt::Display for AccelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoQemu => write!(f, "QEMU binary not found"),
            Self::Unsupported(a, why) => {
                write!(f, "accelerator '{}' unavailable: {why}", a.qemu_name())
            }
            Self::NoHardware => write!(
                f,
                "no hardware accelerator available and allow_emulation=false (refusing silent TCG fallback)"
            ),
        }
    }
}
impl std::error::Error for AccelError {}

impl HostInfo {
    fn accel_ok(&self, a: Accel) -> Result<(), String> {
        let q = self.qemu.as_ref().ok_or("QEMU missing")?;
        if !q.accelerators.iter().any(|x| x == a.qemu_name()) {
            return Err(format!("this QEMU build lacks '{}'", a.qemu_name()));
        }
        match a {
            Accel::Kvm if !self.kvm_usable => Err("/dev/kvm missing or not accessible".into()),
            Accel::Hvf if !self.hvf_usable => Err(format!(
                "Hypervisor.framework not usable: {}",
                self.hvf_error.as_deref().unwrap_or("not probed")
            )),
            Accel::Whpx if self.os != "windows" => Err("WHPX exists only on Windows hosts".into()),
            _ => Ok(()),
        }
    }

    /// Pick a concrete accelerator. Explicit requests are honoured or fail; `Auto` prefers hardware
    /// and only returns TCG when emulation was explicitly allowed.
    pub fn resolve_accel(&self, want: Accel, allow_emulation: bool) -> Result<Accel, AccelError> {
        if self.qemu.is_none() {
            return Err(AccelError::NoQemu);
        }
        match want {
            Accel::Auto => {
                for a in [Accel::Kvm, Accel::Hvf, Accel::Whpx] {
                    if self.accel_ok(a).is_ok() {
                        return Ok(a);
                    }
                }
                if allow_emulation && self.accel_ok(Accel::Tcg).is_ok() {
                    return Ok(Accel::Tcg);
                }
                Err(AccelError::NoHardware)
            }
            a => self
                .accel_ok(a)
                .map(|_| a)
                .map_err(|e| AccelError::Unsupported(a, e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(kvm: bool, accels: &[&str]) -> HostInfo {
        HostInfo {
            os: "linux".into(),
            arch: "x86_64".into(),
            cpu_model: "x".into(),
            logical_cpus: 2,
            mem_total_mib: 1,
            cpu_flags: vec![],
            kvm_usable: kvm,
            hvf_usable: false,
            hvf_error: Some("HVF probe failed: HV_ERROR (0xfae94001)".into()),
            qemu: Some(QemuInfo {
                path: "q".into(),
                version: "8".into(),
                accelerators: accels.iter().map(|s| s.to_string()).collect(),
            }),
        }
    }

    #[test]
    fn auto_prefers_hardware() {
        assert_eq!(
            host(true, &["tcg", "kvm"]).resolve_accel(Accel::Auto, false),
            Ok(Accel::Kvm)
        );
    }
    #[test]
    fn no_silent_tcg_fallback() {
        let h = host(false, &["tcg", "kvm", "hvf"]);
        assert_eq!(
            h.resolve_accel(Accel::Auto, false),
            Err(AccelError::NoHardware)
        );
        assert_eq!(h.resolve_accel(Accel::Auto, true), Ok(Accel::Tcg));
        assert!(matches!(
            h.resolve_accel(Accel::Kvm, true),
            Err(AccelError::Unsupported(Accel::Kvm, _))
        ));
        // The real cause (probe error) must survive into the user-facing error, not a generic sysctl guess.
        assert!(matches!(
            h.resolve_accel(Accel::Hvf, true),
            Err(AccelError::Unsupported(_, why)) if why.contains("0xfae94001")
        ));
    }
    #[test]
    fn missing_qemu() {
        let mut h = host(true, &[]);
        h.qemu = None;
        assert_eq!(h.resolve_accel(Accel::Auto, true), Err(AccelError::NoQemu));
    }
    #[test]
    fn parsers() {
        assert_eq!(
            parse_accel_help("Accelerators supported in QEMU binary:\ntcg\nkvm\n"),
            ["tcg", "kvm"]
        );
        assert_eq!(
            parse_qemu_version("QEMU emulator version 8.2.2 (Debian)\nCopyright"),
            "8.2.2"
        );
        let (m, f) = parse_cpuinfo("model name\t: Intel Foo\nflags\t\t: fpu vmx avx sse4_2 ept\n");
        assert_eq!(m, "Intel Foo");
        assert!(f.contains(&"vmx".to_string()) && !f.contains(&"avx2".to_string()));
    }
}
