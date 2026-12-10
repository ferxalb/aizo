# AiZO OS — Milestone 001 completion report

**Status: pre-alpha. A reproducible, tested, bootable Linux prototype with a Rust control plane. It is not an agentic OS.**
All runtime results were produced on a **software-emulated (QEMU TCG)** x86-64 guest inside a cloud VM without `/dev/kvm`.
**Nothing here has been run on the target Intel iMac, with HVF, or with KVM.** Do not infer Intel Mac compatibility or
hardware-accelerated performance from this report.

Environment: Intel Xeon 2.3 GHz (4 vCPU, inside a hypervisor, no nested virtualization), 16 GiB, Ubuntu 24.04, QEMU 8.2.2,
rustc 1.97.0, gcc 13.3. Details: `docs/research/001-compatibility.md`.

## 1. Definition-of-done check

| Requirement | Result |
| --- | --- |
| Reproducible kernel + userspace build | **Kernel: verified** (bit-identical bzImage from a second build dir, `scripts/repro-check.sh`). **Userspace/rootfs: not verified reproducible** (Buildroot output hashes were not compared across builds). |
| Real successful boot in a supported environment | **Verified under TCG** (BusyBox init and aizo-init, 32 boots in the test-suite plus 30 per benchmark configuration, 0 failures). HVF/KVM: **blocked by environment**. |
| Functioning Rust infrastructure | **Verified** (25 unit tests; fmt/clippy `-D warnings` clean; integration tests below). |
| Automated validation results | **Verified**, logs in `tests/logs/`. |
| Documented baseline performance | **Verified for TCG only**, 30 runs/config, raw JSONL in `benchmarks/results/`. |

## 2. Status by category

### Implemented and verified (on TCG unless noted)

* Pinned and verified upstream inputs: Linux 6.18.67 LTS (sha256 + kernel.org PGP-signed sums), Buildroot 2026.02.3 (sha256, PGP `.sign` verified).
* Layered kernel config (`min` production, `debug`, `baseline`) with a dropped-option audit (0 dropped after fixes); `bzImage` 3.93 MiB.
* Buildroot BR2_EXTERNAL musl + BusyBox initramfs (1.05 MiB zstd); controlled shutdown; `/etc/os-release`.
* Rust workspace (7 crates): config validation, host/accelerator detection (no silent TCG fallback), QEMU argv builder,
  VM lifecycle (structured readiness, graceful shutdown, kill-detection), protocol, telemetry, resource limits, CLI.
* `aizo-init` (Rust PID 1): mounts, signalfd loop, zombie reaping, supervised agent with exponential backoff, graceful
  shutdown; passes the same boot/isolation/crash-recovery tests as BusyBox init.
* Readiness: `AIZO_READY` is printed and reported only after 10 checks (proc, sysfs, devtmpfs, tmpfs, cgroup v2 with
  cpu/memory/pids, 6 namespaces, seccomp, filesystems, urandom, agent port). Negative test proves a reply with failed
  checks is rejected (`cgroup_disable=memory`), and the misconfigured baseline kernel was rejected 30/30 by this gate.
* AiZO Space prototype (cgroup v2 + namespaces + bounded tmpfs): 17 checks pass on both inits: create, write, bounded
  tmpfs (ENOSPC), pids limit (fork fails at 31/32), cgroup OOM kill contained (guest survives), host view isolated,
  terminate, state removed, explicitly exported file survives.
* Graphical smoke test: guest draws bands to virtio-gpu `/dev/fb0`; host QMP screendump verified pixel-exact (12 sample points).
* Kernel tests: config audit (all spec capabilities present; no debug surface in production); KUnit in the debug kernel:
  **25 suites ok / 0 not ok; 345 test cases (340 ok, 5 skipped, 0 failed); 37 parameterized results ok**;
  curated upstream kselftests on the production kernel (4 of 11 binaries fully pass; 7 have reviewed, classified failures, see "known test failures").
* Negative tests (15): invalid memory/vcpus/unknown field/missing kernel/missing file, unsupported accelerator (exit 3),
  TCG without opt-in, boot timeout, no-init panic, garbage kernel, failed readiness, killed VM detected in <2 s, agent crash recovered (both inits).
* Supply-chain docs: license inventory (`docs/licenses/`), pinned toolchains, `Cargo.lock`.

### Implemented but not verified

* HVF (macOS Intel), KVM and WHPX argument paths and profiles (`virtualization/profiles/{hvf,kvm}-*.toml`): unit-tested
  argv generation only; never executed against a real accelerator.
* `aizo doctor` macOS probes (`sysctl kern.hv_support`, `machdep.cpu.*`): code path never run on macOS.
* Rootfs reproducibility; `vsock` (compiled in, no host peer tested).
* User namespaces for untrusted Spaces (compiled in; unused by design, see ADR-0008).

### Failed / known test failures (kept visible)

* **kselftest on the production kernel** — 7 of 11 binaries report failures, all reviewed and gated in
  `tests/kernel/ksft-known-failures.json`: seccomp_bpf 101 ok / 8 fail (all `UPROBE.*`: `CONFIG_UPROBES` not enabled),
  landlock base 11/1 (`cred_transfer`: needs `CONFIG_KEYS`), landlock fs 174/27 (audit tests need `CONFIG_AUDIT`; `pivot_root`
  impossible on an initramfs root; helper binary missing), mount_setattr 24/10 (`mkfs.ext4` absent from the image),
  cgroup test_cpu 5/2 (`cpu.max` accuracy outside 10 % under TCG; flaky class), test_freezer 15/2 (flaky, 1–2 failures),
  **test_memcontrol 1 ok / 12 fail — unresolved**: fails identically with 512 MiB and 1 GiB guests; suspected cause is
  initramfs/ramfs page-cache semantics, **not yet root-caused**. Passing fully: cgroup test_core, test_pids, test_kill, clone3.
* The first baseline kernel (upstream defconfig) **failed AiZO's readiness checks** (no memory cgroup controller, one namespace
  type missing); this was a methodology error in my baseline, fixed (ADR-0003) and re-measured. The earlier data is kept in
  `benchmarks/results/superseded-6.19-headers/`.
* A Buildroot defconfig defect (toolchain used 6.19.14 headers for a 6.18 kernel) was found by the license export,
  fixed, and the rootfs, tests and all benchmarks were redone.

### Blocked by environment

HVF/KVM execution and any hardware-accelerated timing; target-Intel-iMac verification (VT-x/EPT/Unrestricted Guest are
*inferred* from `kern.hv_support`, untested); Rust-for-Linux (`bindgen`, `rust-src` missing, ADR-0006); GPU/virgl/3D;
physical-hardware idle CPU/power numbers.

### Deferred (by design, outside Milestone 001)

Desktop/compositor/Wayland, AI gateway/inference/agents, persistent storage volumes (virtio-blk), networking tests,
installer/DMG, Windows/Apple Silicon, kselftest `mm`/`proc`/`futex`/`overlayfs`, SELinux/AppArmor, Rust init as default.

## 3. Measurements (TCG emulation — NOT hardware-accelerated; QEMU 8.2.2; 30 runs per configuration; raw JSONL in `benchmarks/results/20261209T193309Z/`)

Aggregated table: `benchmarks/results/SUMMARY.md` (median / p95 / stdev). Host and guest metrics overlap and are never added.
"ready" = host wall clock from QEMU spawn to the guest's structured `ready: true` reply (includes SeaBIOS + QEMU start +
kernel decompression + kernel init + userspace). "guest uptime" = guest `/proc/uptime` at readiness (excludes pre-kernel time).

| Question | Evidence (medians, TCG) |
| --- | --- |
| Size: compressed kernel + initramfs (hypothesis ≤ 30 MiB) | 3.93 MiB + 1.05 MiB = **4.98 MiB** (upstream-defconfig baseline kernel: 11.79 MiB) |
| Kernel config effect (same BusyBox init, same initramfs, 128 MiB) | baseline→AiZO min: ready **3204 → 2294 ms (−28%)**, guest uptime 2400 → 1960 ms (−18%), guest used memory 24.8 → 18.1 MiB (−27%), bzImage −67% |
| PID 1 effect (same kernel) | BusyBox init → aizo-init: ready 2294 → 2100 ms (−8%; an earlier independent run gave −4%, so treat as 4–8%); **shutdown 2051 → 37 ms** (BusyBox init sleeps 2×1 s by design) |
| Console-ready ≤ 2 s *under hardware acceleration* (hypothesis) | **Not measurable here.** TCG: 2100 ms ready (guest uptime 1770 ms) |
| 128 MiB functional console profile | boots and passes all checks at 128 / 256 / 512 / 1024 MiB (30/30 each) |
| Idle guest memory (hypothesis < 64 MiB) | guest MemTotal−MemAvailable: **18.1 / 18.6 / 21.5 / 24.2 MiB** at 128 / 256 / 512 / 1024 MiB configured (TCG run; accounting is kernel-side but unverified on HVF) |
| Host process footprint (QEMU, TCG) | RSS 129.5 / 133.6 / 137.6 / 143.6 MiB (dominated by QEMU's own TCG state, not by guest RAM) |
| Idle CPU (hypothesis ≤ 1 % of host capacity) | QEMU used **0.1 %** of total host CPU (4 logical CPUs) over 3 s idle windows (n=30); short window, TCG |
| Repeated boot reliability (30 boots) | **30/30** in each of the 11 boot configurations (plus 30 Space-test boots), all graceful; plus 32 boots in `tests/boot` (30 cycles) with zero kernel panic/oops/BUG/WARNING markers in serial logs |
| Space create / destroy (guest-measured, includes fork + cgroup + mounts) | **159 ms / 21.9 ms** median (p95 206 / 32.9 ms), n=30, 0 failures |
| Virtualization overhead | not measurable without a hardware-accelerated run to compare against; "host_overhead_ms" (ready − guest uptime ≈ 330 ms) is firmware + QEMU start + kernel decompression, not a virtualization-overhead figure |

Caveats: comparisons are within one session on a shared cloud VM; session-to-session drift was ≈ 4 % (compare the superseded
run in `benchmarks/results/superseded-6.19-headers/`), so effects < 5 % are not claimed. The 2-second target was **not
evaluated** and no performance claim about the Intel Mac is made.

## 4. Findings worth acting on

1. With `CONFIG_VT=n` nothing triggers the initial KMS modeset for fbdev; a forced `FBIOPUT_VSCREENINFO` is required (graphics/README.md).
2. Upstream `x86_64_defconfig` lacks the memory cgroup controller and user namespaces, so it cannot host Spaces without changes.
3. Initramfs rootfs prevents `pivot_root`; a real Space runtime should `switch_root` into a tmpfs/overlay root first (landlock/mount tests expose this).
4. BusyBox init spends ~2 s in shutdown; aizo-init removes it.
5. xz for the kernel or initramfs is a net loss on boot time (and RAM) under TCG.
6. `test_memcontrol` failures are unexplained and must be root-caused before relying on memory-cgroup accounting semantics.

## 5. Known limitations

Single-tenant root guest; Spaces are not VM-grade isolation; persistence = survives Space destruction only (RAM-backed guest FS);
no swap and no secure-erase claim; control channel protected only by run-dir permissions; no network testing; the baseline
comparison is one upstream config family (defconfig) not a distro kernel; x86-64 only; Rust crates not audited (`cargo vet` absent).

## 6. Next milestone (proposal)

(1) Run the whole suite on the Intel iMac with HVF (`make doctor`, `virtualization/profiles/hvf-intel-mac-256.toml`) and
redo benchmarks with a published methodology; (2) root-cause memcontrol failures, add overlayfs/proc/futex/mm kselftests;
(3) virtio-blk persistent volume + `switch_root`/overlayfs Space roots + EROFS base image; (4) DRM client + minimal Wayland
compositor graphical profile; (5) per-session capability tokens on the control channel and a host-side policy engine skeleton
(prerequisite for the Model Gateway); (6) decide on enabling Rust-for-Linux once `bindgen`/`rust-src` are provisioned.

## 7. Reproduce

`make doctor && make build && make test && make benchmark && make report` (see `docs/build.md`); raw logs of this run: `tests/logs/`,
`benchmarks/results/logs/`, `tests/kernel/last-*.log|json`. Artifact hashes: `artifacts/MANIFEST.sha256` (copied to `docs/artifacts.sha256`).
