//! The Linux syscall boundary of the engine. Translated code exits on `syscall`; the dispatcher hands the
//! x86-64 Linux ABI arguments (rax = nr; rdi, rsi, rdx, r10, r8, r9) to a [`Kernel`].
//!
//! Two kernels exist in R003:
//! * [`HostKernel`] (here): a deliberately tiny, portable POSIX passthrough used for benchmarks and correctness
//!   tests. It is *not* Linux: it only implements what freestanding test programs need.
//! * `r003_lkl::abi::LklKernel`: forwards file-system syscalls to the hosted Linux kernel (LKL).
//!
//! Errno values returned to the guest are always *Linux* numbers; host errno values (which differ on Darwin,
//! e.g. EAGAIN 35 vs 11) are translated by [`linux_errno`].
use crate::sys::{self, GuestMem, Protection, Region};

pub enum Sys {
    Ret(i64),
    Exit(i32),
}

pub trait Kernel {
    fn syscall(&mut self, nr: u64, a: [u64; 6], mem: &mut GuestMem) -> Sys;
}

/// x86-64 Linux syscall numbers used by the engine.
pub mod nr {
    pub const READ: u64 = 0;
    pub const WRITE: u64 = 1;
    pub const OPEN: u64 = 2;
    pub const CLOSE: u64 = 3;
    pub const FSTAT: u64 = 5;
    pub const LSEEK: u64 = 8;
    pub const MMAP: u64 = 9;
    pub const MPROTECT: u64 = 10;
    pub const MUNMAP: u64 = 11;
    pub const BRK: u64 = 12;
    pub const RT_SIGACTION: u64 = 13;
    pub const RT_SIGPROCMASK: u64 = 14;
    pub const IOCTL: u64 = 16;
    pub const WRITEV: u64 = 20;
    pub const GETPID: u64 = 39;
    pub const EXIT: u64 = 60;
    pub const UNAME: u64 = 63;
    pub const FSYNC: u64 = 74;
    pub const SYNC: u64 = 162;
    pub const RENAMEAT: u64 = 264;
    pub const RENAME: u64 = 82;
    pub const MKDIR: u64 = 83;
    pub const RMDIR: u64 = 84;
    pub const UNLINK: u64 = 87;
    pub const ARCH_PRCTL: u64 = 158;
    pub const GETTID: u64 = 186;
    pub const GETDENTS64: u64 = 217;
    pub const SET_TID_ADDRESS: u64 = 218;
    pub const CLOCK_GETTIME: u64 = 228;
    pub const EXIT_GROUP: u64 = 231;
    pub const OPENAT: u64 = 257;
    pub const MKDIRAT: u64 = 258;
    pub const UNLINKAT: u64 = 263;
}

/// Linux errno numbers (asm-generic/errno-base.h + errno.h).
pub mod e {
    pub const EPERM: i64 = 1;
    pub const ENOENT: i64 = 2;
    pub const EIO: i64 = 5;
    pub const EBADF: i64 = 9;
    pub const EAGAIN: i64 = 11;
    pub const ENOMEM: i64 = 12;
    pub const EACCES: i64 = 13;
    pub const EFAULT: i64 = 14;
    pub const EEXIST: i64 = 17;
    pub const ENOTDIR: i64 = 20;
    pub const EISDIR: i64 = 21;
    pub const EINVAL: i64 = 22;
    pub const ENOTTY: i64 = 25;
    pub const ENOSPC: i64 = 28;
    pub const ESPIPE: i64 = 29;
    pub const EROFS: i64 = 30;
    pub const EPIPE: i64 = 32;
    pub const ERANGE: i64 = 34;
    pub const ENAMETOOLONG: i64 = 36;
    pub const ENOSYS: i64 = 38;
    pub const ENOTEMPTY: i64 = 39;
    pub const ELOOP: i64 = 40;
}

/// Host errno -> Linux errno. Portable: the match arms are the host's own libc constants.
pub fn linux_errno(host: i32) -> i64 {
    match host {
        libc::EPERM => e::EPERM,
        libc::ENOENT => e::ENOENT,
        libc::EIO => e::EIO,
        libc::EBADF => e::EBADF,
        libc::EAGAIN => e::EAGAIN,
        libc::ENOMEM => e::ENOMEM,
        libc::EACCES => e::EACCES,
        libc::EFAULT => e::EFAULT,
        libc::EEXIST => e::EEXIST,
        libc::ENOTDIR => e::ENOTDIR,
        libc::EISDIR => e::EISDIR,
        libc::EINVAL => e::EINVAL,
        libc::ENOTTY => e::ENOTTY,
        libc::ENOSPC => e::ENOSPC,
        libc::ESPIPE => e::ESPIPE,
        libc::EROFS => e::EROFS,
        libc::EPIPE => e::EPIPE,
        libc::ERANGE => e::ERANGE,
        libc::ENAMETOOLONG => e::ENAMETOOLONG,
        libc::ENOSYS => e::ENOSYS,
        libc::ENOTEMPTY => e::ENOTEMPTY,
        libc::ELOOP => e::ELOOP,
        _ => e::EIO,
    }
}

const RW: Protection = Protection {
    r: true,
    w: true,
    x: false,
};

/// Process-level memory services shared by kernels (brk + anonymous mmap). The guest's memory is managed by the
/// engine, not by the hosted kernel: in LKL's no-MMU profile the kernel has no notion of a user address space.
pub struct MemServices {
    pub brk_base: u64,
    pub brk_cur: u64,
    pub brk_max: u64,
}

impl MemServices {
    pub fn brk(&mut self, want: u64, mem: &mut GuestMem) -> i64 {
        if want == 0 || want < self.brk_base || want > self.brk_max {
            return self.brk_cur as i64;
        }
        let page = |x: u64| x.div_ceil(4096) * 4096;
        let (old_end, new_end) = (page(self.brk_cur), page(want));
        if new_end > old_end {
            match Region::fixed(old_end, new_end - old_end, RW) {
                Ok(r) => mem.add(r),
                Err(_) => return self.brk_cur as i64,
            }
        }
        self.brk_cur = want;
        want as i64
    }

    pub fn mmap(&mut self, a: [u64; 6], mem: &mut GuestMem) -> i64 {
        const MAP_ANONYMOUS: u64 = 0x20;
        const MAP_FIXED: u64 = 0x10;
        let (len, prot, flags) = (a[1], a[2], a[3]);
        if flags & MAP_ANONYMOUS == 0 || flags & MAP_FIXED != 0 || len == 0 {
            return -e::EINVAL; // file-backed / fixed mappings are not implemented
        }
        let len = len.div_ceil(4096) * 4096;
        let p = Protection {
            r: prot & 1 != 0,
            w: prot & 2 != 0,
            x: false, // guest code in new mappings would need translation-cache invalidation: not supported
        };
        match Region::anywhere(len, p) {
            Ok(r) => {
                let base = r.base;
                mem.add(r);
                base as i64
            }
            Err(err) => -linux_errno(err.raw_os_error().unwrap_or(0)),
        }
    }

    pub fn munmap(&mut self, a: [u64; 6], mem: &mut GuestMem) -> i64 {
        let len = a[1].div_ceil(4096) * 4096;
        if mem.remove(a[0], len) { 0 } else { -e::EINVAL }
    }
}

/// Passthrough of fds 0/1/2 to the host plus process-memory services. Everything else returns -ENOSYS and is
/// counted, so a test can assert that nothing unexpected was requested.
pub struct HostKernel {
    pub mem: MemServices,
    pub stdout: Vec<u8>,
    pub capture_stdout: bool,
    pub unhandled: Vec<u64>,
    pub calls: u64,
}

impl HostKernel {
    pub fn new(mem: MemServices, capture_stdout: bool) -> Self {
        HostKernel {
            mem,
            stdout: vec![],
            capture_stdout,
            unhandled: vec![],
            calls: 0,
        }
    }
}

pub fn clock_gettime(a: [u64; 6], mem: &mut GuestMem) -> i64 {
    // CLOCK_REALTIME = 0, CLOCK_MONOTONIC = 1 (and *_RAW / *_COARSE / BOOTTIME mapped to monotonic)
    let (s, ns) = sys::host_clock(a[0] == 0);
    match mem.slice_mut(a[1], 16) {
        Some(b) => {
            b[..8].copy_from_slice(&s.to_le_bytes());
            b[8..].copy_from_slice(&ns.to_le_bytes());
            0
        }
        None => -e::EFAULT,
    }
}

pub fn uname(a: [u64; 6], mem: &mut GuestMem, release: &str) -> i64 {
    let Some(b) = mem.slice_mut(a[0], 65 * 6) else {
        return -e::EFAULT;
    };
    b.fill(0);
    for (k, v) in ["Linux", "aizo-r003", release, "#1", "x86_64", "(none)"]
        .iter()
        .enumerate()
    {
        b[k * 65..k * 65 + v.len()].copy_from_slice(v.as_bytes());
    }
    0
}

impl Kernel for HostKernel {
    fn syscall(&mut self, n: u64, a: [u64; 6], mem: &mut GuestMem) -> Sys {
        self.calls += 1;
        let r = match n {
            nr::WRITE if a[0] == 1 || a[0] == 2 => {
                let Some(buf) = mem.slice(a[1], a[2]) else {
                    return Sys::Ret(-e::EFAULT);
                };
                if a[0] == 1 && self.capture_stdout {
                    self.stdout.extend_from_slice(buf);
                    a[2] as i64
                } else {
                    let w = sys::host_write(a[0] as i32, buf);
                    if w < 0 {
                        -linux_errno(sys::last_errno())
                    } else {
                        w as i64
                    }
                }
            }
            nr::WRITE => -e::EBADF,
            nr::EXIT | nr::EXIT_GROUP => return Sys::Exit(a[0] as i32),
            nr::BRK => self.mem.brk(a[0], mem),
            nr::MMAP => self.mem.mmap(a, mem),
            nr::MUNMAP => self.mem.munmap(a, mem),
            nr::CLOCK_GETTIME => clock_gettime(a, mem),
            nr::UNAME => uname(a, mem, "6.18.0-r003-hostkernel"),
            nr::GETPID | nr::GETTID | nr::SET_TID_ADDRESS => 1,
            // Signals are not delivered to guests in R003 (see ADR-0019); accept registration as a no-op.
            nr::RT_SIGACTION | nr::RT_SIGPROCMASK => 0,
            nr::IOCTL => -e::ENOTTY,
            _ => {
                self.unhandled.push(n);
                -e::ENOSYS
            }
        };
        Sys::Ret(r)
    }
}
