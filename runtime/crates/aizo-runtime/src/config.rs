//! Runtime configuration (TOML) and its validation. Validation is purely static (no filesystem
//! access) except `check_files`, so most failure modes are unit-testable.
use aizo_resource::{ResourceError, VmResources};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum ConfigError {
    Parse(String),
    Resource(ResourceError),
    Invalid(String),
    MissingFile(&'static str, PathBuf),
}
impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "cannot parse configuration: {e}"),
            Self::Resource(e) => write!(f, "{e}"),
            Self::Invalid(e) => write!(f, "invalid configuration: {e}"),
            Self::MissingFile(w, p) => write!(f, "{w} not found: {}", p.display()),
        }
    }
}
impl std::error::Error for ConfigError {}
impl From<ResourceError> for ConfigError {
    fn from(e: ResourceError) -> Self {
        Self::Resource(e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accel {
    Auto,
    Kvm,
    Hvf,
    Whpx,
    Tcg,
}
impl Accel {
    pub fn qemu_name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Kvm => "kvm",
            Self::Hvf => "hvf",
            Self::Whpx => "whpx",
            Self::Tcg => "tcg",
        }
    }
    pub fn is_hardware(self) -> bool {
        matches!(self, Self::Kvm | Self::Hvf | Self::Whpx)
    }
}

/// Where the guest's scanout is presented. `None` keeps the guest headless (tests, CI, benchmarks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayBackend {
    #[default]
    None,
    /// Application-managed native macOS window (QEMU's Cocoa UI), first presentation path of AiZO.app.
    Cocoa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InitKind {
    Busybox,
    Aizo,
}

fn d_name() -> String {
    "aizo".into()
}
fn d_mem() -> u32 {
    256
}
fn d_cpus() -> u32 {
    1
}
fn d_accel() -> Accel {
    Accel::Auto
}
fn d_init() -> InitKind {
    InitKind::Busybox
}
fn d_boot() -> u64 {
    60
}
fn d_shut() -> u64 {
    20
}
fn d_workspace() -> PathBuf {
    "build/run".into()
}
fn d_qemu() -> String {
    "qemu-system-x86_64".into()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VmSection {
    #[serde(default = "d_name")]
    pub name: String,
    #[serde(default = "d_mem")]
    pub memory_mib: u32,
    #[serde(default = "d_cpus")]
    pub vcpus: u32,
    #[serde(default = "d_accel")]
    pub accel: Accel,
    /// Software emulation must be opted into explicitly; hardware accel never silently degrades.
    #[serde(default)]
    pub allow_emulation: bool,
    pub kernel: PathBuf,
    pub initrd: PathBuf,
    #[serde(default = "d_init")]
    pub init: InitKind,
    #[serde(default)]
    pub cmdline_extra: String,
    /// Developer escape hatch: extra QEMU arguments (e.g. tracing). Reviewed by `validate`: no '-drive', '-fsdev', '-virtfs' (host disk/dir exposure) allowed.
    #[serde(default)]
    pub qemu_extra_args: Vec<String>,
    #[serde(default = "d_qemu")]
    pub qemu: String,
    /// Firmware/data directory passed to QEMU as `-L` (bundled BIOS, option ROMs). Unset = QEMU's built-in search path.
    #[serde(default)]
    pub firmware_dir: Option<PathBuf>,
}

/// Presentation and input. Defaults reproduce the headless M001-M004 behaviour exactly.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplaySection {
    #[serde(default)]
    pub backend: DisplayBackend,
    /// Guest scanout size (virtio-gpu `xres`/`yres`). Both or neither.
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// Attach virtio keyboard + absolute pointer (tablet) so a presenter can forward input.
    #[serde(default)]
    pub input: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceSection {
    #[serde(default)]
    pub graphics: bool,
    /// Networking is off by default (security-sensitive tests). `true` adds a user-mode NIC.
    #[serde(default)]
    pub network: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeoutSection {
    #[serde(default = "d_boot")]
    pub boot_secs: u64,
    #[serde(default = "d_shut")]
    pub shutdown_secs: u64,
}
impl Default for TimeoutSection {
    fn default() -> Self {
        Self {
            boot_secs: d_boot(),
            shutdown_secs: d_shut(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeConfig {
    pub vm: VmSection,
    #[serde(default)]
    pub devices: DeviceSection,
    #[serde(default)]
    pub display: DisplaySection,
    #[serde(default)]
    pub timeouts: TimeoutSection,
    /// Run directory root. All sockets and logs live below it (never outside the project workspace).
    #[serde(default = "d_workspace")]
    pub workspace: PathBuf,
}

impl RuntimeConfig {
    pub fn from_toml(s: &str) -> Result<Self, ConfigError> {
        let c: Self = toml::from_str(s).map_err(|e| ConfigError::Parse(e.to_string()))?;
        c.validate()?;
        Ok(c)
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let s = std::fs::read_to_string(path)
            .map_err(|e| ConfigError::Parse(format!("{}: {e}", path.display())))?;
        Self::from_toml(&s)
    }

    pub fn resources(&self) -> VmResources {
        VmResources {
            memory_mib: self.vm.memory_mib,
            vcpus: self.vm.vcpus,
        }
    }

    /// Static validation (no I/O).
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.resources().validate()?;
        let n = &self.vm.name;
        if n.is_empty()
            || n.len() > 48
            || !n
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(ConfigError::Invalid(
                "vm.name must be 1-48 chars of [A-Za-z0-9_-]".into(),
            ));
        }
        if self.vm.cmdline_extra.chars().any(|c| c.is_control())
            || self.vm.cmdline_extra.len() > 512
        {
            return Err(ConfigError::Invalid(
                "vm.cmdline_extra: control characters or >512 bytes".into(),
            ));
        }
        if let Err(why) = check_extra_args(&self.vm.qemu_extra_args) {
            return Err(ConfigError::Invalid(format!("qemu_extra_args: {why}")));
        }
        let d = &self.display;
        if d.backend != DisplayBackend::None && !self.devices.graphics {
            return Err(ConfigError::Invalid(
                "display.backend requires devices.graphics = true".into(),
            ));
        }
        if d.width.is_some() != d.height.is_some() {
            return Err(ConfigError::Invalid(
                "display.width and display.height must be set together".into(),
            ));
        }
        if let (Some(w), Some(h)) = (d.width, d.height)
            && (!(320..=7680).contains(&w) || !(200..=4320).contains(&h))
        {
            return Err(ConfigError::Invalid(
                "display size out of range (320x200 .. 7680x4320)".into(),
            ));
        }
        if (d.width.is_some() || d.input) && !self.devices.graphics {
            return Err(ConfigError::Invalid(
                "display.width/height/input require devices.graphics = true".into(),
            ));
        }
        if self.timeouts.boot_secs == 0 || self.timeouts.shutdown_secs == 0 {
            return Err(ConfigError::Invalid("timeouts must be non-zero".into()));
        }
        if self.workspace.is_absolute() && self.workspace.components().count() < 3 {
            return Err(ConfigError::Invalid(
                "workspace must not be a filesystem root or top-level dir".into(),
            ));
        }
        if self.workspace.components().any(|c| c.as_os_str() == "..") {
            return Err(ConfigError::Invalid(
                "workspace must not contain '..'".into(),
            ));
        }
        if self.vm.accel == Accel::Tcg && !self.vm.allow_emulation {
            return Err(ConfigError::Invalid(
                "accel = \"tcg\" requires allow_emulation = true".into(),
            ));
        }
        Ok(())
    }

    /// I/O validation: kernel and initrd must exist.
    pub fn check_files(&self) -> Result<(), ConfigError> {
        for (what, p) in [
            ("kernel image", &self.vm.kernel),
            ("initrd", &self.vm.initrd),
        ] {
            if !p.is_file() {
                return Err(ConfigError::MissingFile(what, p.clone()));
            }
        }
        Ok(())
    }
}

/// Host-safety policy for the `qemu_extra_args` escape hatch (AGENTS.md #6).
///
/// Pre-R003 this was an exact-match deny-list: `--drive`, `-drive=...`, `-blockdev`, `-device virtio-9p-pci`,
/// `-object memory-backend-file`, `-netdev`, `-gdb tcp::1234` or `-qmp tcp:0.0.0.0:4444` all passed. Now:
/// options are normalised (`--x` == `-x`, `-x=v` == `-x v`), host storage / host directory / network options are
/// refused outright, and control endpoints (QMP, monitor, gdb, chardev, serial) may only be unix sockets or
/// loopback TCP; VNC/SPICE (unauthenticated remote display) are refused.
pub fn check_extra_args(args: &[String]) -> Result<(), String> {
    const HOST_STORAGE_OR_DIRS: &[&str] = &[
        "drive",
        "blockdev",
        "fsdev",
        "virtfs",
        "hda",
        "hdb",
        "hdc",
        "hdd",
        "cdrom",
        "fda",
        "fdb",
        "sd",
        "mtdblock",
        "pflash",
        "usb",
        "usbdevice",
        "add-fd",
        "loadvm",
        "incoming",
        "snapshot",
        "netdev",
        "net",
        "nic",
        "bt",
        "spice",
        "vnc",
        "plugin",
        "run-with",
        "chroot",
        "runas",
        "sandbox",
        "readconfig",
        "writeconfig",
    ];
    const ENDPOINTS: &[&str] = &[
        "qmp",
        "qmp-pretty",
        "monitor",
        "mon",
        "gdb",
        "chardev",
        "serial",
        "parallel",
        "debugcon",
    ];
    const DEVICE_DENY: &[&str] = &[
        "9p",
        "vhost-user",
        "vfio",
        "usb-storage",
        "usb-host",
        "pci-assign",
        "ivshmem",
        "virtio-net",
        "e1000",
        "rtl8139",
        "ne2k",
        "pcnet",
        "vmxnet",
    ];
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        if !a.starts_with('-') {
            // Value of a preceding option that needs no inspection (e.g. `-d guest_errors`).
            continue;
        }
        let body = a.trim_start_matches('-');
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (body, None),
        };
        if HOST_STORAGE_OR_DIRS.contains(&name) {
            return Err(format!(
                "may not expose host storage/directories/network or remote displays: {a}"
            ));
        }
        let takes_value = ENDPOINTS.contains(&name)
            || matches!(
                name,
                "device" | "object" | "global" | "machine" | "M" | "set"
            );
        let value = if takes_value {
            match inline {
                Some(v) => v,
                None => it
                    .next()
                    .cloned()
                    .ok_or_else(|| format!("{a} requires a value"))?,
            }
        } else {
            continue;
        };
        let v = value.to_ascii_lowercase();
        if ENDPOINTS.contains(&name) && !endpoint_is_local(&v) {
            return Err(format!(
                "{a} {value}: control endpoints must be unix sockets or loopback TCP without remote access"
            ));
        }
        if name == "device" && DEVICE_DENY.iter().any(|d| v.contains(d)) {
            return Err(format!(
                "-device {value}: host passthrough/shared-dir/network devices are not allowed"
            ));
        }
        if name == "object"
            && (v.contains("memory-backend-file")
                || v.contains("filter-dump")
                || v.contains("tls-creds"))
        {
            return Err(format!("-object {value}: may not map or write host files"));
        }
        if matches!(name, "global" | "set" | "machine" | "M")
            && (v.contains("file=") || v.contains("path=") || v.contains("memory-backend"))
        {
            return Err(format!("{a} {value}: may not reference host paths"));
        }
    }
    Ok(())
}

/// True for endpoint specs that cannot be reached from another machine.
fn endpoint_is_local(v: &str) -> bool {
    // tcp:HOST:PORT / telnet:HOST:PORT / udp:... / websocket ; an empty host means "all interfaces".
    for proto in ["tcp:", "telnet:", "websocket:", "udp:"] {
        if let Some(rest) = v
            .strip_prefix(proto)
            .or_else(|| v.split_once(&format!(",{proto}")).map(|x| x.1))
        {
            let host = rest.rsplit_once(':').map(|x| x.0).unwrap_or("");
            let host = host.trim_start_matches('[').trim_end_matches(']');
            return matches!(host, "127.0.0.1" | "localhost" | "::1");
        }
    }
    if v.contains("socket") && v.contains("host=") {
        return v.contains("host=127.0.0.1")
            || v.contains("host=localhost")
            || v.contains("host=::1");
    }
    !(v.starts_with("udp")
        || v.contains("dev=")
        || v.starts_with("/dev/")
        || v.starts_with("file:")
        || v.contains("path=/dev"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const OK: &str = "[vm]\nkernel='k'\ninitrd='i'\nmemory_mib=128\n";

    #[test]
    fn parses_defaults() {
        let c = RuntimeConfig::from_toml(OK).unwrap();
        assert_eq!(
            (c.vm.memory_mib, c.vm.vcpus, c.vm.accel),
            (128, 1, Accel::Auto)
        );
        assert!(!c.devices.network && !c.devices.graphics);
    }
    #[test]
    fn rejects_bad_values() {
        assert!(matches!(
            RuntimeConfig::from_toml("[vm]\nkernel='k'\ninitrd='i'\nmemory_mib=1\n"),
            Err(ConfigError::Resource(_))
        ));
        assert!(matches!(
            RuntimeConfig::from_toml("[vm]\nkernel='k'\ninitrd='i'\nvcpus=0\n"),
            Err(ConfigError::Resource(_))
        ));
        assert!(RuntimeConfig::from_toml("[vm]\nkernel='k'\ninitrd='i'\nbogus=1\n").is_err());
        assert!(RuntimeConfig::from_toml("[vm]\ninitrd='i'\n").is_err());
        assert!(RuntimeConfig::from_toml("[vm]\nname='a b'\nkernel='k'\ninitrd='i'\n").is_err());
        assert!(RuntimeConfig::from_toml("[vm]\nkernel='k'\ninitrd='i'\naccel='tcg'\n").is_err());
        assert!(
            RuntimeConfig::from_toml("[vm]\nkernel='k'\ninitrd='i'\ncmdline_extra=\"a\\nb\"\n")
                .is_err()
        );
        assert!(
            RuntimeConfig::from_toml("[vm]\nkernel='k'\ninitrd='i'\nqemu_extra_args=['-virtfs']\n")
                .is_err()
        );
        for bad in [
            &["--drive", "file=/etc/passwd"][..],
            &["-drive=file=/dev/sda"],
            &["-blockdev", "driver=file,filename=/x"],
            &["-device", "virtio-9p-pci,fsdev=f,mount_tag=h"],
            &["-object", "memory-backend-file,id=m,mem-path=/tmp/x"],
            &["-netdev", "user,id=n"],
            &["-gdb", "tcp::1234"],
            &["-qmp", "tcp:0.0.0.0:4444,server"],
            &["-monitor", "telnet::5555,server"],
            &["-vnc", ":0"],
            &["-chardev", "socket,id=c,host=0.0.0.0,port=9,server=on"],
            &["-serial", "/dev/ttyS0"],
            &["-qmp"],
        ] {
            let v: Vec<String> = bad.iter().map(|s| s.to_string()).collect();
            assert!(check_extra_args(&v).is_err(), "{bad:?} must be refused");
        }
        for good in [
            &["-d", "guest_errors"][..],
            &["-qmp", "unix:/tmp/aizo-q.sock,server,nowait"],
            &["-gdb", "tcp:127.0.0.1:1234"],
            &["-chardev", "socket,id=c,host=127.0.0.1,port=9,server=on"],
            &["-device", "virtio-rng-pci"],
            &["-trace", "virtio_*"],
        ] {
            let v: Vec<String> = good.iter().map(|s| s.to_string()).collect();
            assert!(check_extra_args(&v).is_ok(), "{good:?} must be allowed");
        }
        assert!(RuntimeConfig::from_toml("workspace='/'\n[vm]\nkernel='k'\ninitrd='i'\n").is_err());
        assert!(
            RuntimeConfig::from_toml("workspace='a/../b'\n[vm]\nkernel='k'\ninitrd='i'\n").is_err()
        );
    }
    #[test]
    fn tcg_with_opt_in_ok() {
        assert!(
            RuntimeConfig::from_toml(
                "[vm]\nkernel='k'\ninitrd='i'\naccel='tcg'\nallow_emulation=true\n"
            )
            .is_ok()
        );
    }
    #[test]
    fn missing_files_reported() {
        let c = RuntimeConfig::from_toml("[vm]\nkernel='/nonexistent/k'\ninitrd='i'\n").unwrap();
        assert!(matches!(
            c.check_files(),
            Err(ConfigError::MissingFile("kernel image", _))
        ));
    }
}
