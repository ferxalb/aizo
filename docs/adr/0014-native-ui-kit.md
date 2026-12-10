# ADR 0014 — Native UI Kit (`aizo-ui`), Typography & Material System

- **Status:** Accepted
- **Date:** 2026-12-09
- **Context:** AiZO OS (ADR 0012, Profile A) provides a direct KMS/DRM + evdev software-rendered shell (`aizo-shell`). Previously, colors, 8x16 bitmap text, layout, and window chrome were hardcoded inside `aizo-shell`. Evolving toward a coherent, refined native desktop requires a reusable UI component layer without introducing Chromium, Electron, WebView, GPUI, or a heavyweight C++/Mesa stack.

The M004 compositor updates the material and cache design recorded here. [ADR 0015](0015-backdrop-composition.md)

## Decisions

1. **Dedicated `#![forbid(unsafe_code)]` UI crate (`runtime/crates/aizo-ui`)**
   - Decoupled from DRM/KMS and evdev so multiple native applications (desktop shell, UI Kit Gallery, future native utilities) share one design system, renderer, and widget set.
   - Single new external dependency: `ab_glyph` (`0.2`, Apache-2.0; transitive: `ab_glyph_rasterizer`, `owned_ttf_parser`, `ttf-parser` — pure safe Rust, no C bindings).

2. **Centralized Semantic Design Tokens**
   - Monochromatic palette with blue reserved for selection, focus, and primary interactions; green is never used for branding.
   - Dark (`#0C0C0E` canvas, `#1C1C20` surface, `#2C2C32` elevated, `#F2F2F5` text, `#587CFF` accent) and Light (`#F5F5F7`, `#FFFFFF`, `#E6E6EB`, `#18181B`, `#345DE6`) share one semantic `Palette` / `Theme` abstraction.
   - 4-point spacing scale (`4, 8, 12, 16, 20, 24, 32`), consistent radii (`6, 8, 12, pill`), hairline borders, and restrained layered shadows.

3. **Typography: OpenMono + Inter**
   - **OpenMono** (`v1.001`, Anomaly, SIL OFL 1.1) for system chrome, menus, window titles, console, and technical interfaces (`Regular`, `SemiBold`).
   - **Inter** (`v4.1`, Rasmus Andersson, SIL OFL 1.1) selectively for headings and proportional body copy (`Regular`, `SemiBold`).
   - Bundled in `graphics/fonts/` with preserved `OpenMono-OFL.txt` and `Inter-OFL.txt` and installed into `/usr/share/fonts/aizo/` only in the graphics overlay (`initramfs-gfx-overlay.cpio.zst`), leaving the headless `initramfs-min.cpio.zst` completely unchanged.
   - Bounded glyph cache (2048 entries max) prevents unbounded memory growth; built-in 8x16 bitmap font remains as a zero-failure fallback.

4. **Restrained Materials & Optional Backdrop Blur**
   - Supports `Opaque`, `Translucent`, and `BackdropBlur` materials.
   - Blur is strictly optional (`aizo.blur=0|1` cmdline and runtime toggle) and applied selectively to desktop chrome (top bar, launcher popover, material preview cards). Application content remains opaque for legibility and performance.
   - Optimizations: damage-clipped compositing, 2x downsampled 2-pass separable integer running-sum box blur, reusable scratch buffers (`MaterialEngine`), bounded cache (8 regions) keyed by `(Rect, radius, content_gen)`, and automatic fallback to translucent tint when disabled or when region area exceeds `max_area_px`.
   - Event-driven rendering is preserved: zero timers or animations run for visual effects.

## Consequences
- `aizo-shell` and the interactive `GalleryState` share one component library with Dark/Light switching and consistent interaction states.
- Graphics overlay size increases by the 4 minimal TTF font variants (~1.3 MiB zstd-compressed); headless initramfs and `min` kernel are unaffected.
- Wayland/X11 compatibility remains an orthogonal future compositor path (ADR 0012).
