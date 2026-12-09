//! AiZO Init: experimental Rust PID 1.
//! Responsibilities: mount essential filesystems, supervise the guest agent (restart with backoff),
//! reap every orphan, handle shutdown signals (BusyBox-compatible: USR2=poweroff, USR1=halt,
//! TERM=reboot, INT=reboot), and power off gracefully (TERM -> grace -> KILL -> sync -> reboot(2)).
mod policy;
mod sys;

use policy::{Decision, RestartPolicy};
use std::time::{Duration, Instant};

const AGENT: &str = "/sbin/aizo-guest-agent";
const GRACE: Duration = Duration::from_secs(2);

fn log(msg: &str) {
    println!("aizo-init: {msg}");
}

fn mount_all() {
    let nodev = libc::MS_NOSUID | libc::MS_NODEV;
    let list: [(&str, &str, &str, u64, &str); 6] = [
        ("proc", "/proc", "proc", nodev | libc::MS_NOEXEC, ""),
        ("sysfs", "/sys", "sysfs", nodev | libc::MS_NOEXEC, ""),
        ("devtmpfs", "/dev", "devtmpfs", libc::MS_NOSUID, "mode=0755"),
        ("tmpfs", "/tmp", "tmpfs", nodev, "mode=1777,size=16m"),
        ("tmpfs", "/run", "tmpfs", nodev, "mode=0755,size=4m"),
        (
            "none",
            "/sys/fs/cgroup",
            "cgroup2",
            nodev | libc::MS_NOEXEC,
            "",
        ),
    ];
    for (src, tgt, fs, fl, data) in list {
        if let Err(e) = sys::mount(src, tgt, fs, fl, data) {
            // EBUSY: already mounted (e.g. devtmpfs auto-mounted by the kernel) is fine.
            if e.raw_os_error() != Some(libc::EBUSY) {
                log(&format!("mount {tgt} ({fs}) failed: {e}"));
            }
        }
    }
}

struct Service {
    path: &'static str,
    pid: Option<i32>,
    policy: RestartPolicy,
    restart_at: Option<Instant>,
    failed: bool,
}

impl Service {
    fn start(&mut self) {
        match std::process::Command::new(self.path).spawn() {
            // std's Child is dropped without waiting; PID 1 reaps via waitpid(-1) instead.
            Ok(c) => self.pid = Some(c.id() as i32),
            Err(e) => {
                log(&format!("cannot start {}: {e}", self.path));
                self.on_exit(Instant::now());
            }
        }
    }
    fn on_exit(&mut self, now: Instant) {
        self.pid = None;
        match self.policy.on_exit(now) {
            Decision::RestartAfter(d) => self.restart_at = Some(now + d),
            Decision::GiveUp => {
                self.failed = true;
                log(&format!(
                    "{} failed too often; giving up (system stays up, degraded)",
                    self.path
                ));
            }
        }
    }
}

fn shutdown(action: i32, name: &str) -> ! {
    log(&format!("{name}: terminating all processes"));
    let _ = sys::kill_all(libc::SIGTERM);
    let t = Instant::now();
    // Reap until no children remain or the grace period ends.
    while sys::has_children() && t.elapsed() < GRACE {
        sys::reap_all();
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = sys::kill_all(libc::SIGKILL);
    sys::reap_all();
    sys::sync();
    log("syncing done; powering off");
    sys::reboot(action);
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

fn main() {
    if sys::getpid() != 1 {
        eprintln!("aizo-init must run as PID 1");
        std::process::exit(1);
    }
    mount_all();
    log(&format!("started (pid 1), kernel {}", sys::uname_release()));
    let sigs = [
        libc::SIGCHLD,
        libc::SIGTERM,
        libc::SIGINT,
        libc::SIGUSR1,
        libc::SIGUSR2,
        libc::SIGPWR,
    ];
    let sfd = sys::signal_fd(&sigs).unwrap_or_else(|e| {
        log(&format!("fatal: signalfd: {e}"));
        sys::reboot(libc::LINUX_REBOOT_CMD_HALT);
        std::process::exit(1)
    });
    let mut agent = Service {
        path: AGENT,
        pid: None,
        policy: RestartPolicy::new(5, Duration::from_secs(30)),
        restart_at: None,
        failed: false,
    };
    agent.start();
    loop {
        let timeout = match agent.restart_at {
            Some(t) => t
                .saturating_duration_since(Instant::now())
                .as_millis()
                .min(1000) as i32,
            None => -1,
        };
        match sys::next_signal(sfd, timeout) {
            Some(libc::SIGCHLD) => {
                for (pid, status) in sys::reap_each() {
                    if Some(pid) == agent.pid {
                        log(&format!("agent (pid {pid}) exited, status {status:#x}"));
                        agent.on_exit(Instant::now());
                    }
                }
            }
            Some(libc::SIGUSR2) | Some(libc::SIGPWR) => {
                shutdown(libc::LINUX_REBOOT_CMD_POWER_OFF, "poweroff")
            }
            Some(libc::SIGUSR1) => shutdown(libc::LINUX_REBOOT_CMD_HALT, "halt"),
            Some(libc::SIGTERM) | Some(libc::SIGINT) => {
                shutdown(libc::LINUX_REBOOT_CMD_RESTART, "reboot")
            }
            _ => {}
        }
        if let Some(t) = agent.restart_at {
            if Instant::now() >= t && !agent.failed {
                agent.restart_at = None;
                log("restarting agent");
                agent.start();
            }
        }
    }
}
