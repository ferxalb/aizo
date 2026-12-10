# AiZO OS

Experimental, lightweight, graphical, **agentic** operating system — Enosis Labs.
Status: **Pre-alpha systems research, Milestone 004.1**. AiZO is a bootable Linux prototype with a native desktop and software compositor. See the milestone report for verification and open items. [M004.1 composition report](docs/m004.1-composition-report.md)

## What exists

| Layer | Content |
| --- | --- |
| Kernel | Upstream Linux **6.18.67 LTS** (PGP/sha256-verified), no downstream patches, AiZO config as layered fragments (`kernel/configs/`), `-aizo-m001` local version |
| Userspace | Buildroot (BR2_EXTERNAL) musl + BusyBox initramfs, static Rust `aizo-init` (PID 1), `aizo-guest-agent`, and `aizo-pulse` telemetry daemon |
| UI Kit & Desktop | `#![forbid(unsafe_code)]` Rust **`aizo-ui`** framework (semantic Dark/Light tokens, OpenMono + Inter typography via `ab_glyph`, optional cached backdrop blur, reusable widgets, UI Kit Gallery) + **`aizo-shell`** direct KMS/DRM + evdev desktop (`Files`, `Console`, `Diagnostics`, `UI Kit Gallery`, `About`) shipped as a separate gfx overlay |
| Runtime | Rust workspace `runtime/`: `aizo` CLI, QEMU orchestration, host/accel detection, protocol, telemetry, resource limits |
| Isolation | AiZO *Space* prototype: cgroup v2 + namespaces + bounded tmpfs (container-grade, **not** VM isolation) |
| Tests | 65 Rust unit tests, boot / isolation / negative / graphics (QMP scanout pixel & input checks) / kernel (config audit + KUnit) suites |
| Benchmarks | Raw JSONL measurements + aggregated reports in `benchmarks/results/` |

## Results

- **Headless (M001, TCG, n=30):** [`docs/milestone-001-report.md`](docs/milestone-001-report.md) · [`benchmarks/results/SUMMARY.md`](benchmarks/results/SUMMARY.md) — 3.9 MiB kernel + 1.05 MiB initramfs, ~2.1 s emulated ready, 18 MiB guest idle memory, 30/30 boots, KUnit 25 suites clean.
- **Native Composition (M004, matched TCG, two active runs per version, preliminary):** file browsing improved from 11.20 to 9.81 ms mean frame time, and idle shell RSS fell from 10,276 to 8,126 KiB. Render stress rose from 13.79 to 15.35 ms. [Report](docs/m004-composition-report.md) · [Benchmarks](benchmarks/results/m004-tcg-matched/README.md) · [Guest screenshots](docs/screenshots/m004/)
- **Composition Performance (M004.1, matched TCG, 8 interleaved rounds, preliminary):** render stress fell from 17.23 to 10.83 ms mean frame time and from 25.02 to 16.81 ms p95 with blur on (matched M003 on the same host: 18.50 / 26.77 ms). Idle stayed at zero rendered frames with M004's RSS savings, and Thin, Regular and Thick are now perceptually distinct in both appearances. [Report](docs/m004.1-composition-report.md) · [Benchmarks](benchmarks/results/m004.1-tcg-matched/README.md) · [Guest screenshots](docs/screenshots/m004.1/)
- **Native UI Kit & Desktop (M003, TCG, n=5 preliminary):** [`docs/m003-ui-kit-report.md`](docs/m003-ui-kit-report.md) · [`docs/ui-kit.md`](docs/ui-kit.md) · [`docs/screenshots/m003/`](docs/screenshots/m003/) — `821 KiB` static musl `aizo-shell`, `1.11 MiB` gfx overlay (with OpenMono + Inter fonts), `1 [1–1]` idle wakeup / 8 s, ~39 MiB guest memory used, `22.4 ms` (`blur-on`) vs `19.4 ms` (`blur-off`) `window_move` frame mean under TCG.

## Quick start (Linux x86-64 or macOS Intel host)

```sh
make doctor        # host + toolchain + accelerator report (non-zero exit on blockers)
make build         # fetch+verify sources, build kernel, Rust runtime, rootfs, initramfs, artifact manifest
make boot          # boot the real guest; waits for structured readiness
make test          # rust + boot + isolation + negative + gfx + kernel suites
make benchmark && make report
```

Host prerequisites: gcc, make, bison, flex, bc, libelf-dev, libssl-dev, cpio, zstd, rsync, perl, python3, curl, gpg,
rustup (latest `stable`, Edition 2024 / MSRV 1.88 in `runtime/rust-toolchain.toml`), `qemu-system-x86_64`.
`make doctor` lists what is missing. Debian/Ubuntu: see `docs/build.md`.

## Accelerators — read before trusting a number

`aizo doctor` reports which accelerators work. HVF (Intel macOS), KVM (Linux) and WHPX (Windows, future) are
hardware-accelerated; **TCG is software emulation**. The runtime never falls back from hardware to TCG silently
(`allow_emulation = true` is required for TCG), and every benchmark result is labelled with its accelerator.
Each benchmark report records the host, accelerator and guest configuration. [Compatibility research](docs/research/001-compatibility.md)

## Layout

`kernel/` configs+patches · `buildroot-external/` BR2_EXTERNAL · `guest/` rootfs overlay · `runtime/` Rust workspace ·
`virtualization/` VM profiles · `tests/` · `benchmarks/` · `scripts/` · `docs/` (architecture, ADRs, research).

## License

GPL-2.0-only for the repository (see `LICENSE`); redistributed components keep their licenses (`docs/licenses.md`).
