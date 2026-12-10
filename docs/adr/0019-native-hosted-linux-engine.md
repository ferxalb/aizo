# ADR-0019 Native hosted Linux engine (LKL + same-ISA execution) — REJECTED as the AiZO execution foundation; LKL KEPT as a candidate host-side storage library
**Status:** accepted (research decision). Evidence: `docs/research/r003-native-hosted-engine.md` and `benchmarks/results/r003-cloud/`.
All R003 numbers come from a **cloud Linux x86-64 VM** (Xeon 2.30 GHz, 4 vCPU), not the reference Intel Mac.

Darwin status (Intel macOS 15 CI VM):
- The engine passes conformance there.
- The pinned Darwin LKL builds and links.
- `lkl-validate` segfaults, cause not found, so **LKL execution on Darwin is not demonstrated**.

**Hypothesis:** a native hosted Linux kernel (LKL) plus a same-ISA x86-64 execution engine can replace QEMU (TCG/HVF) as AiZO's foundation for running Linux applications.

**Measured (cloud VM; engine and LKL n=30 each; UML n=13, preliminary; see SUMMARY.md):**
- Real Linux 6.18 kernel code runs in a normal host process with no QEMU, HVF or KVM. LKL boots, mounts ext4, performs real file I/O (fsync, rename, getdents), unmounts and halts cleanly. Every image passed `e2fsck -fn`, and persistence was verified from a second process.
  - The min profile (CONFIG_NET=n, no PCI/FAT/XFS/Btrfs) cuts kernel text by 60% and boots in 17 ms median (default profile: 44 ms).
- The same-ISA engine runs unmodified static x86-64 Linux ELFs. Results match native in every run. Arithmetic, memory and SIMD run at about native speed. Direct calls cost 3.4× native and indirect branches 8× native, after one measured optimisation.
- The two compose: a static Linux program ran on the engine, and LKL's ext4 served its file syscalls (`lkl-run`). debugfs independently confirmed the data.

**Why rejected as the foundation (source inspection + experiment):**
1. **No process boundary.** LKL deliberately provides no user address spaces (`switch_mm` is a no-op), no user-mode exec, no user signal delivery, and no copy-on-write fork. The engine would have to supply all of it, plus threads, futex and TLS translation. That is a UML/gVisor-class layer, and this brief excludes rewriting Linux. UML provides these only on Linux hosts.
2. **No isolation boundary.** Guest, engine and kernel share one host process. Making it safe for untrusted applications needs SFI in the translator, or one host process per guest with IPC to the kernel. Both are unbuilt and unmeasured, and both erode the measured compute advantage. Unkernel (ADR-0018) already has a sandbox.
3. **Same-ISA only.** There is no path on Apple Silicon without a cross-ISA translator, which is a CPU emulator and out of scope.
4. **Licensing and maintenance.** Static linking makes the AiZO host binary a GPL-2.0 combined work. The only Darwin port is a third-party 6.12 fork with a fixed object profile replayed outside Kbuild.

**Decision:**
- Do not adopt LKL plus the same-ISA engine as the execution backend. Do not integrate it into `runtime/`.
- Keep `research/r003/` as the record, with its tests and CI.
- QEMU remains the backend: HVF where usable, TCG otherwise, per ADR-0007 and the R002 audit fixes.

**Kept open (measurable, narrow):** LKL as an out-of-process, host-side ext4/rootfs tool, so a guest image can be built, inspected or repaired without booting a VM. Prerequisites:
- fix the Darwin `lkl-validate` segfault (the build and link already work);
- `lkl-validate` passes on macOS;
- a GPL-compliant separate-process packaging is designed.

**Revisit if:** LKL gains user address spaces and signals upstream; or a measured SFI translator keeps compute within 1.5× native on the reference Intel Mac while running a dynamically linked, multi-process workload (busybox sh pipeline) through LKL.
