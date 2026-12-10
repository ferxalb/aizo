# ADR 0016 — Exact composition fast paths and per-depth materials

- Status: Accepted
- Date: 2026-12-10
- Builds on ADR 0015. Measurements: [M004.1 composition report](../m004.1-composition-report.md).

## Context

M004's render stress regressed against M003 under TCG. Callgrind over the in-process replay of the render-stress drag
attributed about 33% of instructions to window shadows, 26% to the panel material, 16% to scanout copying and 10% to the
indexed wallpaper. The Gallery's Thin and Regular cards differed by less than one just-noticeable difference (CIE76
ΔE 0.09 dark, 0.21 light), because all three translucent depths shared one tint opacity.

## Decision

Every fast path writes exactly the pixels the M004 path wrote. Tests compare each one with the M004 reference
implementation, or with a full redraw.

- **Shadows.** The falloff alpha comes from a lookup table keyed by squared distance. The table is built from the M004
  float formula, and at most four tables are retained. Rows are split into spans, and a constant-alpha core is blended
  without per-pixel evaluation. When an opaque rounded window body is drawn on top, pixels it covers are skipped.
- **Backdrop reconstruction and filtering.** Reconstruction is separable: one vertically interpolated row of filtered
  cells, then incremental horizontal interpolation. Tint and box means use 16-bit lane packing, with exact division by
  255 and exact reciprocal multiplication for every supported window width. The per-filter admission policy, cache
  identity (exact reduced-texel comparison), budgets and fallback are unchanged.
- **Scanout.** Damage rows are copied as `u32` slices into the mapped dumb buffer instead of per byte.
- **Occlusion.** The vertical middle band of an opaque window, inset by its corner radius, hides every layer below it.
  Lower layers and the wallpaper are composed only over the uncovered parts of the clip. Once the clip has
  been split into more than eight pieces, further covers are ignored, so the result stays conservative. Gallery viewports, whose materials
  sample lower layers, are always composed over the whole clip.
- **Local panel repaint.** When the panel only widens damage, the panel material is repainted over the columns within
  one filter halo of the damage. The local filter is snapped to the full filter's cell grid, and it uses the reduction
  step that a full panel repaint would admit. Pixels outside the panel's damaged columns are saved and restored, so the
  output equals a full repaint.
- **Materials.** Thin, Regular and Thick take their own tint opacity per appearance from new `Opacity` tokens
  (`MaterialDepth::for_theme`). Blur radii and pass counts are unchanged, and Solid stays opaque.

## Rejected after measurement

- **Full XRGB wallpaper copy.** About 3× faster to draw under qemu-user, but it retains +2.36 MB at 1024×768. M004's
  idle RSS saving was a goal, so the indexed format stays. Wallpaper work is reduced by occlusion instead.
- **Bounded wallpaper tile cache** (64×64 tiles, 512 KiB LRU) and **row-run or unrolled index expansion.** All were
  slower than the plain indexed loop on the drag path, because the moving damage rarely reuses a tile.
- **Shared per-frame material budget.** Filter-miss time per frame stayed far below the 12 ms per-filter budget, with
  no fallback in any replay. A shared budget would make a material's result depend on the other materials in the same
  frame. A partial redraw could then differ from a full redraw, which breaks the equivalence ADR 0015 relies on.

## Consequences

The compositor keeps ADR 0015's correctness model, memory limits and deterministic fallback. The shadow tables add at
most 4 × (largest squared distance) bytes, and the panel margins add two strips of panel height. `Surface::shadow_cache_bytes`
reports the table bytes. Occlusion relies on the window body being opaque. A future translucent window
style must opt out through the same `covers` test.
