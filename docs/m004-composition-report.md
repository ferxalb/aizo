# AiZO M004 — Native Composition & Material Engine

M004 starts from `7a9efcedc01a030f08eb7b03dbdfa206b026afd7`. The published M003 TCG figures are historical context. The matched comparison rebuilds M003 on the M004 host and keeps the VM configuration, kernel, base initramfs, fonts, Pulse and init binaries fixed. Only the shell binary differs between the paired graphics overlays.

## Material correctness

The compositor expands its damage rectangle until it contains the complete support of every affected material. The expanded rectangle goes to KMS. The wallpaper and lower layers are rebuilt before any sample is taken. The launcher takes its sample from a capture made before panel composition. Gallery cards share a capture made before any card is painted. Popover shadows, borders, labels, and icons are drawn after sampling. At a physical screen or layer boundary, the sampler extends the edge texels.

Cache reuse compares each filter's reduced input exactly, including its halo. Changes elsewhere can preserve a hit. Stable-size misses reuse buffers, including matching buffers from evicted entries. The eight-entry cache has a 512 KiB pixel budget. Two filter buffers have a 512 KiB shared budget and the common-layer capture has a separate 512 KiB budget. These limits describe retained pixel payloads, with small metadata allocations in addition.

The default 12,000 µs budget admits the estimated work before allocating or filtering. Checkpoints allow an in-flight miss to stop early and raise the estimated cost of future work. A timed-out draw falls back to tint immediately. Recomposition adopts the reduced admission policy before presenting. The deadline covers filter generation with checkpoint granularity. Blending, backdrop capture, drawing and scanout have separate costs.

Pixel tests compare the entire output of partial redraws with a fresh full render. Cases cover overlapping windows, movement under the launcher, an off-screen window edge, launcher opening and closing, and a scrolled Gallery. Material tests cover halo influence, exact local cache reuse, stable-size reuse, RGB invariance at odd screen edges, admission and byte limits.

## Algorithm and visual evaluation

Solid is opaque. Thin and Regular use two running-sum box passes per axis with different widths. Thick uses three. Reduction averages cell footprints, and fixed-point bilinear reconstruction interpolates the filtered cells. The policy can choose 4× reduction for a large region or a slower host. Tint and edge coverage use the UI Kit's existing XRGB color convention, with foreground drawn at native resolution.

The 1D synthetic edge test evaluates four edge phases against a variance-matched Gaussian. The errors below are in 8-bit channel values. It isolates filter shape and reconstruction with the same rounded arithmetic in each row. See `python3 benchmarks/scripts/material_quality.py`.

| Filter per axis | Reduction | Reconstruction | Mean absolute error | Largest adjacent-pixel step |
| --- | ---: | --- | ---: | ---: |
| One box, radius 4 | 2× | Nearest | 3.536 | 29 |
| Two boxes, radius 4 | 2× | Nearest | 2.276 | 29 |
| Two boxes, radius 4 | 2× | Bilinear | 1.390 | 15 |
| Two boxes, radius 2 | 4× | Bilinear | 1.789 | 13 |
| Three boxes, radius 6 | 2× | Bilinear | 1.409 | 8 |
| Three boxes, radius 3 | 4× | Bilinear | 1.589 | 7 |

The 4× path reduces the number of filter texels by approximately four for equal source dimensions. It uses the same full-resolution tint and AA edge logic. Its altered box widths and larger source cells change the step response, so the 2× path is preferred when admitted.

Window shadows use a continuous exterior falloff with one blend per covered pixel. Window body and title bar share a single AA edge. The Gallery's checkerboard and moving blue edge make sampling and reconstruction visible under the four materials. The scene moves on pointer input.

## Composition and presentation

- Skip the wallpaper and lower windows when an opaque window body contains the complete composition clip. Rounded corners and the filter halo are included in the eligibility check.
- Avoid focus damage when the topmost window already has focus. Files scroll damage covers the list and scrollbar. File interaction, Console output and keyboard edits damage the app content. When only the panel widens the damage, the lower desktop is composed separately within the original horizontal bounds.
- Retain the glyph-mask cache and blend the clipped portion of each cached glyph. Console rendering borrows visible lines from its history. During a move, Files or an idle Console can reuse one window snapshot bounded to 1 MiB. Input that can change content, Console output and release invalidate the snapshot. Window shadows use an analytic exterior pass and avoid retaining per-window masks.
- Store one tint index per wallpaper pixel plus a 181-color palette. The original pixel colors are preserved. The experiment with run-length rows is retained in the raw results.
- Coalesce adjacent absolute motion events while preserving button and key ordering. Copy cursor damage to scanout independently of composed UI damage. Keep the QEMU virtio-gpu/KMS page-flip path.
- Record composition and presentation separately, plus the final composition area. Presentation time includes framebuffer copying, the flip ioctl and waiting for flip completion.

## Matched guest comparison

QEMU 10.0.13 TCG on Linux 6.18.64 x86-64, AMD EPYC 9V45, three visible host CPUs with a two-CPU quota. Both guests used one vCPU, 256 MiB of RAM, 1024×768, blur enabled and the same page-flip backend. Values are medians of per-run measurements. Input timing starts at the oldest evdev timestamp in the batch and ends after presentation returns. Two active runs per implementation are preliminary. The workspace runtime restarted after the third M003 idle run. All completed runs are retained.

The common Linux 6.18.67 kernel and temporary BusyBox-static base archive are identified by SHA-256 in both metadata files. The graphics overlays differ only in the shell binary. The 1024×768 measurements use QEMU 10.0.13 and this host, so they are separate from the published QEMU 8.2.2 baseline. [Raw data and metadata](../benchmarks/results/m004-tcg-matched/README.md)

| Workload | Mean frame ms | Frame p95 ms | Mean input-to-presentation ms | Input p95 ms | Guest CPU % |
| --- | ---: | ---: | ---: | ---: | ---: |
| window_move | 7.54 → 7.42 | 10.16 → 9.62 | 8.02 → 7.72 | 11.10 → 9.86 | 5.2 → 4.9 |
| terminal | 8.22 → 5.84 | 12.07 → 9.24 | 9.56 → 9.14 | 22.33 → 20.74 | 58.7 → 59.1 |
| file_browse | 11.20 → 9.81 | 16.02 → 14.81 | 31.69 → 30.14 | 49.67 → 45.38 | 100.0 → 100.0 |
| render_workload | 13.79 → 15.35 | 20.07 → 26.89 | 32.81 → 36.24 | 44.01 → 47.73 | 100.0 → 100.0 |

Median wall-to-ready was **1.96 → 2.06 s**. Median guest uptime at first frame was **1.63 → 1.68 s**. Median idle shell RSS was **10,276 → 8,126 KiB**. M004 idle shell PSS was **8,123 KiB**. PSS instrumentation is available in M004. Every completed idle run had one timer wakeup and zero rendered frames over eight seconds.

| M004 workload | Compose ms/frame | Present ms/frame | Composed pixels/frame |
| --- | ---: | ---: | ---: |
| window_move | 5.86 | 1.56 | 283,099 |
| terminal | 3.22 | 2.62 | 154,924 |
| file_browse | 6.58 | 3.23 | 165,702 |
| render_workload | 10.89 | 4.46 | 296,501 |

M003 cumulative median blur hit rate at the end of render stress was **16.1%**.
M004 cumulative median blur hit rate at the end of render stress was **19.6%**.

At the end of render stress, the median retained blur cache was **264,368 bytes** and scratch including the sibling capture was **487,152 bytes**. M004 recorded a median of **9 blur-buffer allocations** since boot, **8,188,960 source pixels sampled** and **6,387,888 filter texels processed**. Those counters are cumulative. Glyph masks held about 4.3 KiB and sustained over 260,000 hits against about 112 misses. The measured peak drag snapshot was 960,000 bytes. The allocation count covers blur pixel buffers. It excludes the allocator's other shell activity.

Console borrowing and drag reuse improved three frame means and file-browse p95. Render stress still regressed by **11% in mean frame time** and **34% in frame p95**, with both guests saturating their vCPU. It is the largest measured composition bottleneck at about 10.9 ms of composition plus 4.5 ms of presentation per frame. The measurements establish a memory benefit and gains in three workloads. The render-stress regression remains open.

The idle scaling runs used the same TCG configuration and one run per resolution and version. The M003 wallpaper payload below follows directly from its full XRGB buffer size. M004 reports its allocated byte indices and palette.

| Resolution | M003 idle shell RSS KiB | M004 idle shell RSS / PSS KiB | M003 wallpaper bytes | M004 wallpaper bytes |
| --- | ---: | ---: | ---: | ---: |
| 640×480 | 6,468 | 5,648 / 5,645 | 1,228,800 | 307,924 |
| 1920×1080 | 20,376 | 14,540 / 14,541 | 8,294,400 | 2,074,324 |

### Primitive probe

The native x86-64 host probe warmed each operation and timed 2,000 iterations on the same 1024×768 surface using the same bundled fonts. These are individual draw timings without VM emulation or scanout. [Raw probe](../benchmarks/results/m004-tcg-matched/native-primitives/)

| Operation | M003 mean µs | M004 mean µs |
| --- | ---: | ---: |
| Wallpaper, 600×366 damage | 15.56 | 58.55 |
| Rounded fill, 556×320 | 45.13 | 45.55 |
| Active window shadow | 178.10 | 201.88 |
| Alpha fill, 260×180 | 70.58 | 71.94 |
| Cached glyph run | 5.69 | 5.06 |

The indexed wallpaper trades warm draw throughput for retained bytes. The smooth shadow costs more in this probe. The composition counters measure the full window workload with occlusion and drag reuse. The probe isolates draw operations, so its numbers should be read alongside, separately from, the QEMU results.

## Verification

- `make test-rust` verified formatting, Clippy with warnings denied, and 65 workspace tests.
- The pinned min kernel passed all 156 requested configuration checks. The kernel regression audit passed five tests. KUnit requires a debug kernel image.
- The full QMP desktop suite passed on both the temporary and canonical Buildroot bases. The published screenshots come from the canonical guest. It covered interactive Console, Files, Diagnostics and Gallery, blur and theme switching, moving Gallery content, graceful shutdown, three repeated boot cycles, and scanout at 640×480, 1024×768, 1280×800, 1600×900 and 1920×1080. [Gallery material scene](screenshots/m004/materials-moved.png) · [Tint fallback](screenshots/m004/materials-blur-off.png) · [Light Gallery](screenshots/m004/09-gallery-light.png)
- Headless AiZO PID 1 boot and graceful shutdown passed with the temporary base, along with AiZO-init isolation, the framebuffer smoke test, and fourteen negative/integration checks. The paired packaging helper reproduced both measured graphics archives byte for byte.
- The pinned Buildroot 2026.02.3 pipeline completed and produced the canonical headless and graphics images. Canonical regression passed all three boot tests (including five repeated headless boots), both isolation tests, all 16 integration tests, and all four QMP desktop tests.
- Canonical validation exposed two baseline issues. The Makefile's isolated Python discovery specified a package root that requires package directories. BusyBox PID 1's overlay skipped the early mounts needed for the guest-agent port and cgroup readiness. The test targets now discover their suites directly, and the BusyBox inittab restores the required mounts. The benchmark guest selected AiZO PID 1 and used the common temporary root.
- The canonical headless archive is 1,097,375 bytes (SHA-256 `03b8ee55cdbf2eef1637817a441034590b2ddac7290cd13fbb4dbdc8d11de043`). The canonical graphics archive is 2,266,331 bytes (SHA-256 `5c68b713ae915c3ee7c0caf0aaec7965eb79311319aeeeb525e45e5e878bfc17`).

## Reproduction

Build with the pinned toolchain and common artifacts. For the recorded temporary base, the inputs were Debian BusyBox-static 1:1.37.0-6+b9, the repository guest overlay, the pinned musl builds of AiZO init and the guest agent, and the console/null device nodes from the pinned kernel's `gen_init_cpio`. BusyBox applets were linked in `/bin`. Entries have root ownership inside the archive, fixed epoch 1796531416 and sorted names. The base and graphics segments use zstd level 19. Build the M003 shell in a detached worktree at the baseline commit. Pair the two built shells with one base archive using the checked-in packaging helper. Run the benchmark once per pair member, keeping CPU load, accelerator, guest memory and test inputs fixed.

```sh
git worktree add --detach ../aizo-m003 7a9efcedc01a030f08eb7b03dbdfa206b026afd7
(cd ../aizo-m003/runtime && cargo build --release --target x86_64-unknown-linux-musl -p aizo-shell)
benchmarks/scripts/build_gfx_pair.sh ../aizo-m003 artifacts/initramfs-min.cpio.zst build/gfx-pair
AIZO_ACCEL=tcg AIZO_GFX_SUITE=blur-on AIZO_GFX_RUNS=2 \
  AIZO_GFX_ARTIFACT_DIR=/path/to/paired/artifacts \
  AIZO_GFX_OUTPUT=/path/to/results make benchmark BENCHMARK=gfx
python3 benchmarks/scripts/gfx_report.py /path/to/results
python3 benchmarks/scripts/material_quality.py
```

For canonical build and guest tests:

```sh
make fetch kernel rust rootfs initramfs
(cd runtime && cargo build --release --target x86_64-unknown-linux-musl -p aizo-shell -p aizo-pulse)
scripts/initramfs-gfx.sh
make test-rust test-boot test-isolation test-negative
AIZO_GFX_SHOTS=docs/screenshots/m004 python3 tests/gfx/test_desktop.py
```

KVM and HVF are unavailable on this Linux cloud host. The results cover QEMU TCG only and are preliminary.
