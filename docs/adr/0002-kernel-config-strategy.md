# ADR-0002 Kernel config = tinyconfig + layered fragments + dropped-symbol audit
**Decision:** start from `make tinyconfig` (smallest valid upstream config) and merge fragments
`kernel/configs/00-base … 50-graphics` (+ `90-debug` for the debug profile). Kconfig silently drops options whose
dependencies are unmet, so `tools/checkconfig.py` compares every requested symbol to the resolved `.config` on each
configure and `tests/kernel` asserts `dropped=0`. Resolved configs are committed as `kernel/configs/generated-*.config`.
**Built-in, no modules** (`MODULES=n`): single initramfs, no module-loading attack surface, simpler boot; revisit
when a graphical desktop needs optional drivers. **Layers and purpose:** base = serial/initramfs/ACPI/PCI/ELF/procfs/
sysfs/devtmpfs/tmpfs, no swap, no `/dev/mem`; virtio = PCI transport + blk/net/console/rng/balloon/input/vsock;
isolation = cgroup v2 (memory/pids/cpu/cpuset/freezer), 6 namespace kinds, seccomp, Landlock+Yama LSMs;
storage = overlayfs, ext4, EROFS, SquashFS (zstd); hardening = stack protector strong, KASLR, strict RWX, hardened
usercopy, fortify, freelist randomisation/hardening, init-on-alloc, zeroed stack init, PTI/retpoline, IBT, panic on
oops; graphics = virtio-gpu DRM/KMS + fbdev emulation (no VT, no fbcon). **Not enabled:** SELinux/AppArmor/BPF-LSM
(userspace policy tooling absent; Landlock+Yama chosen as the minimal useful LSMs — revisit), KASAN/lockdep (debug
profile only, and only KUnit/cheap checks there). Every symbol and its layer is documented in the fragment headers.
`CONFIG_EXPERT=y` is required by tinyconfig-derived options (it selects `DEBUG_KERNEL`, which is only a menu gate).
