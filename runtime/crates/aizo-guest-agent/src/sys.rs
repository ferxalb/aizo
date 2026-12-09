//! Thin, audited wrappers over the few raw syscalls the guest needs.
//! Every `unsafe` block carries its invariant. All wrappers return `io::Result`.
use std::ffi::CString;
use std::io;

fn cvt(r: libc::c_int) -> io::Result<libc::c_int> {
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(r)
    }
}
fn cstr(s: &str) -> io::Result<CString> {
    CString::new(s).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "interior NUL"))
}

pub enum Fork {
    Child,
    Parent(i32),
}

/// fork(2). The agent is single-threaded, so the child may continue running ordinary Rust code.
pub fn fork() -> io::Result<Fork> {
    // SAFETY: fork has no pointer arguments; the process has no other threads (documented invariant of
    // the agent), so no lock can be held by a thread that does not exist in the child.
    match unsafe { libc::fork() } {
        -1 => Err(io::Error::last_os_error()),
        0 => Ok(Fork::Child),
        p => Ok(Fork::Parent(p)),
    }
}

pub fn pipe() -> io::Result<(i32, i32)> {
    let mut fds = [0i32; 2];
    // SAFETY: `fds` is a valid array of two c_ints, as pipe2 requires.
    cvt(unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) })?;
    Ok((fds[0], fds[1]))
}

pub fn unshare(flags: i32) -> io::Result<()> {
    // SAFETY: plain syscall with integer argument.
    cvt(unsafe { libc::unshare(flags) }).map(|_| ())
}

pub fn mount(src: &str, target: &str, fstype: &str, flags: u64, data: &str) -> io::Result<()> {
    let (s, t, f, d) = (cstr(src)?, cstr(target)?, cstr(fstype)?, cstr(data)?);
    // SAFETY: all four pointers come from live CStrings that outlive the call.
    cvt(unsafe { libc::mount(s.as_ptr(), t.as_ptr(), f.as_ptr(), flags, d.as_ptr().cast()) })
        .map(|_| ())
}

pub fn make_private(target: &str) -> io::Result<()> {
    let t = cstr(target)?;
    // SAFETY: `t` is a live CString; null source/fstype/data are permitted for MS_PRIVATE remounts.
    cvt(unsafe {
        libc::mount(
            std::ptr::null(),
            t.as_ptr(),
            std::ptr::null(),
            libc::MS_REC | libc::MS_PRIVATE,
            std::ptr::null(),
        )
    })
    .map(|_| ())
}

pub fn waitpid(pid: i32) -> io::Result<i32> {
    let mut st = 0;
    loop {
        // SAFETY: `st` is a valid out pointer.
        let r = unsafe { libc::waitpid(pid, &mut st, 0) };
        if r >= 0 {
            return Ok(st);
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

pub fn kill(pid: i32, sig: i32) -> io::Result<()> {
    // SAFETY: integer arguments only.
    cvt(unsafe { libc::kill(pid, sig) }).map(|_| ())
}

pub fn exit_now(code: i32) -> ! {
    // SAFETY: _exit never returns and skips destructors, which is what a forked child wants.
    unsafe { libc::_exit(code) }
}

pub fn getpid() -> i32 {
    // SAFETY: no arguments.
    unsafe { libc::getpid() }
}

pub fn sethostname(name: &str) -> io::Result<()> {
    // SAFETY: pointer/length describe the live `name` slice.
    cvt(unsafe { libc::sethostname(name.as_ptr().cast(), name.len()) }).map(|_| ())
}

pub fn uname_release() -> String {
    // SAFETY: zeroed utsname is a valid out-buffer for uname.
    let mut u: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: `u` is a valid, writable utsname.
    if unsafe { libc::uname(&mut u) } != 0 {
        return "unknown".into();
    }
    // SAFETY: uname NUL-terminates `release`.
    unsafe { std::ffi::CStr::from_ptr(u.release.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

/// prctl(PR_GET_SECCOMP): 0 means seccomp is compiled in and currently disabled for this process.
pub fn seccomp_available() -> bool {
    // SAFETY: PR_GET_SECCOMP takes no pointer arguments.
    unsafe { libc::prctl(libc::PR_GET_SECCOMP, 0, 0, 0, 0) >= 0 }
}

/// Allocate `bytes` and touch every page so the memory is really charged to the cgroup.
pub fn touch_memory(bytes: usize) {
    // SAFETY: anonymous private mapping with no address hint; checked for failure below.
    let p = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            bytes,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    if p == libc::MAP_FAILED {
        return;
    }
    let base = p.cast::<u8>();
    let mut off = 0;
    while off < bytes {
        // SAFETY: `off < bytes`, inside the mapping created above.
        unsafe { base.add(off).write_volatile(1) };
        off += 4096;
    }
}

pub fn power_off() -> io::Result<()> {
    // Ask PID 1 for a graceful power-off (both BusyBox init and AiZO Init use SIGUSR2 for it).
    kill(1, libc::SIGUSR2)
}

pub fn ioctl_read(fd: i32, req: u64, buf: &mut [u8]) -> io::Result<()> {
    // SAFETY: `buf` is a live, writable buffer at least as large as the kernel struct requested by
    // the callers (fb_var_screeninfo = 160 bytes, fb_fix_screeninfo <= 80 bytes; buffers are 256).
    cvt(unsafe { libc::ioctl(fd, req as _, buf.as_mut_ptr()) }).map(|_| ())
}

/// Take ownership of a raw fd returned by `pipe()`.
pub fn file_from_fd(fd: i32) -> std::fs::File {
    use std::os::fd::FromRawFd;
    // SAFETY: callers pass an fd obtained from pipe() that no other owner holds or closes.
    unsafe { std::fs::File::from_raw_fd(fd) }
}

pub fn pause_forever() -> ! {
    loop {
        // SAFETY: pause() takes no arguments and only blocks until a signal arrives.
        unsafe { libc::pause() };
    }
}

/// Wait up to `ms` for `fd` to become readable (or hung up). Ok(false) on timeout.
pub fn poll_in(fd: i32, ms: i32) -> io::Result<bool> {
    let mut p = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `p` is a valid pollfd and nfds == 1.
    let r = unsafe { libc::poll(&mut p, 1, ms) };
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(r > 0)
    }
}

pub fn wifsignaled(st: i32) -> Option<i32> {
    libc::WIFSIGNALED(st).then(|| libc::WTERMSIG(st))
}

/// Clear the inherited signal mask (PID 1 blocks signals for its signalfd; the mask survives exec).
pub fn reset_sigmask() {
    // SAFETY: an emptied, zero-initialised sigset_t is valid input for sigprocmask(SIG_SETMASK).
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigprocmask(libc::SIG_SETMASK, &set, std::ptr::null_mut());
    }
}
