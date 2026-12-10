//! `lkl-validate`: boot a real Linux kernel in-process (no QEMU, no HVF, no hardware virtualization), perform real
//! Linux filesystem operations on an ext4 image through the kernel's VFS + ext4 + block layer, and shut it down.
//!
//!   lkl-validate write  IMG   boot, mount ext4 IMG rw, file/dir ops, persist a marker, umount, halt
//!   lkl-validate verify IMG   boot, mount IMG, check the marker written by a previous *process*, halt
//!
//! One JSON object on stdout. Exit 0 only if every check passed; 1 on a failed check; 2 on usage error.
//! IMG must be a regular file (refused otherwise): host block devices are never attached (AGENTS.md #6).
use std::fs::OpenOptions;
use std::os::fd::AsRawFd;
use std::time::Instant;

use r003_lkl as k;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn pattern(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325u64, |h, &c| {
        (h ^ c as u64).wrapping_mul(0x100000001b3)
    })
}

use k::sys::max_rss_kib;

struct Checks {
    list: Vec<(String, bool, String)>,
}
impl Checks {
    fn add(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        self.list.push((name.into(), ok, detail.into()));
    }
    fn all_ok(&self) -> bool {
        !self.list.is_empty() && self.list.iter().all(|c| c.1)
    }
    fn json(&self) -> String {
        let v: Vec<String> = self
            .list
            .iter()
            .map(|(n, ok, d)| format!("{{\"name\":{n:?},\"ok\":{ok},\"detail\":{d:?}}}"))
            .collect();
        format!("[{}]", v.join(","))
    }
}

fn run(mode: &str, img: &str) -> Result<(Checks, Vec<(String, f64)>), String> {
    let meta = std::fs::metadata(img).map_err(|e| format!("{img}: {e}"))?;
    if !meta.file_type().is_file() {
        return Err(format!(
            "{img}: not a regular file; host devices are never attached"
        ));
    }
    let f = OpenOptions::new()
        .read(true)
        .write(mode == "write")
        .open(img)
        .map_err(|e| format!("{img}: {e}"))?;
    let mut c = Checks { list: vec![] };
    let mut m: Vec<(String, f64)> = vec![];

    let rss0 = max_rss_kib();
    let t = Instant::now();
    let disk = k::sys::disk_add_image(f.as_raw_fd())?; // must precede boot: virtio-mmio devices are probed at init
    k::sys::boot("mem=64M loglevel=3")?;
    m.push(("boot_ms".into(), ms(t)));
    m.push(("max_rss_kib_after_boot".into(), max_rss_kib() as f64));
    m.push(("max_rss_kib_before_boot".into(), rss0 as f64));
    c.add("kernel running", k::sys::is_running(), "lkl_is_running");
    let rel = k::uname_release()?;
    c.add("uname", rel.starts_with("6."), rel.clone());

    // Syscall entry cost: host thread -> LKL syscall thread switch -> sys_getpid -> back.
    let n = 20000;
    let t = Instant::now();
    let mut pid = 0;
    for _ in 0..n {
        pid = k::getpid();
    }
    m.push(("getpid_ns".into(), t.elapsed().as_nanos() as f64 / n as f64));
    c.add("getpid", pid >= 1, format!("pid={pid}"));

    let t = Instant::now();
    let opts = if mode == "write" { "" } else { "ro" };
    let mnt = k::sys::mount_dev(disk, "ext4", opts)?;
    m.push(("ext4_mount_ms".into(), ms(t)));
    c.add("ext4 mount", mnt.starts_with("/mnt/"), mnt.clone());

    let marker = format!("{mnt}/aizo-r003/marker.bin");
    if mode == "write" {
        let dir = format!("{mnt}/aizo-r003");
        let _ = k::unlink(&format!("{dir}/marker.bin"), false);
        let _ = k::unlink(&dir, true);
        k::mkdir(&dir, 0o755)?;
        // 4 MiB file: write, fsync, rename, read back through the page cache.
        let data = pattern(4 << 20, 42);
        let t = Instant::now();
        let fd = k::open(
            &format!("{dir}/tmp.bin"),
            k::O_WRONLY | k::O_CREAT | k::O_TRUNC,
            0o644,
        )?;
        let mut off = 0;
        while off < data.len() {
            off += k::write(fd, &data[off..(off + 65536).min(data.len())])?;
        }
        k::fsync(fd)?;
        k::close(fd)?;
        m.push(("ext4_write_4MiB_fsync_ms".into(), ms(t)));
        k::rename(&format!("{dir}/tmp.bin"), &marker)?;
        let t = Instant::now();
        let back = k::read_file(&marker)?;
        m.push(("ext4_read_4MiB_cached_ms".into(), ms(t)));
        c.add(
            "write/fsync/rename/readback",
            back == data,
            format!("fnv={:016x} size={}", fnv(&back), k::file_size(&marker)?),
        );
        // 300 small files: create+write, list, read, unlink (same count as R002's shell fsops, but via syscalls).
        let t = Instant::now();
        let sdir = format!("{dir}/small");
        k::mkdir(&sdir, 0o755)?;
        for i in 0..300 {
            let fd = k::open(&format!("{sdir}/f{i}"), k::O_WRONLY | k::O_CREAT, 0o644)?;
            k::write(fd, format!("{i}\n").as_bytes())?;
            k::close(fd)?;
        }
        let names = k::list_dir(&sdir)?;
        let mut sum = 0u64;
        for i in 0..300 {
            let b = k::read_file(&format!("{sdir}/f{i}"))?;
            sum += String::from_utf8_lossy(&b)
                .trim()
                .parse::<u64>()
                .unwrap_or(0);
        }
        for i in 0..300 {
            k::unlink(&format!("{sdir}/f{i}"), false)?;
        }
        k::unlink(&sdir, true)?;
        m.push(("ext4_300_small_files_ms".into(), ms(t)));
        c.add(
            "300 small files create/list/read/unlink",
            names.len() == 300 && sum == (0..300).sum::<u64>(),
            format!("listed={} sum={sum}", names.len()),
        );
        k::sync();
    } else {
        let back = k::read_file(&marker)?;
        c.add(
            "persistence across processes",
            back == pattern(4 << 20, 42),
            format!("fnv={:016x}", fnv(&back)),
        );
        let w = k::open(
            &format!("{mnt}/should-fail"),
            k::O_WRONLY | k::O_CREAT,
            0o644,
        );
        c.add(
            "read-only mount refuses writes",
            w.is_err(),
            w.err().unwrap_or_default(),
        );
    }

    let _ = k::mkdir("/proc", 0o555);
    k::mount("proc", "/proc", "proc")?;
    let before = String::from_utf8_lossy(&k::read_file("/proc/mounts")?).into_owned();
    // LKL host tasks are kernel threads (kernel_thread() sets PF_KTHREAD), so mntput() defers cleanup_mnt to
    // delayed_mntput_work: lkl_umount_dev returns *before* ext4_put_super has run. Halting right away left the
    // journal flagged needs_recovery (observed). Wait for the superblock's sysfs node to disappear.
    let sb_nodes = |d: &str| -> Vec<String> {
        k::list_dir(d)
            .unwrap_or_default()
            .into_iter()
            .filter(|n| n != "features")
            .collect()
    };
    let ext4_sysfs = "/sysfs/fs/ext4";
    let had = sb_nodes(ext4_sysfs);
    let t = Instant::now();
    k::sys::umount_dev(disk)?;
    m.push(("ext4_umount_syscall_ms".into(), ms(t)));
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while !sb_nodes(ext4_sysfs).is_empty() && Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let gone = sb_nodes(ext4_sysfs).is_empty();
    m.push(("ext4_umount_complete_ms".into(), ms(t)));
    c.add(
        "superblock released before halt",
        !had.is_empty() && gone,
        format!("sysfs ext4 nodes before={had:?} gone={gone}"),
    );
    let after = String::from_utf8_lossy(&k::read_file("/proc/mounts")?).into_owned();
    if std::env::var_os("R003_DEBUG").is_some() {
        eprintln!("mounts before umount:\n{before}mounts after:\n{after}");
    }
    c.add(
        "umount",
        before.contains(&mnt) && !after.contains(&mnt),
        "mount point gone from /proc/mounts",
    );
    m.push(("max_rss_kib_end".into(), max_rss_kib() as f64));
    let t = Instant::now();
    k::sys::halt()?;
    m.push(("halt_ms".into(), ms(t)));
    c.add(
        "controlled shutdown",
        !k::sys::is_running(),
        "lkl_sys_halt + lkl_cleanup",
    );
    Ok((c, m))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 3 || !matches!(a[1].as_str(), "write" | "verify") {
        eprintln!("usage: lkl-validate write|verify IMG");
        std::process::exit(2);
    }
    let t = Instant::now();
    match run(&a[1], &a[2]) {
        Ok((c, m)) => {
            let ok = c.all_ok();
            let mj: Vec<String> = m.iter().map(|(k, v)| format!("{k:?}:{v:.3}")).collect();
            println!(
                "{{\"tool\":\"lkl-validate\",\"mode\":{:?},\"ok\":{ok},\"os\":{:?},\"arch\":{:?},\"process_wall_ms\":{:.3},\"metrics\":{{{}}},\"checks\":{}}}",
                a[1],
                std::env::consts::OS,
                std::env::consts::ARCH,
                ms(t),
                mj.join(","),
                c.json()
            );
            std::process::exit(if ok { 0 } else { 1 });
        }
        Err(e) => {
            println!(
                "{{\"tool\":\"lkl-validate\",\"mode\":{:?},\"ok\":false,\"error\":{e:?}}}",
                a[1]
            );
            std::process::exit(1);
        }
    }
}
