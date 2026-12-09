//! Software rasteriser: XRGB8888 canvas with clipping, rectangles, borders and 8x16 bitmap text.
//! Palette per the AiZO visual language (opaque surfaces, restrained borders, no transparency or animation).
use crate::drm::Rect;
use crate::font::{FIRST, GLYPHS, GLYPH_H, GLYPH_W, LAST};

pub const VOID: u32 = 0x000B0D10;
pub const CARBON: u32 = 0x00171D25;
pub const STEEL: u32 = 0x00586A7D;
pub const PULSE: u32 = 0x0091B9AB;
pub const LIGHT: u32 = 0x00E8ECF0;
/// Derived tints (blends of the palette, still opaque).
pub const CARBON_HI: u32 = 0x00202935;
pub const STEEL_DIM: u32 = 0x00313D4A;

pub struct Canvas {
    pub w: i32,
    pub px: Vec<u32>,
    pub clip: Rect,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            w,
            px: vec![VOID; (w * h) as usize],
            clip: Rect::new(0, 0, w, h),
        }
    }

    pub fn fill(&mut self, r: Rect, c: u32) {
        let r = clip2(r, self.clip);
        if r.is_empty() {
            return;
        }
        for y in r.y0..r.y1 {
            let o = (y * self.w) as usize;
            self.px[o + r.x0 as usize..o + r.x1 as usize].fill(c);
        }
    }

    pub fn border(&mut self, r: Rect, c: u32) {
        self.fill(Rect { y1: r.y0 + 1, ..r }, c);
        self.fill(Rect { y0: r.y1 - 1, ..r }, c);
        self.fill(Rect { x1: r.x0 + 1, ..r }, c);
        self.fill(Rect { x0: r.x1 - 1, ..r }, c);
    }

    /// Draw text (8x16 glyphs, integer `scale`); returns the x after the last glyph.
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: u32, scale: i32) -> i32 {
        let mut cx = x;
        let gw = GLYPH_W as i32 * scale;
        let gh = GLYPH_H as i32 * scale;
        for ch in s.chars() {
            let b = if ch.is_ascii() { ch as u8 } else { b'?' };
            let b = if (FIRST..=LAST).contains(&b) { b } else { b'?' };
            if cx + gw > self.clip.x0
                && cx < self.clip.x1
                && y + gh > self.clip.y0
                && y < self.clip.y1
            {
                let g = &GLYPHS[(b - FIRST) as usize];
                for (row, bits) in g.iter().enumerate() {
                    for col in 0..GLYPH_W {
                        if bits & (0x80 >> col) != 0 {
                            self.fill(
                                Rect::new(
                                    cx + col as i32 * scale,
                                    y + row as i32 * scale,
                                    scale,
                                    scale,
                                ),
                                c,
                            );
                        }
                    }
                }
            }
            cx += gw;
        }
        cx
    }
}

pub fn text_width(s: &str, scale: i32) -> i32 {
    s.chars().count() as i32 * GLYPH_W as i32 * scale
}

fn clip2(a: Rect, b: Rect) -> Rect {
    Rect {
        x0: a.x0.max(b.x0),
        y0: a.y0.max(b.y0),
        x1: a.x1.min(b.x1),
        y1: a.y1.min(b.y1),
    }
}

/// Pointer arrow, 12x17. 'X' outline (VOID), '.' fill (LIGHT).
pub const CURSOR: [&str; 17] = [
    "X           ",
    "XX          ",
    "X.X         ",
    "X..X        ",
    "X...X       ",
    "X....X      ",
    "X.....X     ",
    "X......X    ",
    "X.......X   ",
    "X........X  ",
    "X.....XXXXX ",
    "X..X..X     ",
    "X.X X..X    ",
    "XX  X..X    ",
    "X    X..X   ",
    "     X..X   ",
    "      XX    ",
];
pub const CURSOR_W: i32 = 12;
pub const CURSOR_H: i32 = 17;

/// Paint the cursor straight into a scanout buffer (XRGB8888, byte pitch), clipped to the screen.
pub fn paint_cursor(buf: &mut [u8], pitch: usize, sw: i32, sh: i32, cx: i32, cy: i32) {
    for (row, line) in CURSOR.iter().enumerate() {
        let y = cy + row as i32;
        if y < 0 || y >= sh {
            continue;
        }
        for (col, ch) in line.bytes().enumerate() {
            let x = cx + col as i32;
            if x < 0 || x >= sw || ch == b' ' {
                continue;
            }
            let c = if ch == b'X' { VOID } else { LIGHT };
            let o = y as usize * pitch + x as usize * 4;
            buf[o..o + 4].copy_from_slice(&c.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_respects_clip() {
        let mut c = Canvas::new(10, 10);
        c.clip = Rect::new(2, 2, 3, 3);
        c.fill(Rect::new(0, 0, 10, 10), LIGHT);
        assert_eq!(c.px[0], VOID);
        assert_eq!(c.px[2 * 10 + 2], LIGHT);
        assert_eq!(c.px[5 * 10 + 5], VOID);
    }

    #[test]
    fn text_draws_pixels_and_measures() {
        let mut c = Canvas::new(64, 32);
        let end = c.text(0, 0, "A", LIGHT, 1);
        assert_eq!(end, 8);
        assert!(c.px.contains(&LIGHT));
        assert_eq!(text_width("abc", 2), 48);
    }

    #[test]
    fn cursor_is_rectangular() {
        assert!(CURSOR.iter().all(|r| r.len() == CURSOR_W as usize));
        assert_eq!(CURSOR.len() as i32, CURSOR_H);
    }
}
