//! Typography engine: OpenMono (primary system/chrome/console) + Inter (proportional long-form)
//! via `ab_glyph`, with bounded glyph caching, consistent baselines, clipping, kerning,
//! and automatic fallback to the built-in 8x16 bitmap font.

use crate::bitmap_font;
use crate::surface::Surface;
use crate::tokens::Color;
use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontFamily {
    /// OpenMono by Anomaly (SIL OFL 1.1) — primary system chrome, menus, titles, console, technical UI.
    Mono,
    /// Inter by Rasmus Andersson (SIL OFL 1.1) — proportional long-form text and descriptions.
    Sans,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontWeight {
    Regular,
    SemiBold,
}

/// Standardized typographic scale (px).
pub struct TypeScale;
impl TypeScale {
    pub const DISPLAY: f32 = 24.0;
    pub const TITLE: f32 = 18.0;
    pub const HEADING: f32 = 15.0;
    pub const BODY: f32 = 13.5;
    pub const UI: f32 = 13.0;
    pub const LABEL: f32 = 12.0;
    pub const CAPTION: f32 = 11.0;
    pub const MONO: f32 = 13.0;
    pub const MONO_SM: f32 = 11.5;
}

#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub family: FontFamily,
    pub weight: FontWeight,
    pub size: f32,
}

impl TextStyle {
    pub const fn new(family: FontFamily, weight: FontWeight, size: f32) -> Self {
        Self {
            family,
            weight,
            size,
        }
    }

    pub const fn mono(size: f32) -> Self {
        Self::new(FontFamily::Mono, FontWeight::Regular, size)
    }

    pub const fn mono_semibold(size: f32) -> Self {
        Self::new(FontFamily::Mono, FontWeight::SemiBold, size)
    }

    pub const fn sans(size: f32) -> Self {
        Self::new(FontFamily::Sans, FontWeight::Regular, size)
    }

    pub const fn sans_semibold(size: f32) -> Self {
        Self::new(FontFamily::Sans, FontWeight::SemiBold, size)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LineMetrics {
    pub ascent: i32,
    pub descent: i32,
    pub line_height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GlyphKey {
    slot: u8,
    px_tenths: u16,
    ch: char,
}

struct CachedGlyph {
    x_off: i32,
    y_off: i32,
    w: usize,
    h: usize,
    advance: f32,
    alpha: Vec<u8>,
}

const MAX_CACHED_GLYPHS: usize = 2048;

/// Font loader, metrics calculator, and bounded antialiased glyph cache.
pub struct FontEngine {
    /// Slots: 0 = Mono Regular, 1 = Mono SemiBold, 2 = Sans Regular, 3 = Sans SemiBold
    faces: [Option<FontVec>; 4],
    cache: HashMap<GlyphKey, CachedGlyph>,
    fifo: VecDeque<GlyphKey>,
    pub loaded_count: usize,
    pub glyph_hits: u64,
    pub glyph_misses: u64,
}

impl Default for FontEngine {
    fn default() -> Self {
        Self::load_system()
    }
}

impl FontEngine {
    /// Load OpenMono and Inter from standard search paths (`AIZO_FONT_DIR`, `/usr/share/fonts/aizo`,
    /// workspace `graphics/fonts`). Missing files gracefully fall back to remaining faces or 8x16 bitmap.
    pub fn load_system() -> Self {
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Ok(env_dir) = std::env::var("AIZO_FONT_DIR") {
            dirs.push(PathBuf::from(env_dir));
        }
        dirs.push(PathBuf::from("/usr/share/fonts/aizo"));
        dirs.push(PathBuf::from("graphics/fonts"));
        dirs.push(PathBuf::from("../graphics/fonts"));
        dirs.push(PathBuf::from("../../graphics/fonts"));
        dirs.push(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../graphics/fonts"
        )));

        let names = [
            "OpenMono-Regular.ttf",
            "OpenMono-SemiBold.ttf",
            "Inter-Regular.ttf",
            "Inter-SemiBold.ttf",
        ];
        let mut faces: [Option<FontVec>; 4] = [None, None, None, None];
        let mut loaded_count = 0usize;

        for (slot, file) in names.iter().enumerate() {
            for dir in &dirs {
                let p = dir.join(file);
                if let Some(fv) = load_ttf(&p) {
                    faces[slot] = Some(fv);
                    loaded_count += 1;
                    break;
                }
            }
        }

        Self {
            faces,
            cache: HashMap::with_capacity(256),
            fifo: VecDeque::with_capacity(256),
            loaded_count,
            glyph_hits: 0,
            glyph_misses: 0,
        }
    }

    pub fn from_dir(dir: &Path) -> Self {
        let names = [
            "OpenMono-Regular.ttf",
            "OpenMono-SemiBold.ttf",
            "Inter-Regular.ttf",
            "Inter-SemiBold.ttf",
        ];
        let mut faces: [Option<FontVec>; 4] = [None, None, None, None];
        let mut loaded_count = 0usize;
        for (slot, file) in names.iter().enumerate() {
            if let Some(fv) = load_ttf(&dir.join(file)) {
                faces[slot] = Some(fv);
                loaded_count += 1;
            }
        }
        Self {
            faces,
            cache: HashMap::with_capacity(256),
            fifo: VecDeque::with_capacity(256),
            loaded_count,
            glyph_hits: 0,
            glyph_misses: 0,
        }
    }

    /// Empty engine (exercises bitmap fallback cleanly in unit tests).
    pub fn bitmap_only() -> Self {
        Self {
            faces: [None, None, None, None],
            cache: HashMap::new(),
            fifo: VecDeque::new(),
            loaded_count: 0,
            glyph_hits: 0,
            glyph_misses: 0,
        }
    }

    pub fn cached_glyphs(&self) -> usize {
        self.cache.len()
    }

    fn slot_index(family: FontFamily, weight: FontWeight) -> usize {
        match (family, weight) {
            (FontFamily::Mono, FontWeight::Regular) => 0,
            (FontFamily::Mono, FontWeight::SemiBold) => 1,
            (FontFamily::Sans, FontWeight::Regular) => 2,
            (FontFamily::Sans, FontWeight::SemiBold) => 3,
        }
    }

    /// Resolve the best available face slot for a style & character (weight fallback -> family fallback).
    fn resolve_slot(&self, style: TextStyle, ch: char) -> Option<usize> {
        let primary = Self::slot_index(style.family, style.weight);
        let fallback_weight = Self::slot_index(style.family, FontWeight::Regular);
        let alt_family = match style.family {
            FontFamily::Mono => FontFamily::Sans,
            FontFamily::Sans => FontFamily::Mono,
        };
        let alt_same = Self::slot_index(alt_family, style.weight);
        let alt_reg = Self::slot_index(alt_family, FontWeight::Regular);

        for slot in [primary, fallback_weight, alt_same, alt_reg] {
            if let Some(face) = &self.faces[slot] {
                if face.glyph_id(ch).0 != 0 || ch.is_whitespace() {
                    return Some(slot);
                }
            }
        }
        None
    }

    pub fn line_metrics(&self, style: TextStyle) -> LineMetrics {
        let primary = Self::slot_index(style.family, style.weight);
        let fallback = Self::slot_index(style.family, FontWeight::Regular);
        let face = self.faces[primary]
            .as_ref()
            .or(self.faces[fallback].as_ref())
            .or_else(|| self.faces.iter().flatten().next());
        if let Some(f) = face {
            let sf = f.as_scaled(PxScale::from(style.size));
            let ascent = sf.ascent().ceil() as i32;
            let descent = (-sf.descent()).ceil() as i32;
            let gap = sf.line_gap().ceil().max(2.0) as i32;
            LineMetrics {
                ascent,
                descent,
                line_height: (ascent + descent + gap).max(12),
            }
        } else {
            let scale = (style.size / 14.0).round().max(1.0) as i32;
            LineMetrics {
                ascent: 12 * scale,
                descent: 4 * scale,
                line_height: 16 * scale,
            }
        }
    }

    /// Measure the pixel width of `text` under `style`.
    pub fn measure(&mut self, text: &str, style: TextStyle) -> i32 {
        let mut x = 0.0f32;
        let mut prev: Option<(usize, ab_glyph::GlyphId)> = None;
        for ch in text.chars() {
            if let Some(slot) = self.resolve_slot(style, ch) {
                let Some(face) = &self.faces[slot] else {
                    continue;
                };
                let sf = face.as_scaled(PxScale::from(style.size));
                let gid = face.glyph_id(ch);
                if let Some((pslot, pgid)) = prev {
                    if pslot == slot && style.family == FontFamily::Sans {
                        x += sf.kern(pgid, gid);
                    }
                }
                x += sf.h_advance(gid);
                prev = Some((slot, gid));
            } else {
                let scale = (style.size / 14.0).round().max(1.0);
                x += bitmap_font::GLYPH_W as f32 * scale;
                prev = None;
            }
        }
        x.ceil() as i32
    }

    /// Truncate `text` with an ellipsis (`...`) if it exceeds `max_width` pixels.
    pub fn truncate(&mut self, text: &str, style: TextStyle, max_width: i32) -> String {
        if max_width <= 0 {
            return String::new();
        }
        if self.measure(text, style) <= max_width {
            return text.to_string();
        }
        let ell = "...";
        let ell_w = self.measure(ell, style);
        if ell_w >= max_width {
            return String::new();
        }
        let mut out = String::new();
        for ch in text.chars() {
            out.push(ch);
            if self.measure(&out, style) + ell_w > max_width {
                out.pop();
                break;
            }
        }
        out.push_str(ell);
        out
    }

    pub fn glyph_cache_bytes(&self) -> usize {
        self.cache
            .values()
            .map(|glyph| glyph.alpha.capacity())
            .sum()
    }

    fn get_or_rasterize(&mut self, slot: usize, size: f32, ch: char) -> Option<&CachedGlyph> {
        let px_tenths = (size * 10.0).round().clamp(40.0, 2000.0) as u16;
        let key = GlyphKey {
            slot: slot as u8,
            px_tenths,
            ch,
        };
        if !self.cache.contains_key(&key) {
            self.glyph_misses += 1;
            let face = self.faces[slot].as_ref()?;
            let scale = PxScale::from(px_tenths as f32 / 10.0);
            let sf = face.as_scaled(scale);
            let gid = face.glyph_id(ch);
            let advance = sf.h_advance(gid);
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(0.0, 0.0));
            let cg = if let Some(og) = face.outline_glyph(glyph) {
                let bb = og.px_bounds();
                let w = bb.width().ceil().max(0.0) as usize;
                let h = bb.height().ceil().max(0.0) as usize;
                let mut alpha = vec![0u8; w * h];
                og.draw(|gx, gy, cov| {
                    let idx = (gy as usize) * w + (gx as usize);
                    if idx < alpha.len() {
                        alpha[idx] = (cov * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                    }
                });
                CachedGlyph {
                    x_off: bb.min.x.floor() as i32,
                    y_off: bb.min.y.floor() as i32,
                    w,
                    h,
                    advance,
                    alpha,
                }
            } else {
                CachedGlyph {
                    x_off: 0,
                    y_off: 0,
                    w: 0,
                    h: 0,
                    advance,
                    alpha: Vec::new(),
                }
            };
            if self.cache.len() >= MAX_CACHED_GLYPHS {
                if let Some(old) = self.fifo.pop_front() {
                    self.cache.remove(&old);
                }
            }
            self.fifo.push_back(key);
            self.cache.insert(key, cg);
        } else {
            self.glyph_hits += 1;
        }
        self.cache.get(&key)
    }

    /// Draw `text` with top-left `(x, y)` (aligned by consistent ascent baseline).
    /// Returns the ending x coordinate.
    pub fn draw_text(
        &mut self,
        surf: &mut Surface,
        x: i32,
        y: i32,
        text: &str,
        style: TextStyle,
        color: Color,
    ) -> i32 {
        let metrics = self.line_metrics(style);
        let baseline = y + metrics.ascent;
        // Quick vertical clip rejection
        if y >= surf.clip.y1 || y + metrics.line_height + 4 < surf.clip.y0 {
            return x + self.measure(text, style);
        }

        let mut pen_x = x as f32;
        let mut prev: Option<(usize, ab_glyph::GlyphId)> = None;

        for ch in text.chars() {
            if let Some(slot) = self.resolve_slot(style, ch) {
                if style.family == FontFamily::Sans {
                    if let (Some((pslot, pgid)), Some(face)) = (prev, &self.faces[slot]) {
                        if pslot == slot {
                            let sf = face.as_scaled(PxScale::from(style.size));
                            let gid = face.glyph_id(ch);
                            pen_x += sf.kern(pgid, gid);
                        }
                    }
                }
                let gid = self.faces[slot].as_ref().map(|f| f.glyph_id(ch));
                let adv = if let Some(cg) = self.get_or_rasterize(slot, style.size, ch) {
                    let gx0 = pen_x.round() as i32 + cg.x_off;
                    let gy0 = baseline + cg.y_off;
                    if cg.w > 0
                        && cg.h > 0
                        && gx0 + cg.w as i32 > surf.clip.x0
                        && gx0 < surf.clip.x1
                        && gy0 + cg.h as i32 > surf.clip.y0
                        && gy0 < surf.clip.y1
                    {
                        let clip = surf.clip;
                        let x0 = gx0.max(clip.x0);
                        let x1 = (gx0 + cg.w as i32).min(clip.x1);
                        let y0 = gy0.max(clip.y0);
                        let y1 = (gy0 + cg.h as i32).min(clip.y1);
                        let width = (x1 - x0) as usize;
                        for y in y0..y1 {
                            let dst = (y * surf.w + x0) as usize;
                            let src = (y - gy0) as usize * cg.w + (x0 - gx0) as usize;
                            for (pixel, &coverage) in surf.px[dst..dst + width]
                                .iter_mut()
                                .zip(&cg.alpha[src..src + width])
                            {
                                if coverage != 0 {
                                    *pixel = Color::blend_over(*pixel, color, coverage);
                                }
                            }
                        }
                    }
                    cg.advance
                } else {
                    0.0
                };
                pen_x += adv;
                prev = gid.map(|g| (slot, g));
            } else {
                // Guaranteed 8x16 bitmap fallback
                let scale = (style.size / 14.0).round().max(1.0) as i32;
                let gx = pen_x.round() as i32;
                draw_bitmap_char(surf, gx, y, ch, color, scale);
                pen_x += (bitmap_font::GLYPH_W as i32 * scale) as f32;
                prev = None;
            }
        }
        pen_x.ceil() as i32
    }

    /// Draw `text` vertically centered inside `rect` at horizontal position `x`.
    pub fn draw_text_vcenter(
        &mut self,
        surf: &mut Surface,
        x: i32,
        rect: crate::geom::Rect,
        text: &str,
        style: TextStyle,
        color: Color,
    ) -> i32 {
        let m = self.line_metrics(style);
        let visual_h = m.ascent + m.descent;
        let y = rect.y0 + (rect.height() - visual_h) / 2;
        self.draw_text(surf, x, y, text, style, color)
    }
}

fn load_ttf(path: &Path) -> Option<FontVec> {
    let bytes = std::fs::read(path).ok()?;
    FontVec::try_from_vec(bytes).ok()
}

fn draw_bitmap_char(surf: &mut Surface, x: i32, y: i32, ch: char, c: Color, scale: i32) {
    let b = if ch.is_ascii() { ch as u8 } else { b'?' };
    let b = if (bitmap_font::FIRST..=bitmap_font::LAST).contains(&b) {
        b
    } else {
        b'?'
    };
    let g = &bitmap_font::GLYPHS[(b - bitmap_font::FIRST) as usize];
    for (row, bits) in g.iter().enumerate() {
        for col in 0..bitmap_font::GLYPH_W {
            if bits & (0x80 >> col) != 0 {
                surf.fill_rect(
                    crate::geom::Rect::new(
                        x + col as i32 * scale,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_system_fonts_and_caches_glyphs() {
        let mut fe = FontEngine::load_system();
        assert_eq!(
            fe.loaded_count, 4,
            "expected OpenMono + Inter Regular/SemiBold"
        );
        let mut s = Surface::new(256, 64, Color::hex(0x0C0C0E));
        let end = fe.draw_text(
            &mut s,
            8,
            8,
            "AiZO OS",
            TextStyle::mono_semibold(16.0),
            Color::hex(0xF2F2F5),
        );
        assert!(end > 40);
        assert!(fe.cached_glyphs() >= 6);
        assert!(s.px.iter().any(|&p| p != 0x0C0C0E));
    }

    #[test]
    fn bitmap_fallback_works_without_ttf_files() {
        let mut fe = FontEngine::bitmap_only();
        let mut s = Surface::new(128, 32, Color::hex(0x0C0C0E));
        let end = fe.draw_text(
            &mut s,
            0,
            0,
            "AiZO",
            TextStyle::mono(14.0),
            Color::hex(0xF2F2F5),
        );
        assert_eq!(end, 32);
        assert!(s.px.contains(&0xF2F2F5));
    }
}
