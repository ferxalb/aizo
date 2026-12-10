//! Audited FFI boundary to liblkl (the only `unsafe` in this crate besides `syscall_raw`'s callers, which go
//! through the safe wrappers below). LKL is the Linux kernel compiled as a library (`arch/lkl`): kernel threads are
//! host threads, "user" memory is the host process's memory (no MMU in the default profile), so pointers passed to
//! `lkl_syscall` are plain host pointers that must stay valid for the duration of the call.
use std::ffi::{CStr, CString, c_char, c_int, c_long, c_uint, c_void};

#[repr(C)]
#[derive(Clone, Copy)]
pub union DiskHandle {
    pub fd: c_int,
    pub handle: *mut c_void,
}

/// `struct lkl_disk` (tools/lkl/include/lkl.h).
#[repr(C)]
pub struct LklDisk {
    pub dev: *mut c_void,
    pub h: DiskHandle,
    /// NULL selects the POSIX file-backed `lkl_dev_blk_ops` from posix-host.c.
    pub ops: *mut c_void,
}

/// Opaque `struct lkl_host_operations`; we only take its address.
#[repr(C)]
pub struct LklHostOps {
    _private: [u8; 0],
}

unsafe extern "C" {
    static mut lkl_host_ops: LklHostOps;
    fn lkl_init(ops: *mut LklHostOps) -> c_int;
    fn lkl_start_kernel(cmd_line: *const c_char, ...) -> c_int;
    fn lkl_cleanup();
    fn lkl_is_running() -> c_int;
    fn lkl_sys_halt() -> c_long;
    fn lkl_syscall(no: c_long, params: *mut c_long) -> c_long;
    fn lkl_strerror(err: c_int) -> *const c_char;
    fn lkl_disk_add(disk: *mut LklDisk) -> c_int;
    fn lkl_mount_dev(
        disk_id: c_uint,
        part: c_uint,
        fs_type: *const c_char,
        flags: c_int,
        opts: *const c_char,
        mnt_str: *mut c_char,
        mnt_str_len: c_uint,
    ) -> c_long;
    fn lkl_umount_dev(disk_id: c_uint, part: c_uint, flags: c_int, timeout_ms: c_long) -> c_long;
}

pub fn strerror(err: i64) -> String {
    let e = err.unsigned_abs() as c_int;
    // SAFETY: lkl_strerror returns a pointer to a static, NUL-terminated string for any int.
    unsafe { CStr::from_ptr(lkl_strerror(e)) }
        .to_string_lossy()
        .into_owned()
}

fn check(what: &str, r: i64) -> Result<i64, String> {
    if r < 0 {
        Err(format!("{what}: {} ({r})", strerror(r)))
    } else {
        Ok(r)
    }
}

/// Initialise the host-ops table and boot the kernel (runs start_kernel → init up to the point where LKL
/// returns control). `cmdline` is a printf format inside LKL, so '%' is refused.
pub fn boot(cmdline: &str) -> Result<(), String> {
    if cmdline.contains('%') {
        return Err("cmdline may not contain '%'".into());
    }
    let c = CString::new(cmdline).map_err(|e| e.to_string())?;
    // SAFETY: lkl_host_ops is the library's own static table; lkl_init only stores the pointer.
    check("lkl_init", unsafe { lkl_init(&raw mut lkl_host_ops) }
        as i64)?;
    // SAFETY: c is a valid NUL-terminated string without format directives, and no variadic args are read.
    check("lkl_start_kernel", unsafe { lkl_start_kernel(c.as_ptr()) }
        as i64)?;
    Ok(())
}

pub fn is_running() -> bool {
    // SAFETY: reads a flag; valid before and after boot.
    unsafe { lkl_is_running() != 0 }
}

/// Controlled shutdown: `reboot(LINUX_REBOOT_CMD_POWER_OFF)` path inside the kernel, then host-side cleanup.
pub fn halt() -> Result<(), String> {
    // SAFETY: valid after a successful boot(); LKL serialises it against running syscalls.
    check("lkl_sys_halt", unsafe { lkl_sys_halt() })?;
    // SAFETY: called once, after halt, as documented in host_ops.h.
    unsafe { lkl_cleanup() };
    Ok(())
}

/// Raw syscall with the asm-generic numbering LKL uses (NOT x86-64 numbers).
///
/// # Safety
/// Every pointer-typed argument must be valid for the access the syscall performs, for the duration of the call.
pub unsafe fn syscall_raw(nr: i64, args: [i64; 6]) -> i64 {
    let mut p: [c_long; 6] = args.map(|a| a as c_long);
    // SAFETY: p is a 6-element array as lkl_syscall expects; pointer validity is the caller's contract.
    unsafe { lkl_syscall(nr as c_long, p.as_mut_ptr()) as i64 }
}

/// One syscall argument whose memory, if any, is borrowed for the duration of the call.
pub enum Arg<'a> {
    Int(i64),
    /// Buffer the kernel only reads (write(2) data).
    In(&'a [u8]),
    /// Buffer the kernel may write, up to its length (read(2), getdents64(2), uname(2)).
    Out(&'a mut [u8]),
    /// NUL-terminated path.
    Path(&'a CStr),
}

/// LKL syscall with borrowed, typed arguments: pointer arguments come from Rust slices, so they are valid for the
/// call. The caller must pass, as the corresponding `Int` length argument, at most the slice length (abi.rs derives
/// every length from the same slice it passes).
pub fn call(nr: i64, args: [Arg<'_>; 6]) -> i64 {
    let raw = args.map(|a| match a {
        Arg::Int(v) => v,
        Arg::In(b) => b.as_ptr() as i64,
        Arg::Out(b) => b.as_mut_ptr() as i64,
        Arg::Path(p) => p.as_ptr() as i64,
    });
    // SAFETY: each pointer in `raw` comes from a borrow of lifetime 'a, which the caller holds across this call,
    // so it is valid (and, for `Out`, uniquely borrowed) until we return; lengths do not exceed the slices per the
    // documented contract; LKL syscalls complete synchronously and do not retain argument pointers.
    unsafe { syscall_raw(nr, raw) }
}

/// Attach a host *file* (a disk image created for the experiment, never a host block device) as virtio-blk.
pub fn disk_add_image(fd: i32) -> Result<u32, String> {
    let mut d = LklDisk {
        dev: std::ptr::null_mut(),
        h: DiskHandle { fd },
        ops: std::ptr::null_mut(),
    };
    // SAFETY: d is a valid lkl_disk; LKL copies what it needs (fd + ops) into its own device.
    let id = check("lkl_disk_add", unsafe { lkl_disk_add(&mut d) } as i64)?;
    Ok(id as u32)
}

pub fn mount_dev(disk_id: u32, fs: &str, opts: &str) -> Result<String, String> {
    let fs = CString::new(fs).map_err(|e| e.to_string())?;
    let opts = CString::new(opts).map_err(|e| e.to_string())?;
    let mut buf = [0 as c_char; 256];
    // SAFETY: strings are NUL-terminated; buf is writable for its stated length.
    let r = unsafe {
        lkl_mount_dev(
            disk_id,
            0,
            fs.as_ptr(),
            0,
            opts.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as c_uint,
        )
    };
    check("lkl_mount_dev", r)?;
    // SAFETY: LKL NUL-terminates the mount point inside buf.
    Ok(unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned())
}

pub fn umount_dev(disk_id: u32) -> Result<(), String> {
    // SAFETY: plain integers.
    check("lkl_umount_dev", unsafe {
        lkl_umount_dev(disk_id, 0, 0, 5000)
    })
    .map(|_| ())
}

/// Peak resident set of this process in KiB (getrusage; macOS reports bytes, Linux KiB).
pub fn max_rss_kib() -> i64 {
    // Linux: VmHWM is per address space, so it resets at execve. ru_maxrss does not reset: it also covers the
    // pre-exec copy of a forking parent (observed: a constant 401792 KiB under a Python harness, invalidating it).
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        if let Some(v) = s.lines().find_map(|l| l.strip_prefix("VmHWM:")) {
            if let Some(kib) = v.split_whitespace().next().and_then(|n| n.parse().ok()) {
                return kib;
            }
        }
    }
    // SAFETY: rusage is plain-old-data; all-zero is a valid value and getrusage only writes it.
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: ru is a valid, writable rusage out-parameter.
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    if cfg!(target_os = "macos") {
        ru.ru_maxrss / 1024
    } else {
        ru.ru_maxrss
    }
}

/// -ENOSYS stubs for the socket wrappers referenced by LKL's host library when the kernel is built without
/// CONFIG_NET (R003 `min` profile). Never called by this host; present only to satisfy the static link.
#[cfg(lkl_no_net)]
mod no_net {
    use std::ffi::c_long;
    const ENOSYS: c_long = 38;
    // SAFETY (no_mangle): these names are not defined anywhere else in a CONFIG_NET=n liblkl.a, so no symbol
    // is shadowed; the functions take no pointers and only return an error code.
    #[unsafe(no_mangle)]
    extern "C" fn lkl_sys_bind(_: c_long, _: c_long, _: c_long) -> c_long {
        -ENOSYS
    }
    #[unsafe(no_mangle)]
    extern "C" fn lkl_sys_recvmsg(_: c_long, _: c_long, _: c_long) -> c_long {
        -ENOSYS
    }
    #[unsafe(no_mangle)]
    extern "C" fn lkl_sys_sendmsg(_: c_long, _: c_long, _: c_long) -> c_long {
        -ENOSYS
    }
    #[unsafe(no_mangle)]
    extern "C" fn lkl_sys_sendto(
        _: c_long,
        _: c_long,
        _: c_long,
        _: c_long,
        _: c_long,
        _: c_long,
    ) -> c_long {
        -ENOSYS
    }
    #[unsafe(no_mangle)]
    extern "C" fn lkl_sys_socket(_: c_long, _: c_long, _: c_long) -> c_long {
        -ENOSYS
    }
}
