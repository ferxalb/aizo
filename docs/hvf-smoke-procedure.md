# HVF readiness and smoke-test procedure (reference Intel iMac)

**Status: NOT EXECUTED.** The development host for M001.1/M002 is a Linux cloud VM without /dev/kvm; `aizo hvf-check` there
prints BLOCKED (verified). No HVF result exists. TCG is never reported as HVF.

1. Build the runtime: `make rust` (or `cd runtime && cargo build --release -p aizo-cli`).
2. `aizo hvf-check [--json]` — exit 0 ready, 3 blocked. It checks: macOS, `sysctl kern.hv_support`, Intel CPU/VMX, no nested VMM,
   `qemu-system-x86_64 -accel help` lists `hvf`, hypervisor entitlement on the QEMU binary, memory, and display/GPU facts.
3. `tests/hvf/smoke.sh` — runs hvf-check, then boots `bzImage-min` + `initramfs-min` with `accel=hvf` and waits for `AIZO_READY`.
   Exit 0 pass, 1 fail, 3 blocked. It never falls back to TCG.
4. Record: macOS version, CPU model, QEMU version, run count, raw log; label any numbers `HVF`. <30 runs = preliminary.
5. Then repeat the open items of `docs/m001.1-memcontrol-rca.md` (memcg min/low, cpu.max nested, freezer) with
   `ksft_variant.py` using an accel switch, and the gfx benchmark, to compare against the TCG numbers.
