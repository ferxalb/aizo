//! Configuration of the bundled desktop guest, VM start-up and supervision. All orchestration is
//! delegated to `aizo-runtime` (config validation, accelerator resolution, readiness, shutdown).
use crate::bundle::{Bundle, StateDirs};
use crate::{manifest::Manifest, sys};
use aizo_runtime::config::RuntimeConfig;
use aizo_runtime::host::{self, HostInfo};
use aizo_runtime::vm::{Vm, VmError};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// Guest window size (virtio-gpu scanout). Matches `scripts/desktop.sh`.
pub const XRES: u32 = 1280;
pub const YRES: u32 = 800;
const SERVICES: &str = "aizo.services=/sbin/aizo-pulse,/sbin/aizo-shell";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Hardware accelerated (HVF on macOS). Fails rather than degrading.
    Accelerated,
    /// Explicit software emulation: slow, identified in window title, logs and smoke reports.
    CompatTcg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presenter {
    Cocoa,
    /// No window; the scanout is read back over QMP (smoke tests, CI).
    Headless,
}

fn q(p: &Path) -> String {
    // JSON string syntax is a valid TOML basic string for every path we produce.
    serde_json::to_string(&p.to_string_lossy()).expect("string serialization cannot fail")
}

/// Pure: builds the TOML profile for the bundled guest. Validated by `RuntimeConfig::from_toml`.
pub fn profile_toml(
    b: &Bundle,
    d: &StateDirs,
    mode: Mode,
    presenter: Presenter,
    logical_cpus: usize,
) -> String {
    let (name, accel, emu, boot) = match (mode, cfg!(target_os = "macos")) {
        (Mode::CompatTcg, _) => ("desktop-tcg-compat", "tcg", true, 300),
        (Mode::Accelerated, true) => ("desktop-hvf", "hvf", false, 90),
        (Mode::Accelerated, false) => ("desktop-kvm", "kvm", false, 90),
    };
    let backend = match presenter {
        Presenter::Cocoa => "cocoa",
        Presenter::Headless => "none",
    };
    let vcpus = if mode == Mode::CompatTcg {
        1
    } else {
        logical_cpus.clamp(1, 2)
    };
    format!(
        r#"workspace = {ws}
[vm]
name = "{name}"
memory_mib = 512
vcpus = {vcpus}
accel = "{accel}"
allow_emulation = {emu}
kernel = {k}
initrd = {i}
init = "aizo"
cmdline_extra = "{SERVICES}"
qemu = {qemu}
firmware_dir = {fw}
[devices]
graphics = true
network = false
[display]
backend = "{backend}"
width = {XRES}
height = {YRES}
input = true
[timeouts]
boot_secs = {boot}
shutdown_secs = 15
"#,
        ws = q(&d.runs),
        k = q(&b.kernel()),
        i = q(&b.initrd()),
        qemu = q(&b.qemu()),
        fw = q(&b.firmware_dir()),
    )
}

pub fn build_config(
    b: &Bundle,
    d: &StateDirs,
    mode: Mode,
    presenter: Presenter,
) -> Result<RuntimeConfig, String> {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    RuntimeConfig::from_toml(&profile_toml(b, d, mode, presenter, cpus)).map_err(|e| e.to_string())
}

/// Verify bundle integrity; `Err` carries a user-presentable explanation.
pub fn verify_bundle(b: &Bundle) -> Result<Manifest, String> {
    let m = Manifest::load(&b.contents)?;
    let problems = m.verify(&b.contents);
    if problems.is_empty() {
        return Ok(m);
    }
    let mut s = format!(
        "{} integrity problem(s) in the application bundle:\n",
        problems.len()
    );
    for p in problems.iter().take(6) {
        s.push_str(&format!("  • {p}\n"));
    }
    s.push_str("\nThe app may be damaged or modified. Download AiZO again.");
    Err(s)
}

pub fn detect_host(b: &Bundle) -> HostInfo {
    host::detect(&b.qemu().to_string_lossy())
}

/// Watchdog that kills QEMU if this process dies without cleaning up (SIGKILL, crash, power loss of the UI session).
/// It holds the read end of a pipe whose write end we keep; EOF means the supervisor is gone.
pub fn spawn_reaper(qemu_pid: u32) -> Option<Child> {
    let exe = std::env::current_exe().ok()?;
    Command::new(exe)
        .args(["--reaper", &qemu_pid.to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

pub fn reaper_main(pid: u32) -> std::process::ExitCode {
    use std::io::Read;
    sys::ignore_term_signals();
    std::thread::spawn(move || {
        while sys::pid_alive(pid) {
            std::thread::sleep(Duration::from_millis(250));
        }
        std::process::exit(0); // target ended normally: nothing to reap
    });
    let mut sink = [0u8; 64];
    let mut stdin = std::io::stdin();
    while matches!(stdin.read(&mut sink), Ok(n) if n > 0) {}
    // Supervisor is gone. Only act on a QEMU of ours (guards against pid reuse).
    let comm = Command::new("ps")
        .args(["-o", "comm=", "-p", &pid.to_string()])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    if comm.contains("qemu-system") {
        sys::signal_pid(pid, libc::SIGTERM);
        for _ in 0..50 {
            if !sys::pid_alive(pid) {
                return std::process::ExitCode::SUCCESS;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        sys::signal_pid(pid, libc::SIGKILL);
    }
    std::process::ExitCode::SUCCESS
}

/// Remove run directories whose owning supervisor (pid is embedded in the name) is gone.
pub fn sweep_stale_runs(runs: &Path) {
    let Ok(rd) = std::fs::read_dir(runs) else {
        return;
    };
    for e in rd.flatten() {
        // name = <vm-name>-<pid>-<nanos>
        let n = e.file_name().to_string_lossy().into_owned();
        let pid = n.rsplit('-').nth(1).and_then(|p| p.parse::<u32>().ok());
        if pid.is_some_and(|p| !sys::pid_alive(p)) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// A started, ready guest together with its watchdog.
pub struct Session {
    pub vm: Vm,
    pub boot: Duration,
    reaper: Option<Child>,
}

impl Session {
    pub fn start(cfg: &RuntimeConfig, host: &HostInfo) -> Result<Self, VmError> {
        let mut vm = Vm::start(cfg, host)?;
        let reaper = spawn_reaper(vm.pid());
        let (_, boot) = vm.wait_ready()?;
        Ok(Self { vm, boot, reaper })
    }

    /// Stop the guest and the watchdog; returns true when no process of ours is left behind.
    pub fn finish(mut self) -> bool {
        let pid = self.vm.pid();
        self.vm.kill(); // no-op when already exited; reaps the child
        let mut clean = !sys::pid_alive(pid);
        if let Some(mut r) = self.reaper.take() {
            drop(r.stdin.take()); // EOF -> reaper exits
            let t = std::time::Instant::now();
            while t.elapsed() < Duration::from_secs(5) {
                if matches!(r.try_wait(), Ok(Some(_))) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            if matches!(r.try_wait(), Ok(None)) {
                let _ = r.kill();
                let _ = r.wait();
                clean = false;
            }
        }
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture() -> (Bundle, StateDirs) {
        let b = Bundle::at(PathBuf::from("/Applications/AiZO.app/Contents"));
        let d = StateDirs::resolve(Some("/Users/u"), Some("/Users/u/s")).unwrap();
        (b, d)
    }

    #[test]
    fn accelerated_profile_is_valid_and_never_tcg() {
        let (b, d) = fixture();
        let c = RuntimeConfig::from_toml(&profile_toml(
            &b,
            &d,
            Mode::Accelerated,
            Presenter::Cocoa,
            8,
        ))
        .unwrap();
        assert!(!c.vm.allow_emulation);
        assert_ne!(c.vm.accel, aizo_runtime::Accel::Tcg);
        assert_eq!(c.vm.vcpus, 2);
        assert!(c.devices.graphics && !c.devices.network);
        assert!(c.display.input);
        assert!(c.vm.qemu.contains("AiZO Display.app"));
    }

    #[test]
    fn compat_profile_is_explicit_and_labelled() {
        let (b, d) = fixture();
        let c = RuntimeConfig::from_toml(&profile_toml(
            &b,
            &d,
            Mode::CompatTcg,
            Presenter::Headless,
            8,
        ))
        .unwrap();
        assert_eq!(c.vm.accel, aizo_runtime::Accel::Tcg);
        assert!(c.vm.allow_emulation && c.vm.name.contains("tcg-compat"));
        assert_eq!(c.vm.vcpus, 1);
    }

    #[test]
    fn state_paths_with_quotes_survive_toml() {
        let b = Bundle::at(PathBuf::from("/Volumes/it's \"odd\"/AiZO.app/Contents"));
        let d = StateDirs::resolve(Some("/Users/u"), Some("/Users/u/s")).unwrap();
        let c = RuntimeConfig::from_toml(&profile_toml(
            &b,
            &d,
            Mode::Accelerated,
            Presenter::Cocoa,
            1,
        ))
        .unwrap();
        assert!(c.vm.kernel.to_string_lossy().contains("it's \"odd\""));
    }

    #[test]
    fn sweep_removes_only_dead_owners() {
        let root = std::env::temp_dir().join(format!("aizo-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let live = root.join(format!("desktop-hvf-{}-1", std::process::id()));
        let dead = root.join("desktop-hvf-2147483646-1");
        std::fs::create_dir_all(&live).unwrap();
        std::fs::create_dir_all(&dead).unwrap();
        sweep_stale_runs(&root);
        assert!(live.exists() && !dead.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
