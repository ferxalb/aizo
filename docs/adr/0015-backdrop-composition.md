# ADR 0015 — Layer-local backdrop composition

- Status: Accepted
- Date: 2026-12-10
- Builds on ADR 0014 and the native KMS/evdev shell.

## Decision

Rebuild the complete sampling support of every affected material before filtering. The shell expands its damage rectangle until it covers every intersecting material dependency and submits that expanded rectangle to KMS. A Gallery viewport is rebuilt as a unit when backdrop blur is enabled and its content is damaged. The cursor is a scanout overlay and has independent damage.

A material samples lower layers with a stable domain. Screen and viewport edges extend the last source texel. The launcher captures its source before the panel is painted. Gallery cards share a capture taken before any card is painted. Decorations and glyphs are drawn after backdrop sampling. An opaque window can replace the layers below it when it covers the entire expanded clip.

Cache identity consists of filter geometry, sample rate, kernel parameters, and an exact comparison of the reduced source texels. The lookup derives reuse from the local texels it will filter. Stable-size misses reuse buffers. The cache retains up to eight entries and 512 KiB of pixel payloads. Filter scratch retains up to 512 KiB and the optional sibling-layer capture retains up to 512 KiB.

Thin and Regular use two separable running-sum box filters per axis. Thick uses three. Filters use area reduction followed by fixed-point bilinear reconstruction. Admission tries 2× and 4× reduction before tint fallback. Time checks during sampling and between groups of filter rows or columns can abort a miss early. An abort raises the workload cost floor until the blur setting is reset. The shell then recomposes with the new admission policy before presenting.

The desktop keeps the direct software compositor, existing color space, UI fonts and headless boot path. A byte per pixel indexes the wallpaper tint palette and preserves the exact quantized colors. The shadow falloff is evaluated once per exterior pixel without storing a full-size mask.

## Trade-offs

Bounding rectangle closure can redraw unaffected pixels between two damaged areas, especially when the launcher joins the full-width panel dependency. Cache hits still compare downsampled input. The deadline applies to a filter miss and has checkpoint granularity. Frame timing also includes capture, tint blending, text, and scanout. See the M004 composition report for the measured cost and open work.


## Follow-up

ADR 0016 (M004.1) adds exact fast paths, occlusion and local panel repaint within this model, and per-depth material opacity. It keeps the per-filter admission and declines a shared per-frame budget. The bounding-rectangle trade-off above is reduced by occlusion culling and the local panel repaint.
