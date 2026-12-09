//! The only `unsafe` in aizo-pulse: uname, signalfd/poll.
use std::io;

pub fn uname() -> (String, String) {
    // SAFETY: utsname is plain old data; uname(2) fills it completely on success and we read only NUL-terminated fields.
    let mut u: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: `u` is a valid, writable utsname.
    if unsafe { libc::uname(&mut u) } != 0 {
        return (String::new(), String::new());
    }
    let s = |a: &[libc::c_char]| {
        let b: Vec<u8> = a
            .iter()
            .take_while(|c| **c != 0)
            .map(|c| *c as u8)
            .collect();
        String::from_utf8_lossy(&b).into_owned()
    };
    (s(&u.release), s(&u.machine))
}

/// Block SIGUSR1/SIGTERM and return a signalfd for them.
pub fn signal_fd() -> io::Result<i32> {
    // SAFETY: sigset_t is initialised by sigemptyset/sigaddset before use; sigprocmask and signalfd get valid pointers.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGUSR1);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::sigaddset(&mut set, libc::SIGINT);
        if libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()) != 0 {
            return Err(io::Error::last_os_error());
        }
        let fd = libc::signalfd(-1, &set, libc::SFD_CLOEXEC);
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(fd)
    }
}

/// Wait up to `timeout_ms` for a signal; returns the signal number or None on timeout.
pub fn wait_signal(fd: i32, timeout_ms: i32) -> Option<i32> {
    let mut p = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `p` is a valid pollfd and nfds is 1.
    let n = unsafe { libc::poll(&mut p, 1, timeout_ms) };
    if n <= 0 {
        return None;
    }
    let mut info = [0u8; 128]; // struct signalfd_siginfo is 128 bytes; ssi_signo is the first u32
                               // SAFETY: buffer is 128 bytes, the exact size signalfd requires.
    let r = unsafe { libc::read(fd, info.as_mut_ptr().cast(), info.len()) };
    if r < 4 {
        return None;
    }
    Some(u32::from_ne_bytes([info[0], info[1], info[2], info[3]]) as i32)
}

pub fn clk_tck() -> i64 {
    // SAFETY: sysconf(_SC_CLK_TCK) is a pure query with no pointers.
    let v = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if v > 0 {
        v
    } else {
        100
    }
}
