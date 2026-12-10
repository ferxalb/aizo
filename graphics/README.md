# AiZO Graphics & Typography (`graphics/`)

AiZO OS uses **Profile A**. The native Rust desktop shell (`aizo-shell`) uses `aizo-ui` and runs directly over Linux KMS/DRM dumb buffers and `evdev`. The software compositor supports damage-aware backdrop materials. [Graphics ADR](../docs/adr/0012-graphics-reference-architecture.md) · [UI Kit ADR](../docs/adr/0014-native-ui-kit.md) · [Composition ADR](../docs/adr/0015-backdrop-composition.md)

## Bundled Fonts (`graphics/fonts/`)

| Family | Variants | Upstream | License | Usage |
| --- | --- | --- | --- | --- |
| **OpenMono** | `Regular`, `SemiBold` | Anomaly `v1.001` | SIL OFL 1.1 (`OpenMono-OFL.txt`) | Primary system chrome, menus, window titles, console, diagnostics |
| **Inter** | `Regular`, `SemiBold` | rsms `v4.1` | SIL OFL 1.1 (`Inter-OFL.txt`) | Headings and proportional long-form text |

Fonts and license notices are installed into `/usr/share/fonts/aizo/` exclusively inside the graphics overlay (`scripts/initramfs-gfx.sh` → `artifacts/initramfs-gfx-overlay.cpio.zst`). The headless `initramfs-min.cpio.zst` does not include graphics binaries or fonts.

## Kernel Cmdline Options (`aizo-shell`)

- `aizo.mode=WxH` — explicit DRM display mode (defaults to connector preferred mode)
- `aizo.present=flip|dirty` — double-buffered page flip with buffer-age damage union (`flip`, default) or single-buffer `DIRTYFB` (`dirty`)
- `aizo.blur=0|1` — enable (`1`, default) or disable (`0`) optional downsampled backdrop blur on desktop chrome
- `aizo.theme=dark|light` — initial appearance (`dark`, default)

## Validation & Reports

- QEMU QMP scanout and input tests cover five resolutions, repeated boots, and the moving Gallery backdrop scene. [Test suite](../tests/gfx/test_desktop.py) · [Canonical guest screenshots](../docs/screenshots/m004/)
- Run `AIZO_GFX_SUITE=blur make benchmark BENCHMARK=gfx` with graphics artifacts in `artifacts/`. The report documents matched image packaging and benchmark options. [M004 report](../docs/m004-composition-report.md) · [Raw benchmarks](../benchmarks/results/m004-tcg-matched/README.md)
- Widget and material APIs are documented in the developer guide. [UI Kit guide](../docs/ui-kit.md)
