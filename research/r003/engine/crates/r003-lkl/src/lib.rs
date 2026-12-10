//! R003: a Rust host for the Linux Kernel Library. Safe wrappers over the asm-generic syscall ABI that LKL exports.
//! The kernel is global per process (LKL can be booted once per process), hence free functions.
pub mod abi;
pub mod sys;

use std::ffi::CString;

/// asm-generic syscall numbers (include/uapi/asm-generic/unistd.h), used by LKL on every host architecture.
pub mod nr {
    pub const GETCWD: i64 = 17;
    pub const MKDIRAT: i64 = 34;
    pub const UNLINKAT: i64 = 35;
    pub const RENAMEAT: i64 = 38;
    pub const UMOUNT2: i64 = 39;
    pub const MOUNT: i64 = 40;
    pub const OPENAT: i64 = 56;
    pub const CLOSE: i64 = 57;
    pub const GETDENTS64: i64 = 61;
    pub const LSEEK: i64 = 62;
    pub const READ: i64 = 63;
    pub const WRITE: i64 = 64;
    pub const NEWFSTATAT: i64 = 79;
    pub const FSTAT: i64 = 80;
    pub const SYNC: i64 = 81;
    pub const FSYNC: i64 = 82;
    pub const EXIT: i64 = 93;
    pub const EXIT_GROUP: i64 = 94;
    pub const CLOCK_GETTIME: i64 = 113;
    pub const UNAME: i64 = 160;
    pub const GETPID: i64 = 172;
    pub const GETTID: i64 = 178;
    pub const BRK: i64 = 214;
    pub const MUNMAP: i64 = 215;
    pub const MMAP: i64 = 222;
}
pub const AT_FDCWD: i64 = -100;
pub const AT_REMOVEDIR: i64 = 0x200;
pub const O_RDONLY: i64 = 0;
pub const O_WRONLY: i64 = 1;
pub const O_RDWR: i64 = 2;
pub const O_CREAT: i64 = 0o100;
pub const O_TRUNC: i64 = 0o1000;
pub const O_DIRECTORY: i64 = 0o200000;

fn res(what: &str, r: i64) -> Result<i64, String> {
    if r < 0 {
        Err(format!("{what}: {} ({r})", sys::strerror(r)))
    } else {
        Ok(r)
    }
}

fn cstr(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|e| e.to_string())
}

pub fn getpid() -> i64 {
    // SAFETY: no pointer arguments.
    unsafe { sys::syscall_raw(nr::GETPID, [0; 6]) }
}

pub fn uname_release() -> Result<String, String> {
    let mut u = [0u8; 65 * 6];
    // SAFETY: struct new_utsname is 6 * 65 bytes; u is that large and writable.
    res("uname", unsafe {
        sys::syscall_raw(nr::UNAME, [u.as_mut_ptr() as i64, 0, 0, 0, 0, 0])
    })?;
    let rel = &u[65 * 2..65 * 3];
    let end = rel.iter().position(|&b| b == 0).unwrap_or(rel.len());
    Ok(String::from_utf8_lossy(&rel[..end]).into_owned())
}

pub fn mkdir(path: &str, mode: i64) -> Result<(), String> {
    let p = cstr(path)?;
    // SAFETY: p is NUL-terminated and outlives the call.
    res("mkdirat", unsafe {
        sys::syscall_raw(nr::MKDIRAT, [AT_FDCWD, p.as_ptr() as i64, mode, 0, 0, 0])
    })
    .map(|_| ())
}

pub fn open(path: &str, flags: i64, mode: i64) -> Result<i64, String> {
    let p = cstr(path)?;
    // SAFETY: p is NUL-terminated and outlives the call.
    res(&format!("openat {path}"), unsafe {
        sys::syscall_raw(nr::OPENAT, [AT_FDCWD, p.as_ptr() as i64, flags, mode, 0, 0])
    })
}

pub fn close(fd: i64) -> Result<(), String> {
    // SAFETY: no pointers.
    res("close", unsafe {
        sys::syscall_raw(nr::CLOSE, [fd, 0, 0, 0, 0, 0])
    })
    .map(|_| ())
}

pub fn write(fd: i64, buf: &[u8]) -> Result<usize, String> {
    // SAFETY: buf is valid for reads of buf.len() bytes during the call.
    res("write", unsafe {
        sys::syscall_raw(
            nr::WRITE,
            [fd, buf.as_ptr() as i64, buf.len() as i64, 0, 0, 0],
        )
    })
    .map(|n| n as usize)
}

pub fn read(fd: i64, buf: &mut [u8]) -> Result<usize, String> {
    // SAFETY: buf is valid for writes of buf.len() bytes during the call.
    res("read", unsafe {
        sys::syscall_raw(
            nr::READ,
            [fd, buf.as_mut_ptr() as i64, buf.len() as i64, 0, 0, 0],
        )
    })
    .map(|n| n as usize)
}

pub fn fsync(fd: i64) -> Result<(), String> {
    // SAFETY: no pointers.
    res("fsync", unsafe {
        sys::syscall_raw(nr::FSYNC, [fd, 0, 0, 0, 0, 0])
    })
    .map(|_| ())
}

pub fn sync() {
    // SAFETY: no arguments.
    unsafe { sys::syscall_raw(nr::SYNC, [0; 6]) };
}

pub fn rename(from: &str, to: &str) -> Result<(), String> {
    let (a, b) = (cstr(from)?, cstr(to)?);
    // SAFETY: both strings are NUL-terminated and outlive the call.
    res("renameat", unsafe {
        sys::syscall_raw(
            nr::RENAMEAT,
            [
                AT_FDCWD,
                a.as_ptr() as i64,
                AT_FDCWD,
                b.as_ptr() as i64,
                0,
                0,
            ],
        )
    })
    .map(|_| ())
}

pub fn unlink(path: &str, dir: bool) -> Result<(), String> {
    let p = cstr(path)?;
    let fl = if dir { AT_REMOVEDIR } else { 0 };
    // SAFETY: p is NUL-terminated and outlives the call.
    res(&format!("unlinkat {path}"), unsafe {
        sys::syscall_raw(nr::UNLINKAT, [AT_FDCWD, p.as_ptr() as i64, fl, 0, 0, 0])
    })
    .map(|_| ())
}

/// Names in a directory (getdents64), excluding "." and "..".
pub fn list_dir(path: &str) -> Result<Vec<String>, String> {
    let fd = open(path, O_RDONLY | O_DIRECTORY, 0)?;
    let mut out = Vec::new();
    let mut buf = vec![0u8; 32768];
    loop {
        // SAFETY: buf is writable for its length during the call.
        let n = res("getdents64", unsafe {
            sys::syscall_raw(
                nr::GETDENTS64,
                [fd, buf.as_mut_ptr() as i64, buf.len() as i64, 0, 0, 0],
            )
        })? as usize;
        if n == 0 {
            break;
        }
        let mut off = 0;
        while off < n {
            // struct linux_dirent64 { u64 ino; i64 off; u16 reclen; u8 type; char name[]; }
            let reclen = u16::from_ne_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let name = &buf[off + 19..off + reclen];
            let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
            let s = String::from_utf8_lossy(&name[..end]).into_owned();
            if s != "." && s != ".." {
                out.push(s);
            }
            off += reclen;
        }
    }
    close(fd)?;
    Ok(out)
}

/// st_size via newfstatat (asm-generic struct stat: st_size at offset 48).
pub fn file_size(path: &str) -> Result<i64, String> {
    let p = cstr(path)?;
    let mut st = [0u8; 128];
    // SAFETY: generic struct stat is 128 bytes; p is NUL-terminated.
    res("newfstatat", unsafe {
        sys::syscall_raw(
            nr::NEWFSTATAT,
            [AT_FDCWD, p.as_ptr() as i64, st.as_mut_ptr() as i64, 0, 0, 0],
        )
    })?;
    Ok(i64::from_ne_bytes(st[48..56].try_into().unwrap()))
}

pub fn mount(src: &str, target: &str, fstype: &str) -> Result<(), String> {
    let (s, t, f) = (cstr(src)?, cstr(target)?, cstr(fstype)?);
    // SAFETY: strings NUL-terminated; data = NULL.
    res(&format!("mount {fstype} {target}"), unsafe {
        sys::syscall_raw(
            nr::MOUNT,
            [
                s.as_ptr() as i64,
                t.as_ptr() as i64,
                f.as_ptr() as i64,
                0,
                0,
                0,
            ],
        )
    })
    .map(|_| ())
}

pub fn read_file(path: &str) -> Result<Vec<u8>, String> {
    let fd = open(path, O_RDONLY, 0)?;
    let mut v = Vec::new();
    let mut b = vec![0u8; 65536];
    loop {
        let n = read(fd, &mut b)?;
        if n == 0 {
            break;
        }
        v.extend_from_slice(&b[..n]);
    }
    close(fd)?;
    Ok(v)
}
