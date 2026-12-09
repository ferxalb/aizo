//! Minimal KMS/DRM client over raw ioctls (no libdrm): connector/mode discovery, dumb buffers, modeset,
//! page flip (double buffering) and DIRTYFB (damage). Struct layouts mirror include/uapi/drm/drm_mode.h.
use crate::sys::{self, ioc, Mapping, IOC_READ, IOC_WRITE};
use std::io;

const RW: u64 = IOC_READ | IOC_WRITE;
const fn d(nr: u64, size: usize) -> u64 {
    ioc(RW, b'd' as u64, nr, size as u64)
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CardRes {
    fb_id_ptr: u64,
    crtc_id_ptr: u64,
    connector_id_ptr: u64,
    encoder_id_ptr: u64,
    count_fbs: u32,
    count_crtcs: u32,
    count_connectors: u32,
    count_encoders: u32,
    min_width: u32,
    max_width: u32,
    min_height: u32,
    max_height: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct ModeInfo {
    pub clock: u32,
    pub hdisplay: u16,
    pub hsync_start: u16,
    pub hsync_end: u16,
    pub htotal: u16,
    pub hskew: u16,
    pub vdisplay: u16,
    pub vsync_start: u16,
    pub vsync_end: u16,
    pub vtotal: u16,
    pub vscan: u16,
    pub vrefresh: u32,
    pub flags: u32,
    pub typ: u32,
    pub name: [u8; 32],
}

impl ModeInfo {
    pub fn name(&self) -> String {
        let n: Vec<u8> = self.name.iter().take_while(|c| **c != 0).copied().collect();
        String::from_utf8_lossy(&n).into_owned()
    }
    pub fn preferred(&self) -> bool {
        self.typ & 8 != 0
    }
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct GetConnector {
    encoders_ptr: u64,
    modes_ptr: u64,
    props_ptr: u64,
    prop_values_ptr: u64,
    count_modes: u32,
    count_props: u32,
    count_encoders: u32,
    encoder_id: u32,
    connector_id: u32,
    connector_type: u32,
    connector_type_id: u32,
    connection: u32,
    mm_width: u32,
    mm_height: u32,
    subpixel: u32,
    pad: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct GetEncoder {
    encoder_id: u32,
    encoder_type: u32,
    crtc_id: u32,
    possible_crtcs: u32,
    possible_clones: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Crtc {
    set_connectors_ptr: u64,
    count_connectors: u32,
    crtc_id: u32,
    fb_id: u32,
    x: u32,
    y: u32,
    gamma_size: u32,
    mode_valid: u32,
    mode: ModeInfo,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CreateDumb {
    height: u32,
    width: u32,
    bpp: u32,
    flags: u32,
    handle: u32,
    pitch: u32,
    size: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct MapDumb {
    handle: u32,
    pad: u32,
    offset: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FbCmd {
    fb_id: u32,
    width: u32,
    height: u32,
    pitch: u32,
    bpp: u32,
    depth: u32,
    handle: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct ClipRect {
    x1: u16,
    y1: u16,
    x2: u16,
    y2: u16,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FbDirty {
    fb_id: u32,
    flags: u32,
    color: u32,
    num_clips: u32,
    clips_ptr: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct PageFlip {
    crtc_id: u32,
    fb_id: u32,
    flags: u32,
    reserved: u32,
    user_data: u64,
}

const GETRESOURCES: u64 = d(0xA0, std::mem::size_of::<CardRes>());
const GETCRTC: u64 = d(0xA1, std::mem::size_of::<Crtc>());
const SETCRTC: u64 = d(0xA2, std::mem::size_of::<Crtc>());
const GETENCODER: u64 = d(0xA6, std::mem::size_of::<GetEncoder>());
const GETCONNECTOR: u64 = d(0xA7, std::mem::size_of::<GetConnector>());
const ADDFB: u64 = d(0xAE, std::mem::size_of::<FbCmd>());
const PAGE_FLIP: u64 = d(0xB0, std::mem::size_of::<PageFlip>());
const DIRTYFB: u64 = d(0xB1, std::mem::size_of::<FbDirty>());
const CREATE_DUMB: u64 = d(0xB2, std::mem::size_of::<CreateDumb>());
const MAP_DUMB: u64 = d(0xB3, std::mem::size_of::<MapDumb>());
const SET_MASTER: u64 = ioc(0, b'd' as u64, 0x1E, 0);
const PAGE_FLIP_EVENT: u32 = 1;

/// Axis-aligned rectangle, half-open [x0,x1) x [y0,y1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn union(self, o: Rect) -> Rect {
        if self.is_empty() {
            return o;
        }
        if o.is_empty() {
            return self;
        }
        Rect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
    pub fn clip(self, w: i32, h: i32) -> Rect {
        Rect {
            x0: self.x0.max(0),
            y0: self.y0.max(0),
            x1: self.x1.min(w),
            y1: self.y1.min(h),
        }
    }
    #[cfg(test)]
    pub fn area(&self) -> u64 {
        if self.is_empty() {
            0
        } else {
            ((self.x1 - self.x0) as u64) * ((self.y1 - self.y0) as u64)
        }
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }
}

struct Buf {
    fb_id: u32,
    map: Mapping,
    /// Region of this buffer that is stale relative to the canvas (buffer-age tracking for double buffering).
    stale: Rect,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PresentMode {
    /// Two buffers + page flip; damage = union(current, what the other buffer is missing).
    Flip,
    /// Single scanout buffer + DRM_IOCTL_MODE_DIRTYFB clip.
    Dirty,
}

pub struct Display {
    fd: i32,
    pub width: u32,
    pub height: u32,
    pub pitch: usize,
    pub mode_name: String,
    pub connector_modes: Vec<String>,
    crtc_id: u32,
    bufs: Vec<Buf>,
    front: usize,
    pub mode: PresentMode,
    pub flips: u64,
    pub bytes_copied: u64,
    pub full_frame_bytes: u64,
}

fn getptr<T>(v: &mut [T]) -> u64 {
    v.as_mut_ptr() as u64
}

impl Display {
    /// Open the first usable /dev/dri/card*, pick the connected connector's preferred mode (or `want` = "WxH"),
    /// create buffers and perform the initial modeset.
    pub fn open(want: Option<(u32, u32)>, mode: PresentMode) -> io::Result<Self> {
        let mut last = io::Error::from(io::ErrorKind::NotFound);
        for n in 0..4 {
            match sys::open(&format!("/dev/dri/card{n}"), libc::O_RDWR) {
                Ok(fd) => match Self::setup(fd, want, mode) {
                    Ok(d) => return Ok(d),
                    Err(e) => {
                        sys::close(fd);
                        last = e;
                    }
                },
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn setup(fd: i32, want: Option<(u32, u32)>, mode: PresentMode) -> io::Result<Self> {
        let mut ign = [0u8; 0];
        let _ = sys::ioctl_buf(fd, SET_MASTER, &mut ign); // best effort: only the first opener needs it
        let mut res = CardRes::default();
        sys::ioctl(fd, GETRESOURCES, &mut res)?;
        let mut crtcs = vec![0u32; res.count_crtcs as usize];
        let mut conns = vec![0u32; res.count_connectors as usize];
        let mut res2 = CardRes {
            count_crtcs: res.count_crtcs,
            count_connectors: res.count_connectors,
            crtc_id_ptr: getptr(&mut crtcs),
            connector_id_ptr: getptr(&mut conns),
            ..Default::default()
        };
        sys::ioctl(fd, GETRESOURCES, &mut res2)?;
        let bad = |m: &str| io::Error::new(io::ErrorKind::NotFound, m.to_string());
        // Find a connected connector with at least one mode.
        let mut chosen = None;
        for &cid in &conns {
            let mut c = GetConnector {
                connector_id: cid,
                ..Default::default()
            };
            sys::ioctl(fd, GETCONNECTOR, &mut c)?;
            if c.connection != 1 || c.count_modes == 0 {
                continue;
            }
            let mut modes = vec![ModeInfo::default(); c.count_modes as usize];
            let mut c2 = GetConnector {
                connector_id: cid,
                count_modes: c.count_modes,
                modes_ptr: getptr(&mut modes),
                ..Default::default()
            };
            sys::ioctl(fd, GETCONNECTOR, &mut c2)?;
            chosen = Some((cid, c2.encoder_id, modes));
            break;
        }
        let (cid, enc_id, modes) = chosen.ok_or_else(|| bad("no connected connector"))?;
        let pick = want
            .and_then(|(w, h)| {
                modes
                    .iter()
                    .find(|m| m.hdisplay as u32 == w && m.vdisplay as u32 == h)
            })
            .or_else(|| modes.iter().find(|m| m.preferred()))
            .or(modes.first())
            .copied()
            .ok_or_else(|| bad("no modes"))?;
        let mut enc = GetEncoder {
            encoder_id: enc_id,
            ..Default::default()
        };
        let crtc_id =
            if enc_id != 0 && sys::ioctl(fd, GETENCODER, &mut enc).is_ok() && enc.crtc_id != 0 {
                enc.crtc_id
            } else {
                *crtcs.first().ok_or_else(|| bad("no crtc"))?
            };
        let (w, h) = (pick.hdisplay as u32, pick.vdisplay as u32);
        let nbuf = if mode == PresentMode::Flip { 2 } else { 1 };
        let mut bufs = Vec::new();
        let mut pitch = 0usize;
        for _ in 0..nbuf {
            let mut cd = CreateDumb {
                width: w,
                height: h,
                bpp: 32,
                ..Default::default()
            };
            sys::ioctl(fd, CREATE_DUMB, &mut cd)?;
            let mut fb = FbCmd {
                width: w,
                height: h,
                pitch: cd.pitch,
                bpp: 32,
                depth: 24,
                handle: cd.handle,
                ..Default::default()
            };
            sys::ioctl(fd, ADDFB, &mut fb)?;
            let mut md = MapDumb {
                handle: cd.handle,
                ..Default::default()
            };
            sys::ioctl(fd, MAP_DUMB, &mut md)?;
            let mut map = Mapping::new(fd, md.offset, cd.size as usize)?;
            map.as_mut_slice().fill(0);
            pitch = cd.pitch as usize;
            bufs.push(Buf {
                fb_id: fb.fb_id,
                map,
                stale: Rect::new(0, 0, w as i32, h as i32),
            });
        }
        let mut cids = [cid];
        let mut crtc = Crtc {
            set_connectors_ptr: getptr(&mut cids),
            count_connectors: 1,
            crtc_id,
            fb_id: bufs[0].fb_id,
            mode_valid: 1,
            mode: pick,
            ..Default::default()
        };
        sys::ioctl(fd, SETCRTC, &mut crtc)?;
        Ok(Self {
            fd,
            width: w,
            height: h,
            pitch,
            mode_name: pick.name(),
            connector_modes: modes.iter().map(|m| m.name()).collect(),
            crtc_id,
            bufs,
            front: 0,
            mode,
            flips: 0,
            bytes_copied: 0,
            full_frame_bytes: (pitch as u64) * (h as u64),
        })
    }

    /// Copy `damage` from the canvas (XRGB8888 pixels, row stride = width) into the back buffer, let `overlay` draw
    /// on top (cursor), and make it visible. Returns bytes copied.
    pub fn present(
        &mut self,
        canvas: &[u32],
        damage: Rect,
        overlay: &mut dyn FnMut(&mut [u8], usize),
    ) -> io::Result<u64> {
        let (w, h) = (self.width as i32, self.height as i32);
        let damage = damage.clip(w, h);
        match self.mode {
            PresentMode::Dirty => {
                let pitch = self.pitch;
                let b = &mut self.bufs[0];
                let bytes = copy_rect(canvas, w as usize, b.map.as_mut_slice(), pitch, damage);
                overlay(b.map.as_mut_slice(), pitch);
                let mut clip = ClipRect {
                    x1: damage.x0 as u16,
                    y1: damage.y0 as u16,
                    x2: damage.x1 as u16,
                    y2: damage.y1 as u16,
                };
                if !damage.is_empty() {
                    let mut dirty = FbDirty {
                        fb_id: b.fb_id,
                        num_clips: 1,
                        clips_ptr: &mut clip as *mut ClipRect as u64,
                        ..Default::default()
                    };
                    sys::ioctl(self.fd, DIRTYFB, &mut dirty)?;
                }
                self.bytes_copied += bytes;
                Ok(bytes)
            }
            PresentMode::Flip => {
                let back = 1 - self.front;
                let pitch = self.pitch;
                // Back buffer is missing everything drawn since it was last shown (b.stale) plus this frame.
                let region = self.bufs[back].stale.union(damage).clip(w, h);
                let bytes = copy_rect(
                    canvas,
                    w as usize,
                    self.bufs[back].map.as_mut_slice(),
                    pitch,
                    region,
                );
                overlay(self.bufs[back].map.as_mut_slice(), pitch);
                let mut pf = PageFlip {
                    crtc_id: self.crtc_id,
                    fb_id: self.bufs[back].fb_id,
                    flags: PAGE_FLIP_EVENT,
                    ..Default::default()
                };
                sys::ioctl(self.fd, PAGE_FLIP, &mut pf)?;
                self.wait_flip();
                // The old front now lacks this frame's damage; the new front is fully current.
                self.bufs[self.front].stale = damage;
                self.bufs[back].stale = Rect::default();
                self.front = back;
                self.flips += 1;
                self.bytes_copied += bytes;
                Ok(bytes)
            }
        }
    }

    fn wait_flip(&self) {
        let mut ev = [0u8; 64];
        for _ in 0..50 {
            if sys::poll(&[self.fd], 100).is_empty() {
                continue;
            }
            // drm_event header: type u32, length u32; DRM_EVENT_FLIP_COMPLETE = 2
            if sys::read(self.fd, &mut ev).unwrap_or(0) >= 8 {
                return;
            }
        }
    }

    /// Read back the committed CRTC mode (validation helper).
    pub fn crtc_size(&self) -> Option<(u32, u32)> {
        let mut c = Crtc {
            crtc_id: self.crtc_id,
            ..Default::default()
        };
        sys::ioctl(self.fd, GETCRTC, &mut c).ok()?;
        (c.mode_valid != 0).then_some((c.mode.hdisplay as u32, c.mode.vdisplay as u32))
    }
}

/// Copy `r` from a XRGB canvas (stride = `cw` pixels) to a buffer with byte pitch `pitch`. Returns bytes copied.
pub fn copy_rect(canvas: &[u32], cw: usize, dst: &mut [u8], pitch: usize, r: Rect) -> u64 {
    if r.is_empty() {
        return 0;
    }
    let (x0, x1) = (r.x0 as usize, r.x1 as usize);
    let mut n = 0u64;
    for y in r.y0 as usize..r.y1 as usize {
        let src = &canvas[y * cw + x0..y * cw + x1];
        let d = &mut dst[y * pitch + x0 * 4..y * pitch + x1 * 4];
        for (px, o) in src.iter().zip(d.chunks_exact_mut(4)) {
            o.copy_from_slice(&px.to_le_bytes());
        }
        n += ((x1 - x0) * 4) as u64;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uapi_struct_sizes_match_kernel() {
        assert_eq!(std::mem::size_of::<CardRes>(), 64);
        assert_eq!(std::mem::size_of::<ModeInfo>(), 68);
        assert_eq!(std::mem::size_of::<GetConnector>(), 80);
        assert_eq!(std::mem::size_of::<GetEncoder>(), 20);
        assert_eq!(std::mem::size_of::<Crtc>(), 104);
        assert_eq!(std::mem::size_of::<CreateDumb>(), 32);
        assert_eq!(std::mem::size_of::<MapDumb>(), 16);
        assert_eq!(std::mem::size_of::<FbCmd>(), 28);
        assert_eq!(std::mem::size_of::<FbDirty>(), 24);
        assert_eq!(std::mem::size_of::<PageFlip>(), 24);
    }

    #[test]
    fn ioctl_numbers_match_drm_h() {
        // DRM_IOCTL_MODE_GETRESOURCES = DRM_IOWR(0xA0, struct drm_mode_card_res) = 0xC04064A0
        assert_eq!(GETRESOURCES, 0xC040_64A0);
        assert_eq!(CREATE_DUMB, 0xC020_64B2);
        assert_eq!(SETCRTC, 0xC068_64A2);
    }

    #[test]
    fn rect_union_clip_area() {
        let a = Rect::new(10, 10, 10, 10);
        let b = Rect::new(30, 5, 5, 5);
        assert_eq!(
            a.union(b),
            Rect {
                x0: 10,
                y0: 5,
                x1: 35,
                y1: 20
            }
        );
        assert_eq!(Rect::default().union(a), a);
        assert_eq!(
            Rect::new(-5, -5, 10, 10).clip(100, 100),
            Rect {
                x0: 0,
                y0: 0,
                x1: 5,
                y1: 5
            }
        );
        assert_eq!(Rect::new(0, 0, 4, 3).area(), 12);
        assert!(Rect::default().is_empty());
    }

    #[test]
    fn copy_rect_copies_only_the_damage() {
        let cw = 4usize;
        let canvas: Vec<u32> = (0..16).collect();
        let mut dst = vec![0xAAu8; 4 * 4 * 4];
        let n = copy_rect(&canvas, cw, &mut dst, 16, Rect::new(1, 1, 2, 2));
        assert_eq!(n, 16);
        assert_eq!(dst[0], 0xAA); // outside damage untouched
        assert_eq!(&dst[16 + 4..16 + 8], &5u32.to_le_bytes());
    }
}
