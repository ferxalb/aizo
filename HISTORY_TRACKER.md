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

### Errors encountered (and how each was resolved)
| # | Error | Cause | Resolution |
|---|---|---|---|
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

## Milestone 001.1 + 002 — Core hardening; first interactive desktop (in progress)
- Date 2026-12-09 / branch `claude/jolly-bell-bvn7b6` / environment: Linux cloud VM, QEMU 8.2.2 **TCG only** (no KVM/HVF).
### Integrated
memcontrol RCA + separate ext4 test root, selftest diagnostics patch, single-variable kernel experiments, `aizo hvf-check`, AiZO Shell (raw DRM/KMS, evdev, software raster), AiZO Pulse v0, gfx overlay initramfs, automated QMP graphical tests, gfx benchmark + report scripts.
### Key results
12 memcontrol failures explained (test-env/selftest bugs, no kernel defect found); cpu.max cause = selftest HZ fallback; desktop boots to first frame ≈2.9 s guest uptime, 5 resolutions + 5 boot cycles pass; Pulse overhead not measurable at n=5. Reports: `docs/m001.1-report.md`, `docs/m002-report.md`.
### Corrections
M001 "cpu.max flaky under TCG" was wrong (deterministic, 5/5); M001 Makefile was never committed; baseline kernel lacks CFS_BANDWIDTH (not capability-equivalent).
### Not verified / open
HVF/KVM; initramfs reproducibility (hash differs from M001, uninvestigated); freezer intermittency; Profile B/C evaluation; idle CPU ~16 % of a core under TCG unexplained; production rootfs rebuild + full regression rerun; 30-run statistics.
### Evidence
`docs/m001.1-memcontrol-rca.md`, `docs/m001.1-report.md`, `docs/m002-report.md`, ADR 0011–0013, `tests/kernel/{memcg,ksft}/`, `benchmarks/results/20261209T224506Z-gfx/`, `docs/screenshots/m002/`.

---
<!-- Template for next entry:
## Milestone NNN — Title
- Date / branch / environment (accelerator!)
### Integrated · ### Key results · ### Corrections · ### Not verified / open · ### Evidence · ### Next
-->
