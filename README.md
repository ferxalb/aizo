# AiZO OS

Experimental, lightweight, graphical, **agentic** operating system — Enosis Labs.
Status: **pre-alpha / systems research, Milestone 001** (kernel, runtime, validation). This is a bootable Linux
prototype, *not* an agentic OS yet. See `docs/milestone-001-report.md` for exactly what is and is not verified.

## What exists

| Layer | Content |
|---|---|
| Kernel | Upstream Linux **6.18.67 LTS** (PGP/sha256-verified), no downstream patches, AiZO config as layered fragments (`kernel/configs/`), `-aizo-m001` local version |
| Userspace | Buildroot (BR2_EXTERNAL) musl + BusyBox initramfs, plus static Rust `aizo-init` (PID 1) and `aizo-guest-agent` |
| Runtime | Rust workspace `runtime/`: `aizo` CLI, QEMU orchestration, host/accel detection, protocol, telemetry, resource limits |
| Isolation | AiZO *Space* prototype: cgroup v2 + namespaces + bounded tmpfs (container-grade, **not** VM isolation) |
| Tests | Rust unit tests, boot / isolation / negative / graphics / kernel (config audit + KUnit) suites |
| Benchmarks | Raw JSONL measurements + aggregated reports in `benchmarks/results/` |

## Results
See [`docs/milestone-001-report.md`](docs/milestone-001-report.md) (status by category, measurements, limitations, next steps) and
[`benchmarks/results/SUMMARY.md`](benchmarks/results/SUMMARY.md). Headline (TCG emulation only): 3.9 MiB kernel + 1.05 MiB initramfs, boots to structured
readiness in ~2.1 s emulated, 18 MiB guest memory in use at idle, 30/30 boots per configuration, 17/17 Space-lifecycle checks, KUnit 25 suites clean.

## Quick start (Linux x86-64 or macOS Intel host)

```sh
make doctor        # host + toolchain + accelerator report (non-zero exit on blockers)
make build         # fetch+verify sources, build kernel, Rust runtime, rootfs, initramfs, artifact manifest
make boot          # boot the real guest; waits for structured readiness
make test          # rust + boot + isolation + negative + gfx + kernel suites
make benchmark && make report
```
Host prerequisites: gcc, make, bison, flex, bc, libelf-dev, libssl-dev, cpio, zstd, rsync, perl, python3, curl, gpg,
rustup (toolchain pinned in `runtime/rust-toolchain.toml`), `qemu-system-x86_64`.
`make doctor` lists what is missing. Debian/Ubuntu: see `docs/build.md`.

## Accelerators — read before trusting a number
`aizo doctor` reports which accelerators work. HVF (Intel macOS), KVM (Linux) and WHPX (Windows, future) are
hardware-accelerated; **TCG is software emulation**. The runtime never falls back from hardware to TCG silently
(`allow_emulation = true` is required for TCG), and every benchmark result is labelled with its accelerator.
**The target Intel iMac has not been tested.** All results in this repository so far come from the environment named in
`docs/research/001-compatibility.md`.

## Layout
`kernel/` configs+patches · `buildroot-external/` BR2_EXTERNAL · `guest/` rootfs overlay · `runtime/` Rust workspace ·
`virtualization/` VM profiles · `tests/` · `benchmarks/` · `scripts/` · `docs/` (architecture, ADRs, research).

## License
GPL-2.0-only for the repository (see `LICENSE`); redistributed components keep their licenses (`docs/licenses.md`).
