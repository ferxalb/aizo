//! The only module with `unsafe`: thin audited wrappers over libc and CoreFoundation.
use std::sync::atomic::{AtomicBool, Ordering};

static TERM: AtomicBool = AtomicBool::new(false);

extern "C" fn on_term(_sig: libc::c_int) {
    TERM.store(true, Ordering::SeqCst);
}

/// SIGINT/SIGTERM/SIGHUP request a graceful shutdown instead of killing the supervisor.
pub fn install_term_handlers() {
    for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: `on_term` is async-signal-safe (a single atomic store) and has the C signature signal() expects.
        unsafe {
            libc::signal(sig, on_term as *const () as libc::sighandler_t);
        }
    }
}

pub fn term_requested() -> bool {
    TERM.load(Ordering::SeqCst)
}

/// The reaper must outlive its supervisor's signals: it exits only on EOF or when the target dies.
pub fn ignore_term_signals() {
    for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: SIG_IGN is a valid disposition for these signals.
        unsafe {
            libc::signal(sig, libc::SIG_IGN);
        }
    }
}

pub fn pid_alive(pid: u32) -> bool {
    // SAFETY: signal 0 performs only the existence/permission check.
    let r = unsafe { libc::kill(pid as libc::pid_t, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

pub fn signal_pid(pid: u32, sig: i32) {
    // SAFETY: plain kill(2) on a pid we spawned; failure (already gone) is ignored by design.
    unsafe {
        libc::kill(pid as libc::pid_t, sig);
    }
}

/// Non-blocking exclusive advisory lock (single running instance). The lock lives as long as the file is open.
pub fn try_lock_exclusive(f: &std::fs::File) -> bool {
    use std::os::fd::AsRawFd;
    // SAFETY: flock on a descriptor owned by `f`, which outlives the call.
    unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Default,
    Alternate,
}

/// Native modal alert. `alternate` adds a second button. Non-macOS hosts print to stderr.
#[cfg(target_os = "macos")]
pub fn alert(title: &str, message: &str, default: &str, alternate: Option<&str>) -> Button {
    use std::ffi::c_void;
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithBytes(
            alloc: *const c_void,
            bytes: *const u8,
            n: isize,
            enc: u32,
            external: u8,
        ) -> *const c_void;
        fn CFRelease(o: *const c_void);
        fn CFUserNotificationDisplayAlert(
            timeout: f64,
            flags: usize,
            icon: *const c_void,
            sound: *const c_void,
            localization: *const c_void,
            header: *const c_void,
            message: *const c_void,
            default: *const c_void,
            alternate: *const c_void,
            other: *const c_void,
            response: *mut usize,
        ) -> i32;
    }
    const UTF8: u32 = 0x0800_0100;
    fn cfs(s: &str) -> *const c_void {
        // SAFETY: pointer/length come from a live &str; a null allocator selects the default.
        unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as isize, UTF8, 0) }
    }
    let (h, m, d) = (cfs(title), cfs(message), cfs(default));
    let a = alternate.map_or(std::ptr::null(), cfs);
    let mut resp: usize = 0;
    // SAFETY: all CFStringRefs are valid (or null where optional) and released exactly once below;
    // `resp` is a valid out-pointer. Level 2 = caution alert. Timeout 0 = wait for the user.
    let rc = unsafe {
        let rc = CFUserNotificationDisplayAlert(
            0.0,
            2,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            h,
            m,
            d,
            a,
            std::ptr::null(),
            &mut resp,
        );
        for o in [h, m, d, a] {
            if !o.is_null() {
                CFRelease(o);
            }
        }
        rc
    };
    if rc == 0 && resp == 1 {
        Button::Alternate
    } else {
        Button::Default
    }
}

#[cfg(not(target_os = "macos"))]
pub fn alert(title: &str, message: &str, _default: &str, _alternate: Option<&str>) -> Button {
    eprintln!("[{title}] {message}");
    Button::Default
}
