//! evdev input: discovers /dev/input/event* devices (virtio-input keyboard + tablet/mouse under QEMU), turns raw
//! `struct input_event`s into high-level events. No device is grabbed; reading is non-blocking.
use crate::sys::{self, ioc, IOC_READ, IOC_WRITE};

const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
pub const BTN_LEFT: u16 = 0x110;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ev {
    Key {
        code: u16,
        down: bool,
    },
    Button {
        code: u16,
        down: bool,
    },
    /// Pointer moved to an absolute screen position (already scaled).
    MoveTo {
        x: i32,
        y: i32,
    },
    /// Relative motion / wheel.
    Rel {
        dx: i32,
        dy: i32,
        wheel: i32,
    },
}

struct Dev {
    fd: i32,
    pub name: String,
    abs_x: Option<(i32, i32)>,
    abs_y: Option<(i32, i32)>,
    cur_x: i32,
    cur_y: i32,
    pending_abs: bool,
}

pub struct Input {
    devs: Vec<Dev>,
    pub screen: (i32, i32),
    /// Oldest evdev timestamp (CLOCK_MONOTONIC, ns) among events read since the last `take_ts`.
    oldest_ts_ns: Option<u64>,
}

fn evioc_bits(ev: u64, len: u64) -> u64 {
    ioc(IOC_READ, b'E' as u64, 0x20 + ev, len)
}
fn bit(buf: &[u8], n: usize) -> bool {
    buf.get(n / 8).is_some_and(|b| b & (1 << (n % 8)) != 0)
}

impl Input {
    pub fn open(screen: (i32, i32)) -> Self {
        let mut devs = Vec::new();
        if let Ok(rd) = std::fs::read_dir("/dev/input") {
            let mut names: Vec<_> = rd
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            for n in names.into_iter().filter(|n| n.starts_with("event")) {
                if let Ok(fd) = sys::open(
                    &format!("/dev/input/{n}"),
                    libc::O_RDONLY | libc::O_NONBLOCK,
                ) {
                    let mut types = [0u8; 4];
                    let mut name = [0u8; 80];
                    let _ = sys::ioctl_buf(fd, evioc_bits(0, 4), &mut types);
                    let _ = sys::ioctl_buf(fd, ioc(IOC_READ, b'E' as u64, 0x06, 80), &mut name);
                    let nm = String::from_utf8_lossy(
                        &name[..name.iter().position(|c| *c == 0).unwrap_or(0)],
                    )
                    .into_owned();
                    // Ask the kernel to stamp events with CLOCK_MONOTONIC so input->present latency can be measured in-guest.
                    let mut clk: i32 = libc::CLOCK_MONOTONIC;
                    let _ = sys::ioctl(fd, ioc(IOC_WRITE, b'E' as u64, 0xa0, 4), &mut clk);
                    let mut dev = Dev {
                        fd,
                        name: nm,
                        abs_x: None,
                        abs_y: None,
                        cur_x: 0,
                        cur_y: 0,
                        pending_abs: false,
                    };
                    if bit(&types, EV_ABS as usize) {
                        let mut ai = [0u8; 24]; // struct input_absinfo: value,min,max,fuzz,flat,res (i32 each)
                        for (axis, slot) in [(0u64, 0usize), (1, 1)] {
                            if sys::ioctl_buf(
                                fd,
                                ioc(IOC_READ, b'E' as u64, 0x40 + axis, 24),
                                &mut ai,
                            )
                            .is_ok()
                            {
                                let min = i32::from_ne_bytes(ai[4..8].try_into().unwrap_or([0; 4]));
                                let max =
                                    i32::from_ne_bytes(ai[8..12].try_into().unwrap_or([0; 4]));
                                if max > min {
                                    if slot == 0 {
                                        dev.abs_x = Some((min, max))
                                    } else {
                                        dev.abs_y = Some((min, max))
                                    }
                                }
                            }
                        }
                    }
                    if bit(&types, EV_KEY as usize)
                        || bit(&types, EV_REL as usize)
                        || dev.abs_x.is_some()
                    {
                        devs.push(dev);
                    } else {
                        sys::close(fd);
                    }
                }
            }
        }
        Self {
            devs,
            screen,
            oldest_ts_ns: None,
        }
    }

    pub fn take_ts(&mut self) -> Option<u64> {
        self.oldest_ts_ns.take()
    }

    pub fn fds(&self) -> Vec<i32> {
        self.devs.iter().map(|d| d.fd).collect()
    }
    pub fn names(&self) -> Vec<String> {
        self.devs.iter().map(|d| d.name.clone()).collect()
    }
    pub fn is_empty(&self) -> bool {
        self.devs.is_empty()
    }

    /// Drain all pending events from device `idx`.
    pub fn read(&mut self, idx: usize, out: &mut Vec<Ev>) {
        let (sw, sh) = self.screen;
        let Some(d) = self.devs.get_mut(idx) else {
            return;
        };
        let mut buf = [0u8; 24 * 64];
        loop {
            let n = match sys::read(d.fd, &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            for c in buf[..n].chunks_exact(24) {
                let sec = u64::from_ne_bytes(c[0..8].try_into().unwrap_or([0; 8]));
                let usec = u64::from_ne_bytes(c[8..16].try_into().unwrap_or([0; 8]));
                let ts = sec * 1_000_000_000 + usec * 1000;
                self.oldest_ts_ns = Some(self.oldest_ts_ns.map_or(ts, |o| o.min(ts)));
                let typ = u16::from_ne_bytes([c[16], c[17]]);
                let code = u16::from_ne_bytes([c[18], c[19]]);
                let val = i32::from_ne_bytes([c[20], c[21], c[22], c[23]]);
                match typ {
                    EV_KEY if val != 2 => {
                        let down = val == 1;
                        if (BTN_LEFT..BTN_LEFT + 3).contains(&code) {
                            out.push(Ev::Button { code, down });
                        } else {
                            out.push(Ev::Key { code, down });
                        }
                    }
                    EV_REL => match code {
                        0 => out.push(Ev::Rel { dx: val, dy: 0, wheel: 0 }),
                        1 => out.push(Ev::Rel { dx: 0, dy: val, wheel: 0 }),
                        8 => out.push(Ev::Rel { dx: 0, dy: 0, wheel: val }),
                        _ => {}
                    },
                    EV_ABS => {
                        if code == 0 {
                            if let Some((a, b)) = d.abs_x {
                                d.cur_x = ((val - a) as i64 * (sw as i64 - 1) / (b - a) as i64) as i32;
                                d.pending_abs = true;
                            }
                        } else if code == 1 {
                            if let Some((a, b)) = d.abs_y {
                                d.cur_y = ((val - a) as i64 * (sh as i64 - 1) / (b - a) as i64) as i32;
                                d.pending_abs = true;
                            }
                        }
                    }
                    0 /* EV_SYN */ if d.pending_abs => {
                        d.pending_abs = false;
                        let motion = Ev::MoveTo { x: d.cur_x, y: d.cur_y };
                        if let Some(last @ Ev::MoveTo { .. }) = out.last_mut() {
                            *last = motion;
                        } else {
                            out.push(motion);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// US-layout keycode -> character (None for non-printing keys).
pub fn keychar(code: u16, shift: bool) -> Option<char> {
    const ROW1: &str = "1234567890-=";
    const ROW1S: &str = "!@#$%^&*()_+";
    const Q: &str = "qwertyuiop[]";
    const QS: &str = "QWERTYUIOP{}";
    const A: &str = "asdfghjkl;'`";
    const AS: &str = "ASDFGHJKL:\"~";
    const Z: &str = "\\zxcvbnm,./";
    const ZS: &str = "|ZXCVBNM<>?";
    let pick = |t: &str, ts: &str, i: usize| (if shift { ts } else { t }).chars().nth(i);
    match code {
        2..=13 => pick(ROW1, ROW1S, (code - 2) as usize),
        16..=27 => pick(Q, QS, (code - 16) as usize),
        30..=41 => pick(A, AS, (code - 30) as usize),
        43..=53 => pick(Z, ZS, (code - 43) as usize),
        57 => Some(' '),
        _ => None,
    }
}

pub const KEY_ESC: u16 = 1;
pub const KEY_BACKSPACE: u16 = 14;
pub const KEY_ENTER: u16 = 28;
pub const KEY_LCTRL: u16 = 29;
pub const KEY_K: u16 = 37;
pub const KEY_LSHIFT: u16 = 42;
pub const KEY_RSHIFT: u16 = 54;
pub const KEY_RCTRL: u16 = 97;
pub const KEY_LMETA: u16 = 125;
pub const KEY_F12: u16 = 88;
pub const KEY_PAGEUP: u16 = 104;
pub const KEY_PAGEDOWN: u16 = 109;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keymap_us_layout() {
        assert_eq!(keychar(30, false), Some('a'));
        assert_eq!(keychar(30, true), Some('A'));
        assert_eq!(keychar(2, true), Some('!'));
        assert_eq!(keychar(57, false), Some(' '));
        assert_eq!(keychar(52, false), Some('.'));
        assert_eq!(keychar(53, true), Some('?'));
        assert_eq!(keychar(KEY_ENTER, false), None);
        assert_eq!(keychar(200, false), None);
    }

    #[test]
    fn evioc_numbers() {
        // EVIOCGNAME(80) = _IOC(_IOC_READ,'E',0x06,80)
        assert_eq!(ioc(IOC_READ, b'E' as u64, 0x06, 80), 0x8050_4506);
    }
}
