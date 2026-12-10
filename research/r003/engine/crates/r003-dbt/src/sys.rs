//! Audited host boundary of the execution engine: every `unsafe` block of r003-dbt lives here.
//!
//! What crosses this boundary:
//! * fixed-address anonymous mappings for the guest image, its stack and the code cache (POSIX `mmap`);
//! * raw reads/writes of guest memory (the guest shares the host address space: NO isolation, trusted code only);
//! * the jump into generated code (`enter`) and the 5-byte patch that chains two translated blocks;
//! * CPU feature queries (CPUID/XGETBV) used to pick the XSAVE component mask.
//!
//! Platform split: POSIX calls only (Linux and Darwin share them). Darwin differences are isolated here:
//! no `MAP_FIXED_NOREPLACE` (we pass a hint and verify), and `MAP_JIT` is not used because this research binary
//! is not built with the hardened runtime (a signed product build would need MAP_JIT + pthread_jit_write_protect).
#![allow(clippy::missing_safety_doc)]

use std::io;

#[derive(Debug, Clone, Copy)]
pub struct Protection {
    pub r: bool,
    pub w: bool,
    pub x: bool,
}

fn prot_bits(p: Protection) -> libc::c_int {
    (if p.r { libc::PROT_READ } else { 0 })
        | (if p.w { libc::PROT_WRITE } else { 0 })
        | (if p.x { libc::PROT_EXEC } else { 0 })
}

/// Map `len` bytes of zeroed anonymous memory exactly at `addr` (page aligned) or fail. Never replaces an existing
/// mapping: Linux uses MAP_FIXED_NOREPLACE; elsewhere the address is a hint and a different result is unmapped.
pub fn map_fixed(addr: u64, len: u64, p: Protection) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_FIXED_NOREPLACE;
    #[cfg(not(target_os = "linux"))]
    let flags = libc::MAP_PRIVATE | libc::MAP_ANON;
    // SAFETY: anonymous mapping; with NOREPLACE (or a mere hint) no existing mapping can be clobbered.
    let r = unsafe {
        libc::mmap(
            addr as *mut libc::c_void,
            len as usize,
            prot_bits(p),
            flags,
            -1,
            0,
        )
    };
    if r == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    if r as u64 != addr {
        // SAFETY: r/len is the mapping the kernel just created for us.
        unsafe { libc::munmap(r, len as usize) };
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            format!("could not map {addr:#x}+{len:#x} (got {:#x})", r as u64),
        ));
    }
    Ok(())
}

/// Anonymous mapping anywhere.
pub fn map_any(len: u64, p: Protection) -> io::Result<u64> {
    #[cfg(target_os = "linux")]
    let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;
    #[cfg(not(target_os = "linux"))]
    let flags = libc::MAP_PRIVATE | libc::MAP_ANON;
    // SAFETY: anonymous mapping at a kernel-chosen address.
    let r = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len as usize,
            prot_bits(p),
            flags,
            -1,
            0,
        )
    };
    if r == libc::MAP_FAILED {
        Err(io::Error::last_os_error())
    } else {
        Ok(r as u64)
    }
}

/// Unmap a range previously returned by `map_fixed`/`map_any` (or by the guest's own mmap emulation).
pub fn unmap(addr: u64, len: u64) -> io::Result<()> {
    // SAFETY: callers only pass ranges this engine mapped for the guest; the guest owns them.
    if unsafe { libc::munmap(addr as *mut libc::c_void, len as usize) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn protect(addr: u64, len: u64, p: Protection) -> io::Result<()> {
    // SAFETY: changes protection of an engine-owned guest range.
    if unsafe { libc::mprotect(addr as *mut libc::c_void, len as usize, prot_bits(p)) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Copy host bytes into guest memory.
///
/// # Safety
/// `[addr, addr+data.len())` must be a writable mapping owned by the engine.
pub unsafe fn write_guest(addr: u64, data: &[u8]) {
    // SAFETY: caller guarantees the destination; source is a valid slice; ranges cannot overlap.
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), addr as *mut u8, data.len()) }
}

/// Borrow guest bytes (for decoding or for syscall buffers).
///
/// # Safety
/// `[addr, addr+len)` must be readable for the lifetime of the returned slice, and not concurrently written.
pub unsafe fn guest_slice<'a>(addr: u64, len: usize) -> &'a [u8] {
    // SAFETY: caller contract above.
    unsafe { std::slice::from_raw_parts(addr as *const u8, len) }
}

/// Mutable view of guest bytes.
///
/// # Safety
/// `[addr, addr+len)` must be writable and not aliased for the lifetime of the returned slice.
pub unsafe fn guest_slice_mut<'a>(addr: u64, len: usize) -> &'a mut [u8] {
    // SAFETY: caller contract above.
    unsafe { std::slice::from_raw_parts_mut(addr as *mut u8, len) }
}

/// Run generated code: `entry` is the engine's own enter-trampoline (no arguments, returns when translated code
/// exits to the dispatcher).
///
/// # Safety
/// `entry` must point to a trampoline produced by `crate::emit::trampolines` in an executable mapping, and the
/// context it references must be fully initialised.
pub unsafe fn enter(entry: u64) {
    // SAFETY: the trampoline is a valid `extern "C" fn()` that saves/restores all callee-saved state.
    let f: extern "C" fn() = unsafe { std::mem::transmute::<u64, extern "C" fn()>(entry) };
    f()
}

/// Patch a 5-byte `jmp rel32` at `site` (block chaining). `site` must start an exit stub whose first instruction
/// is at least 5 bytes long, so no partial instruction is ever left behind.
///
/// # Safety
/// `site` must be an exit-stub patch site inside the engine's code cache, and `target` translated code within ±2 GiB.
pub unsafe fn patch_jmp(site: u64, target: u64) {
    let rel = (target as i64 - (site as i64 + 5)) as i32;
    let mut b = [0u8; 5];
    b[0] = 0xE9;
    b[1..].copy_from_slice(&rel.to_le_bytes());
    // SAFETY: the code cache is mapped RWX and single-threaded; caller guarantees site validity.
    unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), site as *mut u8, 5) }
}

/// XSAVE component mask to preserve guest FP/SSE/AVX state across exits: XCR0 & (x87|SSE|AVX).
pub fn xsave_mask() -> Option<u64> {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{__cpuid, _xgetbv};
        let l1 = __cpuid(1); // leaf 1 exists on every x86-64 CPU (safe intrinsic)
        let osxsave = l1.ecx & (1 << 27) != 0;
        if !osxsave {
            return None;
        }
        // SAFETY: XGETBV is available when CPUID.1:ECX.OSXSAVE is set (checked above).
        let xcr0 = unsafe { _xgetbv(0) };
        Some(xcr0 & 0x7)
    }
    #[cfg(not(target_arch = "x86_64"))]
    None
}

/// CPU has AVX2 usable by user code (for selecting SIMD benchmark variants).
pub fn has_avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// Host `write(2)` for passthrough file descriptors.
pub fn host_write(fd: i32, buf: &[u8]) -> isize {
    // SAFETY: buf is a valid slice for the call's duration.
    unsafe { libc::write(fd, buf.as_ptr() as *const libc::c_void, buf.len()) }
}

pub fn host_read(fd: i32, buf: &mut [u8]) -> isize {
    // SAFETY: buf is a valid writable slice for the call's duration.
    unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) }
}

pub fn last_errno() -> i32 {
    io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// (seconds, nanoseconds) of CLOCK_MONOTONIC or CLOCK_REALTIME.
pub fn host_clock(realtime: bool) -> (i64, i64) {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let id = if realtime {
        libc::CLOCK_REALTIME
    } else {
        libc::CLOCK_MONOTONIC
    };
    // SAFETY: ts is a valid out-parameter.
    unsafe { libc::clock_gettime(id, &mut ts) };
    #[allow(clippy::unnecessary_cast)] // time_t / c_long are not i64 on every POSIX target
    (ts.tv_sec as i64, ts.tv_nsec as i64)
}

/// An engine-owned mapping with bounds-checked accessors (safe interface over raw memory). Unmapped on drop.
pub struct Region {
    pub base: u64,
    pub len: u64,
}

impl Region {
    pub fn fixed(addr: u64, len: u64, p: Protection) -> io::Result<Region> {
        map_fixed(addr, len, p)?;
        Ok(Region { base: addr, len })
    }
    pub fn anywhere(len: u64, p: Protection) -> io::Result<Region> {
        Ok(Region {
            base: map_any(len, p)?,
            len,
        })
    }
    fn check(&self, off: u64, n: u64) {
        assert!(
            off.checked_add(n).is_some_and(|e| e <= self.len),
            "region access {off:#x}+{n} outside {:#x}",
            self.len
        );
    }
    pub fn read_u64(&self, off: u64) -> u64 {
        self.check(off, 8);
        // SAFETY: bounds checked against our own live mapping; unaligned read is allowed.
        unsafe { std::ptr::read_unaligned((self.base + off) as *const u64) }
    }
    pub fn write_u64(&self, off: u64, v: u64) {
        self.check(off, 8);
        // SAFETY: bounds checked against our own live, writable mapping.
        unsafe { std::ptr::write_unaligned((self.base + off) as *mut u64, v) }
    }
    pub fn write_bytes(&self, off: u64, b: &[u8]) {
        self.check(off, b.len() as u64);
        // SAFETY: bounds checked; source is a valid slice.
        unsafe { write_guest(self.base + off, b) }
    }
    pub fn fill_zero(&self, off: u64, n: u64) {
        self.check(off, n);
        // SAFETY: bounds checked against our own writable mapping.
        unsafe { std::ptr::write_bytes((self.base + off) as *mut u8, 0, n as usize) }
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        let _ = unmap(self.base, self.len);
    }
}

/// Guest address space bookkeeping: every range the guest may touch through a syscall buffer is listed here, so a
/// guest pointer is validated before the host dereferences it. (Not an isolation boundary: guest *code* can still
/// touch any host memory directly. This only keeps the syscall layer from faulting on bad pointers.)
#[derive(Default)]
pub struct GuestMem {
    pub regions: Vec<Region>,
}

impl GuestMem {
    pub fn add(&mut self, r: Region) {
        self.regions.push(r);
    }
    pub fn contains(&self, addr: u64, len: u64) -> bool {
        let Some(end) = addr.checked_add(len) else {
            return false;
        };
        len == 0
            || self
                .regions
                .iter()
                .any(|r| addr >= r.base && end <= r.base + r.len)
    }
    pub fn slice(&self, addr: u64, len: u64) -> Option<&[u8]> {
        // SAFETY: the range lies entirely inside one live engine-owned mapping (checked); the guest is not
        // running while the dispatcher handles a syscall, so nothing writes it concurrently.
        self.contains(addr, len)
            .then(|| unsafe { guest_slice(addr, len as usize) })
    }
    pub fn slice_mut(&mut self, addr: u64, len: u64) -> Option<&mut [u8]> {
        // SAFETY: as above, and &mut self prevents a second live borrow through this GuestMem.
        self.contains(addr, len)
            .then(|| unsafe { guest_slice_mut(addr, len as usize) })
    }
    /// NUL-terminated guest string (bounded).
    pub fn cstr(&self, addr: u64, max: u64) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        for k in 0..max {
            let b = *self.slice(addr + k, 1)?.first()?;
            if b == 0 {
                return Some(out);
            }
            out.push(b);
        }
        None
    }
    pub fn remove(&mut self, addr: u64, len: u64) -> bool {
        if let Some(i) = self
            .regions
            .iter()
            .position(|r| r.base == addr && r.len == len)
        {
            self.regions.remove(i); // Drop unmaps
            true
        } else {
            false
        }
    }
}

/// Chain an exit stub to translated code (checked wrapper over `patch_jmp`).
pub fn chain(cache: &Region, cursor: u64, site: u64, host: u64) {
    assert!(
        site >= cache.base && site + 5 <= cursor,
        "patch site outside the used code cache"
    );
    assert!(
        host >= cache.base && host < cursor,
        "chain target outside the used code cache"
    );
    // SAFETY: both addresses are inside the live RWX code cache (asserted); the engine only passes exit-stub
    // starts recorded from BlockEncoder offsets, whose first instruction is a 7-byte store (>= 5 bytes).
    unsafe { patch_jmp(site, host) }
}

/// Enter translated code through the enter-trampoline at `entry` (checked wrapper over `enter`).
pub fn run_translated(cache: &Region, entry: u64) {
    assert!(entry >= cache.base && entry < cache.base + cache.len);
    // SAFETY: `entry` is the trampoline emitted by emit::trampolines into this cache; the engine initialises the
    // context (target, GPRs, XSAVE area and mask, table pointer) before every call.
    unsafe { enter(entry) }
}
