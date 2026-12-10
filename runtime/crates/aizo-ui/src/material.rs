//! Software backdrop filters with bounded working storage.

use crate::geom::Rect;
use crate::surface::Surface;
use crate::tokens::Color;
use std::time::{Duration, Instant};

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
    /// Admission and deadline for one filter miss, in microseconds.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialDepth {
    Solid,
    Thin,
    Regular,
    Thick,
}

impl MaterialDepth {
    pub const fn tinted(self, tint: Color, alpha: u8) -> Material {
        let radius = match self {
            Self::Solid => return Material::Opaque(tint),
            Self::Thin => 4,
            Self::Regular => 8,
            Self::Thick => 12,
        };
        Material::BackdropBlur {
            tint,
            alpha,
            radius,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Filter {
    source: Rect,
    step: usize,
    radius: usize,
    passes: usize,
}

#[derive(Default)]
struct CachedBlur {
    filter: Option<Filter>,
    input: Vec<u32>,
    pixels: Vec<u32>,
}

const CACHE_BYTES: usize = 512 * 1024;
const SCRATCH_BYTES: usize = 512 * 1024;
const CAPTURE_BYTES: usize = 512 * 1024;
const MAX_ENTRIES: usize = 8;
const INITIAL_NS_PER_WORK: u64 = 70;

/// Cache entries store an exact copy of their reduced input. Reuse depends on
/// the local pixels seen by the filter, including its halo.
#[derive(Default)]
pub struct MaterialEngine {
    pub policy: BlurPolicy,
    sample: Vec<u32>,
    work: Vec<u32>,
    capture: Vec<u32>,
    captured: Rect,
    cache: Vec<CachedBlur>,
    ns_per_work: u64,
    pub blur_hits: u64,
    pub blur_misses: u64,
    pub blur_fallbacks: u64,
    pub last_blur_us: u64,
    pub sampled_pixels: u64,
    pub filtered_texels: u64,
    pub buffer_allocations: u64,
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
        self.captured = Rect::default();
        self.ns_per_work = 0;
    }

    pub fn admission_cost(&self) -> u64 {
        self.ns_per_work
    }

    pub fn cache_bytes(&self) -> usize {
        self.cache
            .iter()
            .map(|entry| bytes(&entry.input) + bytes(&entry.pixels))
            .sum()
    }

    pub fn scratch_bytes(&self) -> usize {
        bytes(&self.sample) + bytes(&self.work) + bytes(&self.capture)
    }

    /// Preserve the common source for sibling surfaces before any sibling is
    /// painted. The capture must be rebuilt by the caller on each redraw.
    pub fn capture_backdrop(&mut self, surf: &Surface, region: Rect) {
        self.captured = Rect::default();
        let region = region.intersect(surf.bounds());
        if !self.policy.enabled
            || region.is_empty()
            || region.intersect(surf.clip) != region
            || region.area() > (CAPTURE_BYTES / size_of::<u32>()) as u64
        {
            return;
        }
        resize(
            &mut self.capture,
            region.area() as usize,
            &mut self.buffer_allocations,
        );
        let width = region.width() as usize;
        for (row, pixels) in self.capture.chunks_exact_mut(width).enumerate() {
            let offset = (region.y0 as usize + row) * surf.w as usize + region.x0 as usize;
            pixels.copy_from_slice(&surf.px[offset..offset + width]);
        }
        self.captured = region;
    }

    pub fn paint_captured(
        &mut self,
        surf: &mut Surface,
        r: Rect,
        radius: i32,
        material: Material,
        domain: Rect,
    ) {
        self.paint_over(surf, r, radius, material, (domain, true), |_| {});
    }

    /// Conservative source support at both admitted sampling rates.
    pub fn support(r: Rect, material: Material, domain: Rect) -> Rect {
        match material {
            Material::BackdropBlur { radius, .. } if radius != 0 => filter(r, domain, radius, 2)
                .source
                .union(filter(r, domain, radius, 4).source),
            _ => r.intersect(domain),
        }
    }

    /// The active clip is a freshly composed layer. For partial redraws pass a
    /// stable layer boundary to paint_in_domain.
    pub fn paint_rounded(&mut self, surf: &mut Surface, r: Rect, radius: i32, material: Material) {
        self.paint_in_domain(surf, r, radius, material, surf.clip);
    }

    /// Sample only inside the stable layer domain and the freshly composed clip.
    pub fn paint_in_domain(
        &mut self,
        surf: &mut Surface,
        r: Rect,
        corner_radius: i32,
        material: Material,
        domain: Rect,
    ) {
        self.paint_over(surf, r, corner_radius, material, (domain, false), |_| {});
    }

    /// Draw decoration beneath the material after capturing the backdrop.
    pub(crate) fn paint_over(
        &mut self,
        surf: &mut Surface,
        r: Rect,
        corner_radius: i32,
        material: Material,
        (domain, captured): (Rect, bool),
        underlay: impl FnOnce(&mut Surface),
    ) {
        let vis = r.intersect(surf.clip).clip(surf.w, surf.h);
        if vis.is_empty() {
            underlay(surf);
            return;
        }
        let (tint, alpha, radius) = match material {
            Material::Opaque(c) => {
                underlay(surf);
                return surf.fill_rounded_rect(r, corner_radius, c, 255);
            }
            Material::Translucent { tint, alpha } => {
                underlay(surf);
                return surf.fill_rounded_rect(r, corner_radius, tint, alpha);
            }
            Material::BackdropBlur {
                tint,
                alpha,
                radius,
            } => (tint, alpha, radius),
        };
        let domain = domain.clip(surf.w, surf.h);
        if self.policy.enabled
            && radius > 0
            && r.area() <= self.policy.max_area_px
            && vis.intersect(domain) == vis
        {
            let fresh = if captured { self.captured } else { surf.clip };
            for step in [2, 4] {
                let f = filter(r, domain, radius, step);
                if f.source.intersect(fresh) != f.source {
                    continue;
                }
                let previous_cost = self.ns_per_work;
                if let Some(entry) = self.prepare(surf, f, captured) {
                    underlay(surf);
                    if step == 2 {
                        composite::<2>(surf, r, vis, corner_radius, tint, alpha, entry, f);
                    } else {
                        composite::<4>(surf, r, vis, corner_radius, tint, alpha, entry, f);
                    }
                    return;
                }
                if previous_cost != self.ns_per_work {
                    break;
                }
            }
        }
        underlay(surf);
        self.blur_fallbacks += 1;
        surf.fill_rounded_rect(r, corner_radius, tint, alpha.saturating_add(28).min(238));
    }

    fn prepare(&mut self, surf: &Surface, f: Filter, captured: bool) -> Option<&CachedBlur> {
        let start = Instant::now();
        let deadline = start.checked_add(Duration::from_micros(self.policy.budget_us))?;
        let (w, h) = dimensions(f);
        let need = w * h;
        let required = need * 2 * size_of::<u32>();
        let units = (need * (2 * f.passes + 1) + f.source.area() as usize / 4) as u64;
        let limit_ns = self.policy.budget_us.saturating_mul(1000);
        if required > CACHE_BYTES.min(SCRATCH_BYTES)
            || units.saturating_mul(self.ns_per_work.max(INITIAL_NS_PER_WORK)) > limit_ns
        {
            return None;
        }
        resize(&mut self.sample, need, &mut self.buffer_allocations);
        let source = f.source;
        let (pixels, stride, origin) = if captured {
            (
                &self.capture[..],
                self.captured.width() as usize,
                self.captured,
            )
        } else {
            (&surf.px[..], surf.w as usize, surf.bounds())
        };
        let offset = ((source.y0 - origin.y0) as usize * stride) + (source.x0 - origin.x0) as usize;
        let pixels = &pixels[offset..];
        let downsampled = if f.step == 2 {
            downsample::<2>(pixels, stride, source, w, &mut self.sample, deadline)
        } else {
            downsample::<4>(pixels, stride, source, w, &mut self.sample, deadline)
        };
        if !downsampled {
            self.record_timeout(limit_ns, units);
            return None;
        }
        self.sampled_pixels += f.source.area();
        let slot = self.cache.iter().position(|e| e.filter == Some(f));
        if let Some(slot) = slot {
            if self.cache[slot].input == self.sample {
                self.blur_hits += 1;
                return self.cache.get(slot);
            }
        }

        self.blur_misses += 1;
        resize(&mut self.work, need, &mut self.buffer_allocations);
        let mut entry = slot.map(|slot| self.cache.remove(slot)).unwrap_or_default();
        while self.cache.len() >= MAX_ENTRIES || self.cache_bytes() + required > CACHE_BYTES {
            let evicted = self.cache.remove(0);
            if entry.input.is_empty() && evicted.input.len() == need {
                entry = evicted;
            }
        }
        resize(&mut entry.input, need, &mut self.buffer_allocations);
        resize(&mut entry.pixels, need, &mut self.buffer_allocations);
        entry.input.copy_from_slice(&self.sample);
        let mut src = &entry.input[..];
        for _ in 0..f.passes {
            if !box_blur_h(src, &mut self.work, w, h, f.radius, deadline)
                || !box_blur_v(&self.work, &mut entry.pixels, w, h, f.radius, deadline)
            {
                self.record_timeout(limit_ns, units);
                return None;
            }
            src = &entry.pixels;
            self.filtered_texels += (need * 2) as u64;
        }
        self.last_blur_us = start.elapsed().as_micros() as u64;
        if Instant::now() >= deadline {
            self.record_timeout(limit_ns, units);
            return None;
        }
        entry.filter = Some(f);
        self.cache.push(entry);
        self.cache.last()
    }

    fn record_timeout(&mut self, limit_ns: u64, units: u64) {
        // Admission rejects workloads this large on subsequent draws, including
        // after movement or cache eviction.
        self.ns_per_work = self
            .ns_per_work
            .max(((limit_ns / units + 1) * 5).div_ceil(4));
    }
}

fn bytes(buf: &Vec<u32>) -> usize {
    buf.capacity() * size_of::<u32>()
}

fn resize(buf: &mut Vec<u32>, len: usize, allocations: &mut u64) {
    if buf.capacity() < len {
        *buf = vec![0; len];
        *allocations += 1;
    } else {
        buf.resize(len, 0);
    }
}

fn filter(r: Rect, domain: Rect, radius: u8, step: usize) -> Filter {
    let passes = if radius >= 12 { 3 } else { 2 };
    let radius = (usize::from(radius) / step).clamp(1, 12);
    // Include reconstruction neighbors and the footprint of their source cells.
    let halo = ((radius * passes + 2) * step) as i32;
    let visible = r.intersect(domain);
    let source = if visible.is_empty() {
        visible
    } else {
        visible.expand(halo).intersect(domain)
    };
    Filter {
        source,
        step,
        radius,
        passes,
    }
}

fn downsample<const STEP: usize>(
    pixels: &[u32],
    stride: usize,
    source: Rect,
    width: usize,
    output: &mut [u32],
    deadline: Instant,
) -> bool {
    let last_row = source.height() as usize - 1;
    let last_col = source.width() as usize - 1;
    let shift = (STEP * STEP).trailing_zeros();
    let bias = ((1u64 << shift) / 2) * 0x1_0001_0001;
    for (dy, dst) in output.chunks_exact_mut(width).enumerate() {
        if dy % 16 == 0 && Instant::now() >= deadline {
            return false;
        }
        let rows: [&[u32]; STEP] = std::array::from_fn(|i| {
            let y = (dy * STEP + i).min(last_row) * stride;
            &pixels[y..=y + last_col]
        });
        for (dx, pixel) in dst.iter_mut().enumerate() {
            let x = dx * STEP;
            let mut sum = 0;
            for row in rows {
                for col in x..x + STEP {
                    sum += unpack(row[col.min(last_col)]);
                }
            }
            *pixel = pack((sum + bias) >> shift);
        }
    }
    true
}

fn dimensions(f: Filter) -> (usize, usize) {
    (
        (f.source.width() as usize).div_ceil(f.step),
        (f.source.height() as usize).div_ceil(f.step),
    )
}

// 16-bit lanes isolate RGB channels during averaging and interpolation.
fn unpack(rgb: u32) -> u64 {
    u64::from(rgb & 0xff) | (u64::from(rgb & 0xff00) << 8) | (u64::from(rgb & 0xff0000) << 16)
}

fn pack(rgb: u64) -> u32 {
    ((rgb & 0xff) | ((rgb >> 8) & 0xff00) | ((rgb >> 16) & 0xff0000)) as u32
}

fn axis<const STEP: usize>(pixel: i32, len: usize) -> (usize, usize, u64) {
    // Pixel and cell centers differ by multiples of one eighth of a cell at
    // both supported sample rates.
    let pos = ((pixel * 8 + 4) / STEP as i32 - 4).max(0) as usize;
    let lo = (pos / 8).min(len - 1);
    (lo, (lo + 1).min(len - 1), (pos % 8) as u64)
}

#[allow(clippy::too_many_arguments)]
fn composite<const STEP: usize>(
    surf: &mut Surface,
    r: Rect,
    vis: Rect,
    corner_radius: i32,
    tint: Color,
    tint_alpha: u8,
    entry: &CachedBlur,
    f: Filter,
) {
    let (w, h) = dimensions(f);
    let source = f.source;
    let rad = corner_radius.max(0).min(r.width() / 2).min(r.height() / 2);
    let rf = rad as f32;
    let cx_l = r.x0 as f32 + rf;
    let cx_r = r.x1 as f32 - rf;
    let cy_t = r.y0 as f32 + rf;
    let cy_b = r.y1 as f32 - rf;

    for y in vis.y0..vis.y1 {
        let (y0, y1, fy) = axis::<STEP>(y - source.y0, h);
        let top = &entry.pixels[y0 * w..(y0 + 1) * w];
        let bottom = &entry.pixels[y1 * w..(y1 + 1) * w];
        let dst_row = (y * surf.w) as usize;
        let in_y_corner = rad > 0 && (y < r.y0 + rad || y >= r.y1 - rad);
        let dy = if y < r.y0 + rad {
            (y as f32 + 0.5) - cy_t
        } else {
            (y as f32 + 0.5) - cy_b
        };

        for x in vis.x0..vis.x1 {
            let (x0, x1, fx) = axis::<STEP>(x - source.x0, w);
            let top = unpack(top[x0]) * (8 - fx) + unpack(top[x1]) * fx;
            let bottom = unpack(bottom[x0]) * (8 - fx) + unpack(bottom[x1]) * fx;
            let blurred = pack((top * (8 - fy) + bottom * fy + 0x20_0020_0020) >> 6);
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

fn box_blur_h(
    src: &[u32],
    dst: &mut [u32],
    w: usize,
    h: usize,
    rad: usize,
    deadline: Instant,
) -> bool {
    let win = (rad * 2 + 1) as u32;
    let round = rad as u32;
    for y in 0..h {
        if y % 16 == 0 && Instant::now() >= deadline {
            return false;
        }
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
            dst[row + x] =
                (((sr + round) / win) << 16) | (((sg + round) / win) << 8) | ((sb + round) / win);
            let out_x = x.saturating_sub(rad);
            let in_x = (x + rad + 1).min(w - 1);
            let pout = src[row + out_x];
            let pin = src[row + in_x];
            sr = sr + ((pin >> 16) & 0xFF) - ((pout >> 16) & 0xFF);
            sg = sg + ((pin >> 8) & 0xFF) - ((pout >> 8) & 0xFF);
            sb = sb + (pin & 0xFF) - (pout & 0xFF);
        }
    }
    true
}

fn box_blur_v(
    src: &[u32],
    dst: &mut [u32],
    w: usize,
    h: usize,
    rad: usize,
    deadline: Instant,
) -> bool {
    let win = (rad * 2 + 1) as u32;
    let round = rad as u32;
    for x in 0..w {
        if x % 16 == 0 && Instant::now() >= deadline {
            return false;
        }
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
            dst[y * w + x] =
                (((sr + round) / win) << 16) | (((sg + round) / win) << 8) | ((sb + round) / win);
            let out_y = y.saturating_sub(rad);
            let in_y = (y + rad + 1).min(h - 1);
            let pout = src[out_y * w + x];
            let pin = src[in_y * w + x];
            sr = sr + ((pin >> 16) & 0xFF) - ((pout >> 16) & 0xFF);
            sg = sg + ((pin >> 8) & 0xFF) - ((pout >> 8) & 0xFF);
            sb = sb + (pin & 0xFF) - (pout & 0xFF);
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> MaterialEngine {
        MaterialEngine::new(BlurPolicy {
            budget_us: 1_000_000,
            ..BlurPolicy::default()
        })
    }

    #[test]
    fn halo_affects_surface_and_unrelated_pixels_keep_cache() {
        let screen = Rect::new(0, 0, 100, 80);
        let r = Rect::new(0, 7, 37, 29);
        let tint = Color::hex(0);
        let mat = MaterialDepth::Regular.tinted(tint, 0);
        let mut surf = Surface::new(100, 80, tint);
        let mut materials = engine();
        materials.paint_in_domain(&mut surf, r, 6, mat, screen);
        assert_eq!(materials.blur_misses, 1);
        surf.fill_rect(Rect::new(90, 75, 3, 3), Color::hex(0xffffff));
        materials.paint_in_domain(&mut surf, r, 6, mat, screen);
        assert_eq!(materials.blur_hits, 1);

        let allocations = materials.buffer_allocations;
        surf.fill_rect(Rect::new(37, 7, 6, 29), Color::hex(0xffffff));
        materials.paint_in_domain(&mut surf, r, 6, mat, screen);
        assert_eq!(materials.blur_misses, 2);
        assert_eq!(materials.buffer_allocations, allocations);
        assert!(surf.px[20 * 100 + 36] & 0xff > 0);
        assert_eq!(surf.px[20 * 100], 0);
    }

    #[test]
    fn admission_rejects_before_allocating_and_timeout_raises_cost_floor() {
        let mut surf = Surface::new(100, 80, Color::hex(0));
        let r = surf.clip;
        let mat = MaterialDepth::Thick.tinted(Color::hex(0xffffff), 120);
        let mut materials = engine();
        materials.policy.budget_us = 1;
        materials.paint_rounded(&mut surf, r, 6, mat);
        assert_eq!(materials.blur_fallbacks, 1);
        assert_eq!(materials.blur_misses, 0);
        assert_eq!(materials.buffer_allocations, 0);

        // Feed the same calibration path as a real deadline miss.
        materials.policy.budget_us = 12_000;
        let small = filter(r, r, 12, 4);
        let (w, h) = dimensions(small);
        materials.record_timeout(12_000_000, (w * h * 7 + r.area() as usize / 4) as u64);
        materials.paint_rounded(&mut surf, r, 6, mat);
        assert_eq!(materials.blur_fallbacks, 2);
        assert_eq!(materials.buffer_allocations, 0);
    }

    #[test]
    fn solid_color_survives_filter_at_odd_screen_edges() {
        let color = Color::hex(0x173bce);
        let mut surf = Surface::new(37, 23, color);
        let domain = surf.clip;
        let mut materials = engine();
        for depth in [
            MaterialDepth::Thin,
            MaterialDepth::Regular,
            MaterialDepth::Thick,
        ] {
            materials.paint_in_domain(
                &mut surf,
                Rect::new(-5, -2, 44, 28),
                8,
                depth.tinted(Color::hex(0), 0),
                domain,
            );
            assert!(surf.px.iter().all(|&pixel| pixel == color.0));
        }
        assert_eq!(materials.blur_misses, 3);
    }

    #[test]
    fn cache_and_scratch_remain_within_byte_budgets() {
        let mut surf = Surface::new(640, 480, Color::hex(0));
        let mut materials = engine();
        for i in 0..24 {
            let r = Rect::new(i * 5, 50, 340 + i * 2, 300 + i);
            let filter = MaterialDepth::Regular.tinted(Color::hex(0x113355), 128);
            surf.fill_rect(surf.clip, Color::hex(0x111111));
            materials.paint_rounded(&mut surf, r, 8, filter);
            assert!(materials.cache_bytes() <= CACHE_BYTES);
            assert!(materials.scratch_bytes() <= SCRATCH_BYTES);
        }
        assert_eq!(materials.blur_misses, 24);
    }
}
