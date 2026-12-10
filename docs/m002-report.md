# Milestone 002 — Graphics, display, first interactive desktop (engineering report)

Environment: Linux cloud VM, Intel Xeon 4 vCPU, 15 GiB, **no /dev/kvm → all results QEMU 8.2.2 TCG**. No HVF/KVM number exists.
Benchmarks: 5 runs per config → **PRELIMINARY** (<30). Raw data: `benchmarks/results/20261209T224506Z-gfx/*.jsonl`,
aggregate `summary.md` (script `benchmarks/scripts/gfx_report.py`). Host and guest figures are never summed.

## Delivered and verified (TCG)

- **AiZO Shell** (`runtime/crates/aizo-shell`, Rust, static musl, deps serde_json+libc; `unsafe` only in `sys.rs`): direct KMS/DRM via raw
  ioctls, dumb buffers, page-flip double buffering with buffer-age damage union (`aizo.present=flip`) or DIRTYFB single buffer
  (`dirty`), evdev virtio keyboard/tablet, software rasteriser, 8x16 bitmap font, AiZO palette (opaque, no animation).
  Panel, launcher, draggable windows, Console (runs `/bin/sh -c`), Files, Diagnostics, About, graceful shutdown, native mode / `aizo.mode=WxH`.
- **AiZO Pulse v0** (`aizo-pulse`): real telemetry only (MemTotal−MemAvailable, CPU from /proc/stat, process count, active Spaces,
  boot time, display, compositor state, own RSS/CPU), 5 s heartbeat, SIGUSR1 immediate sample (rate-limited 1 Hz); atomic `/run/aizo/pulse.json`.
- `aizo-init` supervises extra services from `aizo.services=` (paths restricted to /sbin,/usr/sbin,/usr/bin).
- Graphics image is a **separate overlay** (`scripts/initramfs-gfx.sh`) over the production initramfs; production artifacts and `min` kernel unchanged
  (the `min` kernel already contains DRM/virtio-gpu/evdev; no separate gfx kernel was needed — `make kernel-gfx` is not implemented and should be removed or defined).
- Automated tests (`tests/gfx/test_desktop.py`, real QMP screendump pixel checks): interactive desktop, 5 resolutions, 5 boot+UI-shutdown cycles — all pass.
  Screenshots (real): `docs/screenshots/m002/`.

## Measurements (TCG, 5 runs/config, median [min–max]; see summary.md)

- Time to first frame: guest uptime 2.86 s at 1024x768 (2.82–3.03); 3.2 s at 1920x1080. Host wall → ready 3.4–3.7 s.
- Idle (static desktop, no input; 1 wakeup per 8 s window): QEMU 15.6–16.8 % of one core at every resolution; guest CPU 13.4–14.8 %.
  **The idle CPU is not explained.** My attempted idle baseline of the console profile was invalid (the production init needs the virtio-serial agent port and reported NOT_READY), so I cannot attribute it to the shell, TCG timer overhead or the kernel. Not claimed either way.
- Shell RSS idle: 1.8 MB (640x480), 3.7 (1024x768), 4.7 (1280x800), 6.2 (1600x900), 8.8 MB (1920x1080) — scales with framebuffer size (two buffers + back copy).
  Pulse RSS ≈ 0.4–0.46 MB. Guest MemAvailable at 1024x768: 85.6 MB of a 128 MiB guest, 470.6 MB of 512 MiB; 128 MiB guest booted the desktop 5/5.
- Pulse overhead (1280x800, pulse on vs off, idle): guest CPU 14.29 % vs 14.77 %, QEMU CPU 16.43 vs 16.82 % — difference is within run-to-run spread; no measurable CPU cost at this sample size. Pulse RSS 0.46 MB.
- Present mode (1280x800, window_move): flip frame mean 5.09 ms vs dirty 3.81 ms; terminal 9.3 vs 6.6 ms (single-variable, n=5). Dirty is cheaper in the shell under TCG; real GPU/scanout behaviour on hardware untested.
- Frame time and input latency are nearly independent of resolution for window_move (4.1–5.7 ms mean) except 1600x900 (11.7 ms, outlier config with no explanation yet).
- file_browse and render_workload saturate the guest CPU (100 %) at every resolution, input latency 33–48 ms mean. These phases are synthetic (scripted input bursts); I have not profiled where time goes, so no optimisation claim is made.

## Profiles B and C — NOT evaluated

- B (labwc/wlroots+Pixman): Buildroot 2026.02.3 has no labwc package and its wlroots needs EGL+GLES+GBM (Mesa); the toolchain is built without C++. Ubuntu labwc 0.7.1 would need a glibc ldd-closure eval rootfs (non-representative). **Not built, no measurement.**
- C (Smithay): crates.io reachable; no PoC written.
- Therefore the reference architecture choice (ADR 0012) is **provisional**: Profile A is the only one measured, chosen because it meets the milestone criteria with ~0.4 MB + ≤9 MB RSS and no C++/GPU stack; it is not shown to beat B or C.

## Completion criteria

Guest displays real graphics ✔ · accepts real input ✔ · runs ≥1 graphical app (AiZO Shell Console/Files/Diagnostics) ✔ · reports real telemetry ✔ — all under TCG only.
Not done: Profile B/C comparison, HVF execution (procedure + `tests/hvf/smoke.sh`, host reports BLOCKED), virtio-gpu resolution *change* at runtime (resolutions tested by boot-time mode), 30-run statistics.

## Agent-space interface (prepared, not integrated)

Shell writes structured state to `/run/aizo/shell.json`; graphical session is a service separate from any agent session; the host owns the trust boundary; no AI component was added.
