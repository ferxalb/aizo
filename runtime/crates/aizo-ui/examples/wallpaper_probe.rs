//! Wallpaper reconstruction experiments (M004.1). Every variant writes the
//! exact XRGB8888 colors of `Surface::draw_wallpaper` and is checked against
//! it before timing. Prints one JSON line per variant: retained bytes and the
//! mean time for one 600x366 damage rectangle swept along the render-stress
//! drag path. Run natively, under qemu-user, or inside the guest.

use aizo_ui::{Rect, Surface, Theme, ThemeMode};
use std::hint::black_box;
use std::time::Instant;

const W: usize = 1024;
const H: usize = 768;
const TILE: usize = 64;

/// Same index field as `Surface::draw_wallpaper`.
fn indices() -> Vec<u8> {
    let (wf, hf) = (W as f32, H as f32);
    let mut out = vec![0u8; W * H];
    for (y, row) in out.as_chunks_mut::<W>().0.iter_mut().enumerate() {
        let yn = y as f32 / hf;
        for (x, pixel) in row.iter_mut().enumerate() {
            let xn = x as f32 / wf;
            let dx = xn - 0.68;
            let dy = yn - 0.34;
            let glow = (1.0 - (dx * dx * 1.6 + dy * dy * 2.2).sqrt()).clamp(0.0, 1.0);
            let wave = ((xn * 3.1 + yn * 1.4).sin() * 0.5 + 0.5) * 0.32;
            *pixel = ((glow * glow * 0.58 + wave * glow * 0.42) * 255.0).clamp(0.0, 180.0) as u8;
        }
    }
    out
}

fn zip_rows(dst: &mut [u32], idx: &[u8], pal: &[u32; 181], r: Rect) {
    for y in r.y0 as usize..r.y1 as usize {
        let range = y * W + r.x0 as usize..y * W + r.x1 as usize;
        for (d, &i) in dst[range.clone()].iter_mut().zip(&idx[range]) {
            *d = pal[i as usize];
        }
    }
}

fn unrolled_rows(dst: &mut [u32], idx: &[u8], pal: &[u32; 181], r: Rect) {
    for y in r.y0 as usize..r.y1 as usize {
        let range = y * W + r.x0 as usize..y * W + r.x1 as usize;
        let (d, i) = (&mut dst[range.clone()], &idx[range]);
        let (dc, d_rem) = d.as_chunks_mut::<8>();
        let (ic, i_rem) = i.as_chunks::<8>();
        for (d8, i8) in dc.iter_mut().zip(ic.iter()) {
            let v = u64::from_le_bytes(*i8);
            for (k, d) in d8.iter_mut().enumerate() {
                *d = pal[((v >> (8 * k)) & 0xff) as usize];
            }
        }
        for (d, &i) in d_rem.iter_mut().zip(i_rem) {
            *d = pal[i as usize];
        }
    }
}

/// Per-row runs of equal indices: (start column, index).
struct Runs {
    starts: Vec<u32>,
    row_first: Vec<u32>,
    values: Vec<u8>,
}

fn runs(idx: &[u8]) -> Runs {
    let mut r = Runs {
        starts: vec![],
        row_first: vec![],
        values: vec![],
    };
    for row in idx.as_chunks::<W>().0 {
        r.row_first.push(r.starts.len() as u32);
        for (x, &v) in row.iter().enumerate() {
            if x == 0 || row[x - 1] != v {
                r.starts.push(x as u32);
                r.values.push(v);
            }
        }
    }
    r.row_first.push(r.starts.len() as u32);
    r
}

fn run_rows(dst: &mut [u32], runs: &Runs, pal: &[u32; 181], r: Rect) {
    for y in r.y0 as usize..r.y1 as usize {
        let (a, b) = (runs.row_first[y] as usize, runs.row_first[y + 1] as usize);
        let starts = &runs.starts[a..b];
        let mut k = starts.partition_point(|&s| s <= r.x0 as u32) - 1;
        let mut x = r.x0 as usize;
        while x < r.x1 as usize {
            let end = starts
                .get(k + 1)
                .map_or(W, |&s| s as usize)
                .min(r.x1 as usize);
            dst[y * W + x..y * W + end].fill(pal[runs.values[a + k] as usize]);
            x = end;
            k += 1;
        }
    }
}

fn copy_rows(dst: &mut [u32], full: &[u32], r: Rect) {
    for y in r.y0 as usize..r.y1 as usize {
        let range = y * W + r.x0 as usize..y * W + r.x1 as usize;
        dst[range.clone()].copy_from_slice(&full[range]);
    }
}

/// LRU cache of expanded 64x64 tiles within a byte budget.
struct Tiles {
    budget: usize,
    slots: Vec<(usize, u64, Vec<u32>)>,
    clock: u64,
    misses: u64,
}

impl Tiles {
    fn draw(&mut self, dst: &mut [u32], idx: &[u8], pal: &[u32; 181], r: Rect) {
        let (tx0, tx1) = (r.x0 as usize / TILE, (r.x1 as usize).div_ceil(TILE));
        let (ty0, ty1) = (r.y0 as usize / TILE, (r.y1 as usize).div_ceil(TILE));
        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                self.clock += 1;
                let id = ty * (W / TILE) + tx;
                let slot = match self.slots.iter().position(|s| s.0 == id) {
                    Some(slot) => slot,
                    None => {
                        self.misses += 1;
                        let mut px = if (self.slots.len() + 1) * TILE * TILE * 4 > self.budget {
                            let lru = (0..self.slots.len())
                                .min_by_key(|&i| self.slots[i].1)
                                .unwrap();
                            self.slots.swap_remove(lru).2
                        } else {
                            vec![0; TILE * TILE]
                        };
                        for row in 0..TILE {
                            let s = (ty * TILE + row) * W + tx * TILE;
                            for (d, &i) in
                                px[row * TILE..][..TILE].iter_mut().zip(&idx[s..s + TILE])
                            {
                                *d = pal[i as usize];
                            }
                        }
                        self.slots.push((id, 0, px));
                        self.slots.len() - 1
                    }
                };
                self.slots[slot].1 = self.clock;
                let tile = Rect::new(
                    (tx * TILE) as i32,
                    (ty * TILE) as i32,
                    TILE as i32,
                    TILE as i32,
                );
                let v = tile.intersect(r);
                let px = &self.slots[slot].2;
                for y in v.y0..v.y1 {
                    let src = (y as usize - ty * TILE) * TILE + v.x0 as usize - tx * TILE;
                    let d = y as usize * W + v.x0 as usize;
                    let n = v.width() as usize;
                    dst[d..d + n].copy_from_slice(&px[src..src + n]);
                }
            }
        }
    }
}

/// Damage rectangles of the render-stress drag (window origin path).
fn path() -> Vec<Rect> {
    (0..160i32)
        .map(|i| {
            let s = if (i / 4) % 2 == 0 { 1 } else { -1 };
            let k = (i % 4) + 1;
            let x = (72 + (s * 200 * k).div_euclid(4) - 24).clamp(0, W as i32 - 600);
            let y = (82 + (s * 140 * k).div_euclid(4) - 16).clamp(0, H as i32 - 366);
            Rect::new(x, y, 600, 366)
        })
        .collect()
}

fn time(name: &str, bytes: usize, rounds: usize, mut f: impl FnMut(Rect)) {
    let path = path();
    for &r in &path {
        f(r);
    }
    let start = Instant::now();
    for _ in 0..rounds {
        for &r in &path {
            f(r);
        }
    }
    let per = start.elapsed().as_nanos() as f64 / (rounds * path.len()) as f64 / 1000.0;
    println!(
        "{{\"variant\":\"{name}\",\"retained_bytes\":{bytes},\"mean_us_per_600x366\":{per:.2},\"draws\":{}}}",
        rounds * path.len()
    );
}

fn main() {
    let rounds: usize = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let theme = Theme::new(ThemeMode::Dark);
    let mut reference = Surface::new(W as i32, H as i32, theme.colors.canvas);
    reference.draw_wallpaper(&theme);
    let idx = indices();
    let pal: [u32; 181] = std::array::from_fn(|i| {
        theme
            .colors
            .canvas
            .lerp(theme.colors.wallpaper_tint, i as u8)
            .0
    });
    let full: Vec<u32> = idx.iter().map(|&i| pal[i as usize]).collect();
    assert!(
        full == reference.px,
        "index field must equal draw_wallpaper"
    );
    let rl = runs(&idx);
    let mut tiles = Tiles {
        budget: 512 * 1024,
        slots: vec![],
        clock: 0,
        misses: 0,
    };
    let screen = Rect::new(0, 0, W as i32, H as i32);
    let mut dst = vec![0u32; W * H];
    for check in 0..5 {
        dst.fill(0);
        match check {
            0 => zip_rows(&mut dst, &idx, &pal, screen),
            1 => unrolled_rows(&mut dst, &idx, &pal, screen),
            2 => run_rows(&mut dst, &rl, &pal, screen),
            3 => copy_rows(&mut dst, &full, screen),
            _ => tiles.draw(&mut dst, &idx, &pal, screen),
        }
        assert!(
            dst == reference.px,
            "variant {check} must reproduce exact colors"
        );
    }
    tiles.slots.clear();
    tiles.misses = 0;

    let mut surf = Surface::new(W as i32, H as i32, theme.colors.canvas);
    surf.draw_wallpaper(&theme);
    let bytes = surf.wallpaper_cache_bytes();
    time("surface_draw_wallpaper", bytes, rounds, |r| {
        surf.clip = r;
        surf.draw_wallpaper(&theme);
        black_box(&surf.px);
    });
    time("indexed_zip", idx.len() + 181 * 4, rounds, |r| {
        zip_rows(&mut dst, &idx, &pal, r);
        black_box(&dst);
    });
    time("indexed_unrolled8", idx.len() + 181 * 4, rounds, |r| {
        unrolled_rows(&mut dst, &idx, &pal, r);
        black_box(&dst);
    });
    let run_bytes = rl.starts.len() * 4 + rl.values.len() + rl.row_first.len() * 4 + 181 * 4;
    time("row_runs", run_bytes, rounds, |r| {
        run_rows(&mut dst, &rl, &pal, r);
        black_box(&dst);
    });
    time("full_xrgb_copy", full.len() * 4, rounds, |r| {
        copy_rows(&mut dst, &full, r);
        black_box(&dst);
    });
    time(
        "tiles_512k_lru_plus_indices",
        idx.len() + 512 * 1024,
        rounds,
        |r| {
            tiles.draw(&mut dst, &idx, &pal, r);
            black_box(&dst);
        },
    );
    println!(
        "{{\"variant\":\"tiles_512k_lru_plus_indices\",\"tile_misses\":{},\"tile_lookups\":{}}}",
        tiles.misses, tiles.clock
    );
    println!(
        "{{\"runs_per_row_mean\":{:.1}}}",
        rl.starts.len() as f64 / H as f64
    );
}
