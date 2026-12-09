# ADR-0003 Benchmark baseline
**Decision:** the baseline is an unmodified upstream configuration — `x86_64_defconfig` + `kvm_guest.config` plus
the 10 symbols the shared userspace needs (`kernel/configs/baseline.fragment`; initramfs zstd, virtio-console/balloon/
rng/gpu, fbdev, overlayfs, no modules) — booted with the **same initramfs, same QEMU arguments, same memory/vCPU**.
Comparisons change exactly one variable: kernel config (baseline vs min), PID 1 (BusyBox vs aizo-init) or guest
memory. Both kernels keep their upstream hardening; the AiZO config is smaller because it omits drivers/subsystems,
**not** because it removes security features (see ADR-0002 and `tests/kernel`).
