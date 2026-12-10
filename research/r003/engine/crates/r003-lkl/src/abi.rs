//! x86-64 Linux syscall ABI -> LKL bridge: lets an unmodified static x86-64 Linux program, run by the R003 same-ISA
//! engine, perform its file-system syscalls inside the hosted Linux kernel (real VFS, page cache and ext4).
//!
//! What crosses the boundary:
//! * x86-64 syscall numbers are mapped to asm-generic numbers (LKL's ABI on every host). Legacy calls (open, mkdir,
//!   rename, unlink, rmdir) become their `*at` forms with AT_FDCWD, which is what the x86-64 kernel does internally.
//! * Every guest pointer is bounds-checked against the engine's guest mappings before LKL sees it; paths are copied.
//!   The engine and LKL share one host address space (LKL is no-MMU), so validated buffers are passed zero-copy.
//! * Guest fds 0/1/2 stay on the host console; fds >= 3 name LKL file descriptors through a private table, so a guest
//!   can never address an LKL fd it did not open.
//! * Memory management (brk/mmap/munmap), exit, clocks and the small process-identity set are served by the portable
//!   [`HostKernel`]: LKL has no notion of this guest's address space (see the R003 report, "process boundary").
//!
//! Flag values (O_*, AT_*) and the layouts of `linux_dirent64` and `struct utsname` are identical between x86-64 and
//! asm-generic; `struct stat` is *not* (x86-64 has its own layout), so fstat/stat are not forwarded (ENOSYS).
use crate::nr as g;
use crate::sys::{self, Arg};
use r003_dbt::kernel::{e, nr as x};
use r003_dbt::sys::GuestMem;
use r003_dbt::{HostKernel, Kernel, Sys};
use std::collections::BTreeMap;
use std::ffi::CString;

const AT_FDCWD: i64 = -100;
const AT_REMOVEDIR: i64 = 0x200;
const PATH_MAX: u64 = 4096;
/// Largest single read/write forwarded at once (the guest sees a short count, as Linux allows).
const IO_MAX: u64 = 1 << 20;

pub struct LklKernel {
    pub host: HostKernel,
    fds: BTreeMap<i64, i64>, // guest fd -> LKL fd
    next_fd: i64,
    /// Syscalls executed inside LKL / served by the host side.
    pub forwarded: u64,
    pub local: u64,
    pub unhandled: Vec<u64>,
}

impl LklKernel {
    pub fn new(host: HostKernel) -> Self {
        LklKernel {
            host,
            fds: BTreeMap::new(),
            next_fd: 3,
            forwarded: 0,
            local: 0,
            unhandled: vec![],
        }
    }

    fn path(mem: &GuestMem, p: u64) -> Result<CString, i64> {
        let b = mem.cstr(p, PATH_MAX).ok_or(-e::EFAULT)?;
        CString::new(b).map_err(|_| -e::EINVAL)
    }

    fn dirfd(&self, fd: i64) -> Result<i64, i64> {
        if fd == AT_FDCWD {
            Ok(AT_FDCWD)
        } else {
            self.fds.get(&fd).copied().ok_or(-e::EBADF)
        }
    }

    fn lkl_fd(&self, fd: u64) -> Option<i64> {
        self.fds.get(&(fd as i64)).copied()
    }

    fn openat(&mut self, mem: &GuestMem, dirfd: i64, p: u64, flags: u64, mode: u64) -> i64 {
        let (d, path) = match (self.dirfd(dirfd), Self::path(mem, p)) {
            (Ok(d), Ok(path)) => (d, path),
            (Err(r), _) | (_, Err(r)) => return r,
        };
        let r = sys::call(
            g::OPENAT,
            [
                Arg::Int(d),
                Arg::Path(&path),
                Arg::Int(flags as i64),
                Arg::Int(mode as i64),
                Arg::Int(0),
                Arg::Int(0),
            ],
        );
        if r < 0 {
            return r;
        }
        let gfd = self.next_fd;
        self.next_fd += 1;
        self.fds.insert(gfd, r);
        gfd
    }

    /// Two-int-plus-path calls of the form f(dirfd, path, int).
    fn at_path(&mut self, mem: &GuestMem, nr: i64, dirfd: i64, p: u64, v: i64) -> i64 {
        match (self.dirfd(dirfd), Self::path(mem, p)) {
            (Ok(d), Ok(path)) => sys::call(
                nr,
                [
                    Arg::Int(d),
                    Arg::Path(&path),
                    Arg::Int(v),
                    Arg::Int(0),
                    Arg::Int(0),
                    Arg::Int(0),
                ],
            ),
            (Err(r), _) | (_, Err(r)) => r,
        }
    }

    fn renameat(&mut self, mem: &GuestMem, od: i64, op: u64, nd: i64, np: u64) -> i64 {
        let (od, nd) = match (self.dirfd(od), self.dirfd(nd)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(r), _) | (_, Err(r)) => return r,
        };
        let (from, to) = match (Self::path(mem, op), Self::path(mem, np)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(r), _) | (_, Err(r)) => return r,
        };
        sys::call(
            g::RENAMEAT,
            [
                Arg::Int(od),
                Arg::Path(&from),
                Arg::Int(nd),
                Arg::Path(&to),
                Arg::Int(0),
                Arg::Int(0),
            ],
        )
    }

    /// read/getdents64-shaped: (fd, out buffer, len).
    fn out_buf(&mut self, mem: &mut GuestMem, nr: i64, lfd: i64, p: u64, len: u64) -> i64 {
        let len = len.min(IO_MAX);
        let Some(b) = mem.slice_mut(p, len) else {
            return -e::EFAULT;
        };
        let n = b.len() as i64;
        sys::call(
            nr,
            [
                Arg::Int(lfd),
                Arg::Out(b),
                Arg::Int(n),
                Arg::Int(0),
                Arg::Int(0),
                Arg::Int(0),
            ],
        )
    }
}

/// Is this x86-64 syscall one that LKL serves (as opposed to the host side)?
fn routed_to_lkl(n: u64, a: &[u64; 6]) -> bool {
    match n {
        x::READ | x::WRITE | x::CLOSE | x::LSEEK | x::FSYNC => a[0] > 2,
        x::GETDENTS64 => true,
        x::OPEN | x::OPENAT | x::MKDIR | x::MKDIRAT | x::RMDIR | x::UNLINK | x::UNLINKAT => true,
        x::RENAME | x::RENAMEAT | x::UNAME | x::SYNC => true,
        _ => false,
    }
}

impl Kernel for LklKernel {
    fn syscall(&mut self, n: u64, a: [u64; 6], mem: &mut GuestMem) -> Sys {
        if !routed_to_lkl(n, &a) {
            self.local += 1;
            return self.host.syscall(n, a, mem);
        }
        self.forwarded += 1;
        let i = |k: usize| a[k] as i64;
        let fd = |s: &Self| s.lkl_fd(a[0]).ok_or(-e::EBADF);
        let r = match n {
            x::READ | x::GETDENTS64 => {
                let gnr = if n == x::READ { g::READ } else { g::GETDENTS64 };
                match fd(self) {
                    Ok(l) => self.out_buf(mem, gnr, l, a[1], a[2]),
                    Err(r) => r,
                }
            }
            x::WRITE => match fd(self) {
                Ok(l) => match mem.slice(a[1], a[2].min(IO_MAX)) {
                    Some(b) => sys::call(
                        g::WRITE,
                        [
                            Arg::Int(l),
                            Arg::In(b),
                            Arg::Int(b.len() as i64),
                            Arg::Int(0),
                            Arg::Int(0),
                            Arg::Int(0),
                        ],
                    ),
                    None => -e::EFAULT,
                },
                Err(r) => r,
            },
            x::CLOSE => match self.fds.remove(&i(0)) {
                Some(l) => sys::call(g::CLOSE, int_args(&[l])),
                None => -e::EBADF,
            },
            x::LSEEK => match fd(self) {
                Ok(l) => sys::call(g::LSEEK, int_args(&[l, i(1), i(2)])),
                Err(r) => r,
            },
            x::FSYNC => match fd(self) {
                Ok(l) => sys::call(g::FSYNC, int_args(&[l])),
                Err(r) => r,
            },
            x::SYNC => sys::call(g::SYNC, int_args(&[])),
            x::OPEN => self.openat(mem, AT_FDCWD, a[0], a[1], a[2]),
            x::OPENAT => self.openat(mem, i(0), a[1], a[2], a[3]),
            x::MKDIR => self.at_path(mem, g::MKDIRAT, AT_FDCWD, a[0], i(1)),
            x::MKDIRAT => self.at_path(mem, g::MKDIRAT, i(0), a[1], i(2)),
            x::UNLINK => self.at_path(mem, g::UNLINKAT, AT_FDCWD, a[0], 0),
            x::RMDIR => self.at_path(mem, g::UNLINKAT, AT_FDCWD, a[0], AT_REMOVEDIR),
            x::UNLINKAT => self.at_path(mem, g::UNLINKAT, i(0), a[1], i(2)),
            x::RENAME => self.renameat(mem, AT_FDCWD, a[0], AT_FDCWD, a[1]),
            x::RENAMEAT => self.renameat(mem, i(0), a[1], i(2), a[3]),
            x::UNAME => match mem.slice_mut(a[0], 6 * 65) {
                Some(b) => sys::call(
                    g::UNAME,
                    [
                        Arg::Out(b),
                        Arg::Int(0),
                        Arg::Int(0),
                        Arg::Int(0),
                        Arg::Int(0),
                        Arg::Int(0),
                    ],
                ),
                None => -e::EFAULT,
            },
            _ => {
                self.unhandled.push(n);
                -e::ENOSYS
            }
        };
        Sys::Ret(r)
    }
}

fn int_args(v: &[i64]) -> [Arg<'static>; 6] {
    let mut out = [
        Arg::Int(0),
        Arg::Int(0),
        Arg::Int(0),
        Arg::Int(0),
        Arg::Int(0),
        Arg::Int(0),
    ];
    for (o, x) in out.iter_mut().zip(v) {
        *o = Arg::Int(*x);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn console_fds_stay_on_the_host() {
        assert!(!routed_to_lkl(x::WRITE, &[1, 0, 0, 0, 0, 0]));
        assert!(!routed_to_lkl(x::WRITE, &[2, 0, 0, 0, 0, 0]));
        assert!(routed_to_lkl(x::WRITE, &[3, 0, 0, 0, 0, 0]));
        assert!(!routed_to_lkl(x::BRK, &[0; 6]));
        assert!(!routed_to_lkl(x::EXIT_GROUP, &[0; 6]));
        assert!(routed_to_lkl(x::OPENAT, &[0; 6]));
    }
}
