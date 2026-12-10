# AiZO Graphics & Typography (`graphics/`)

AiZO OS uses **Profile A** (ADR 0012, ADR 0014): a native Rust desktop shell (`aizo-shell`) built on **`aizo-ui`** running directly over Linux KMS/DRM dumb buffers and `evdev` input — with zero C++/Mesa/Chromium/WebView dependencies and an untouched headless profile.

## Bundled Fonts (`graphics/fonts/`)

| Family | Variants | Upstream | License | Usage |
|---|---|---|---|---|
| **OpenMono** | `Regular`, `SemiBold` | Anomaly `v1.001` | SIL OFL 1.1 (`OpenMono-OFL.txt`) | Primary system chrome, menus, window titles, console, diagnostics |
| **Inter** | `Regular`, `SemiBold` | rsms `v4.1` | SIL OFL 1.1 (`Inter-OFL.txt`) | Headings and proportional long-form text |

Fonts and license notices are installed into `/usr/share/fonts/aizo/` exclusively inside the graphics overlay (`scripts/initramfs-gfx.sh` → `artifacts/initramfs-gfx-overlay.cpio.zst`). The headless `initramfs-min.cpio.zst` does not include graphics binaries or fonts.

## Kernel Cmdline Options (`aizo-shell`)
- `aizo.mode=WxH` — explicit DRM display mode (defaults to connector preferred mode)
- `aizo.present=flip|dirty` — double-buffered page flip with buffer-age damage union (`flip`, default) or single-buffer `DIRTYFB` (`dirty`)
- `aizo.blur=0|1` — enable (`1`, default) or disable (`0`) optional downsampled backdrop blur on desktop chrome
- `aizo.theme=dark|light` — initial appearance (`dark`, default)

## Validation & Reports
- Real QEMU QMP scanout & input tests: `tests/gfx/test_desktop.py` (screenshots in `docs/screenshots/m003/`)
- Benchmarks (`blur-on` vs `blur-off`, resolutions, present modes): `benchmarks/scripts/gfx_bench.py`
- Documentation: `docs/ui-kit.md`, `docs/adr/0012-graphics-reference-architecture.md`, `docs/adr/0014-native-ui-kit.md`, `docs/m003-ui-kit-report.md`
