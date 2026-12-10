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
        if let Some(bad) = self.vm.qemu_extra_args.iter().find(|a| {
            matches!(
                a.as_str(),
                "-drive"
                    | "-fsdev"
                    | "-virtfs"
                    | "-hda"
                    | "-hdb"
                    | "-cdrom"
                    | "-usb"
                    | "-usbdevice"
            )
        }) {
            return Err(ConfigError::Invalid(format!(
                "qemu_extra_args may not expose host storage/devices: {bad}"
            )));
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
