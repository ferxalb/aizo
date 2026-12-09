# ADR-0010 Kernel validation: config audit + KUnit (debug kernel) + curated kselftests (production kernel)
* **Config audit** (`tests/kernel/test_kernel.py`): every capability in the milestone spec is asserted in the resolved
  production config; production must not contain `/dev/mem`, modules, KUnit, DEBUG_VM/LIST, lockdep, KASAN. Dropped
  symbols (Kconfig silently ignoring unmet dependencies) are a test failure.
* **KUnit** runs only in the separate `-aizo-m001-debug` kernel (never benchmarked). Selected suites cover mm
  (slub, memcpy, usercopy, fortify, overflow), fs (ext4), string/bit/list/hash helpers, sysctl, stack init, printf,
  ratelimit. Results are counted **per KTAP nesting depth** so summary lines cannot be double counted; failures,
  skips and configs unavailable (dropped) are reported separately.
* **kselftests** run against the **production** kernel: seccomp_bpf, cgroup (core/pids/kill/freezer/memcontrol/cpu),
  landlock (base, fs), clone3, mount_setattr, statically linked with host gcc, shipped as a second initramfs segment.
  Failures are classified in `tests/kernel/ksft-known-failures.json` (config-absent by design: KEYS, AUDIT, UPROBES;
  environment: no `pivot_root` on initramfs rootfs, no `mkfs.ext4`/`true` in image; flaky: cpu.max accuracy under TCG;
  **unresolved**: cgroup `test_memcontrol` — see milestone report). The test gates on *new* failures relative to this
  reviewed baseline and requires the run to complete without panic/oops/BUG.
* Not yet covered: kselftest `mm`, `proc`, `futex`, `namespaces`, `filesystems/overlayfs` (need extra userspace/config),
  virtio device selftests (no upstream kselftest exists; virtio devices are validated by the boot readiness checks).
