//! Pure construction of the QEMU command line (no process spawning) so it can be unit-tested.
use crate::config::{Accel, DisplayBackend, InitKind, RuntimeConfig};
use aizo_protocol::AGENT_PORT_NAME;
use std::path::{Path, PathBuf};

pub struct RunDir {
    pub root: PathBuf,
}
impl RunDir {
    pub fn agent_sock(&self) -> PathBuf {
        self.root.join("agent.sock")
    }
    pub fn qmp_sock(&self) -> PathBuf {
        self.root.join("qmp.sock")
    }
    pub fn serial_log(&self) -> PathBuf {
        self.root.join("serial.log")
    }
}

/// Kernel command line for the guest.
pub fn cmdline(cfg: &RuntimeConfig) -> String {
    let init = match cfg.vm.init {
        InitKind::Busybox => "/sbin/init",
        InitKind::Aizo => "/sbin/aizo-init",
    };
    let mut s = format!("console=ttyS0 panic=-1 loglevel=4 rdinit={init}");
    if !cfg.vm.cmdline_extra.is_empty() {
        s.push(' ');
        s.push_str(&cfg.vm.cmdline_extra);
    }
    s
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Full argument vector (excluding the binary). `accel` must already be resolved (never Auto).
pub fn args(cfg: &RuntimeConfig, accel: Accel, run: &RunDir) -> Vec<String> {
    assert!(
        accel != Accel::Auto,
        "accelerator must be resolved before building arguments"
    );
    let cpu = if matches!(accel, Accel::Kvm | Accel::Hvf) {
        "host"
    } else {
        "qemu64"
    };
    let mut a: Vec<String> = Vec::new();
    a.push("-name".to_string());
    a.push(format!("aizo-{}", cfg.vm.name));
    a.push("-nodefaults".to_string());
    a.push("-no-user-config".to_string());
    a.push("-no-reboot".to_string());
    if let Some(dir) = &cfg.vm.firmware_dir {
        a.push("-L".to_string());
        a.push(path_str(dir));
    }
    a.push("-display".to_string());
    a.push(
        match cfg.display.backend {
            DisplayBackend::None => "none",
            DisplayBackend::Cocoa => "cocoa",
        }
        .to_string(),
    );
    a.push("-machine".to_string());
    a.push(format!("pc,accel={}", accel.qemu_name()));
    a.push("-cpu".to_string());
    a.push(cpu.to_string());
    a.push("-smp".to_string());
    a.push(cfg.vm.vcpus.to_string());
    a.push("-m".to_string());
    a.push(format!("{}M", cfg.vm.memory_mib));
    a.extend([
        "-kernel".into(),
        path_str(&cfg.vm.kernel),
        "-initrd".into(),
        path_str(&cfg.vm.initrd),
        "-append".into(),
        cmdline(cfg),
    ]);
    a.extend([
        "-serial".into(),
        format!("file:{}", path_str(&run.serial_log())),
    ]);
    a.extend([
        "-qmp".into(),
        format!("unix:{},server=on,wait=off", path_str(&run.qmp_sock())),
    ]);
    // Host<->guest control channel: virtio-serial port, backed by a unix socket in the 0700 run dir.
    a.extend(["-device".into(), "virtio-serial-pci,id=vser0".into()]);
    a.extend([
        "-chardev".into(),
        format!(
            "socket,id=agent,path={},server=on,wait=off",
            path_str(&run.agent_sock())
        ),
    ]);
    a.extend([
        "-device".into(),
        format!("virtserialport,chardev=agent,name={AGENT_PORT_NAME}"),
    ]);
    a.extend([
        "-device".into(),
        "virtio-rng-pci".into(),
        "-device".into(),
        "virtio-balloon-pci".into(),
    ]);
    if cfg.devices.graphics {
        let gpu = match (cfg.display.width, cfg.display.height) {
            (Some(w), Some(h)) => format!("virtio-gpu-pci,xres={w},yres={h}"),
            _ => "virtio-gpu-pci".to_string(),
        };
        a.extend(["-device".into(), gpu]);
        if cfg.display.input {
            a.extend([
                "-device".into(),
                "virtio-keyboard-pci".into(),
                "-device".into(),
                "virtio-tablet-pci".into(),
            ]);
        }
    }
    if cfg.devices.network {
        a.extend([
            "-netdev".into(),
            "user,id=n0,restrict=on".into(),
            "-device".into(),
            "virtio-net-pci,netdev=n0".into(),
        ]);
    } else {
        a.extend(["-nic".into(), "none".into()]);
    }
    a.extend(cfg.vm.qemu_extra_args.iter().cloned());
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg(extra: &str) -> RuntimeConfig {
        RuntimeConfig::from_toml(&format!(
            "[vm]\nkernel='k'\ninitrd='i'\nmemory_mib=128\n{extra}"
        ))
        .unwrap()
    }
    fn run() -> RunDir {
        RunDir {
            root: "/w/r".into(),
        }
    }
    #[test]
    fn default_has_no_network_and_no_gpu() {
        let a = args(&cfg(""), Accel::Tcg, &run());
        let j = a.join(" ");
        assert!(j.contains("-nic none") && !j.contains("virtio-net") && !j.contains("virtio-gpu"));
        assert!(j.contains("-m 128M") && j.contains("pc,accel=tcg") && j.contains("-cpu qemu64"));
        assert!(j.contains("name=org.aizo.agent.0"));
    }
    #[test]
    fn hardware_uses_host_cpu() {
        assert!(
            args(&cfg(""), Accel::Kvm, &run())
                .join(" ")
                .contains("-cpu host")
        );
    }
    #[test]
    fn init_selection_and_gfx() {
        let c = cfg("init='aizo'\ncmdline_extra='quiet'\n[devices]\ngraphics=true\nnetwork=true\n");
        assert!(cmdline(&c).contains("rdinit=/sbin/aizo-init") && cmdline(&c).ends_with("quiet"));
        let j = args(&c, Accel::Kvm, &run()).join(" ");
        assert!(j.contains("virtio-gpu-pci") && j.contains("restrict=on"));
    }
    #[test]
    fn desktop_display_and_input() {
        let c = cfg(
            "firmware_dir='/b/fw'\n[devices]\ngraphics=true\n[display]\nbackend='cocoa'\nwidth=1280\nheight=800\ninput=true\n",
        );
        let j = args(&c, Accel::Hvf, &run()).join(" ");
        assert!(j.contains("-L /b/fw") && j.contains("-display cocoa"));
        assert!(j.contains("virtio-gpu-pci,xres=1280,yres=800"));
        assert!(j.contains("virtio-keyboard-pci") && j.contains("virtio-tablet-pci"));
        assert!(!j.contains("-display none"));
    }
    #[test]
    fn display_validation() {
        let bad = |x: &str| {
            RuntimeConfig::from_toml(&format!("[vm]\nkernel='k'\ninitrd='i'\n{x}")).is_err()
        };
        assert!(bad("[display]\nbackend='cocoa'\n"));
        assert!(bad("[devices]\ngraphics=true\n[display]\nwidth=800\n"));
        assert!(bad(
            "[devices]\ngraphics=true\n[display]\nwidth=10\nheight=10\n"
        ));
        assert!(bad("[display]\ninput=true\n"));
    }
    #[test]
    #[should_panic]
    fn auto_must_be_resolved() {
        args(&cfg(""), Accel::Auto, &run());
    }
}
