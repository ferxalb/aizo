# 001 — Host discovery and compatibility report

Collected 2026-12-09 with `aizo host` / `aizo doctor`. No serial numbers, hostnames, user IDs or personal files were
read; only OS, arch, CPU model string, feature flags, memory size and accelerator availability.

## Development environment (where every result in this repo was produced)

| Item | Value |
|---|---|
| OS / kernel | Ubuntu 24.04 container-VM, Linux 6.18.44 (Firecracker-style cloud sandbox) |
| CPU | Intel Xeon @ 2.30 GHz (Sapphire Rapids class), 4 logical CPUs, running **inside a hypervisor** |
| RAM / disk | 16 GiB / ~60 GiB free |
| `/dev/kvm` | **absent** — no nested virtualization; `vmx` not exposed |
| QEMU | 8.2.2 (Ubuntu), accelerators: `tcg`, `kvm` (kvm unusable here) |
| Toolchains | gcc 13.3, clang 18.1, GNU ld 2.42, rustc/cargo 1.97.0 (+musl target), bison 3.8, flex, bc, python 3.13 |
| GPU | none (no `/dev/dri`); guest graphics use QEMU's software-rendered virtio-gpu 2D |

**Consequence:** all boot, isolation, graphics and benchmark results are **TCG (software emulation)**. They
validate functional correctness but say nothing about HVF/KVM speed. They must never be compared with hardware numbers.

## Target machine (Intel iMac) — NOT TESTED

Requirements to verify on the real machine with `make doctor`:
* Hypervisor.framework: `sysctl kern.hv_support` must be `1` (the runtime checks exactly this for `hvf`).
* Intel VT-x with EPT and Unrestricted Guest: HVF on Intel Macs requires them; they are present on every Intel Mac
  that supports `kern.hv_support`. The doctor reports `vmx` from `machdep.cpu.features`; EPT/UG are not individually
  exposed by sysctl and are *inferred* from HVF availability — this inference is unverified until run on the iMac.
* QEMU for macOS Intel must be built with `--enable-hvf` (e.g. Homebrew `qemu`); check `qemu-system-x86_64 -accel help`.
* The guest ISA is generic x86-64 (Buildroot `BR2_x86_x86_64`, kernel `-march` default): **no AVX2 or newer** is
  required of the host or guest. The development host has AVX2/AVX-512, which AiZO deliberately does not use.
* The runtime passes `-cpu host` only for HVF/KVM; TCG uses `qemu64`.

## Kernel selection (kernel.org, 2026-12-09)
Longterm series available: 6.18, 6.12, 6.6, 6.1, 5.15, 5.10. **6.18.67** is the newest LTS: chosen for the longest
remaining support window and mature Rust-for-Linux infrastructure (see ADR-0001, ADR-0006). Buildroot 2026.02.3 is
the LTS Buildroot line and ships headers option `BR2_PACKAGE_HOST_LINUX_HEADERS_CUSTOM_6_18`.

## Rust in the kernel
`make rustavailable` on 6.18.67 (raw output: `rustavailable.txt`): rustc 1.97.0 satisfies the 1.78.0 minimum, but
`bindgen` and the `rust-src` component are missing in this environment, so `CONFIG_RUST` is **blocked by
environment** and, per the spec, not required for boot (ADR-0006).
