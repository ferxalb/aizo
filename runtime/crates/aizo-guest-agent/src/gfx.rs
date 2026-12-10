//! Graphical smoke test, guest half: draw the stripe pattern into /dev/fb0 (virtio-gpu fbdev).
//! The host half (QMP screendump + pixel comparison) lives in aizo-cli.
use crate::sys;
use aizo_protocol::{Check, GFX_STRIPES, TestReport};
use std::io::Write;
use std::os::fd::AsRawFd;

const FBIOGET_VSCREENINFO: u64 = 0x4600;
const FBIOGET_FSCREENINFO: u64 = 0x4602;
const FBIOPUT_VSCREENINFO: u64 = 0x4601;

fn u32at(b: &[u8], o: usize) -> u32 {
    u32::from_ne_bytes(b[o..o + 4].try_into().unwrap())
}

pub fn run() -> TestReport {
    let mut checks = Vec::new();
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/fb0");
    let Ok(mut f) = f else {
        checks.push(Check::new("fb0_open", false, format!("{}", f.unwrap_err())));
        return TestReport::from_checks("gfx", checks, vec![]);
    };
    checks.push(Check::new("fb0_open", true, "/dev/fb0"));
    let (mut var, mut fix) = ([0u8; 256], [0u8; 256]);
    if sys::ioctl_read(f.as_raw_fd(), FBIOGET_VSCREENINFO, &mut var).is_err()
        || sys::ioctl_read(f.as_raw_fd(), FBIOGET_FSCREENINFO, &mut fix).is_err()
    {
        checks.push(Check::new("fb_ioctl", false, "FBIOGET_*SCREENINFO failed"));
        return TestReport::from_checks("gfx", checks, vec![]);
    }
    // Without a VT/fbcon nothing commits the initial modeset; set_var with the current mode does.
    var[84..88].copy_from_slice(&(128u32).to_ne_bytes()); // activate = FB_ACTIVATE_NOW | FB_ACTIVATE_FORCE (identical mode is otherwise skipped)
    let put = sys::ioctl_read(f.as_raw_fd(), FBIOPUT_VSCREENINFO, &mut var);
    checks.push(Check::new("fb_modeset", put.is_ok(), format!("{put:?}")));
    let (xres, yres, bpp) = (
        u32at(&var, 0) as usize,
        u32at(&var, 4) as usize,
        u32at(&var, 24),
    );
    let (ro, go, bo) = (u32at(&var, 32), u32at(&var, 44), u32at(&var, 56));
    let stride = u32at(&fix, 48) as usize;
    checks.push(Check::new(
        "fb_geometry",
        xres > 0 && yres > 0 && bpp == 32 && stride >= xres * 4,
        format!("{xres}x{yres} {bpp}bpp stride={stride} r/g/b offsets={ro}/{go}/{bo}"),
    ));
    if bpp != 32 || xres == 0 || stride < xres * 4 {
        return TestReport::from_checks("gfx", checks, vec![]);
    }
    let mut row = vec![0u8; stride];
    for x in 0..xres {
        let (r, g, b) = GFX_STRIPES[(x * GFX_STRIPES.len() / xres).min(GFX_STRIPES.len() - 1)];
        let px = ((r as u32) << ro) | ((g as u32) << go) | ((b as u32) << bo);
        row[x * 4..x * 4 + 4].copy_from_slice(&px.to_ne_bytes());
    }
    let mut frame = Vec::with_capacity(stride * yres);
    for _ in 0..yres {
        frame.extend_from_slice(&row);
    }
    let ok = f.write_all(&frame).and_then(|_| f.flush()).is_ok();
    checks.push(Check::new(
        "fb_draw",
        ok,
        format!("{} bytes written", frame.len()),
    ));
    TestReport::from_checks("gfx", checks, vec![])
}
