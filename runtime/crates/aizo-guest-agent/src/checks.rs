//! Boot-time readiness checks. `Ready.ready` is true only if every check passed; the AIZO_READY
//! console marker is printed only in that case.
use crate::sys;
use aizo_protocol::{Check, Ready, AGENT_PORT_NAME};
use std::fs;
use std::io::Read;

pub fn find_port() -> Option<String> {
    for e in fs::read_dir("/sys/class/virtio-ports").ok()?.flatten() {
        let name = fs::read_to_string(e.path().join("name")).unwrap_or_default();
        if name.trim() == AGENT_PORT_NAME {
            return Some(format!("/dev/{}", e.file_name().to_string_lossy()));
        }
    }
    None
}

fn mounted(mounts: &str, fstype: &str, target: &str) -> bool {
    mounts.lines().any(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        f.len() > 2 && f[1] == target && f[2] == fstype
    })
}

pub fn run() -> Vec<Check> {
    let mut c = Vec::new();
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    c.push(Check::new(
        "proc",
        !mounts.is_empty(),
        "/proc/mounts readable",
    ));
    c.push(Check::new(
        "sysfs",
        mounted(&mounts, "sysfs", "/sys"),
        "sysfs on /sys",
    ));
    c.push(Check::new(
        "devtmpfs",
        mounted(&mounts, "devtmpfs", "/dev"),
        "devtmpfs on /dev",
    ));
    c.push(Check::new(
        "tmpfs_tmp",
        mounted(&mounts, "tmpfs", "/tmp"),
        "bounded tmpfs on /tmp",
    ));
    let ctl = fs::read_to_string("/sys/fs/cgroup/cgroup.controllers").unwrap_or_default();
    let need = ["cpu", "memory", "pids"];
    let have = need.iter().all(|n| ctl.split_whitespace().any(|x| x == *n));
    c.push(Check::new(
        "cgroup2",
        mounted(&mounts, "cgroup2", "/sys/fs/cgroup") && have,
        format!("controllers: {}", ctl.trim()),
    ));
    let ns = ["mnt", "pid", "net", "user", "uts", "ipc"]
        .iter()
        .filter(|n| fs::metadata(format!("/proc/self/ns/{n}")).is_err())
        .count();
    c.push(Check::new("namespaces", ns == 0, format!("{ns} missing")));
    c.push(Check::new(
        "seccomp",
        sys::seccomp_available(),
        "PR_GET_SECCOMP",
    ));
    let fsl = fs::read_to_string("/proc/filesystems").unwrap_or_default();
    let want = ["tmpfs", "overlay", "ext4", "proc", "sysfs"];
    let miss: Vec<&str> = want
        .iter()
        .copied()
        .filter(|w| !fsl.lines().any(|l| l.split_whitespace().last() == Some(*w)))
        .collect();
    c.push(Check::new(
        "filesystems",
        miss.is_empty(),
        format!("missing: {}", miss.join(",")),
    ));
    let mut b = [0u8; 16];
    let rnd = fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_ok()
        && b.iter().any(|x| *x != 0);
    c.push(Check::new("urandom", rnd, "16 bytes from /dev/urandom"));
    let port = find_port();
    c.push(Check::new(
        "agent_port",
        port.is_some(),
        port.unwrap_or_else(|| "virtio port not found".into()),
    ));
    c
}

pub fn pid1_name() -> String {
    fs::read_to_string("/proc/1/comm")
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub fn uptime_ms() -> u64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| aizo_telemetry::parse_uptime_ms(&s))
        .unwrap_or(0)
}

pub fn ready_report() -> Ready {
    let checks = run();
    Ready {
        agent_version: env!("CARGO_PKG_VERSION").into(),
        kernel_release: sys::uname_release(),
        pid1: pid1_name(),
        uptime_ms: uptime_ms(),
        ready: checks.iter().all(|c| c.ok),
        checks,
    }
}
