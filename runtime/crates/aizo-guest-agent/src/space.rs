//! AiZO Space lifecycle self-test (guest side). A "Space" here is a container-grade sandbox:
//! cgroup v2 limits + mount/PID/UTS/IPC/net namespaces + a size-bounded tmpfs workspace.
//! This is NOT VM-level isolation: all Spaces share the guest kernel. See docs/architecture.
//!
//! Lifecycle verified: create -> write -> limit -> terminate -> verify state removed -> verify
//! explicitly exported file survived. Plus a controlled OOM test and a pids-limit test.
use crate::sys::{self, Fork};
use aizo_protocol::{Check, TestReport};
use aizo_resource::SpaceLimits;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

const CG: &str = "/sys/fs/cgroup";
const ROOT: &str = "/run/aizo/spaces";
const PERSIST: &str = "/persist";

fn ck(v: &mut Vec<Check>, name: &str, ok: bool, detail: impl Into<String>) {
    v.push(Check::new(name, ok, detail));
}

struct Cg(String);
impl Cg {
    fn create(name: &str, l: &SpaceLimits) -> std::io::Result<Cg> {
        let _ = fs::write(format!("{CG}/cgroup.subtree_control"), "+cpu +memory +pids");
        let base = format!("{CG}/aizo");
        let _ = fs::create_dir(&base);
        let _ = fs::write(
            format!("{base}/cgroup.subtree_control"),
            "+cpu +memory +pids",
        );
        let p = format!("{base}/{name}");
        fs::create_dir(&p)?;
        fs::write(format!("{p}/memory.max"), l.memory_max_bytes.to_string())?;
        fs::write(format!("{p}/pids.max"), l.pids_max.to_string())?;
        fs::write(format!("{p}/cpu.max"), l.cpu_max())?;
        Ok(Cg(p))
    }
    fn read(&self, f: &str) -> String {
        fs::read_to_string(format!("{}/{f}", self.0))
            .unwrap_or_default()
            .trim()
            .to_string()
    }
    fn join_self(&self) -> std::io::Result<()> {
        fs::write(format!("{}/cgroup.procs", self.0), "0")
    }
    fn kill_all(&self) {
        let _ = fs::write(format!("{}/cgroup.kill", self.0), "1");
    }
    fn wait_empty(&self, max: Duration) -> bool {
        let t = Instant::now();
        while t.elapsed() < max {
            if self
                .read("cgroup.events")
                .lines()
                .any(|l| l == "populated 0")
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }
    fn remove(&self) -> bool {
        for _ in 0..500 {
            if fs::remove_dir(&self.0).is_ok() || !std::path::Path::new(&self.0).exists() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }
}

fn say(w: &mut fs::File, ok: bool, name: &str, detail: &str) {
    let d: String = detail
        .chars()
        .map(|c| if c == '|' || c == '\n' { ' ' } else { c })
        .collect();
    let _ = writeln!(w, "{}|{name}|{d}", if ok { "ok" } else { "fail" });
}

/// Runs as PID 1 of the new PID namespace. Never returns.
fn workload(l: &SpaceLimits, id: &str, ws: &str, mut w: fs::File) -> ! {
    say(
        &mut w,
        sys::getpid() == 1,
        "space_pidns_init",
        &format!("getpid()={}", sys::getpid()),
    );
    let _ = sys::sethostname("aizo-space");
    let m = sys::mount(
        "tmpfs",
        ws,
        "tmpfs",
        libc::MS_NOSUID | libc::MS_NODEV | libc::MS_NOEXEC,
        &format!("size={},mode=0700", l.tmpfs_bytes),
    );
    say(&mut w, m.is_ok(), "space_tmpfs_mounted", &format!("{m:?}"));
    let wrote = fs::write(format!("{ws}/hello.txt"), "ephemeral").is_ok();
    say(
        &mut w,
        wrote,
        "space_write_file",
        "hello.txt on bounded tmpfs",
    );
    let big = vec![0u8; l.tmpfs_bytes as usize + (1 << 20)];
    let e = fs::write(format!("{ws}/fill.bin"), &big);
    let enospc = matches!(&e, Err(x) if x.raw_os_error() == Some(libc::ENOSPC));
    say(
        &mut w,
        enospc,
        "space_tmpfs_bounded",
        &format!(
            "writing {} B into {} B tmpfs -> {:?}",
            big.len(),
            l.tmpfs_bytes,
            e.as_ref().err().map(|x| x.to_string())
        ),
    );
    let exp = fs::write(format!("{PERSIST}/{id}/export.txt"), "kept").is_ok();
    say(
        &mut w,
        exp,
        "space_explicit_export",
        "copied one file to /persist",
    );
    // pids limit: fork until the cgroup refuses.
    let mut kids = Vec::new();
    let mut last_err = 0;
    for _ in 0..(l.pids_max as usize * 2) {
        match sys::fork() {
            Ok(Fork::Child) => sys::pause_forever(),
            Ok(Fork::Parent(p)) => kids.push(p),
            Err(e) => {
                last_err = e.raw_os_error().unwrap_or(0);
                break;
            }
        }
    }
    let spawned = kids.len();
    for k in kids {
        let _ = sys::kill(k, libc::SIGKILL);
        let _ = sys::waitpid(k);
    }
    say(
        &mut w,
        last_err == libc::EAGAIN && spawned < l.pids_max as usize,
        "space_pids_limit",
        &format!(
            "spawned {spawned} children before fork() failed with errno {last_err} (pids.max={})",
            l.pids_max
        ),
    );
    say(&mut w, true, "READY", "");
    drop(w);
    sys::pause_forever()
}

fn mountinfo_has(path: &str) -> bool {
    fs::read_to_string("/proc/self/mountinfo")
        .unwrap_or_default()
        .lines()
        .any(|l| l.split_whitespace().nth(4) == Some(path))
}

pub fn run(l: SpaceLimits) -> TestReport {
    let mut c = Vec::new();
    let mut t = Vec::new();
    if let Err(e) = l.validate() {
        ck(&mut c, "limits_valid", false, e.to_string());
        return TestReport::from_checks("space", c, t);
    }
    let id = format!(
        "{}",
        std::process::id() ^ (Instant::now().elapsed().subsec_nanos())
    );
    let (spath, ws, pdir) = (
        format!("{ROOT}/{id}"),
        format!("{ROOT}/{id}/ws"),
        format!("{PERSIST}/{id}"),
    );
    let host_name = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let t0 = Instant::now();
    let setup = (|| -> std::io::Result<Cg> {
        fs::create_dir_all(&ws)?;
        fs::create_dir_all(&pdir)?;
        Cg::create(&format!("space-{id}"), &l)
    })();
    let cg = match setup {
        Ok(cg) => cg,
        Err(e) => {
            ck(&mut c, "space_setup", false, e.to_string());
            return TestReport::from_checks("space", c, t);
        }
    };
    ck(
        &mut c,
        "space_cgroup_limits",
        cg.read("memory.max") == l.memory_max_bytes.to_string()
            && cg.read("pids.max") == l.pids_max.to_string()
            && cg.read("cpu.max") == l.cpu_max(),
        format!(
            "memory.max={} pids.max={} cpu.max={}",
            cg.read("memory.max"),
            cg.read("pids.max"),
            cg.read("cpu.max")
        ),
    );

    let (rd, wr) = match sys::pipe() {
        Ok(p) => p,
        Err(e) => {
            ck(&mut c, "space_pipe", false, e.to_string());
            return TestReport::from_checks("space", c, t);
        }
    };
    match sys::fork() {
        Ok(Fork::Child) => {
            // Intermediate process: join the cgroup, enter new namespaces, fork the namespace init, exit.
            let _ = sys::file_from_fd(rd);
            let mut w = sys::file_from_fd(wr);
            if cg.join_self().is_err() {
                say(
                    &mut w,
                    false,
                    "space_join_cgroup",
                    "cgroup.procs write failed",
                );
                sys::exit_now(1);
            }
            let flags = libc::CLONE_NEWNS
                | libc::CLONE_NEWPID
                | libc::CLONE_NEWUTS
                | libc::CLONE_NEWIPC
                | libc::CLONE_NEWNET;
            if let Err(e) = sys::unshare(flags).and_then(|_| sys::make_private("/")) {
                say(&mut w, false, "space_unshare", &e.to_string());
                sys::exit_now(1);
            }
            match sys::fork() {
                Ok(Fork::Child) => workload(&l, &id, &ws, w),
                _ => sys::exit_now(0),
            }
        }
        Ok(Fork::Parent(a)) => {
            let mut r = BufReader::new(sys::file_from_fd(rd));
            drop(sys::file_from_fd(wr)); // close our write end so EOF is observable
            let _ = sys::waitpid(a);
            let mut got_ready = false;
            loop {
                if !sys::poll_in(std::os::fd::AsRawFd::as_raw_fd(r.get_ref()), 15_000)
                    .unwrap_or(false)
                {
                    ck(
                        &mut c,
                        "space_workload_timeout",
                        false,
                        "no report within 15 s",
                    );
                    break;
                }
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                let p: Vec<&str> = line.trim_end().splitn(3, '|').collect();
                if p.len() == 3 {
                    if p[1] == "READY" {
                        got_ready = true;
                        break;
                    }
                    ck(&mut c, p[1], p[0] == "ok", p[2]);
                }
            }
            if !got_ready {
                ck(
                    &mut c,
                    "space_created",
                    false,
                    "workload did not reach READY",
                );
            } else {
                t.push(("space_create_us".into(), t0.elapsed().as_micros() as u64));
                ck(&mut c, "space_created", true, "namespaces + cgroup + tmpfs");
            }
            // While running: the host namespace must not see the Space's mount, file, or hostname.
            let leak = mountinfo_has(&ws) || fs::metadata(format!("{ws}/hello.txt")).is_ok();
            ck(
                &mut c,
                "space_host_view_isolated",
                !leak && got_ready,
                "tmpfs mount/file invisible from host mount namespace",
            );
            ck(
                &mut c,
                "space_uts_isolated",
                fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default() == host_name,
                "hostname unchanged on host",
            );
            // Terminate.
            let t1 = Instant::now();
            cg.kill_all();
            let empty = cg.wait_empty(Duration::from_secs(3));
            let _ = fs::remove_dir(&ws);
            let _ = fs::remove_dir(&spath);
            let removed = cg.remove();
            t.push(("space_destroy_us".into(), t1.elapsed().as_micros() as u64));
            ck(
                &mut c,
                "space_terminated",
                empty,
                "cgroup.kill emptied the cgroup",
            );
            ck(
                &mut c,
                "space_cgroup_removed",
                removed && !std::path::Path::new(&cg.0).exists(),
                "cgroup directory removed",
            );
            ck(
                &mut c,
                "space_state_removed",
                !std::path::Path::new(&spath).exists() && !mountinfo_has(&ws),
                "workspace dir and tmpfs mount gone",
            );
            let kept = fs::read_to_string(format!("{pdir}/export.txt"))
                .map(|s| s == "kept")
                .unwrap_or(false);
            ck(
                &mut c,
                "space_persist_survives",
                kept,
                "explicitly exported file readable after destroy",
            );
            let _ = fs::remove_dir_all(&pdir);
        }
        Err(e) => ck(&mut c, "space_fork", false, e.to_string()),
    }
    oom_test(&mut c, &l);
    TestReport::from_checks("space", c, t)
}

/// Controlled memory exhaustion: a process that exceeds memory.max must be OOM-killed inside its
/// cgroup while the agent (and the guest) survive.
fn oom_test(c: &mut Vec<Check>, l: &SpaceLimits) {
    let lim = SpaceLimits {
        memory_max_bytes: 8 << 20,
        tmpfs_bytes: 1 << 20,
        ..*l
    };
    let id = format!("oom-{}", std::process::id());
    let cg = match Cg::create(&id, &lim) {
        Ok(cg) => cg,
        Err(e) => return ck(c, "oom_setup", false, e.to_string()),
    };
    match sys::fork() {
        Ok(Fork::Child) => {
            if cg.join_self().is_err() {
                sys::exit_now(2);
            }
            sys::touch_memory(64 << 20);
            sys::exit_now(0);
        }
        Ok(Fork::Parent(p)) => {
            let st = sys::waitpid(p).unwrap_or(0);
            let sig = sys::wifsignaled(st);
            let events = cg.read("memory.events");
            let kills = events
                .lines()
                .find_map(|l| l.strip_prefix("oom_kill ")?.parse::<u64>().ok())
                .unwrap_or(0);
            ck(
                c,
                "oom_contained",
                sig == Some(libc::SIGKILL) && kills >= 1,
                format!(
                    "child killed by signal {sig:?}, memory.events oom_kill={kills}, limit {} B, tried 64 MiB",
                    lim.memory_max_bytes
                ),
            );
            let after = std::fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|m| aizo_telemetry::MemInfo::parse(&m));
            ck(
                c,
                "oom_guest_healthy",
                after.is_some_and(|m| m.available_kb > 0),
                format!(
                    "agent alive; MemAvailable={} kB after the OOM",
                    after.map(|m| m.available_kb).unwrap_or(0)
                ),
            );
            cg.kill_all();
            cg.wait_empty(Duration::from_secs(2));
            ck(c, "oom_cgroup_removed", cg.remove(), "oom cgroup removed");
        }
        Err(e) => ck(c, "oom_fork", false, e.to_string()),
    }
}
