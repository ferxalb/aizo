//! Software backdrop filters with bounded working storage.

use crate::geom::Rect;
use crate::surface::Surface;
use crate::tokens::{Color, Opacity, Theme, ThemeMode};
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
    /// The semantic material in `theme`: thinner depths admit more of the
    /// backdrop through a lighter tint and a smaller diffusion radius.
    pub const fn for_theme(self, theme: &Theme) -> Material {
        let dark = matches!(theme.mode, ThemeMode::Dark);
        let alpha = match self {
            Self::Solid => return Material::Opaque(theme.colors.surface),
            Self::Thin if dark => Opacity::MATERIAL_THIN_DARK,
            Self::Thin => Opacity::MATERIAL_THIN_LIGHT,
            Self::Regular if dark => Opacity::MATERIAL_REGULAR_DARK,
            Self::Regular => Opacity::MATERIAL_REGULAR_LIGHT,
            Self::Thick if dark => Opacity::MATERIAL_THICK_DARK,
            Self::Thick => Opacity::MATERIAL_THICK_LIGHT,
        };
        self.tinted(theme.colors.surface, alpha)
    }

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
    /// One vertically interpolated row of filtered cells, 16-bit lanes.
    row: Vec<u64>,
    cache: Vec<CachedBlur>,
    ns_per_work: u64,
    pub blur_hits: u64,
    pub blur_misses: u64,
    pub blur_fallbacks: u64,
    pub last_blur_us: u64,
    pub sampled_pixels: u64,
    pub filtered_texels: u64,
    pub buffer_allocations: u64,
    /// Filtered draws reconstructed from 4x-reduced cells.
    pub reduced_4x: u64,
    /// Cumulative time spent sampling and filtering misses, in microseconds.
    pub filter_us: u64,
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
        bytes(&self.sample)
            + bytes(&self.work)
            + bytes(&self.capture)
            + self.row.capacity() * size_of::<u64>()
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
        self.paint_over(
            surf,
            r,
            radius,
            material,
            (domain, Sampling::Captured),
            |_| {},
        );
    }

    /// Repaint only the part of `r` inside the surface clip. The filter reads
    /// the support of that part alone, which must lie inside `composed`. Cell
    /// grid, reduction step and edge extension are those of a full
    /// `paint_in_domain` of `r`, so the repainted pixels are identical to it.
    pub fn paint_local(
        &mut self,
        surf: &mut Surface,
        r: Rect,
        corner_radius: i32,
        material: Material,
        (domain, composed): (Rect, Rect),
    ) {
        let sampling = Sampling::Local(composed);
        self.paint_over(surf, r, corner_radius, material, (domain, sampling), |_| {});
    }

    /// Conservative source read by `paint_local` for the part `vis` of `r`.
    pub fn local_support(r: Rect, vis: Rect, material: Material, domain: Rect) -> Rect {
        match material {
            Material::BackdropBlur { radius, .. } if radius != 0 => {
                let local = |step| local_filter(filter(r, domain, radius, step), vis, step).source;
                local(2).union(local(4))
            }
            _ => vis.intersect(domain),
        }
    }

    /// Columns of `r` whose filtered value can depend on pixels in `changed`.
    pub fn affected(r: Rect, changed: Rect, material: Material) -> Rect {
        let pad = match material {
            Material::BackdropBlur { radius, .. } if radius != 0 => {
                halo(radius, 2).max(halo(radius, 4))
            }
            _ => 0,
        };
        if !r.overlaps(changed.expand(pad)) {
            return Rect::default();
        }
        Rect::from_edges(changed.x0 - pad, r.y0, changed.x1 + pad, r.y1).intersect(r)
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
        self.paint_over(
            surf,
            r,
            corner_radius,
            material,
            (domain, Sampling::Domain),
            |_| {},
        );
    }

    /// Draw decoration beneath the material after capturing the backdrop.
    pub(crate) fn paint_over(
        &mut self,
        surf: &mut Surface,
        r: Rect,
        corner_radius: i32,
        material: Material,
        (domain, sampling): (Rect, Sampling),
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
            let fresh = match sampling {
                Sampling::Captured => self.captured,
                Sampling::Domain => surf.clip,
                Sampling::Local(composed) => composed,
            };
            let captured = sampling == Sampling::Captured;
            for step in [2, 4] {
                let mut f = filter(r, domain, radius, step);
                if let Sampling::Local(_) = sampling {
                    // Choose the step a full repaint would admit.
                    if !self.admits(f) {
                        continue;
                    }
                    f = local_filter(f, vis, step);
                }
                if f.source.intersect(fresh) != f.source {
                    continue;
                }
                let previous_cost = self.ns_per_work;
                if let Some(slot) = self.prepare(surf, f, captured) {
                    underlay(surf);
                    let shade = Shade {
                        r,
                        vis,
                        corner_radius,
                        tint,
                        alpha,
                    };
                    let (entry, row) = (&self.cache[slot], &mut self.row);
                    if step == 2 {
                        composite::<2>(surf, shade, entry, f, row);
                    } else {
                        self.reduced_4x += 1;
                        composite::<4>(surf, shade, entry, f, row);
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

    fn prepare(&mut self, surf: &Surface, f: Filter, captured: bool) -> Option<usize> {
        let start = Instant::now();
        let hits = self.blur_hits;
        let slot = self.lookup_or_filter(surf, f, captured, start);
        if self.blur_hits == hits {
            self.filter_us += start.elapsed().as_micros() as u64;
        }
        slot
    }

    fn lookup_or_filter(
        &mut self,
        surf: &Surface,
        f: Filter,
        captured: bool,
        start: Instant,
    ) -> Option<usize> {
        let deadline = start.checked_add(Duration::from_micros(self.policy.budget_us))?;
        let (w, h) = dimensions(f);
        let need = w * h;
        let units = work_units(f);
        let required = need * 2 * size_of::<u32>();
        let limit_ns = self.policy.budget_us.saturating_mul(1000);
        if !self.admits(f) {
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
                return Some(slot);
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
        Some(self.cache.len() - 1)
    }

    /// Static admission: retained bytes and estimated work within budget.
    fn admits(&self, f: Filter) -> bool {
        let (w, h) = dimensions(f);
        let required = w * h * 2 * size_of::<u32>();
        let limit_ns = self.policy.budget_us.saturating_mul(1000);
        required <= CACHE_BYTES.min(SCRATCH_BYTES)
            && work_units(f).saturating_mul(self.ns_per_work.max(INITIAL_NS_PER_WORK)) <= limit_ns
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sampling {
    /// The surface clip is freshly composed up to the domain boundaries.
    Domain,
    /// A capture taken before sibling surfaces were painted.
    Captured,
    /// Only this rectangle is freshly composed; repaint the clipped part.
    Local(Rect),
}

fn work_units(f: Filter) -> u64 {
    let (w, h) = dimensions(f);
    (w * h * (2 * f.passes + 1) + f.source.area() as usize / 4) as u64
}

fn passes(radius: u8) -> usize {
    if radius >= 12 {
        3
    } else {
        2
    }
}

fn cell_radius(radius: u8, step: usize) -> usize {
    (usize::from(radius) / step).clamp(1, 12)
}

/// Include reconstruction neighbors and the footprint of their source cells.
fn halo(radius: u8, step: usize) -> i32 {
    ((cell_radius(radius, step) * passes(radius) + 2) * step) as i32
}

/// The part of the full filter `f` that reconstructs `vis`. Cells keep the
/// full filter's grid. Edges that are not full-filter edges lie at least one
/// halo from `vis`, so their extension cannot reach a reconstructed pixel.
fn local_filter(f: Filter, vis: Rect, step: usize) -> Filter {
    let full = f.source;
    let pad = ((f.radius * f.passes + 2) * step) as i32;
    let want = vis.expand(pad).intersect(full);
    if want.is_empty() {
        return Filter { source: want, ..f };
    }
    let snap = |v: i32, origin: i32| origin + (v - origin) / step as i32 * step as i32;
    Filter {
        source: Rect::from_edges(
            snap(want.x0, full.x0),
            snap(want.y0, full.y0),
            want.x1,
            want.y1,
        ),
        ..f
    }
}

fn filter(r: Rect, domain: Rect, radius: u8, step: usize) -> Filter {
    let passes = passes(radius);
    let halo = halo(radius, step);
    let radius = cell_radius(radius, step);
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

/// Destination geometry and tint of one material draw.
#[derive(Clone, Copy)]
struct Shade {
    r: Rect,
    vis: Rect,
    corner_radius: i32,
    tint: Color,
    alpha: u8,
}

const LANES: u64 = 0x00ff_00ff_00ff;

/// Bilinear reconstruction and tint, separable form of `axis` interpolation.
/// Each output row first interpolates the two filtered cell rows it reads,
/// then interpolates horizontally. The integer sum equals the 2D weights.
fn composite<const STEP: usize>(
    surf: &mut Surface,
    shade: Shade,
    entry: &CachedBlur,
    f: Filter,
    row: &mut Vec<u64>,
) {
    let Shade {
        r,
        vis,
        corner_radius,
        tint,
        alpha: tint_alpha,
    } = shade;
    let (w, h) = dimensions(f);
    let source = f.source;
    let rad = corner_radius.max(0).min(r.width() / 2).min(r.height() / 2);
    let rf = rad as f32;
    let cx_l = r.x0 as f32 + rf;
    let cx_r = r.x1 as f32 - rf;
    let cy_t = r.y0 as f32 + rf;
    let cy_b = r.y1 as f32 - rf;
    // Cells read by this row span, as `axis` would select them.
    let (first, _, _) = axis::<STEP>(vis.x0 - source.x0, w);
    let (_, last, _) = axis::<STEP>(vis.x1 - 1 - source.x0, w);
    row.clear();
    row.resize(last + 1, 0);
    // Tint terms per 16-bit lane: tint * alpha + 127, and backdrop weight.
    let a = u64::from(tint_alpha);
    let tint_term = unpack(tint.0) * a + 0x7f_007f_007f;
    let inverse = 255 - a;
    // axis(): pos = px * 8 / STEP + 4 / STEP - 4, exact for STEP 2 and 4.
    let advance = (8 / STEP) as i32;
    let pos0 = (vis.x0 - source.x0) * advance + (4 / STEP) as i32 - 4;

    for y in vis.y0..vis.y1 {
        let (y0, y1, fy) = axis::<STEP>(y - source.y0, h);
        let top = &entry.pixels[y0 * w..(y0 + 1) * w];
        let bottom = &entry.pixels[y1 * w..(y1 + 1) * w];
        for i in first..=last {
            row[i] = unpack(top[i]) * (8 - fy) + unpack(bottom[i]) * fy;
        }
        let dst_row = (y * surf.w) as usize;
        let in_y_corner = rad > 0 && (y < r.y0 + rad || y >= r.y1 - rad);
        let dy = if y < r.y0 + rad {
            (y as f32 + 0.5) - cy_t
        } else {
            (y as f32 + 0.5) - cy_b
        };

        let mut pos = pos0;
        for x in vis.x0..vis.x1 {
            let p = pos.max(0) as usize;
            pos += advance;
            let lo = (p / 8).min(w - 1);
            let hi = (lo + 1).min(w - 1);
            let fx = (p % 8) as u64;
            let blurred = ((row[lo] * (8 - fx) + row[hi] * fx + 0x20_0020_0020) >> 6) & LANES;
            // blend_over per lane: (backdrop * (255 - a) + tint * a + 127) / 255.
            let t = blurred * inverse + tint_term;
            let tinted = pack(((t + ((t >> 8) & LANES) + 0x1_0001_0001) >> 8) & LANES);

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

/// Rounded mean of a box window: `(sum + radius) / win` for every channel,
/// with sums kept in 16-bit lanes. The reciprocal is exact for these sums.
#[derive(Clone, Copy)]
struct Mean {
    round: u64,
    reciprocal: u64,
}

impl Mean {
    fn new(radius: usize) -> Self {
        let win = (radius * 2 + 1) as u64;
        Self {
            round: radius as u64 * 0x1_0001_0001,
            reciprocal: (1u64 << 24).div_ceil(win),
        }
    }

    #[inline]
    fn of(self, sum: u64) -> u32 {
        let s = sum + self.round;
        let lane = |shift: u32| (((s >> shift) & 0xffff) * self.reciprocal) >> 24;
        ((lane(32) << 16) | (lane(16) << 8) | lane(0)) as u32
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
    let mean = Mean::new(rad);
    for y in 0..h {
        if y % 16 == 0 && Instant::now() >= deadline {
            return false;
        }
        let row = &src[y * w..(y + 1) * w];
        let out = &mut dst[y * w..(y + 1) * w];
        let mut sum = 0u64;
        for i in 0..=(rad * 2) {
            sum += unpack(row[i.saturating_sub(rad).min(w - 1)]);
        }
        for (x, o) in out.iter_mut().enumerate() {
            *o = mean.of(sum);
            // The outgoing texel is part of the sum, so no lane borrows.
            sum = sum + unpack(row[(x + rad + 1).min(w - 1)]) - unpack(row[x.saturating_sub(rad)]);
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
    let mean = Mean::new(rad);
    for x in 0..w {
        if x % 16 == 0 && Instant::now() >= deadline {
            return false;
        }
        let mut sum = 0u64;
        for i in 0..=(rad * 2) {
            sum += unpack(src[i.saturating_sub(rad).min(h - 1) * w + x]);
        }
        for y in 0..h {
            dst[y * w + x] = mean.of(sum);
            sum = sum + unpack(src[(y + rad + 1).min(h - 1) * w + x])
                - unpack(src[y.saturating_sub(rad) * w + x]);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The M004 running sums with per-channel division, kept as the reference.
    fn reference_box_blur_h(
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
                dst[row + x] = (((sr + round) / win) << 16)
                    | (((sg + round) / win) << 8)
                    | ((sb + round) / win);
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

    fn reference_box_blur_v(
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
                dst[y * w + x] = (((sr + round) / win) << 16)
                    | (((sg + round) / win) << 8)
                    | ((sb + round) / win);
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

    #[test]
    fn lane_box_filter_matches_reference() {
        let far = Instant::now() + Duration::from_secs(60);
        let mut seed = 7u32;
        for (w, h) in [(1, 1), (3, 2), (37, 23), (64, 5)] {
            let src: Vec<u32> = (0..w * h)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    if seed & 0x100 == 0 {
                        0xff_ffff
                    } else {
                        seed >> 8
                    }
                })
                .collect();
            for rad in 1..=12 {
                let (mut a, mut b) = (vec![0; w * h], vec![0; w * h]);
                assert!(box_blur_h(&src, &mut a, w, h, rad, far));
                assert!(reference_box_blur_h(&src, &mut b, w, h, rad, far));
                assert_eq!(a, b, "h {w}x{h} r{rad}");
                assert!(box_blur_v(&src, &mut a, w, h, rad, far));
                assert!(reference_box_blur_v(&src, &mut b, w, h, rad, far));
                assert_eq!(a, b, "v {w}x{h} r{rad}");
            }
        }
    }

    /// The M004 per-pixel reconstruction, kept as the reference for exactness.
    #[allow(clippy::too_many_arguments)]
    fn reference_composite<const STEP: usize>(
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

    fn engine() -> MaterialEngine {
        MaterialEngine::new(BlurPolicy {
            budget_us: 1_000_000,
            ..BlurPolicy::default()
        })
    }

    #[test]
    fn depths_stay_ordered_and_separated_in_both_appearances() {
        for theme in [Theme::dark(), Theme::light()] {
            let mut stats = Vec::new();
            for depth in [
                MaterialDepth::Thin,
                MaterialDepth::Regular,
                MaterialDepth::Thick,
            ] {
                let mut surf = Surface::new(160, 80, theme.colors.canvas);
                for y in 0..80 {
                    for x in 0..160 {
                        if (x / 8 + y / 8) % 2 == 0 {
                            surf.px[y * 160 + x] = theme.colors.text_muted.0;
                        }
                    }
                }
                let card = Rect::new(20, 10, 120, 60);
                engine().paint_rounded(&mut surf, card, 8, depth.for_theme(&theme));
                let luma: Vec<f64> = (30..60)
                    .flat_map(|y| (40..120).map(move |x| (x, y)))
                    .map(|(x, y)| {
                        let p = surf.px[y * 160 + x];
                        0.2126 * f64::from((p >> 16) & 0xff)
                            + 0.7152 * f64::from((p >> 8) & 0xff)
                            + 0.0722 * f64::from(p & 0xff)
                    })
                    .collect();
                let mean = luma.iter().sum::<f64>() / luma.len() as f64;
                let var = luma.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / luma.len() as f64;
                stats.push((mean, var.sqrt()));
            }
            let tint = f64::from(theme.colors.surface.g());
            for pair in stats.windows(2) {
                // Each deeper material moves toward its tint and hides more texture.
                assert!(
                    (pair[1].0 - tint).abs() + 4.0 < (pair[0].0 - tint).abs(),
                    "{:?} {stats:?}",
                    theme.mode
                );
                assert!(pair[1].1 < pair[0].1, "{:?} {stats:?}", theme.mode);
            }
        }
        assert_eq!(
            MaterialDepth::Solid.for_theme(&Theme::dark()),
            Material::Opaque(Theme::dark().colors.surface)
        );
    }

    #[test]
    fn local_repaint_equals_full_repaint_at_both_steps() {
        let (w, h) = (300, 90);
        let mut backdrop = Surface::new(w, h, Color::hex(0));
        for (i, p) in backdrop.px.iter_mut().enumerate() {
            let (x, y) = (i as u32 % w as u32, i as u32 / w as u32);
            *p = if (x / 7 + y / 5) % 3 == 0 {
                0xf0_e0d0
            } else {
                (x * 0x10101 + y * 0x30507) & 0xff_ffff
            };
        }
        let screen = backdrop.bounds();
        let panel = Rect::new(0, 0, w, 32);
        for depth in [
            MaterialDepth::Thin,
            MaterialDepth::Regular,
            MaterialDepth::Thick,
        ] {
            let mat = depth.tinted(Color::hex(0x20_2428), 180);
            // A generous budget admits 2x; this one admits only 4x for the full panel.
            let full_units = |step| work_units(filter(panel, screen, 12, step));
            for budget_us in [
                1_000_000,
                (full_units(4) * INITIAL_NS_PER_WORK).div_ceil(1000) + 1,
            ] {
                let policy = BlurPolicy {
                    budget_us,
                    ..BlurPolicy::default()
                };
                let mut full = Surface::new(w, h, Color::hex(0));
                full.px.copy_from_slice(&backdrop.px);
                let mut reference = MaterialEngine::new(policy);
                reference.paint_in_domain(&mut full, panel, 0, mat, screen);
                assert_eq!(reference.blur_fallbacks, 0);
                if depth == MaterialDepth::Thick {
                    assert_eq!(reference.reduced_4x, u64::from(budget_us != 1_000_000));
                }
                for changed in [
                    Rect::new(0, 10, 9, 9),
                    Rect::new(97, 3, 41, 60),
                    Rect::new(280, 0, 20, 90),
                ] {
                    let vis = MaterialEngine::affected(panel, changed, mat);
                    let support = MaterialEngine::local_support(panel, vis, mat, screen);
                    let mut part = Surface::new(w, h, Color::hex(0));
                    part.px.copy_from_slice(&backdrop.px);
                    let mut local = MaterialEngine::new(policy);
                    part.clip = vis;
                    local.paint_local(&mut part, panel, 0, mat, (screen, support));
                    assert_eq!(local.blur_fallbacks, 0);
                    assert_eq!(local.reduced_4x, reference.reduced_4x);
                    for y in 0..h {
                        for x in 0..w {
                            let i = (y * w + x) as usize;
                            let want = if vis.contains(x, y) {
                                full.px[i]
                            } else {
                                backdrop.px[i]
                            };
                            assert_eq!(
                                part.px[i], want,
                                "{depth:?} {budget_us} {changed:?} ({x},{y})"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn separable_reconstruction_matches_reference() {
        let domain = Rect::new(0, 0, 160, 120);
        let mut seed = 0x1234_5678u32;
        for (step, radius) in [(2, 4u8), (2, 8), (2, 12), (4, 8), (4, 12)] {
            for (r, clip, corner) in [
                (Rect::new(10, 12, 97, 61), Rect::new(0, 0, 160, 120), 12),
                (Rect::new(-7, 3, 80, 40), Rect::new(5, 9, 31, 22), 0),
                (Rect::new(40, 50, 120, 90), Rect::new(41, 60, 77, 70), 9),
                (Rect::new(0, 0, 160, 120), Rect::new(0, 0, 160, 120), 0),
            ] {
                let f = filter(r, domain, radius, step);
                let (w, h) = dimensions(f);
                let entry = CachedBlur {
                    filter: Some(f),
                    input: Vec::new(),
                    pixels: (0..w * h)
                        .map(|_| {
                            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                            seed >> 8
                        })
                        .collect(),
                };
                for (tint, alpha) in [
                    (0x00_0000, 0),
                    (0xff_ffff, 255),
                    (0x3a_80c4, 147),
                    (0x18_1c22, 200),
                ] {
                    let mut expected = Surface::new(160, 120, Color::hex(0x55_6677));
                    expected.clip = clip;
                    let vis = r.intersect(clip).clip(160, 120);
                    let mut fast = Surface::new(160, 120, Color::hex(0x55_6677));
                    fast.clip = clip;
                    let tint = Color::hex(tint);
                    let shade = Shade {
                        r,
                        vis,
                        corner_radius: corner,
                        tint,
                        alpha,
                    };
                    let mut row = Vec::new();
                    if step == 2 {
                        reference_composite::<2>(
                            &mut expected,
                            r,
                            vis,
                            corner,
                            tint,
                            alpha,
                            &entry,
                            f,
                        );
                        composite::<2>(&mut fast, shade, &entry, f, &mut row);
                    } else {
                        reference_composite::<4>(
                            &mut expected,
                            r,
                            vis,
                            corner,
                            tint,
                            alpha,
                            &entry,
                            f,
                        );
                        composite::<4>(&mut fast, shade, &entry, f, &mut row);
                    }
                    assert!(
                        expected.px == fast.px,
                        "step {step} radius {radius} {r:?} {clip:?}"
                    );
                }
            }
        }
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
