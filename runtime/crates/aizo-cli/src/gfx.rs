//! Host half of the graphics smoke test: parse the QMP screendump (binary PPM, P6) and compare
//! pixels against the pattern the guest drew into /dev/fb0.
use aizo_protocol::GFX_STRIPES;
use std::path::Path;

pub struct Ppm {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

pub fn parse_ppm(b: &[u8]) -> Result<Ppm, String> {
    // Header: "P6\n<w> <h>\n<max>\n" (whitespace-separated tokens, no comments from QEMU).
    let mut pos = 0;
    let mut tok = || -> Option<String> {
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let s = pos;
        while pos < b.len() && !b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        (s < pos).then(|| String::from_utf8_lossy(&b[s..pos]).into_owned())
    };
    if tok().as_deref() != Some("P6") {
        return Err("not a P6 PPM".into());
    }
    let w: usize = tok().and_then(|t| t.parse().ok()).ok_or("bad width")?;
    let h: usize = tok().and_then(|t| t.parse().ok()).ok_or("bad height")?;
    let max: usize = tok().and_then(|t| t.parse().ok()).ok_or("bad maxval")?;
    if max != 255 {
        return Err(format!("unsupported maxval {max}"));
    }
    let data = b[pos + 1..].to_vec();
    if data.len() < w * h * 3 {
        return Err(format!(
            "truncated pixel data: {} < {}",
            data.len(),
            w * h * 3
        ));
    }
    Ok(Ppm { w, h, data })
}

pub fn verify(p: &Ppm) -> Result<String, String> {
    let mut hits = 0;
    for (i, want) in GFX_STRIPES.iter().enumerate() {
        let x = (i * 2 + 1) * p.w / (GFX_STRIPES.len() * 2); // centre of band i
        for y in [p.h / 4, p.h / 2, 3 * p.h / 4] {
            let o = (y * p.w + x) * 3;
            let got = (p.data[o], p.data[o + 1], p.data[o + 2]);
            if got != *want {
                return Err(format!("pixel ({x},{y}) = {got:?}, expected {want:?}"));
            }
            hits += 1;
        }
    }
    Ok(format!(
        "{}x{} screendump matches guest-drawn stripes at {hits} sample points",
        p.w, p.h
    ))
}

pub fn verify_ppm(path: &Path) -> Result<String, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    verify(&parse_ppm(&b)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn make(w: usize, h: usize) -> Vec<u8> {
        let mut v = format!("P6\n{w} {h}\n255\n").into_bytes();
        for _ in 0..h {
            for x in 0..w {
                let (r, g, b) = GFX_STRIPES[x * 4 / w];
                v.extend([r, g, b]);
            }
        }
        v
    }
    #[test]
    fn accepts_correct_pattern() {
        assert!(verify(&parse_ppm(&make(64, 16)).unwrap()).is_ok());
    }
    #[test]
    fn rejects_wrong_pixels_and_truncation() {
        let mut b = make(64, 16);
        let n = b.len();
        b[n / 2] ^= 0xff;
        assert!(parse_ppm(&b[..40]).is_err());
        assert!(parse_ppm(b"P5\n1 1\n255\nx").is_err());
        let black = Ppm {
            w: 64,
            h: 16,
            data: vec![0; 64 * 16 * 3],
        };
        assert!(verify(&black).is_err());
    }
}
