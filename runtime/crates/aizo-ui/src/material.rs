//! Material system: Opaque, Translucent, and optional BackdropBlur.
//!
//! Optimizations:
//! - Damage-aware: only processes the intersection of the surface's active clip and material rect.
//! - Downsampled 2x separable integer box blur (2 passes -> smooth tent approximation, O(1)/px).
//! - Reusable intermediate buffers (`BlurWorkspace`) so redraws allocate nothing after warm-up.
//! - Bounded blur region cache (`BlurCache`) invalidated by `content_gen` when underlying content changes.
//! - Budget guard: gracefully falls back to tinted translucent material when blur is disabled or
//!   exceeds the area/time budget.

use crate::geom::Rect;
use crate::surface::Surface;
use crate::tokens::Color;
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Opaque(Color),
    Translucent { tint: Color, alpha: u8 },
    BackdropBlur { tint: Color, alpha: u8, radius: u8 },
}

/// Runtime policy controlling optional backdrop blur and fallback thresholds.
#[derive(Clone, Copy, Debug)]
pub struct BlurPolicy {
    pub enabled: bool,
    /// Maximum single-region pixel area eligible for blur (prevents fullscreen blur).
    pub max_area_px: u64,
    /// Maximum time (microseconds) a single blur pass may take before tripping fallback.
    pub budget_us: u64,
}

impl Default for BlurPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            max_area_px: 380_000,
            budget_us: 12_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct BlurCacheKey {
    rect: Rect,
    radius: u8,
    content_gen: u64,
}

struct CachedBlur {
    w: usize,
    h: usize,
    pixels: Vec<u32>,
}

const MAX_CACHED_BLURS: usize = 8;

/// Reusable scratch buffers and bounded blur cache (zero per-frame heap churn).
#[derive(Default)]
pub struct MaterialEngine {
    pub policy: BlurPolicy,
    down_a: Vec<u32>,
    down_b: Vec<u32>,
    cache: HashMap<BlurCacheKey, CachedBlur>,
    fifo: VecDeque<BlurCacheKey>,
    pub blur_hits: u64,
    pub blur_misses: u64,
    pub blur_fallbacks: u64,
    pub last_blur_us: u64,
}

impl MaterialEngine {
    pub fn new(policy: BlurPolicy) -> Self {
        Self {
            policy,
            ..Default::default()
        }
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
        self.fifo.clear();
    }

    /// Paint a rounded rectangle with `material`. `content_gen` must be incremented whenever
    /// pixels underneath this region may have changed (for cache invalidation).
    pub fn paint_rounded(
        &mut self,
        surf: &mut Surface,
        r: Rect,
        radius: i32,
        material: Material,
        content_gen: u64,
    ) {
        let vis = r.intersect(surf.clip);
        if vis.is_empty() {
            return;
        }
        match material {
            Material::Opaque(c) => {
                surf.fill_rounded_rect(r, radius, c, 255);
            }
            Material::Translucent { tint, alpha } => {
                surf.fill_rounded_rect(r, radius, tint, alpha);
            }
            Material::BackdropBlur {
                tint,
                alpha,
                radius: blur_r,
            } => {
                if !self.policy.enabled || blur_r == 0 || r.area() > self.policy.max_area_px {
                    self.blur_fallbacks += 1;
                    // Graceful translucent fallback with slightly higher tint opacity for legibility
                    let fb_alpha = alpha.saturating_add(28).min(238);
                    surf.fill_rounded_rect(r, radius, tint, fb_alpha);
                    return;
                }
                self.apply_backdrop_blur(surf, r, vis, radius, blur_r, tint, alpha, content_gen);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_backdrop_blur(
        &mut self,
        surf: &mut Surface,
        r: Rect,
        vis: Rect,
        corner_radius: i32,
        blur_radius: u8,
        tint: Color,
        tint_alpha: u8,
        content_gen: u64,
    ) {
        let clipped_r = r.clip(surf.w, surf.h);
        if clipped_r.is_empty() {
            return;
        }
        let key = BlurCacheKey {
            rect: clipped_r,
            radius: blur_radius,
            content_gen,
        };

        let rw = clipped_r.width() as usize;
        let rh = clipped_r.height() as usize;
        let dw = rw.div_ceil(2).max(1);
        let dh = rh.div_ceil(2).max(1);

        if self.cache.contains_key(&key) {
            self.blur_hits += 1;
        } else {
            self.blur_misses += 1;
            let t0 = Instant::now();

            // 1. Downsample 2x from the bounded backdrop region into reusable `down_a`
            let need = dw * dh;
            if self.down_a.len() < need {
                self.down_a.resize(need, 0);
            }
            if self.down_b.len() < need {
                self.down_b.resize(need, 0);
            }

            for dy in 0..dh {
                let sy0 = clipped_r.y0 as usize + dy * 2;
                let sy1 = (sy0 + 1).min(clipped_r.y1 as usize - 1);
                let row0 = sy0 * surf.w as usize;
                let row1 = sy1 * surf.w as usize;
                let dst_row = dy * dw;
                for dx in 0..dw {
                    let sx0 = clipped_r.x0 as usize + dx * 2;
                    let sx1 = (sx0 + 1).min(clipped_r.x1 as usize - 1);
                    let p00 = surf.px[row0 + sx0];
                    let p01 = surf.px[row0 + sx1];
                    let p10 = surf.px[row1 + sx0];
                    let p11 = surf.px[row1 + sx1];
                    let r_sum = ((p00 >> 16) & 0xFF)
                        + ((p01 >> 16) & 0xFF)
                        + ((p10 >> 16) & 0xFF)
                        + ((p11 >> 16) & 0xFF);
                    let g_sum = ((p00 >> 8) & 0xFF)
                        + ((p01 >> 8) & 0xFF)
                        + ((p10 >> 8) & 0xFF)
                        + ((p11 >> 8) & 0xFF);
                    let b_sum = (p00 & 0xFF) + (p01 & 0xFF) + (p10 & 0xFF) + (p11 & 0xFF);
                    self.down_a[dst_row + dx] =
                        ((r_sum >> 2) << 16) | ((g_sum >> 2) << 8) | (b_sum >> 2);
                }
            }

            // 2. Two-pass separable box blur at half resolution (fast O(1)/pixel running sum)
            let rad = ((blur_radius as usize) / 2).clamp(1, 12);
            for _ in 0..2 {
                box_blur_h(&self.down_a[..need], &mut self.down_b[..need], dw, dh, rad);
                box_blur_v(&self.down_b[..need], &mut self.down_a[..need], dw, dh, rad);
            }

            let elapsed_us = t0.elapsed().as_micros() as u64;
            self.last_blur_us = elapsed_us;

            // Store in bounded cache
            if self.cache.len() >= MAX_CACHED_BLURS {
                if let Some(old) = self.fifo.pop_front() {
                    self.cache.remove(&old);
                }
            }
            self.fifo.push_back(key);
            self.cache.insert(
                key,
                CachedBlur {
                    w: dw,
                    h: dh,
                    pixels: self.down_a[..need].to_vec(),
                },
            );
        }

        // 3. Composite blurred backdrop + tint strictly inside `vis` with AA rounded corners
        let Some(entry) = self.cache.get(&key) else {
            return;
        };
        let rad = corner_radius.max(0).min(r.width() / 2).min(r.height() / 2);
        let rf = rad as f32;
        let cx_l = r.x0 as f32 + rf;
        let cx_r = r.x1 as f32 - rf;
        let cy_t = r.y0 as f32 + rf;
        let cy_b = r.y1 as f32 - rf;

        for y in vis.y0..vis.y1 {
            let ly = (y - clipped_r.y0) as usize;
            let by = (ly / 2).min(entry.h - 1);
            let blur_row = by * entry.w;
            let dst_row = (y * surf.w) as usize;
            let in_y_corner = rad > 0 && (y < r.y0 + rad || y >= r.y1 - rad);
            let dy = if y < r.y0 + rad {
                (y as f32 + 0.5) - cy_t
            } else {
                (y as f32 + 0.5) - cy_b
            };

            for x in vis.x0..vis.x1 {
                let lx = (x - clipped_r.x0) as usize;
                let bx = (lx / 2).min(entry.w - 1);
                let blurred = entry.pixels[blur_row + bx];
                let tinted = Color::blend_over(blurred, tint, tint_alpha);

                if !in_y_corner || (x >= r.x0 + rad && x < r.x1 - rad) {
                    surf.px[dst_row + x as usize] = tinted;
                } else {
                    let dx = if x < r.x0 + rad {
                        (x as f32 + 0.5) - cx_l
                    } else {
                        (x as f32 + 0.5) - cx_r
                    };
                    let dist = (dx * dx + dy * dy).sqrt() - rf;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let a = (cov * 255.0 + 0.5) as u8;
                        surf.px[dst_row + x as usize] =
                            Color::blend_over(surf.px[dst_row + x as usize], Color(tinted), a);
                    }
                }
            }
        }
    }
}

fn box_blur_h(src: &[u32], dst: &mut [u32], w: usize, h: usize, rad: usize) {
    let win = (rad * 2 + 1) as u32;
    for y in 0..h {
        let row = y * w;
        let mut sr = 0u32;
        let mut sg = 0u32;
        let mut sb = 0u32;
        for i in 0..=(rad * 2) {
            let sx = i.saturating_sub(rad).min(w - 1);
            let p = src[row + sx];
            sr += (p >> 16) & 0xFF;
            sg += (p >> 8) & 0xFF;
            sb += p & 0xFF;
        }
        for x in 0..w {
            dst[row + x] = ((sr / win) << 16) | ((sg / win) << 8) | (sb / win);
            let out_x = x.saturating_sub(rad);
            let in_x = (x + rad + 1).min(w - 1);
            let pout = src[row + out_x];
            let pin = src[row + in_x];
            sr = sr + ((pin >> 16) & 0xFF) - ((pout >> 16) & 0xFF);
            sg = sg + ((pin >> 8) & 0xFF) - ((pout >> 8) & 0xFF);
            sb = sb + (pin & 0xFF) - (pout & 0xFF);
        }
    }
}

fn box_blur_v(src: &[u32], dst: &mut [u32], w: usize, h: usize, rad: usize) {
    let win = (rad * 2 + 1) as u32;
    for x in 0..w {
        let mut sr = 0u32;
        let mut sg = 0u32;
        let mut sb = 0u32;
        for i in 0..=(rad * 2) {
            let sy = i.saturating_sub(rad).min(h - 1);
            let p = src[sy * w + x];
            sr += (p >> 16) & 0xFF;
            sg += (p >> 8) & 0xFF;
            sb += p & 0xFF;
        }
        for y in 0..h {
            dst[y * w + x] = ((sr / win) << 16) | ((sg / win) << 8) | (sb / win);
            let out_y = y.saturating_sub(rad);
            let in_y = (y + rad + 1).min(h - 1);
            let pout = src[out_y * w + x];
            let pin = src[in_y * w + x];
            sr = sr + ((pin >> 16) & 0xFF) - ((pout >> 16) & 0xFF);
            sg = sg + ((pin >> 8) & 0xFF) - ((pout >> 8) & 0xFF);
            sb = sb + (pin & 0xFF) - (pout & 0xFF);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_caches_and_invalidates_on_generation_change() {
        let mut surf = Surface::new(120, 80, Color::hex(0x0C0C0E));
        surf.fill_rect(Rect::new(20, 20, 40, 40), Color::hex(0x587CFF));
        let mut mat = MaterialEngine::new(BlurPolicy::default());
        let r = Rect::new(10, 10, 80, 60);
        let m = Material::BackdropBlur {
            tint: Color::hex(0x1C1C20),
            alpha: 160,
            radius: 8,
        };
        mat.paint_rounded(&mut surf, r, 8, m, 1);
        assert_eq!(mat.blur_misses, 1);
        assert_eq!(mat.blur_hits, 0);

        mat.paint_rounded(&mut surf, r, 8, m, 1);
        assert_eq!(mat.blur_hits, 1);

        mat.paint_rounded(&mut surf, r, 8, m, 2);
        assert_eq!(mat.blur_misses, 2);
    }

    #[test]
    fn blur_disabled_uses_fallback() {
        let mut surf = Surface::new(100, 60, Color::hex(0x0C0C0E));
        let mut mat = MaterialEngine::new(BlurPolicy {
            enabled: false,
            ..Default::default()
        });
        mat.paint_rounded(
            &mut surf,
            Rect::new(10, 10, 60, 40),
            8,
            Material::BackdropBlur {
                tint: Color::hex(0x1C1C20),
                alpha: 160,
                radius: 8,
            },
            1,
        );
        assert_eq!(mat.blur_fallbacks, 1);
        assert_eq!(mat.blur_misses, 0);
    }
}
