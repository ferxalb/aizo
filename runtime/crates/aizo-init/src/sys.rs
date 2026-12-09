//! Raw syscall wrappers for PID 1. Every `unsafe` block states its invariant.
use std::ffi::CString;
use std::io;

pub fn getpid() -> i32 {
    // SAFETY: no arguments.
    unsafe { libc::getpid() }
}

pub fn mount(src: &str, target: &str, fstype: &str, flags: u64, data: &str) -> io::Result<()> {
    let _ = std::fs::create_dir_all(target);
    let (s, t, f, d) = (
        CString::new(src).unwrap(),
        CString::new(target).unwrap(),
        CString::new(fstype).unwrap(),
        CString::new(data).unwrap(),
    );
    // SAFETY: all pointers come from live CStrings that outlive the call.
    if unsafe { libc::mount(s.as_ptr(), t.as_ptr(), f.as_ptr(), flags, d.as_ptr().cast()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn uname_release() -> String {
    // SAFETY: a zeroed utsname is a valid out-buffer.
    let mut u: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: `u` is valid and writable.
    if unsafe { libc::uname(&mut u) } != 0 {
        return "?".into();
    }
    // SAFETY: uname NUL-terminates the release field.
    unsafe { std::ffi::CStr::from_ptr(u.release.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

/// Block `sigs` and return a signalfd for them. The blocked mask is inherited across fork/exec,
/// so every supervised service must clear it at start (the AiZO agent does, see its main()).
pub fn signal_fd(sigs: &[i32]) -> io::Result<i32> {
    // SAFETY: sigset_t is plain data; sigemptyset/sigaddset initialise it before use.
    let mut set: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut set);
        for s in sigs {
            libc::sigaddset(&mut set, *s);
        }
    }
    // SAFETY: `set` is initialised above.
    if unsafe { libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `set` is initialised; -1 asks for a new fd.
    let fd = unsafe { libc::signalfd(-1, &set, libc::SFD_CLOEXEC) };
    if fd < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(fd)
    }
}

/// Wait up to `timeout_ms` (-1 = forever) for a signal; returns its number.
pub fn next_signal(fd: i32, timeout_ms: i32) -> Option<i32> {
    let mut p = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: valid pollfd, nfds == 1.
    if unsafe { libc::poll(&mut p, 1, timeout_ms) } <= 0 {
        return None;
    }
    let mut info = [0u8; 128]; // sizeof(struct signalfd_siginfo) == 128
                               // SAFETY: buffer is 128 writable bytes, the exact size read(2) must be given for signalfd.
    let n = unsafe { libc::read(fd, info.as_mut_ptr().cast(), info.len()) };
    if n != 128 {
        return None;
    }
    Some(u32::from_ne_bytes([info[0], info[1], info[2], info[3]]) as i32) // ssi_signo is the first field
}

/// Reap every zombie; returns (pid, status) pairs.
pub fn reap_each() -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    loop {
        let mut st = 0;
        // SAFETY: valid out pointer; WNOHANG never blocks.
        let p = unsafe { libc::waitpid(-1, &mut st, libc::WNOHANG) };
        if p <= 0 {
            return v;
        }
        v.push((p, st));
    }
}

pub fn reap_all() -> usize {
    reap_each().len()
}

/// True while PID 1 still has children (live or zombie). Reaps at most one zombie as a side effect.
pub fn has_children() -> bool {
    let mut st = 0;
    // SAFETY: valid out pointer; WNOHANG never blocks.
    let r = unsafe { libc::waitpid(-1, &mut st, libc::WNOHANG) };
    // SAFETY: __errno_location returns this thread's valid errno pointer.
    r >= 0 || unsafe { *libc::__errno_location() } != libc::ECHILD
}

pub fn kill_all(sig: i32) -> io::Result<()> {
    // SAFETY: kill(-1, sig) signals every process except PID 1 itself; integer args only.
    if unsafe { libc::kill(-1, sig) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn sync() {
    // SAFETY: no arguments.
    unsafe { libc::sync() };
}

pub fn reboot(cmd: i32) {
    // SAFETY: reboot(2) with a valid LINUX_REBOOT_CMD constant; as PID 1 we have CAP_SYS_BOOT.
    unsafe { libc::reboot(cmd) };
}
