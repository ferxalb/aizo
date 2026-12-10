# HISTORY TRACKER

Chronological log of every integration into AiZO OS. Append one entry per milestone or significant integration
(newest last). Each entry records scope, what was verified, what was not, and where the evidence lives.
Rule (AGENTS.md #1): numbers must come from raw measurements; label accelerator (TCG vs HVF/KVM), run count and host.

---

## Milestone 001 — Kernel, Runtime and Experimental Validation

- **Date:** 2026-12-09 · **Branch:** `claude/magical-bell-5or1yi` · **Stage:** pre-alpha / systems research
- **Environment:** Intel Xeon 2.3 GHz, 4 vCPU cloud VM, no `/dev/kvm`; QEMU 8.2.2 **TCG only**. Target Intel iMac **not tested**; HVF/KVM **not run**.

### Integrated

| Area | Integration |
| --- | --- |
| Upstream inputs | Linux 6.18.67 LTS (sha256 + kernel.org PGP-signed sums), Buildroot 2026.02.3 (sha256 + PGP `.sign`) |
| Kernel | `-aizo-m001`: tinyconfig + layered fragments (`min`, `debug`, `baseline`), 0 dropped options, no downstream patches; bit-identical rebuild verified |
| Userspace | Buildroot BR2_EXTERNAL musl + BusyBox initramfs (6.18 headers); static Rust `aizo-init` (PID 1) and `aizo-guest-agent` |
| Runtime | Rust workspace (7 crates): config, host/accel detection (no silent TCG fallback), QEMU orchestration, protocol, telemetry, resource limits, `aizo` CLI |
| Isolation | Space prototype: cgroup v2 + namespaces + bounded tmpfs (container-level, not VM-level) |
| Graphics | virtio-gpu fbdev smoke test with host QMP screendump pixel check |
| Tests | 25 Rust unit tests; boot (30 cycles), isolation (17 checks), negative (15), gfx, KUnit (25 suites, 0 failed), kselftests |
| Benchmarks | 30 runs per config, raw JSONL; 11 boot configs + Space lifecycle |
| Docs | ADRs 0001–0010, architecture overview, compatibility research, licenses, milestone report |

### Key results (TCG only)

Kernel+initramfs 4.98 MiB · ready ≈2.1 s emulated · guest idle memory 18–24 MiB · idle host CPU 0.1 % · 30/30 boots per config ·
min vs upstream-defconfig baseline: ready −28 %, bzImage −67 % · Space create/destroy 159 / 22 ms.

### Corrections made during the milestone

- Baseline kernel failed the readiness gate (no memcg / user ns) → baseline fixed, re-measured.
- Toolchain used 6.19.14 headers for a 6.18 kernel → defconfig fixed, rootfs, tests and all benchmarks redone (old data in `benchmarks/results/superseded-6.19-headers/`).

### Errors encountered (and how each was resolved)

| # | Error | Cause | Resolution |
| --- | --- | --- | --- |
| 1 | Kernel `tinyconfig` dropped 22 requested options | tinyconfig hides deps (SHMEM, SLUB_TINY, CPU_MITIGATIONS, RELOCATABLE, MISC_FILESYSTEMS); some symbols removed upstream (RANDOM_TRUST_CPU, PROC_PID_CPUSET) | Added `tools/checkconfig.py` audit; fixed fragments; 0 dropped |
| 2 | Debug kernel dropped 21 KUnit options | Missing `CONFIG_RUNTIME_TESTING_MENU` | Added; rebuilt; 0 dropped |
| 3 | Graphics smoke test: black 640x480 screendump | With `VT=n` nothing does the initial KMS modeset; identical-mode `FBIOPUT_VSCREENINFO` is a no-op | Forced `FB_ACTIVATE_FORCE` modeset; pixel check passes |
| 4 | Host got `Connection reset` / `Broken pipe` instead of "QEMU exited" | Read/write errors on the control socket were treated as fatal | Treated as reconnect/exit-check; killed VM detected in <2 s |
| 5 | Space test check `oom_guest_healthy` missing from the guest | My edit silently failed to apply after `cargo fmt` reflowed the code; stale rootfs binary | Re-applied edit, rebuilt rootfs through `make rootfs` |
| 6 | KUnit totals potentially double counted | Two summary-line styles summed together | Count result lines per KTAP nesting depth |
| 7 | Baseline kernel failed readiness 30/30 | Upstream defconfig lacks memory cgroup controller and user namespaces; my baseline was not functionally equivalent | Added MEMCG/USER_NS to baseline, rebuilt, re-measured (ADR-0003) |
| 8 | Toolchain used Linux 6.19.14 headers for a 6.18 kernel | Wrong Buildroot option (`..._CUSTOM_6_18` does not select headers) | `BR2_KERNEL_HEADERS_6_18=y`; rebuilt rootfs; re-ran all tests and benchmarks |
| 9 | Test-design mistakes | Agent-as-PID-1 test could not find its port; BusyBox-init tests ran on a BusyBox-less dev initramfs; `DEBUG_KERNEL` asserted off though `EXPERT` selects it | Switched to `cgroup_disable=memory` readiness test; tests default to the real rootfs; assert real debug facilities instead |
| 10 | clippy `-D warnings` failures, one TOML test wrong (`'\n'` literal) | Needless casts, `drop` of a closure, `.ok()` match | Fixed; fmt/clippy/test clean |

### Limitations

- **Accelerator:** every runtime result is QEMU TCG (software emulation); no HVF/KVM/WHPX run; Intel iMac untested; VT-x/EPT/Unrestricted Guest only *inferred* from `kern.hv_support`.
- **Performance:** ≤2 s hardware boot target not evaluated; virtualization overhead not measurable; session-to-session drift ≈4 %, so effects <5 % are not claimed; single shared cloud VM; idle-CPU windows only 3 s.
- **Baseline:** only the upstream `x86_64_defconfig` family, not a distro kernel.
- **Isolation:** Spaces are container-level (shared guest kernel); user namespaces compiled in but unused; guest is single-tenant root; no secure-erase claim (tmpfs is RAM, host may swap).
- **Persistence:** only "survives Space destruction" inside a RAM-backed guest FS; no virtio-blk volume yet.
- **Control channel:** protected only by run-dir permissions (0700 socket); no per-session tokens.
- **Kernel:** no SELinux/AppArmor/BPF-LSM, audit, keyring or uprobes; no modules; Rust-for-Linux blocked (`bindgen`, `rust-src` missing); vsock compiled in but untested.
- **Testing gaps:** kselftest `mm`/`proc`/`futex`/`namespaces`/`overlayfs` not run; `pivot_root` impossible on the initramfs root; `mkfs.ext4` absent from image; 7 of 11 kselftest binaries have reviewed failures, `test_memcontrol` (12) unexplained.
- **Supply chain:** rootfs reproducibility unchecked; no SBOM, `cargo vet`/`cargo deny`; Rust crates unaudited.
- **Scope:** no desktop/compositor/Wayland, networking tests, AI services, installer/DMG, Windows or Apple Silicon.

### Not verified / open

HVF, KVM, WHPX execution; Intel iMac compatibility; rootfs reproducibility; kselftest `test_memcontrol` (12 failures, unexplained);
Rust-for-Linux (blocked: no `bindgen`/`rust-src`); persistence on disk, networking, desktop, AI services (deferred).

### Evidence

`docs/milestone-001-report.md` · `benchmarks/results/SUMMARY.md` · `tests/logs/` · `tests/kernel/` · `docs/adr/` · `docs/artifacts.sha256`
(commits `fd0394f`, `8273ce7`, `85a4807`)

### Next

Run full suite + benchmarks on the Intel iMac with HVF; root-cause memcontrol; virtio-blk persistence and `switch_root` Space roots;
DRM/Wayland graphical profile; capability tokens + host policy engine skeleton.

## Milestone 001.1 + 002 — Core hardening; first interactive desktop

- Date 2026-12-09 / branch `claude/jolly-bell-bvn7b6` (commits `9266b19`, `e8c6203`, + tracker update) / environment: Linux cloud VM, Intel Xeon 4 vCPU, QEMU 8.2.2 **TCG only** (no KVM/HVF).
- **Closure status: CLOSED WITH OPEN ITEMS (closure accepted by the project owner, 2026-12-09).** M002 completion criteria (real graphics, real input, >=1 graphical app, real telemetry) are met under TCG only. M001.1 is closed for the memcontrol RCA, test root, HVF procedure and cpu.max diagnosis; it is NOT fully closed for reproducibility, freezer and hardware confirmation (see Open).

### Integrated

memcontrol RCA + separate ext4 test root (`scripts/testroot.sh`), selftest diagnostics patch, single-variable kernel experiments (`kernel/experiments/`), ADR 0011-0013, `aizo hvf-check` + `tests/hvf/smoke.sh`, AiZO Shell (raw DRM/KMS, evdev, software raster), AiZO Pulse v0, `aizo.services=` init supervision, gfx overlay initramfs, QMP graphical tests, gfx benchmark + report scripts, Makefile (restored).

### Key results (all TCG; 5-10 runs = preliminary)

- 12 memcontrol failures explained: 9 swap files absent (SWAP=n), 1 tmpfs page cache, 1 selftest `is_swap_enabled()` bug, 1 missing lo + /etc/hosts. No kernel defect found. min/low residual flakiness = shared-fd race in test (same on upstream-config kernel).
- cpu.max: selftest `get_config_hz()` falls back to 1000 without /proc/config.gz; with IKCONFIG max 5/5, nested 4/5.
- Desktop: first frame ~2.9 s guest uptime (1024x768), 5 resolutions + 5 boot cycles pass, 128 MiB guest boots desktop 5/5, Pulse overhead not measurable at n=5. Details: `docs/m001.1-report.md`, `docs/m002-report.md`.

### Errors found and fixed (process and tooling)

- M001 never committed its Makefile (bare `Makefile` rule in .gitignore) -> negation added, Makefile recreated.
- Kernel variant UPROBES silently dropped (needs PERF_EVENTS+FTRACE+UPROBE_EVENTS); caught because the bzImage was byte-identical to min.
- testroot: `ln -sf busybox bin/busybox` overwrote the real binary (ELOOP); missing /mnt, landlock helper binaries, /etc/hosts; audit test regex needed original binary basenames.
- Diagnostic macro recursion in selftest patch; PASS/SKIP exits wrongly reported as failures -> fixed.
- gfx tests: wrong event regexes, ready-line read race, stale gfx overlay after rebuilding binaries (must rerun `scripts/initramfs-gfx.sh`).
- `cargo fmt` reflow broke scripted patches silently (fixed manually).
- Benchmark methodology: first smoke run discarded (kernel build running concurrently; idle window polluted by interactive probe; no per-phase guest CPU) -> idle/active runs split, guest CPU counters added.
- Incomplete experiment: E3t tmpfs+swap hung with memcg OOM kills; killed and recorded as incomplete, not a result.
- Invalid idle baseline: console-profile boot without virtio-serial agent port reported AIZO_NOT_READY; discarded, idle CPU left unexplained.
- First commit included a stray `.pyc`; removed in follow-up commit (still in history of `9266b19`).

### Corrections to earlier records

M001 "cpu.max flaky under TCG" was wrong (deterministic 5/5 failure, HZ-fallback cause). M001 `baseline` kernel lacks CONFIG_CFS_BANDWIDTH, so it is not capability-equivalent. M001 "memcontrol unresolved/initramfs page cache" superseded by the RCA. M001 numbers are not overwritten.

### Not verified / open

- HVF/KVM execution (host BLOCKED, verified) and hardware re-run of memcg min/low, cpu.max nested, freezer.
- Freezer ptrace/stopped intermittency: cause not isolated.
- Initramfs reproducibility: rebuilt `initramfs-min` d2aa5d10 != M001 37b081a1, not investigated; second-dir Rust build, second Buildroot build, repro-check extension not done.
- Production rootfs not rebuilt with new `aizo-init`; boot/isolation/negative suites not re-run after the change (Rust fmt/clippy/51 tests pass).
- Profile B (labwc/wlroots) and C (Smithay) not evaluated -> ADR 0012 provisional; `make kernel-gfx` target not implemented.
- Idle ~16% of one core under TCG unexplained; file_browse/render phases saturate guest CPU, not profiled; 1600x900 frame-time outlier unexplained; <30 runs.
- Runtime resolution change inside the guest not tested (boot-time mode only).

### Evidence

`docs/m001.1-memcontrol-rca.md`, `docs/m001.1-report.md`, `docs/m002-report.md`, `docs/hvf-smoke-procedure.md`, ADR 0011-0013, `tests/kernel/{memcg,ksft}/`, `benchmarks/results/20261209T224506Z-gfx/`, `docs/screenshots/m002/`.

### Next

Run on the Intel iMac with HVF (`tests/hvf/smoke.sh`, then ksft + gfx bench); investigate initramfs hash drift; rebuild production rootfs and re-run regression suites; evaluate Profile B/C; profile shell CPU in file/render phases.

---

## Milestone 003 — Native UI Kit (`aizo-ui`) & Desktop Evolution

- **Date:** 2026-12-09 · **Branch:** `main` · **Stage:** pre-alpha / native UI framework & desktop refinement
- **Environment:** Linux cloud VM (`Linux-6.18.65-x86_64`), 2 logical CPUs, no `/dev/kvm`; QEMU 8.2.2 **TCG only**. HVF/KVM **not run**. Benchmarks: 5 runs/config (**PRELIMINARY**, `<30`).

### Integrated

| Area | Integration |
| --- | --- |
| UI Framework | New `#![forbid(unsafe_code)]` workspace crate `runtime/crates/aizo-ui` (`geom`, `tokens`, `font`, `surface`, `icon`, `layout`, `material`, `widgets`, `gallery`), single external dep `ab_glyph` `0.2.32` (+ `ttf-parser` `0.25.1`, pure safe Rust) |
| Design System | Centralized semantic tokens (Dark `#0C0C0E / #1C1C20 / #2C2C32 / #F2F2F5 / #587CFF`, Light `#F5F5F7 / #FFFFFF / #E6E6EB / #18181B / #345DE6`), 4-pt spacing, rounded geometry, hairline borders, restrained shadows, zero green branding |
| Typography | Bundled minimal variants of **OpenMono** (`v1.001`, Anomaly, SIL OFL 1.1) and **Inter** (`v4.1`, rsms, SIL OFL 1.1) (`Regular` + `SemiBold` + OFL notices in `graphics/fonts/`, installed to `/usr/share/fonts/aizo/` in gfx overlay only); bounded 2,048-glyph cache + 8×16 bitmap fallback |
| Materials & Blur | `Opaque`, `Translucent`, and optional `BackdropBlur` (`aizo.blur=0\|1`, runtime toggle); damage-clipped 2× downsampled 2-pass separable integer box blur, reusable scratch buffers, `content_gen`-keyed bounded cache, translucent fallback; zero continuous rendering |
| Desktop & Apps | Migrated `aizo-shell` (`821 KiB` static musl) to `aizo-ui`: minimal top system bar (theme & blur toggles, no raw kernel dump in chrome), compact searchable launcher (`Ctrl K` / `Super`), window chrome (`− □ ×`, drag + resize + shadow-aware damage), migrated **Files** (sidebar + toolbar + scrollable list), **Console**, **Diagnostics** (card sections + real Pulse data), **About**, and interactive **UI Kit Gallery** |
| Tests & Benchmarks | Updated `tests/gfx/test_desktop.py` (real QMP scanout checks + Gallery + Dark/Light switch), `benchmarks/scripts/gfx_bench.py` (`blur-on` vs `blur-off` suite), 57 Rust unit tests (`make test-rust` clean) |
| Docs | ADR 0014 (`docs/adr/0014-native-ui-kit.md`), `docs/m003-ui-kit-report.md`, `docs/ui-kit.md`, updated `docs/licenses.md`, `docs/licenses/rust-crates.csv`, `versions.env`, `graphics/README.md`, `docs/architecture/overview.md`, `README.md` |

### Key results (QEMU 8.2.2 TCG, 2 vCPU, `1024×768`, 256 MiB guest, `n = 5` = PRELIMINARY)

- **Before vs after renderer optimization** (pre-rendered wallpaper scanline cache + shadow interior band skipping in `aizo-ui/src/surface.rs`):
  - `window_move` frame mean: `178.8 ms` → **`22.39 ms`** (`blur-on`, **8.0× faster**), guest CPU `76.0%` → **`14.1%`**.
  - `terminal` frame mean: `183.8 ms` → **`25.27 ms`** (`blur-on`, **7.3× faster**).
  - `file_browse` frame mean: `703.1 ms` → **`42.01 ms`** (`blur-on`, **16.7× faster**).
  - `render_workload` frame mean: `861.3 ms` → **`64.80 ms`** (`blur-on`, **13.3× faster**).
- **Blur On vs Blur Off (post-opt):** idle wakeups `1 [1–1]` per 8 s window for both; idle guest CPU `3.98%` vs `4.08%`; shell RSS `10,250 KiB` vs `10,160 KiB` (`+90 KiB`); `window_move` `22.39 ms` vs `19.44 ms` (`+2.95 ms` / +15%); `terminal` `25.27 ms` vs `24.45 ms` (`+0.82 ms` / +3.4%).
- **Footprint:** `aizo-shell` static musl binary `821 KiB`; `initramfs-gfx-overlay.cpio.zst` `1.11 MiB` (includes 4 TTF variants + OFL notices); headless `initramfs-min.cpio.zst` untouched. Live guest memory ~39 MiB used of 242 MiB.
- **Validation:** `make test-rust` (57 tests, `fmt`, `clippy -D warnings`) pass; `tests/gfx/test_desktop.py Desktop.test_interactive_desktop` passes (`29.4 s`, `fonts=4`, `blur=true`, real Pulse telemetry, Dark ↔ Light switch, graceful shutdown); 20/20 benchmark runs clean.

### Errors found and fixed during the milestone

- Per-frame software-FPU `sqrt`/`sin` in `draw_wallpaper` and full-interior alpha blending in `draw_shadow` caused `178 ms` `window_move` frames under TCG → caught by benchmarking, fixed with `Surface::wallpaper_cache` scanline blits and 4-band exterior shadow clipping (7.3×–16.7× speedup).
- Rounded corner clip leak in `draw_material_backdrop` and gallery scroll range clipping → fixed after inspecting native PNG renders.

### Not verified / open

- HVF/KVM execution (no `/dev/kvm` on host); `<30` runs per benchmark config (preliminary).
- Test `initramfs-min.cpio.zst` assembled with `busybox-static` + `guest/rootfs-overlay` to avoid a full Buildroot toolchain rebuild in this session (`make rootfs` unchanged).
- Multi-resolution (`test_resolutions`) and repeated-boot (`test_repeated_boot_cycles`) suites not re-run after M003 changes.
- Wayland/X11 application compatibility remains deferred (ADR 0012).

### Evidence

`docs/adr/0014-native-ui-kit.md` · `docs/m003-ui-kit-report.md` · `docs/ui-kit.md` · `benchmarks/results/20261209T235545Z-gfx/` · `benchmarks/results/20261210T000623Z-gfx/` · `docs/screenshots/m003/`

### Next

Run full regression + 30-run benchmarks on hardware-accelerated KVM/HVF; run `test_resolutions` and `test_repeated_boot_cycles`; rebuild production rootfs via `make rootfs`; evaluate Wayland client compatibility path (ADR 0012).

---

## Milestone 004 — Native Composition & Material Engine

- **Date** 2026-12-10. Baseline `7a9efcedc01a030f08eb7b03dbdfa206b026afd7`. Matched runs used QEMU 10.0.13 TCG on Linux 6.18.64 with a two-CPU quota, one guest vCPU, 256 MiB guest RAM, and page flips.
- **Integrated** Solid, Thin, Regular and Thick materials use stable sampling support, expanded composition damage, fresh sibling captures, bounded cache and scratch storage, and deadline fallback. The renderer uses indexed wallpaper storage, opaque-window culling, reusable drag content, clipped glyph blending, and separate cursor damage.

### Preliminary results

Medians of two active runs per shell with blur enabled at 1024×768.

| Workload | Mean frame ms, M003 → M004 | Frame p95 ms, M003 → M004 |
| --- | ---: | ---: |
| Window movement | 7.54 → 7.42 | 10.16 → 9.62 |
| Terminal | 8.22 → 5.84 | 12.07 → 9.24 |
| File browsing | 11.20 → 9.81 | 16.02 → 14.81 |
| Render stress | 13.79 → 15.35 | 20.07 → 26.89 |

Idle shell RSS was 10,276 → 8,126 KiB. Each eight-second idle window recorded one wakeup and zero rendered frames. At 1920×1080, single-run idle RSS was 20,376 → 14,540 KiB. The report includes input latency, CPU, startup, PSS, cache and allocation counters, and the recorded rendering experiments. [M004 report](docs/m004-composition-report.md)

### Verification and corrections

- Passed 65 Rust tests including pixel parity, five min-kernel configuration tests, and the canonical Buildroot pipeline.
- Canonical boot and isolation passed for both BusyBox and AiZO PID 1. The suites passed 16 integration checks and four desktop tests covering five resolutions, three repeated desktop boots, and the moving Gallery backdrop. The canonical guest produced 17 QMP screenshots.
- Fixed the BusyBox overlay's missing early mounts and the Makefile's test discovery. The timed comparison used identical temporary BusyBox-static bases and the same pinned kernel. The paired graphics archives reproduced byte for byte.

### Open

Render stress still regresses in mean and p95 frame time. KVM and HVF were unavailable on the benchmark host. Debug-kernel KUnit execution remains open.

### Evidence

[Composition report](docs/m004-composition-report.md) · [ADR 0015](docs/adr/0015-backdrop-composition.md) · [Raw benchmarks and experiments](benchmarks/results/m004-tcg-matched/README.md) · [Canonical screenshots](docs/screenshots/m004/)

---

## Milestone 004.1 — Composition Performance & Material Refinement

- **Date** 2026-12-10 · **Branch** `claude/intelligent-fermat-w6fmhg` · **Start** `d61327890d10a868e88563187786e81e8f19802d`
  (M004). The host was an Intel Xeon @ 2.10 GHz cloud VM with 4 CPUs, Linux 6.18.44 and QEMU 8.2.2, using **TCG only**
  (no `/dev/kvm`). The guest had one vCPU and 256 MiB of RAM, used page flips and ran at 1024×768.
- **Integrated** The following changes produce exactly the same pixels as before:
  - shadow alpha tables, with pixels under the opaque window body skipped;
  - separable lane-packed backdrop reconstruction and box filters;
  - word-wide scanout copy;
  - occlusion culling of covered window bands;
  - local panel material repaint snapped to the full filter grid.

  Thin, Regular and Thick also gained per-depth, per-appearance tint opacity tokens. Other additions are an in-process
  replay profiler (`aizo-shell --replay`, plus `aizo.shell.replay=` in the guest), an interleaved matched benchmark
  driver, a reproducible temporary guest base, and the fix for the harness's dropped `|` keystroke.

### Preliminary results (8 interleaved rounds per configuration, TCG)

| render_workload | Frame mean ms, M003 → M004 → M004.1 | Frame p95 ms, M003 → M004 → M004.1 |
| --- | ---: | ---: |
| Blur on | 18.50 → 17.23 → 10.83 | 26.77 → 25.02 → 16.81 |
| Blur off | 15.08 → 13.87 → 9.62 | 22.30 → 18.83 → 15.16 |

- Against M004, render stress improved by a median per-round ratio of 0.594 (mean) and 0.653 (p95) with blur on.
- File browsing and window movement improved, and the terminal blur-on mean was unchanged. The terminal blur-off p95
  (20.32 → 24.24 ms) has overlapping interquartile ranges and is open.
- Every idle run rendered zero frames with one wakeup per 8-second window. Idle shell RSS was 10,248 → 8,072 → 8,134 KiB
  with blur on.
- The backdrop cache hit rate at the end of render stress rose from 12.5% to 87.2%.
- Callgrind replay instructions fell from 4.90 G to 2.53 G.
- The Thin → Regular difference rose from ΔE76 0.09 to 4.31 (dark) and from 0.21 to 6.00 (light).
- Rejected after measurement:
  - full XRGB wallpaper (+2.36 MB);
  - wallpaper tile LRU (99.6% misses);
  - row runs and unrolled expansion (slower);
  - a shared per-frame material budget, which breaks partial/full equivalence; the worst per-frame miss time was
    1.67 ms against the 12 ms budget.

### Verification and corrections

- `make test-rust` passed, including new full-redraw parity tests for the render-stress drag (blur on and off),
  occluded layers, local panel repaint at 2× and 4×, the exact shadow, lane and reconstruction paths, and material
  separation.
- On the temporary base, `make test-boot`, `test-isolation`, `test-negative` and `test-gfx` passed. `tests/gfx/test_desktop.py`
  passed all 4 tests and produced 17 real guest screenshots.
- `build_temp_base.sh` first produced a base without `/sbin/init` or an fstab. It was fixed with the BusyBox
  `--list-full` layout and the pinned Buildroot skeleton.
- The M004 harness's `|` keystroke was an invalid QMP qcode and was silently dropped, so `yes` kept running through
  later phases for M003 and M004. `gfxlib.key()` now raises on QMP errors. The legacy input is reproducible with
  `AIZO_GFX_LEGACY_TERMINAL=1`.

### Not verified / open

- The matched benchmark was stopped after 8 of 30 planned rounds to close the session, so it is preliminary.
- The idle resolution scaling runs (640×480 and 1920×1080) and the legacy-harness comparison were not repeated.
- The canonical Buildroot image was not rebuilt this session.
- KVM and HVF were unavailable.

### Evidence

[M004.1 report](docs/m004.1-composition-report.md) · [ADR 0016](docs/adr/0016-composition-performance.md) ·
[Matched benchmarks](benchmarks/results/m004.1-tcg-matched/README.md) · [In-guest replay](benchmarks/results/m004.1-replay-tcg/) ·
[Profiling](benchmarks/results/m004.1-profile/) · [Guest screenshots](docs/screenshots/m004.1/)

### Next

- Complete 30 matched rounds and the resolution idle runs with `benchmarks/scripts/gfx_matched.py`.
- Resolve the terminal blur-off p95.
- Re-run on KVM or HVF.

---

---

## Milestone 005 — Native Host Application (`AiZO.app`) [IN PROGRESS — PAUSED FOR HANDOFF]

- **Date:** 2026-12-10 · **Branch:** `main` · **Start:** `3326b99`
- **Host environment (partial):** macOS 26.7.1 (`Darwin 25.6.0`, `x86_64`), `Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz`, `kern.hv_support = 1`, Xcode CLT (`clang 21.0.0`), `rustc 1.100.1`. Session stopped before completing the macOS QEMU build, app assembly, DMG packaging, and HVF smoke/resource runs so the user can finish in another environment.

### Integrated so far

| Area | Integration |
| --- | --- |
| Runtime extensions | `aizo-runtime` (`config.rs`, `qemu.rs`, `lib.rs`): additive, default-off `DisplayBackend` (`None` / `Cocoa`), `[display]` (`backend`, `width`, `height`, `input`), and `vm.firmware_dir` (`-L <dir>`). Headless CLI behavior unchanged. |
| Host application (`aizo-host`) | New workspace crate (`aizo-app` binary, shipped as `Contents/MacOS/AiZO`): bundle layout & outside-bundle state dirs (`~/Library/Application Support/AiZO`, `~/Library/Logs/AiZO`, `AIZO_STATE_DIR`), self-contained FIPS 180-4 SHA-256 + `manifest.json` verification, `aizo-runtime` orchestration, CoreFoundation modal alerts, single-instance `flock`, `--reaper` watchdog + stale-run sweep, explicit `Accelerated` (HVF/KVM) vs `CompatTcg` modes, `--smoke` headless acceptance mode, `ps` resource sampler. |
| Pinned QEMU & deps (`versions.env`) | Pinned `MACOS_MIN_VERSION=12.0`, `QEMU_VERSION=11.1.4`, `GLIB_VERSION=2.90.2`, `PIXMAN_VERSION=0.46.4`, `PCRE2_VERSION=10.49`, `LIBFFI_VERSION=3.8.3`, `PROXY_LIBINTL_VERSION=0.5`, and build-only venv tools (`ninja==1.13.0`, `pkgconf==2.4.3.post2`). |
| Packaging & scripts | `scripts/qemu-macos.sh` (static deps + QEMU `--without-default-features --enable-cocoa --enable-hvf --enable-tcg`), `scripts/app-assemble.sh`, `scripts/app-sign.sh`, `scripts/app-verify.sh`, `scripts/app-dmg.sh`, `scripts/app-notarize.sh`, `scripts/app-smoke.sh`, `scripts/guest-manifest.sh`, `scripts/common.sh` (`sysctl -n hw.ncpu` fallback); `packaging/macos/{Info.plist.in,Display-Info.plist.in,AiZO.entitlements,Display.entitlements,make_manifest.py,make_icon.py}`. |
| CI & build targets | `Makefile` (`guest-gfx-rust`, `initramfs-gfx`, `guest-manifest`, `app-qemu`, `app`, `app-verify`, `app-smoke`, `app-dmg`, `app-notarize`, `app-all`, `test-app`); `.github/workflows/app.yml` (Linux guest build + `macos-15-intel` app assembly/TCG smoke/DMG). |
| Tests & Docs | `tests/app/test_app.py` (manifest integrity + assembled bundle checks); `docs/adr/0017-native-macos-host-app.md`, `docs/redistribution.md`, `docs/m005-report.md`, `docs/build.md`. |

### Verified so far

- `make test-rust`: `cargo fmt --check`, `cargo clippy ... -- -D warnings`, and **61 Rust unit tests passed** (`aizo-cli` 2, `aizo-host` 12, `aizo-protocol` 4, `aizo-resource` 2, `aizo-runtime` 19, `aizo-telemetry` 3, `aizo-ui` 19; 0 failed).
- `make test-app`: **4 passed** (`ManifestIntegrity` on synthetic `Contents/`), **3 skipped** (`AssembledBundle`, awaiting `build/macos/AiZO.app`).
- `packaging/macos/make_icon.py`: verified `iconutil` `.icns` generation.
- `scripts/guest-manifest.sh`: generated `artifacts/GUEST.sha256` from the existing `artifacts/bzImage-min` and `artifacts/initramfs-gfx.cpio.zst`.

### Errors encountered during setup

- Homebrew dropped Intel x86_64 bottles (`ninja`/`pkgconf` failed); resolved in `scripts/qemu-macos.sh` by installing pinned `ninja` and `pkgconf` into `build/macos/venv` and `meson` from QEMU's bundled wheel (`python/wheels/meson-*.whl`).
- Python `pkgconf` wrapper printed debug lines to stdout; resolved by symlinking the underlying `pkgconf` binary directly as `pkg-config`.
- `glib` 2.90.2 wrap-mode `nodownload` failed on missing `intl` fallback; resolved by pinning `proxy-libintl` 0.5 in `versions.env` and pre-staging it into `glib-2.90.2/subprojects/packagecache/`.
- `scripts/qemu-macos.sh` was cancelled mid-run (`task-142`) at user request before finishing `pcre2`/`pixman`/`glib`/`qemu`.

### Not verified / open (to finish in next environment)

- Complete `make app-qemu`, `make app`, `make app-verify`, `make app-dmg`.
- Run `make app-smoke` (HVF on real Intel Mac hardware, plus `--compat-tcg` if needed) and `make test-app` (all 7 tests, 0 skipped) to record measured boot/desktop/resource numbers in `benchmarks/results/m005-app-smoke.jsonl`.
- Interactive Cocoa window launch (`open build/macos/AiZO.app`) verification: graphical boot, keyboard/pointer input, graceful quit, zero orphaned `qemu-system-x86_64` / `AiZO` processes.
- Developer ID code signing + `make app-notarize` (when Apple signing/notary credentials are configured).
- Existing headless/gfx regression suites (`make test-boot`, `make test-isolation`, `make test-negative`, `make test-gfx`) against the assembled environment.

### Evidence

`docs/adr/0017-native-macos-host-app.md` · `docs/redistribution.md` · `docs/m005-report.md` · `docs/build.md` · `.github/workflows/app.yml` · `runtime/crates/aizo-host/` · `packaging/macos/` · `tests/app/test_app.py`

### Next

Finish building and verifying on the target environment (`make app-qemu && make app && make app-verify && make app-smoke && make app-dmg && make test-app`) and record the measured HVF results in `docs/m005-report.md` and `HISTORY_TRACKER.md`.

---

## Research R003 — Native Hosted Linux Engine (LKL + same-ISA x86-64 execution) [CLOSED — REJECTED as foundation]
- **Date:** 2026-12-10
- **Branch:** `claude/friendly-bell-vob595`, from `research/hosted-kernel` @ 70636ca.
- **Environment:** cloud Linux x86-64 VM (Xeon 2.30 GHz, 4 vCPU), **no accelerator**, plus GitHub macOS 15 Intel CI VMs. The reference Intel Mac was unavailable, so **no reference-Mac numbers** exist for R003.

### Integrated
- **R002 audit fixes** (`runtime/`, `benchmarks/`, `scripts/`):
  - three-state HVF verdict from a QMP probe; HVF errors preserved;
  - benchmark exit, shutdown and timeout validation; sha256 provenance;
  - deny-list for host mounts and devices; demo host mount removed; loopback-only endpoints.
- **Isolated research workspace `research/r003/`** (production dependency tree untouched):
  - `r003-elf`: static ELF loader plan.
  - `r003-dbt`: same-ISA translator. Trusted code only, not a sandbox.
  - `r003-lkl`: Rust LKL host, `lkl-validate`, `lkl-run`, and the x86-64 → LKL syscall bridge.
  - Guest programs, UML/LKL build scripts, a reproducible bench initramfs, harnesses, and `battery.sh`.
- **CI:** `.github/workflows/r003-research.yml` (Linux + macOS 15 Intel).
- **Docs:** `docs/research/r003-*.md` (3 files) and `docs/adr/0019-native-hosted-linux-engine.md`.

### Key results (cloud VM; n=30 unless stated)
- **LKL, real Linux 6.18 kernel code with no QEMU/HVF/KVM:** 30/30 ok for each profile, every image `e2fsck`-clean.
  - Boot: 44 ms (default profile), 17 ms (min profile, −60% kernel text).
  - getpid: ~40 µs.
- **Same-ISA engine vs native:**
  - arith 0.99×, memory 1.04×, branch 1.06×, SIMD 1.01×;
  - calls 3.40×, indirect 7.99×;
  - every result identical to native.
- **QEMU user TCG vs native, same programs:** 1.3–974×.
- **One-variable optimisation** (flag-free indirect lookup, n=10 before/after): calls 36.1 → 14.7 ms, indirect 1720 → 844 ms.
- **Unmodified static Linux ELF on the engine, file syscalls served by LKL ext4 (`lkl-run`):**
  - 30/30 ok; total 57 ms (min) / 77 ms (default);
  - data verified independently with debugfs.
- **macOS 15 Intel CI:**
  - Engine conformance and benchmark results match native Darwin.
  - The Darwin LKL fork builds (universal `liblkl.a` sha256 `2bfb6f4c…`) and links.
- **UML vs TCG, preliminary:** UML (n=13, 10 ok) boot 150 ms, fork+exec 10.5 ms. TCG (n=1) boot 1701 ms, fork+exec 5.9 ms.

### Decision
ADR-0019 rejects LKL plus the engine as the execution foundation:
- **no process boundary:** LKL has no user address spaces, user exec, user signals or COW fork [src];
- **no isolation boundary;**
- **same-ISA only;**
- **GPL static-link and Darwin-fork maintenance burden.**

QEMU (HVF/TCG) remains the backend. LKL is kept open only as a candidate out-of-process host-side ext4 tool.

### Corrections
- **LKL RSS in the n=30 battery is invalid.** `ru_maxrss` survives `execve`. Fixed to `VmHWM`, not re-measured.
- **An early "min profile getpid 15 µs" (n=1) was not borne out.** Both profiles take ~40 µs at n=30.
- **The first macOS conformance diffs were CI design errors:** an AMD-vs-Intel `cpuid` baseline, and Linux-syscall probes in a Darwin-native build. Both are fixed.
- **3/13 UML runs failed with pty-harness timeouts** (busybox `ESC[6n` cursor query). They are kept as failures.

### Not verified / open
- TCG system n=30 and UML n=30 (battery stopped on request).
- LKL RSS re-measurement.
- **Darwin `lkl-validate` segfault: root cause unknown, so LKL execution on macOS is not demonstrated.**
- No reference-Intel-Mac measurement of anything in R003.
- Dynamic linking, TLS, fork/exec, signals and threads in the engine (out of scope by decision).

### Evidence
- `docs/research/r003-native-hosted-engine.md`
- `docs/research/r003-process-boundary.md`
- `docs/research/r003-lkl-vs-wasm.md`
- `docs/adr/0019-native-hosted-linux-engine.md`
- `benchmarks/results/r003-cloud/` (SUMMARY.md + raw JSONL)
- `research/r003/`
- `.github/workflows/r003-research.yml`

### Next
None proposed for the engine. If the host-side LKL tool is pursued:
1. fix the Darwin segfault (lldb CI step);
2. run `lkl-validate` n=30 on the reference Intel Mac;
3. design GPL-compliant out-of-process packaging.

---

<!-- Template for next entry:
## Milestone NNN — Title
- Date / branch / environment (accelerator!)
### Integrated · ### Key results · ### Corrections · ### Not verified / open · ### Evidence · ### Next
-->
