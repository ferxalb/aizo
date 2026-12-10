# AiZO UI Kit (`aizo-ui`) Developer Guide

`runtime/crates/aizo-ui` is AiZO OS's lightweight, `#![forbid(unsafe_code)]` native Rust UI framework. It is decoupled from DRM/KMS and `evdev` so `aizo-shell`, the native **UI Kit Gallery**, and future native guest applications share one visual language, typography engine, material system, and widget set.

## 1. Design System (`tokens.rs`)

Predominantly monochromatic with blue reserved for selection, focus, and primary interactions. Green is never used for branding.

| Semantic Token | Dark (`ThemeMode::Dark`) | Light (`ThemeMode::Light`) |
|---|---|---|
| `canvas` | `#0C0C0E` | `#F5F5F7` |
| `surface` | `#1C1C20` | `#FFFFFF` |
| `elevated` | `#2C2C32` | `#E6E6EB` |
| `text_primary` | `#F2F2F5` | `#18181B` |
| `accent` | `#587CFF` | `#345DE6` |

- **Spacing:** 4-point scale (`Spacing::XS = 4` through `Spacing::XXXL = 32`).
- **Geometry:** `Radius::SM = 6`, `MD = 8`, `LG = 12`, `PILL = 999`.
- **Elevation:** Restrained exterior-only drop shadows (`Elevation::SUBTLE`, `WINDOW_INACTIVE`, `WINDOW_ACTIVE`, `POPOVER`).

## 2. Typography (`font.rs`)

- **OpenMono** (`FontFamily::Mono`, `Regular` / `SemiBold`): system chrome, menus, window titles, console, technical metadata.
- **Inter** (`FontFamily::Sans`, `Regular` / `SemiBold`): display titles, headings, and proportional body text.
- Rasterized via `ab_glyph` (`0.2`, pure safe Rust) with a bounded **2,048-glyph FIFO cache**, consistent ascent/descent baselines, kerning for `Sans`, and an automatic fallback chain ending at the built-in 8×16 VGA bitmap font.
- Font search paths: `AIZO_FONT_DIR` → `/usr/share/fonts/aizo` → `graphics/fonts`.

## 3. Components & Layout (`layout.rs`, `widgets.rs`, `icon.rs`)

- **Layout:** zero-allocation `VStack`, `HStack`, `Grid`, `SplitPane`, `Align`.
- **Controls:** `draw_button` (`Primary`, `Secondary`, `Ghost`, `Danger`), `draw_icon_button`, `draw_toggle`, `draw_segmented_control`, `draw_text_input` (with icon, placeholder, shortcut badge, focus ring, caret), `draw_list_item`, `draw_scrollbar`, `draw_card`, `draw_popover`, `draw_dialog`, `draw_separator`, `draw_window_frame`.
- **States:** `WidgetState::{Normal, Hover, Pressed, Focused, Selected, Disabled}`.
- **Icons:** 21 resolution-independent geometric vector icons in `Icon` (`Folder`, `FolderFilled`, `File`, `Terminal`, `Diagnostics`, `Gallery`, `About`, `Search`, `Settings`, `Home`, `System`, `Close`, `Minimize`, `Maximize`, `Plus`, `ChevronLeft`, `ChevronRight`, `Power`, `Sun`, `Moon`, `Sparkle`).

## 4. Materials & Optional Backdrop Blur (`material.rs`)

- `Material::Opaque(Color)` — default for application content.
- `Material::Translucent { tint, alpha }` — lightweight alpha tint.
- `Material::BackdropBlur { tint, alpha, radius }` — selective chrome/popover blur:
  - 2× downsampled 2-pass separable integer running-sum box blur.
  - Reusable scratch buffers (`MaterialEngine`) and bounded 8-entry cache keyed by `(Rect, radius, content_gen)`.
  - Graceful fallback to `Translucent` when `BlurPolicy::enabled == false` (`aizo.blur=0`) or region area exceeds `max_area_px`.
  - Strictly event-driven: zero timers or background animation loops.

## 5. Previews & Testing

```sh
# Run unit tests, formatting, and clippy (-D warnings)
make test-rust

# Render standalone UI Kit Gallery previews (Dark, Light, Blur Off)
cd runtime && cargo run --release -p aizo-ui --example render_preview -- /tmp/aizo-previews

# Render full 1024x768 desktop previews (Ready, Launcher, Apps, Gallery)
cd runtime && cargo run --release -p aizo-shell -- --render-preview /tmp/aizo-previews
```
