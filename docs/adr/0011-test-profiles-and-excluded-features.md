# ADR 0011 — Kernel test profiles and features excluded from production

Status: accepted (M001.1). Evidence: `docs/m001.1-memcontrol-rca.md`, raw logs in `tests/kernel/{memcg,ksft}/`. All TCG, no hardware confirmation.

## Decision
1. The production `min` profile keeps **SWAP=n, KEYS=n, AUDIT=n, UPROBES/PERF_EVENTS/FTRACE=n**. These are needed only to make
   upstream kselftests run to completion, not by any AiZO function. Measured size cost on `bzImage-min` (4,125,696 B):
   SWAP +24,576; KEYS +28,672; AUDIT +40,960; UPROBES+PERF+FTRACE +389,120; IKCONFIG_PROC +20,480.
2. Test-only needs are satisfied by a **separate ext4-backed test root** (`scripts/testroot.sh`, `artifacts/testroot-*`),
   never by growing the production rootfs. Kernel variants for tests are single-variable fragments in `kernel/experiments/`
   built with `scripts/kernel-variant.sh` into `artifacts/bzImage-min-<variant>`.
3. Selftest diagnostics live only in `kernel/patches/selftests/` (stderr prints, no assertion changes) and apply to a private copy of the test tree.
4. No security option was weakened; no downstream kernel patch was added.
5. Regression status (`ksft-known-failures.json`) and correctness status (`docs/m001.1-memcontrol-rca.md`) are tracked separately.

## Consequences
Production `min` will report the swap-dependent memcontrol tests as failing; that is expected and explained, not hidden.
Open: freezer ptrace/stopped intermittency, memcg min/low race and cpu.max nested margin need hardware (HVF/KVM) runs.
