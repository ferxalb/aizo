//! `lkl-run IMG PROG.elf [ARGS...]`: boot the hosted Linux kernel (LKL), mount the ext4 image IMG read-write, then
//! run the static x86-64 Linux program PROG on the R003 same-ISA engine with its file-system syscalls served by LKL.
//! An argument equal to `@MNT` is replaced by the mount point. Afterwards: unmount (waiting for the superblock to
//! be released), halt, and print one JSON line on stderr. Exit status: the guest's, or 70 on engine/kernel failure.
//! Trusted code only: the engine is not an isolation boundary.
use r003_dbt::{Engine, HostKernel};
use r003_lkl as k;
use r003_lkl::abi::LklKernel;
use std::os::fd::AsRawFd;
use std::time::Instant;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn sb_nodes() -> Vec<String> {
    k::list_dir("/sysfs/fs/ext4")
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n != "features")
        .collect()
}

fn run(img: &str, prog: &str, args: &[String]) -> Result<(i32, String), String> {
    let elf = std::fs::read(prog).map_err(|e| format!("{prog}: {e}"))?;
    let meta = std::fs::metadata(img).map_err(|e| format!("{img}: {e}"))?;
    if !meta.file_type().is_file() {
        return Err(format!(
            "{img}: not a regular file (host block devices are never attached)"
        ));
    }
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(img)
        .map_err(|e| format!("{img}: {e}"))?;
    let t_all = Instant::now();
    let disk = k::sys::disk_add_image(f.as_raw_fd())?;
    k::sys::boot("mem=64M loglevel=3")?;
    let boot_ms = ms(t_all);
    let mnt = k::sys::mount_dev(disk, "ext4", "")?;
    let argv: Vec<String> = std::iter::once(prog.to_string())
        .chain(
            args.iter()
                .map(|a| if a == "@MNT" { mnt.clone() } else { a.clone() }),
        )
        .collect();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();

    let t = Instant::now();
    let mut eng = Engine::load(&elf, &argv, &["PATH=/bin"])?;
    let mut kern = LklKernel::new(HostKernel::new(eng.mem_services(), false));
    let status = eng.run(&mut kern);
    let guest_ms = ms(t);

    let t = Instant::now();
    let had = sb_nodes();
    k::sys::umount_dev(disk)?;
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while !sb_nodes().is_empty() && Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let released = !had.is_empty() && sb_nodes().is_empty();
    let umount_ms = ms(t);
    k::sys::halt()?;
    let status = status?;
    let s = &eng.stats;
    let json = format!(
        "{{\"tool\":\"lkl-run\",\"prog\":{prog:?},\"mount\":{mnt:?},\"status\":{status},\"superblock_released\":{released},\"boot_ms\":{boot_ms:.3},\"guest_ms\":{guest_ms:.3},\"umount_ms\":{umount_ms:.3},\"total_ms\":{:.3},\"syscalls_to_lkl\":{},\"syscalls_host_side\":{},\"unhandled\":{:?},\"host_unhandled\":{:?},\"blocks\":{},\"dispatches\":{},\"max_rss_kib\":{}}}",
        ms(t_all),
        kern.forwarded,
        kern.local,
        kern.unhandled,
        kern.host.unhandled,
        s.blocks,
        s.dispatches,
        k::sys::max_rss_kib(),
    );
    if !released {
        return Err(format!("superblock not released before halt: {json}"));
    }
    Ok((status, json))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        eprintln!("usage: lkl-run IMG PROG.elf [ARGS... (@MNT = mount point)]");
        std::process::exit(2);
    }
    match run(&a[0], &a[1], &a[2..]) {
        Ok((status, json)) => {
            eprintln!("{json}");
            std::process::exit(status);
        }
        Err(e) => {
            eprintln!("lkl-run: {e}");
            std::process::exit(70);
        }
    }
}
