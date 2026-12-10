# R002 — Hosted kernel proof of concept (upstream Unkernel) — STATUS: PARTIAL, saved mid-iteration

Host: Intel i5-10400F, 12 logical CPUs, 24 GiB, macOS 26.7.1, Node 26.15.0, Chrome 158, QEMU 11.1.4. All numbers are raw host-side
measurements in `benchmarks/results/r002-hosted-kernel/raw/*.jsonl` (n=30 per config = publishable); summary tables in `SUMMARY.md`.

## 1. HVF blocker (reproduced, nothing changed on the host)
`kern.hv_support=1`, `kern.hv_disable=0`, VMX in CPU features, `kern.hv_vmm_present=0`, yet a minimal C program with the
`com.apple.security.hypervisor` entitlement gets `hv_vm_create() = 0xfae94001` (same as QEMU `-accel hvf`). The host runs a
custom configuration (SIP custom, boot-args include `amfi=0x80 revpatch=sbvmm revblock=auto,media`). Root cause not determined;
no host/BIOS/OpenCore setting was touched, per constraints. Hardware virtualization stays unavailable here.

## 2. Pin and provenance
`unkernel 0.3.0-261208-e33fa0c` (tag `v0.3.0-261208-e33fa0c`, commit `e33fa0c`), pinned in `versions.env`. Commit signature valid on
GitHub, npm SLSA provenance present, `unkernel.wasm` and tarball sha256 equal the release assets, Alpine image sha256 matches.
Run exactly as published (npm package, zero dependencies); kernel not rebuilt, nothing forked.

## 3. Functional validation (CLI, Node) — all PASS
Linux 7.3.8 (aarch64 userland) boots; fork/exec; ext4/overlay/tmpfs file ops; persistence across processes (`--data`, root overlay
and /data); `/dev/fb0` frames captured as PPM; independent X11 stack (Xorg 21.1.26 fbdev + twm + xterm + xeyes from Alpine)
renders and reacts to pointer input — `benchmarks/results/r002-hosted-kernel/evidence/x11-xterm-xeyes-aarch64-800x600.png`.
Reproduce: `scripts/r002-unkernel-demo.sh [--x11]` (**written but not yet executed end-to-end**; the same steps were run by hand).

## 4. Measurements (n=30 each, medians; see SUMMARY.md for p95/stdev)
Guests differ: Unkernel = aarch64 Alpine, kernel native wasm on V8, user code on kwemu interpreter/JIT, no hardware accel.
AiZO TCG = x86_64 busybox, QEMU 11.1.4 TCG, 512 MiB, kernel bzImage-min 6.18.67. Same workload text, same host clock, same pty protocol.

| metric | Unkernel (CLI) | AiZO TCG | note |
|---|---|---|---|
| boot to shell prompt | 525 ms | 2479 ms | Unkernel 4.7x faster |
| fork+exec+wait `/bin/true` | 994 us | 5208 us | 5.2x faster |
| fork+exit (no exec) | 420 us | 2209 us | 5.3x faster |
| 300 small-file create/cat/rm | 100 ms | 192 ms | 1.9x faster |
| shutdown | 269 ms | 2087 ms | |
| gzip -c 1.29 MB | 1066 ms | 329 ms | **TCG 3.2x faster** (output byte-identical, 428472 B) |
| gunzip + md5sum | 167 ms | 108 ms | **TCG 1.5x faster** |
| host RSS after boot | 216 MiB (default 2 GiB guest) / 193 MiB (`--mem 512`) | 139 MiB | TCG smaller |
| idle CPU, % of one core | 0.37 | 0.25 (p95 1.7) | both negligible |
| command RTT, hot / after 150 ms idle | 23.2 / 22.7 ms | 1.6 / 27.7 ms | Unkernel has a ~23 ms floor, cause unexamined |
| 1-char echo after idle | 0.39 ms | 7.3 ms | |

Reading: kernel-bound work (boot, fork/exec, syscalls) is a clear win; pure user-space compute is slower than x86-on-x86 TCG because
kwemu interprets aarch64. TCG-on-x86 is the most favourable TCG case, so this is not a general "Unkernel is slow" claim.
Cold-start (empty cache + download), in-browser numbers, JIT-off and worker-mode variants were **not measured**.

## 5. NOT done (explicit)
- Browser runtime run (harness written: `benchmarks/browser/`, untested). Cold vs warm start, browser memory/idle CPU: no data.
- Desktop-class graphics workload: `aizo-shell --replay` (headless composition) needs an aarch64 build and was not run on either
  guest here. kwemu runs FP/SIMD on the interpreter, so composition cost is the key unknown.
- Existing Xeon/Linux TCG numbers in `benchmarks/results/SUMMARY.md` were NOT used (different host); the only equivalent TCG data is the
  new run on this Mac. The earlier `m005-app-smoke.jsonl` run on this Mac is n=1 and `pass:false`.
- Host-only vs guest test split: the Makefile already separates `HOST_RUST_PKGS` (aizo-host/cli/runtime/protocol/telemetry/resource/ui)
  from Linux-guest crates (aizo-init, guest-agent, shell, pulse; musl cross-clippy only). No change made; `make test-rust` not re-run.
- peak-RSS field is absent in the first two configs (harness bug, fixed before the third).

## 6. Integration requirements (from source/ABI inspection, not prototyped)
- `unkernel.wasm` (13.3 MB) imports 83 functions: 3 core (`switch_to`, `snapshot_point`, stack dump), ~66 `driver_*` (fb, virtio, block,
  net, input, vsock, serial, usb, bt, sound, camera, shm), 3 JIT (`kw_host_jit_caps/free/compile`), 13 WASI; exports 9.
- Needs JSPI (`WebAssembly.Suspending/promising`): task switches suspend wasm stacks. A Rust host would need a wasm engine with stack
  switching / async host calls, shared memory, and runtime-generated JIT modules linked into the kernel's function table.
- The host side is ~59k lines of TypeScript (MIT): devices, TCP/IP stack in JS, disks, 9p-style mounts, snapshots. Integrating into the
  Rust runtime = reimplementing or embedding that, or a permanent Node/browser dependency (currently out of scope).
- Licensing: kernel patches, kwemu, kernel bundle GPL-2.0(-or-later); JS SDK/page MIT; package is `MIT AND GPL-2.0-only`. AiZO already
  redistributes GPL QEMU/Linux. Whether a Rust host that loads the GPL wasm in-process is a combined work needs legal review.
- Guests are aarch64: AiZO's x86_64 guest components would need aarch64 rebuilds (a measurement build only, not a port, for the replay test).

## 7. Decision: see `docs/adr/0018-hosted-kernel-evaluation.md`
