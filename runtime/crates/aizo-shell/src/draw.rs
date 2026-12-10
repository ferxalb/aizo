//! Scanout cursor overlay painted directly into the DRM dumb buffer after canvas copy.

const CURSOR_OUTLINE: u32 = 0x000C_0C0E;
const CURSOR_FILL: u32 = 0x00F2_F2F5;

/// Pointer arrow, 12x17. 'X' outline (`#0C0C0E`), '.' fill (`#F2F2F5`).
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

/// Paint the cursor straight into a scanout buffer (XRGB8888 words, row stride in words), clipped to the screen.
pub fn paint_cursor(buf: &mut [u32], stride: usize, sw: i32, sh: i32, cx: i32, cy: i32) {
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
            let c = if ch == b'X' {
                CURSOR_OUTLINE
            } else {
                CURSOR_FILL
            };
            buf[y as usize * stride + x as usize] = c.to_le();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_is_rectangular() {
        assert!(CURSOR.iter().all(|r| r.len() == CURSOR_W as usize));
        assert_eq!(CURSOR.len() as i32, CURSOR_H);
    }
}
