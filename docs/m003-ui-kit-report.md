# AiZO OS — Native UI Kit & Desktop Evolution Report (M003)

## 1. Summary

Implemented **AiZO UI Kit** (`runtime/crates/aizo-ui`, `#![forbid(unsafe_code)]`) and migrated `aizo-shell` and its native applications (**Files**, **Console**, **Diagnostics**, **UI Kit Gallery**, **About**) to the shared design system, antialiased typography, and optional material/blur renderer while preserving Profile A (direct KMS/DRM + evdev, event-driven `poll(2)`, headless profile untouched).

Architectural decisions are recorded in `docs/adr/0014-native-ui-kit.md`.

## 2. Dependencies & Assets Added

| Component | Version | License | Footprint / Scope |
| --- | --- | --- | --- |
| `ab_glyph` (+ `ab_glyph_rasterizer`, `owned_ttf_parser`, `ttf-parser`) | `0.2.32` / `0.25.1` | Apache-2.0 / MIT | Pure safe Rust, statically linked into `aizo-shell` (`821 KiB` musl binary) |
| **OpenMono** (`Regular`, `SemiBold`) | `1.001` (Anomaly) | SIL OFL 1.1 | `graphics/fonts/OpenMono-{Regular,SemiBold}.ttf` + `OpenMono-OFL.txt` (gfx overlay only) |
| **Inter** (`Regular`, `SemiBold`) | `4.1` (Rasmus Andersson) | SIL OFL 1.1 | `graphics/fonts/Inter-{Regular,SemiBold}.ttf` + `Inter-OFL.txt` (gfx overlay only) |

- Headless `initramfs-min.cpio.zst` is **not** modified by graphics assets.
- `initramfs-gfx-overlay.cpio.zst` grew from `384,645 B` (M002) to `1,163,103 B` (`1.11 MiB`, zstd -19) with the 4 TTF variants, OFL notices, and `aizo-shell` + `aizo-ui`.

## 3. Benchmarks (QEMU 8.2.2 TCG, 1024×768, 256 MiB guest, 5 runs/config = PRELIMINARY)

Host for M003 runs: `Linux-6.18.65-x86_64`, **2 logical CPUs**, **no `/dev/kvm` → QEMU 8.2.2 TCG**.
Note: M002 baseline (`20261209T224506Z-gfx`) ran on a 4-vCPU TCG host; M003 pre-opt (`20261209T235545Z-gfx`) and post-opt (`20261210T000623Z-gfx`) ran back-to-back on the same 2-vCPU TCG host. All values are **median [min–max]** over `n = 5` runs (`<30` = preliminary).

### Idle (static desktop, 8 s window, no input)

| Config | Host wall→ready (s) | Guest uptime first frame (s) | Guest CPU (%) | Shell RSS (KiB) | Pulse RSS (KiB) | Guest MemAvail (MiB) | Wakeups / 8 s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| M002 baseline (`res-1024x768`, 4 vCPU) | 3.46 | 2.86 | 14.23 | 3,704 | 464 | 207.4 | 1 [1–1] |
| M003 pre-opt (`blur-off`, 2 vCPU) | 6.78 | 5.78 | 4.10 | 7,080 | 396 | 202.1 | 1 [1–1] |
| M003 pre-opt (`blur-on`, 2 vCPU) | 6.79 | 5.87 | 3.72 | 7,208 | 464 | 202.1 | 1 [1–1] |
| M003 post-opt (`blur-off`, 2 vCPU) | 6.88 | 5.92 | 4.08 | 10,160 | 456 | 198.2 | 1 [1–1] |
| M003 post-opt (`blur-on`, 2 vCPU) | 6.79 | 5.93 | 3.98 | 10,250 | 460 | 198.3 | 1 [1–1] |

### Active Phases (2-vCPU TCG, `1024×768`, `n = 5`, median frame mean µs / guest CPU %)

| Phase | M003 pre-opt `blur-off` | M003 pre-opt `blur-on` | M003 post-opt `blur-off` | M003 post-opt `blur-on` | Optimization speedup (`blur-on`) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `window_move` | 174.2 ms / 74.6% | 178.8 ms / 76.0% | **19.44 ms** / 12.8% | **22.39 ms** / 14.1% | **8.0× faster** |
| `terminal` | 183.2 ms / 98.4% | 183.8 ms / 98.3% | **24.45 ms** / 66.2% | **25.27 ms** / 66.5% | **7.3× faster** |
| `file_browse` | 762.2 ms / 100% | 703.1 ms / 100% | **37.87 ms** / 100% | **42.01 ms** / 100% | **16.7× faster** |
| `render_workload` | 858.9 ms / 100% | 861.3 ms / 100% | **52.27 ms** / 100% | **64.80 ms** / 100% | **13.3× faster** |

### Key Takeaways & Measured Regressions

1. **Optimization impact:** Caching the pre-rendered wallpaper in `Surface::wallpaper_cache` (eliminating per-frame software-FPU `sqrt`/`sin` calls) and clipping `draw_shadow` to exclude opaque window interiors improved active frame times by **7.3×–16.7×** and cut `window_move` guest CPU from 76.0% to 14.1%.
2. **Blur overhead:** With 2× downsampling, reusable scratch buffers, and `content_gen`-keyed caching, enabling backdrop blur on top-bar/launcher chrome adds **+90 KiB** RSS, **0 idle wakeups** (`1 [1–1]`), **+0.82 ms (+3.4%)** on `terminal`, and **+2.95 ms (+15%)** on `window_move` under TCG. Disabling blur (`aizo.blur=0` or runtime toggle) cleanly falls back to translucent tinted surfaces.
3. **Measured regressions vs M002:**
   - **Shell RSS:** `+6.5 MiB` (`3.7 MiB` → `10.2 MiB`), accounted for by the 4 loaded TTF faces (`~3.1 MiB`), bounded glyph cache, and cached `1024×768` wallpaper (`3.0 MiB`). Total guest memory used remains ~39 MiB of 242 MiB.
   - **Boot to first frame:** `5.9 s` guest uptime on 2-vCPU TCG (vs `2.86 s` on 4-vCPU TCG in M002), reflecting both the smaller host vCPU count and initial TTF loading + first-frame wallpaper generation.
   - **Active frame time:** `19–22 ms` (`window_move`) vs `4.2 ms` (M002 flat 8×16 bitmap rectangles), due to antialiased rounded corners, shadow bands, and vector glyph alpha-blending under software TCG emulation.

## 4. Verification & Real Screenshots

- `make test-rust`: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and all 57 workspace unit tests pass.
- `tests/gfx/test_desktop.py` (`Desktop.test_interactive_desktop`): passes under real QEMU TCG with `fonts=4`, `blur=true`, real keyboard/pointer input, live Pulse telemetry, UI Kit Gallery rendering, live Dark ↔ Light theme switching, and graceful shutdown.
- Real guest QMP scanout screenshots: `docs/screenshots/m003/` (`01-desktop-ready.png` through `09-gallery-light.png`).

## 5. Unresolved Limitations

- No KVM or HVF measurements (host lacks `/dev/kvm`; all benchmarks are QEMU TCG, `<30` runs = preliminary).
- Test `initramfs-min.cpio.zst` in this environment was assembled with `busybox-static` + `guest/rootfs-overlay` + static musl `aizo-init`/`aizo-guest-agent` to avoid a full Buildroot toolchain rebuild; `make rootfs` remains intact and unmodified.
- Wayland/X11 application compatibility remains deferred (ADR 0012).
