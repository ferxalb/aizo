//! All `unsafe` of aizo-shell lives here: raw ioctl, mmap, poll, open, signal helpers.
use std::io;

/// ioctl with a pointer to a `repr(C)` kernel UAPI struct.
pub fn ioctl<T>(fd: i32, req: u64, arg: &mut T) -> io::Result<()> {
    // SAFETY: callers pass a `#[repr(C)]` struct matching the layout the kernel expects for `req`; the pointer is valid
    // and exclusively borrowed for the duration of the call.
    let r = unsafe { libc::ioctl(fd, req as _, arg as *mut T) };
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// ioctl with a raw byte buffer (EVIOCGNAME / EVIOCGBIT style: the kernel writes up to buf.len() bytes).
pub fn ioctl_buf(fd: i32, req: u64, buf: &mut [u8]) -> io::Result<()> {
    // SAFETY: `req` encodes buf.len() as its size field (built with `ioc`), so the kernel writes at most buf.len() bytes.
    let r = unsafe { libc::ioctl(fd, req as _, buf.as_mut_ptr()) };
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn open(path: &str, flags: i32) -> io::Result<i32> {
    let c =
        std::ffi::CString::new(path).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: `c` is a valid NUL-terminated string.
    let fd = unsafe { libc::open(c.as_ptr(), flags | libc::O_CLOEXEC) };
    if fd < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(fd)
    }
}

pub fn close(fd: i32) {
    // SAFETY: closing an fd we own; errors are irrelevant here.
    unsafe { libc::close(fd) };
}

/// Read into `buf`; returns bytes read, Ok(0) for EAGAIN/EOF.
pub fn read(fd: i32, buf: &mut [u8]) -> io::Result<usize> {
    // SAFETY: buf is a valid writable slice of the stated length.
    let r = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
    if r >= 0 {
        return Ok(r as usize);
    }
    let e = io::Error::last_os_error();
    if e.kind() == io::ErrorKind::WouldBlock {
        Ok(0)
    } else {
        Err(e)
    }
}

pub fn write_byte(fd: i32) {
    // SAFETY: writes one byte from a valid stack location.
    unsafe { libc::write(fd, [1u8].as_ptr().cast(), 1) };
}

/// Poll `fds` for readability; returns indices that are readable.
pub fn poll(fds: &[i32], timeout_ms: i32) -> Vec<usize> {
    let mut p: Vec<libc::pollfd> = fds
        .iter()
        .map(|&fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        })
        .collect();
    // SAFETY: `p` is a valid array of pollfd of length p.len().
    let n = unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, timeout_ms) };
    if n <= 0 {
        return vec![];
    }
    p.iter()
        .enumerate()
        .filter(|(_, x)| x.revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP) != 0)
        .map(|(i, _)| i)
        .collect()
}

/// A shared, writable file mapping (DRM dumb buffer). Unmapped on drop.
pub struct Mapping {
    ptr: *mut u8,
    len: usize,
}

impl Mapping {
    pub fn new(fd: i32, offset: u64, len: usize) -> io::Result<Self> {
        // SAFETY: requesting a fresh shared mapping of a DRM dumb-buffer offset returned by MAP_DUMB; result is checked.
        let p = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd,
                offset as libc::off_t,
            )
        };
        if p == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { ptr: p.cast(), len })
    }
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: ptr/len describe a live mapping owned by self; &mut self gives exclusive access.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
    /// The mapping as 32-bit words, for whole-pixel copies of XRGB8888 rows.
    pub fn as_mut_words(&mut self) -> &mut [u32] {
        assert!(self.ptr.align_offset(align_of::<u32>()) == 0);
        // SAFETY: ptr/len describe a live mapping owned by self and &mut self gives exclusive access. mmap returns a
        // page-aligned address (checked above for u32), the length is truncated to whole words, and every bit
        // pattern is a valid u32.
        unsafe {
            std::slice::from_raw_parts_mut(self.ptr.cast::<u32>(), self.len / size_of::<u32>())
        }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: unmapping exactly the region mapped in `new`.
        unsafe { libc::munmap(self.ptr.cast(), self.len) };
    }
}

pub fn uname() -> (String, String) {
    // SAFETY: zeroed utsname is valid; uname fills NUL-terminated fields.
    let mut u: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: valid writable pointer.
    if unsafe { libc::uname(&mut u) } != 0 {
        return ("unknown".into(), "unknown".into());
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

pub fn kill(pid: i32, sig: i32) -> bool {
    // SAFETY: plain syscall with integer arguments.
    unsafe { libc::kill(pid, sig) == 0 }
}

pub fn getpid() -> i32 {
    // SAFETY: getpid has no preconditions.
    unsafe { libc::getpid() }
}

/// Create a non-blocking, close-on-exec pipe: (read_fd, write_fd).
pub fn pipe() -> io::Result<(i32, i32)> {
    let mut fds = [0i32; 2];
    // SAFETY: `fds` has room for two ints as pipe2 requires.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((fds[0], fds[1]))
}

/// Linux _IOC encoding for x86-64.
pub const fn ioc(dir: u64, ty: u64, nr: u64, size: u64) -> u64 {
    (dir << 30) | (size << 16) | (ty << 8) | nr
}
pub const IOC_WRITE: u64 = 1;
pub const IOC_READ: u64 = 2;

/// CLOCK_MONOTONIC in nanoseconds (same clock the evdev timestamps use after EVIOCSCLOCKID).
pub fn monotonic_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: valid pointer to a timespec.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}
