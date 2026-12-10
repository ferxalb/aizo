//! Software rasterizer (`Surface`, XRGB8888) with clipping, antialiased rounded geometry,
//! borders, circles, lines, restrained drop shadows, and zero per-frame allocations.

use crate::geom::Rect;
use crate::tokens::{Color, Elevation, Theme};

/// 32-bit XRGB8888 pixel surface with an active clip rectangle and cached wallpaper backdrop.
pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    pub clip: Rect,
    wallpaper_indices: Vec<u8>,
    wallpaper_palette: [u32; 181],
    wallpaper_colors: Option<(Color, Color)>,
    shadow_luts: Vec<((i32, i32, u8), Vec<u8>)>,
}

/// Distinct shadow shapes whose alpha tables are retained (a few KiB each).
const SHADOW_LUTS: usize = 4;

impl Surface {
    pub fn new(w: i32, h: i32, clear: Color) -> Self {
        Self {
            w,
            h,
            px: vec![clear.0; (w.max(0) * h.max(0)) as usize],
            clip: Rect::new(0, 0, w, h),
            wallpaper_indices: Vec::new(),
            wallpaper_palette: [0; 181],
            wallpaper_colors: None,
            shadow_luts: Vec::new(),
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h)
    }

    pub fn with_clip<F: FnOnce(&mut Self)>(&mut self, r: Rect, f: F) {
        let prev = self.clip;
        self.clip = prev.intersect(r).clip(self.w, self.h);
        if !self.clip.is_empty() {
            f(self);
        }
        self.clip = prev;
    }

    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: Color, alpha: u8) {
        if alpha == 0 || !self.clip.contains(x, y) {
            return;
        }
        let idx = (y * self.w + x) as usize;
        if alpha == 255 {
            self.px[idx] = color.0;
        } else {
            self.px[idx] = Color::blend_over(self.px[idx], color, alpha);
        }
    }

    pub fn fill_rect(&mut self, r: Rect, c: Color) {
        let r = r.intersect(self.clip);
        if r.is_empty() {
            return;
        }
        for y in r.y0..r.y1 {
            let o = (y * self.w) as usize;
            self.px[o + r.x0 as usize..o + r.x1 as usize].fill(c.0);
        }
    }

    pub fn fill_rect_alpha(&mut self, r: Rect, c: Color, alpha: u8) {
        if alpha == 0 {
            return;
        }
        if alpha == 255 {
            self.fill_rect(r, c);
            return;
        }
        let r = r.intersect(self.clip);
        if r.is_empty() {
            return;
        }
        for y in r.y0..r.y1 {
            let o = (y * self.w) as usize;
            let row = &mut self.px[o + r.x0 as usize..o + r.x1 as usize];
            for px in row.iter_mut() {
                *px = Color::blend_over(*px, c, alpha);
            }
        }
    }

    pub fn stroke_rect(&mut self, r: Rect, c: Color) {
        if r.is_empty() {
            return;
        }
        self.fill_rect(Rect::from_edges(r.x0, r.y0, r.x1, r.y0 + 1), c);
        self.fill_rect(Rect::from_edges(r.x0, r.y1 - 1, r.x1, r.y1), c);
        self.fill_rect(Rect::from_edges(r.x0, r.y0, r.x0 + 1, r.y1), c);
        self.fill_rect(Rect::from_edges(r.x1 - 1, r.y0, r.x1, r.y1), c);
    }

    /// Antialiased rounded rectangle fill (opaque or alpha-blended).
    pub fn fill_rounded_rect(&mut self, r: Rect, radius: i32, c: Color, alpha: u8) {
        if alpha == 0 || r.is_empty() {
            return;
        }
        let vis = r.intersect(self.clip);
        if vis.is_empty() {
            return;
        }
        let rad = radius.max(0).min(r.width() / 2).min(r.height() / 2);
        if rad <= 0 {
            self.fill_rect_alpha(vis, c, alpha);
            return;
        }

        // Fast-path interior horizontal band (no corner math needed).
        let mid_y0 = (r.y0 + rad).max(vis.y0);
        let mid_y1 = (r.y1 - rad).min(vis.y1);
        if mid_y0 < mid_y1 {
            self.fill_rect_alpha(Rect::from_edges(vis.x0, mid_y0, vis.x1, mid_y1), c, alpha);
        }

        let rf = rad as f32;
        let cx_l = r.x0 as f32 + rf;
        let cx_r = r.x1 as f32 - rf;
        let cy_t = r.y0 as f32 + rf;
        let cy_b = r.y1 as f32 - rf;

        let draw_band = |surf: &mut Surface, y0: i32, y1: i32, cy: f32| {
            let y0 = y0.max(vis.y0);
            let y1 = y1.min(vis.y1);
            if y0 >= y1 {
                return;
            }
            for y in y0..y1 {
                let dy = (y as f32 + 0.5) - cy;
                // Inner unrounded span between corners
                let span_x0 = (r.x0 + rad).max(vis.x0);
                let span_x1 = (r.x1 - rad).min(vis.x1);
                if span_x0 < span_x1 {
                    let o = (y * surf.w) as usize;
                    if alpha == 255 {
                        surf.px[o + span_x0 as usize..o + span_x1 as usize].fill(c.0);
                    } else {
                        for px in &mut surf.px[o + span_x0 as usize..o + span_x1 as usize] {
                            *px = Color::blend_over(*px, c, alpha);
                        }
                    }
                }
                // Left corner
                let lx0 = r.x0.max(vis.x0);
                let lx1 = (r.x0 + rad).min(vis.x1);
                for x in lx0..lx1 {
                    let dx = (x as f32 + 0.5) - cx_l;
                    let dist = (dx * dx + dy * dy).sqrt() - rf;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let a = ((cov * alpha as f32) + 0.5) as u8;
                        surf.blend_pixel(x, y, c, a);
                    }
                }
                // Right corner
                let rx0 = (r.x1 - rad).max(vis.x0);
                let rx1 = r.x1.min(vis.x1);
                for x in rx0..rx1 {
                    let dx = (x as f32 + 0.5) - cx_r;
                    let dist = (dx * dx + dy * dy).sqrt() - rf;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let a = ((cov * alpha as f32) + 0.5) as u8;
                        surf.blend_pixel(x, y, c, a);
                    }
                }
            }
        };

        draw_band(self, r.y0, r.y0 + rad, cy_t);
        draw_band(self, r.y1 - rad, r.y1, cy_b);
    }

    /// Antialiased 1px rounded rectangle border.
    pub fn stroke_rounded_rect(&mut self, r: Rect, radius: i32, c: Color, alpha: u8) {
        if alpha == 0 || r.is_empty() {
            return;
        }
        let vis = r.intersect(self.clip);
        if vis.is_empty() {
            return;
        }
        let rad = radius.max(0).min(r.width() / 2).min(r.height() / 2);
        if rad <= 0 {
            if alpha == 255 {
                self.stroke_rect(r, c);
            } else {
                self.fill_rect_alpha(Rect::from_edges(r.x0, r.y0, r.x1, r.y0 + 1), c, alpha);
                self.fill_rect_alpha(Rect::from_edges(r.x0, r.y1 - 1, r.x1, r.y1), c, alpha);
                self.fill_rect_alpha(
                    Rect::from_edges(r.x0, r.y0 + 1, r.x0 + 1, r.y1 - 1),
                    c,
                    alpha,
                );
                self.fill_rect_alpha(
                    Rect::from_edges(r.x1 - 1, r.y0 + 1, r.x1, r.y1 - 1),
                    c,
                    alpha,
                );
            }
            return;
        }

        // Straight edges
        self.fill_rect_alpha(
            Rect::from_edges(r.x0 + rad, r.y0, r.x1 - rad, r.y0 + 1),
            c,
            alpha,
        );
        self.fill_rect_alpha(
            Rect::from_edges(r.x0 + rad, r.y1 - 1, r.x1 - rad, r.y1),
            c,
            alpha,
        );
        self.fill_rect_alpha(
            Rect::from_edges(r.x0, r.y0 + rad, r.x0 + 1, r.y1 - rad),
            c,
            alpha,
        );
        self.fill_rect_alpha(
            Rect::from_edges(r.x1 - 1, r.y0 + rad, r.x1, r.y1 - rad),
            c,
            alpha,
        );

        let rf = rad as f32;
        let inner_r = (rf - 1.0).max(0.0);
        let corners = [
            (
                r.x0,
                r.x0 + rad,
                r.y0,
                r.y0 + rad,
                r.x0 as f32 + rf,
                r.y0 as f32 + rf,
            ),
            (
                r.x1 - rad,
                r.x1,
                r.y0,
                r.y0 + rad,
                r.x1 as f32 - rf,
                r.y0 as f32 + rf,
            ),
            (
                r.x0,
                r.x0 + rad,
                r.y1 - rad,
                r.y1,
                r.x0 as f32 + rf,
                r.y1 as f32 - rf,
            ),
            (
                r.x1 - rad,
                r.x1,
                r.y1 - rad,
                r.y1,
                r.x1 as f32 - rf,
                r.y1 as f32 - rf,
            ),
        ];

        for (x0, x1, y0, y1, cx, cy) in corners {
            let x0 = x0.max(vis.x0);
            let x1 = x1.min(vis.x1);
            let y0 = y0.max(vis.y0);
            let y1 = y1.min(vis.y1);
            for y in y0..y1 {
                let dy = (y as f32 + 0.5) - cy;
                for x in x0..x1 {
                    let dx = (x as f32 + 0.5) - cx;
                    let d = (dx * dx + dy * dy).sqrt();
                    let outer = (0.5 - (d - rf)).clamp(0.0, 1.0);
                    let inner = (0.5 - (d - inner_r)).clamp(0.0, 1.0);
                    let cov = (outer - inner).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let a = ((cov * alpha as f32) + 0.5) as u8;
                        self.blend_pixel(x, y, c, a);
                    }
                }
            }
        }
    }

    /// Antialiased filled circle.
    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Color, alpha: u8) {
        if alpha == 0 || radius <= 0.0 {
            return;
        }
        let x0 = ((cx - radius - 1.0).floor() as i32).max(self.clip.x0);
        let x1 = ((cx + radius + 1.0).ceil() as i32).min(self.clip.x1);
        let y0 = ((cy - radius - 1.0).floor() as i32).max(self.clip.y0);
        let y1 = ((cy + radius + 1.0).ceil() as i32).min(self.clip.y1);
        for y in y0..y1 {
            let dy = (y as f32 + 0.5) - cy;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5) - cx;
                let dist = (dx * dx + dy * dy).sqrt() - radius;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((cov * alpha as f32) + 0.5) as u8;
                    self.blend_pixel(x, y, c, a);
                }
            }
        }
    }

    /// Antialiased stroked circle.
    pub fn stroke_circle(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        stroke: f32,
        c: Color,
        alpha: u8,
    ) {
        if alpha == 0 || radius <= 0.0 {
            return;
        }
        let half = stroke * 0.5;
        let x0 = ((cx - radius - half - 1.0).floor() as i32).max(self.clip.x0);
        let x1 = ((cx + radius + half + 1.0).ceil() as i32).min(self.clip.x1);
        let y0 = ((cy - radius - half - 1.0).floor() as i32).max(self.clip.y0);
        let y1 = ((cy + radius + half + 1.0).ceil() as i32).min(self.clip.y1);
        for y in y0..y1 {
            let dy = (y as f32 + 0.5) - cy;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5) - cx;
                let d = ((dx * dx + dy * dy).sqrt() - radius).abs() - half;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((cov * alpha as f32) + 0.5) as u8;
                    self.blend_pixel(x, y, c, a);
                }
            }
        }
    }

    /// Antialiased line segment with thickness `stroke`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_line(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        stroke: f32,
        c: Color,
        alpha: u8,
    ) {
        if alpha == 0 {
            return;
        }
        let half = stroke * 0.5;
        let pad = half + 1.5;
        let bx0 = (x0.min(x1) - pad).floor() as i32;
        let bx1 = (x0.max(x1) + pad).ceil() as i32;
        let by0 = (y0.min(y1) - pad).floor() as i32;
        let by1 = (y0.max(y1) + pad).ceil() as i32;
        let rx0 = bx0.max(self.clip.x0);
        let rx1 = bx1.min(self.clip.x1);
        let ry0 = by0.max(self.clip.y0);
        let ry1 = by1.min(self.clip.y1);
        let vx = x1 - x0;
        let vy = y1 - y0;
        let len2 = vx * vx + vy * vy;
        if len2 <= 1e-6 {
            self.fill_circle(x0, y0, half, c, alpha);
            return;
        }
        for y in ry0..ry1 {
            let py = y as f32 + 0.5 - y0;
            for x in rx0..rx1 {
                let px = x as f32 + 0.5 - x0;
                let t = ((px * vx + py * vy) / len2).clamp(0.0, 1.0);
                let dx = px - t * vx;
                let dy = py - t * vy;
                let dist = (dx * dx + dy * dy).sqrt() - half;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((cov * alpha as f32) + 0.5) as u8;
                    self.blend_pixel(x, y, c, a);
                }
            }
        }
    }

    /// Smooth rounded shadow. Paint each exterior pixel once and leave the
    /// guaranteed opaque interior alone.
    pub fn draw_shadow(&mut self, r: Rect, radius: i32, elev: Elevation, color: Color) {
        self.shadow(r, radius, elev, color, false);
    }

    /// Shadow for a body that the caller then covers with an opaque rounded
    /// rectangle of the same `r` and `radius`. Pixels that body covers fully
    /// are skipped; the final image equals `draw_shadow` followed by the body.
    pub fn draw_shadow_under_opaque(
        &mut self,
        r: Rect,
        radius: i32,
        elev: Elevation,
        color: Color,
    ) {
        self.shadow(r, radius, elev, color, true);
    }

    fn shadow(&mut self, r: Rect, radius: i32, elev: Elevation, color: Color, opaque: bool) {
        if elev.spread <= 0 || elev.max_alpha == 0 || r.is_empty() {
            return;
        }
        let radius = radius.clamp(0, r.width().min(r.height()) / 2);
        let inner = r.inset(crate::geom::Insets::all(radius));
        let core = inner.translate(0, elev.offset_y);
        let outer = r.translate(0, elev.offset_y).expand(elev.spread);
        let vis = outer.intersect(self.clip);
        if vis.is_empty() {
            return;
        }
        let inner_sq = (2 * radius).pow(2);
        let outer_sq = (2 * (radius + elev.spread)).pow(2);
        let slot = self.shadow_lut(inner_sq, outer_sq, elev.max_alpha);
        let lut = std::mem::take(&mut self.shadow_luts[slot].1);
        // Squared distances below the inner radius use the strongest alpha.
        let alpha_at = |distance_sq: i32| lut[(distance_sq.max(inner_sq) - inner_sq) as usize];
        for y in vis.y0..vis.y1 {
            // Columns excluded on this row: the shadow's own unpainted interior,
            // widened to the part of the opaque body without corner coverage.
            let (ex0, ex1) = if opaque && y >= r.y0 + radius && y < r.y1 - radius {
                (r.x0, r.x1)
            } else if (opaque && y >= r.y0 && y < r.y1) || (y >= inner.y0 && y < inner.y1) {
                (inner.x0, inner.x1)
            } else {
                (0, 0)
            };
            let dy = (2 * (core.y0 - y) - 1).max(2 * (y - core.y1) + 1).max(0);
            let dy_sq = dy * dy;
            let row = (y * self.w) as usize;
            let flat = alpha_at(dy_sq);
            let spans = if ex0 < ex1 {
                [(vis.x0, ex0.min(vis.x1)), (ex1.max(vis.x0), vis.x1)]
            } else {
                [(vis.x0, vis.x1), (0, 0)]
            };
            for (x0, x1) in spans {
                if x0 >= x1 {
                    continue;
                }
                // Within the core's column range the distance is vertical only.
                let c0 = core.x0.clamp(x0, x1);
                let c1 = core.x1.clamp(c0, x1);
                for x in (x0..c0).chain(c1..x1) {
                    let dx = (2 * (core.x0 - x) - 1).max(2 * (x - core.x1) + 1).max(0);
                    let distance_sq = dx * dx + dy_sq;
                    if distance_sq < outer_sq {
                        let pixel = &mut self.px[row + x as usize];
                        *pixel = Color::blend_over(*pixel, color, alpha_at(distance_sq));
                    }
                }
                if dy_sq < outer_sq && flat != 0 {
                    for pixel in &mut self.px[row + c0 as usize..row + c1 as usize] {
                        *pixel = Color::blend_over(*pixel, color, flat);
                    }
                }
            }
        }
        self.shadow_luts[slot].1 = lut;
    }

    /// Exact shadow alpha for every squared distance in `inner_sq..outer_sq`,
    /// evaluated with the falloff expression once per value and retained for
    /// at most `SHADOW_LUTS` shadow shapes.
    fn shadow_lut(&mut self, inner_sq: i32, outer_sq: i32, max_alpha: u8) -> usize {
        let key = (inner_sq, outer_sq, max_alpha);
        match self.shadow_luts.iter().position(|(k, _)| *k == key) {
            Some(slot) => slot,
            None => {
                if self.shadow_luts.len() >= SHADOW_LUTS {
                    self.shadow_luts.remove(0);
                }
                let inverse_range = 1.0 / (outer_sq - inner_sq) as f32;
                let strength = f32::from(max_alpha);
                let lut = (inner_sq..outer_sq)
                    .map(|distance_sq| {
                        let falloff = (outer_sq - distance_sq) as f32 * inverse_range;
                        (falloff * falloff * strength + 0.5) as u8
                    })
                    .collect();
                self.shadow_luts.push((key, lut));
                self.shadow_luts.len() - 1
            }
        }
    }

    pub fn shadow_cache_bytes(&self) -> usize {
        self.shadow_luts.iter().map(|(_, lut)| lut.capacity()).sum()
    }

    /// Subtle monochromatic desktop backdrop with restrained geometric wave (zero green).
    /// Cache the exact quantized tint at one byte per pixel. The small palette
    /// expands the indices to XRGB8888 only within damage.
    pub fn draw_wallpaper(&mut self, theme: &Theme) {
        let vis = self.clip.clip(self.w, self.h);
        if vis.is_empty() {
            return;
        }
        let base = theme.colors.canvas;
        let tint = theme.colors.wallpaper_tint;
        let need = self.px.len();
        if self.wallpaper_colors != Some((base, tint)) || self.wallpaper_indices.len() != need {
            self.wallpaper_indices.resize(need, 0);
            self.wallpaper_palette = std::array::from_fn(|i| base.lerp(tint, i as u8).0);
            let wf = self.w.max(1) as f32;
            let hf = self.h.max(1) as f32;
            for (y, row) in self
                .wallpaper_indices
                .chunks_exact_mut(self.w as usize)
                .enumerate()
            {
                let yn = y as f32 / hf;
                for (x, pixel) in row.iter_mut().enumerate() {
                    let xn = x as f32 / wf;
                    let dx = xn - 0.68;
                    let dy = yn - 0.34;
                    let glow = (1.0 - (dx * dx * 1.6 + dy * dy * 2.2).sqrt()).clamp(0.0, 1.0);
                    let wave = ((xn * 3.1 + yn * 1.4).sin() * 0.5 + 0.5) * 0.32;
                    *pixel =
                        ((glow * glow * 0.58 + wave * glow * 0.42) * 255.0).clamp(0.0, 180.0) as u8;
                }
            }
            self.wallpaper_colors = Some((base, tint));
        }
        let palette = &self.wallpaper_palette;
        for y in vis.y0 as usize..vis.y1 as usize {
            let row = y * self.w as usize;
            let range = row + vis.x0 as usize..row + vis.x1 as usize;
            for (dst, &index) in self.px[range.clone()]
                .iter_mut()
                .zip(&self.wallpaper_indices[range])
            {
                *dst = palette[index as usize];
            }
        }
    }

    pub fn wallpaper_cache_bytes(&self) -> usize {
        self.wallpaper_indices.capacity() + size_of_val(&self.wallpaper_palette)
    }

    /// Encode this surface as binary PPM (P6) for host-side visual verification and tests.
    pub fn to_ppm(&self) -> Vec<u8> {
        let header = format!("P6\n{} {}\n255\n", self.w, self.h);
        let mut out = Vec::with_capacity(header.len() + self.px.len() * 3);
        out.extend_from_slice(header.as_bytes());
        for &p in &self.px {
            out.push(((p >> 16) & 0xFF) as u8);
            out.push(((p >> 8) & 0xFF) as u8);
            out.push((p & 0xFF) as u8);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_rect_respects_clip_and_antialiases_corners() {
        let mut s = Surface::new(40, 40, Color::hex(0x0C0C0E));
        s.fill_rounded_rect(Rect::new(4, 4, 32, 32), 8, Color::hex(0x587CFF), 255);
        // Outside corner remains canvas
        assert_eq!(s.px[4 * 40 + 4], 0x0C0C0E);
        // Center is accent
        assert_eq!(s.px[20 * 40 + 20], 0x587CFF);
    }

    /// The M004 per-pixel shadow, kept as the reference for exactness.
    fn reference_shadow(s: &mut Surface, r: Rect, radius: i32, elev: Elevation, color: Color) {
        let radius = radius.clamp(0, r.width().min(r.height()) / 2);
        let inner = r.inset(crate::geom::Insets::all(radius));
        let core = inner.translate(0, elev.offset_y);
        let outer = r.translate(0, elev.offset_y).expand(elev.spread);
        let bands = [
            Rect::from_edges(outer.x0, outer.y0, outer.x1, inner.y0),
            Rect::from_edges(outer.x0, inner.y1, outer.x1, outer.y1),
            Rect::from_edges(outer.x0, inner.y0, inner.x0, inner.y1),
            Rect::from_edges(inner.x1, inner.y0, outer.x1, inner.y1),
        ];
        let inner_sq = (2 * radius).pow(2);
        let outer_sq = (2 * (radius + elev.spread)).pow(2);
        let inverse_range = 1.0 / (outer_sq - inner_sq) as f32;
        let strength = f32::from(elev.max_alpha);
        for band in bands {
            let vis = band.intersect(outer).intersect(s.clip);
            for y in vis.y0..vis.y1 {
                let dy = (2 * (core.y0 - y) - 1).max(2 * (y - core.y1) + 1).max(0);
                for x in vis.x0..vis.x1 {
                    let dx = (2 * (core.x0 - x) - 1).max(2 * (x - core.x1) + 1).max(0);
                    let distance_sq = dx * dx + dy * dy;
                    if distance_sq < outer_sq {
                        let falloff = (outer_sq - distance_sq.max(inner_sq)) as f32 * inverse_range;
                        let alpha = (falloff * falloff * strength + 0.5) as u8;
                        let pixel = &mut s.px[(y * s.w + x) as usize];
                        *pixel = Color::blend_over(*pixel, color, alpha);
                    }
                }
            }
        }
    }

    fn pattern(w: i32, h: i32) -> Surface {
        let mut s = Surface::new(w, h, Color::hex(0));
        for (i, p) in s.px.iter_mut().enumerate() {
            *p = (i as u32).wrapping_mul(0x9e37_79b9) & 0xff_ffff;
        }
        s
    }

    #[test]
    fn table_shadow_matches_reference_and_opaque_skip_is_invisible() {
        let elevations = [
            Elevation::SUBTLE,
            Elevation::WINDOW_INACTIVE,
            Elevation::WINDOW_ACTIVE,
            Elevation::POPOVER,
        ];
        let rects = [
            Rect::new(20, 30, 120, 80),
            Rect::new(-15, -9, 60, 41),
            Rect::new(70, 50, 23, 17),
            Rect::new(5, 100, 180, 9),
        ];
        let clips = [
            Rect::new(0, 0, 200, 160),
            Rect::new(13, 21, 57, 101),
            Rect::new(90, 0, 110, 77),
        ];
        for (i, elev) in elevations.into_iter().enumerate() {
            for r in rects {
                for clip in clips {
                    for radius in [0, 6, 12, 40] {
                        let color = Color::hex(0x10_2030 * i as u32);
                        let mut expected = pattern(200, 160);
                        let mut fast = pattern(200, 160);
                        let mut skipped = pattern(200, 160);
                        expected.clip = clip;
                        fast.clip = clip;
                        skipped.clip = clip;
                        reference_shadow(&mut expected, r, radius, elev, color);
                        fast.draw_shadow(r, radius, elev, color);
                        assert!(expected.px == fast.px, "{elev:?} {r:?} {clip:?} {radius}");
                        skipped.draw_shadow_under_opaque(r, radius, elev, color);
                        let body = Color::hex(0x445566);
                        expected.fill_rounded_rect(r, radius, body, 255);
                        skipped.fill_rounded_rect(r, radius, body, 255);
                        assert!(
                            expected.px == skipped.px,
                            "{elev:?} {r:?} {clip:?} {radius}"
                        );
                    }
                }
            }
        }
        assert!(pattern(1, 1).shadow_cache_bytes() == 0);
    }

    #[test]
    fn shadow_only_paints_inside_clip() {
        let mut s = Surface::new(64, 64, Color::hex(0x0C0C0E));
        s.clip = Rect::new(0, 0, 10, 10);
        s.draw_shadow(
            Rect::new(20, 20, 24, 24),
            8,
            Elevation::WINDOW_ACTIVE,
            Color::hex(0x000000),
        );
        assert_eq!(s.px[30 * 64 + 30], 0x0C0C0E);
    }
}
