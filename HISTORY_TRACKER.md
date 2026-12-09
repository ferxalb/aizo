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
|---|---|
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

### Not verified / open
HVF, KVM, WHPX execution; Intel iMac compatibility; rootfs reproducibility; kselftest `test_memcontrol` (12 failures, unexplained);
Rust-for-Linux (blocked: no `bindgen`/`rust-src`); persistence on disk, networking, desktop, AI services (deferred).

### Evidence
`docs/milestone-001-report.md` · `benchmarks/results/SUMMARY.md` · `tests/logs/` · `tests/kernel/` · `docs/adr/` · `docs/artifacts.sha256`
(commits `fd0394f`, `8273ce7`, `85a4807`)

### Next
Run full suite + benchmarks on the Intel iMac with HVF; root-cause memcontrol; virtio-blk persistence and `switch_root` Space roots;
DRM/Wayland graphical profile; capability tokens + host policy engine skeleton.

---
<!-- Template for next entry:
## Milestone NNN — Title
- Date / branch / environment (accelerator!)
### Integrated · ### Key results · ### Corrections · ### Not verified / open · ### Evidence · ### Next
-->
