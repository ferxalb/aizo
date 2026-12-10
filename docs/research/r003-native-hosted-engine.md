# R003 — Native hosted Linux engine (LKL + same-ISA x86-64 execution) — STATUS: CLOSED

**Verdict: REJECTED as AiZO's execution foundation** (ADR-0019).
- **What works:** real Linux kernel code runs without QEMU or HVF, and the engine runs real Linux programs at near-native compute speed.
- **What is missing:** a user-process boundary and an isolation boundary. Building both means rewriting a UML- or gVisor-class layer, which the brief excludes.
- **What stays open:** LKL in one narrow role, an out-of-process host-side tool for building and checking ext4 images.

**Host for every number below:** cloud Linux x86-64 VM, Intel Xeon @ 2.30 GHz, 4 vCPU, Linux 6.18.44.
- No hardware accelerator. LKL and the engine run as plain host processes; QEMU is TCG software emulation, version 8.2.2.
- **These are not reference-Intel-Mac results.** The Mac was unavailable.
- Run counts are stated per table. Fewer than 30 runs means preliminary (AGENTS.md #1).
- Raw data and SUMMARY.md: `benchmarks/results/r003-cloud/`.
- Labels: **[obs]** measured, **[src]** from source inspection, **[hyp]** not tested.

## 1. R002 audit defects: fixed (commit b9f2d90)
- HVF readiness is now three-state (ready / unverified / blocked), based on a real QMP probe.
- HVF diagnostic errors are kept and shown to the user.
- Benchmarks check exit and shutdown status, with a 60 s shutdown timeout and a bounded reap.
- Benchmarks record sha256 provenance for their inputs.
- A deny-list for host mounts and devices is applied to extra QEMU args. The demo no longer mounts host directories.
- Research endpoints listen on loopback only.
- `make test-rust` passes.

## 2. Hosted kernels
**Pins** (`research/r003/pins.env`):

| Kernel | Pin |
|---|---|
| lkl/linux | `642b93a` (Linux 6.18.0) |
| xlinuxfs | `f9da28e` |
| Darwin LKL fork | `c4d0895` (6.12) |
| UML | versions.env 6.18.67 |

**[obs] LKL on Linux, Rust host (`r003-lkl`), n=30 per profile, 30/30 ok:**
- Steps per run: boot, ext4 mount, 4 MiB write + fsync, rename, readback, 300 small files, mount of /proc, unmount (waiting for superblock release), halt.
- Then a second process verifies persistence and checks that a read-only mount refuses writes.
- Every image passed `e2fsck -fn`.
- Upstream boot tests: 35/35.

| Metric (median / p95) | default profile | min profile (`CONFIG_NET=n`; no PCI, FAT, XFS, Btrfs) |
|---|---|---|
| kernel text (lkl.o) | 7.49 MB | 2.97 MB (−60%) |
| boot | 44.3 / 56.2 ms | **17.1 / 21.9 ms** |
| getpid (one syscall) | 38 / 55 µs | 45 / 54 µs (no profile difference) |
| ext4 mount | 1.5 ms | 1.9 ms |
| 4 MiB write + fsync | 4.5 ms | 4.5 ms |
| 300 small files | 15.3 ms | 15.3 ms |
| unmount until superblock released | 18.0 ms | 17.3 ms |
| halt | 2.5 ms | 2.0 ms |
| peak RSS | **invalid in this battery** (see below); single direct runs: 19 → 33 MiB | 13.6 → 28 MiB |

- **[obs] RSS is invalid in the n=30 battery.** `ru_maxrss` survives `execve`, so it included the forking harness's memory and stayed constant across runs. A fix that reads `VmHWM` is committed but was **not re-measured**.
- **[obs] The ext4 unmount trap:** LKL host tasks are kernel threads, so unmount returns before `ext4_put_super` runs. Halting at that point left the journal dirty. The fix is to wait for the superblock's sysfs node to disappear.
- **[obs] Darwin (Intel macOS 15 CI VM):**
  - The pinned Darwin fork builds with LLVM 19: a 22 MB universal `liblkl.a`, sha256 `2bfb6f4c…`.
  - Its profile tests pass 7/7, and the R003 Rust host links against it.
  - **`lkl-validate write` then segfaults before printing anything. The cause is not found.** The disk backend and host-ops objects are present, and the C signatures match the bindings.
  - An lldb-backtrace CI step was added; its run was still in progress when R003 was closed.
  - **Real LKL execution on Darwin is therefore NOT demonstrated.**

**UML vs TCG (same bench initramfs, sha256 `d9410ab9…`):**

| Metric | UML (n=13, 10 ok, **preliminary**) | TCG system (n=1, **preliminary**) |
|---|---|---|
| boot | 150 ms | 1701 ms |
| fork+exec | 10.5 ms | 5.9 ms |
| fork | 5.8 ms | 2.8 ms |
| gzip 1.29 MB | 75 ms | 281 ms |
| memory | 16–20 MiB (RSS) | 143 MiB (RSS) |

- The 3 failed UML runs were pty-harness timeouts: busybox's line editor sends a cursor-position query that the harness pipe never answers.
- UML runs only on a Linux host. It is a reference point, not a candidate. Its process creation is slower than TCG because guest processes are ptrace-controlled host processes.
- The n=30 TCG battery was not run, because the battery was stopped on request.

## 3. The user-process boundary (detail: `r003-process-boundary.md`)
**[src]** LKL has none of the following:
- user address spaces (`switch_mm` is a no-op);
- user-mode exec (`start_thread` is empty);
- user signal delivery (the code comment says so explicitly);
- copy-on-write fork.

Every syscall also serialises on one LKL CPU lock. **[hyp]** That lock is consistent with the roughly 40 µs getpid; this was not profiled.

The engine would have to supply processes, signals, threads and futexes, TLS translation, executable file mappings, and isolation.

## 4. Same-ISA engine (`r003-dbt`, trusted code only, NOT an isolation boundary)
**How it works:**
- iced-x86 decodes guest blocks and re-encodes them.
- Direct branches are chained.
- Indirect branches go through a flag-free in-cache lookup table.
- XSAVE preserves guest FP state.
- `syscall` exits to a Rust kernel interface.
- The guest's original text stays non-executable.
- All unsafe code is in `sys.rs`.

**[obs] Correctness:**
- **Linux:** 16 conformance probes give identical stdout and exit status to native.
- **macOS 15 Intel CI VM:**
  - The same Linux-built ELF matches native Darwin on every comparable probe.
  - Three probes issue raw Linux syscalls and cannot have a Darwin-native baseline; they are checked on Linux.
  - The 8 benchmark results match native Darwin.
- Across the 30-run battery, every engine result matches native.

**[obs] Performance, n=30, cloud VM.** Median ms; ratio = median / native median:

| kernel | native | engine | engine/native | QEMU user TCG/native |
|---|---|---|---|---|
| arith | 222.5 | 220.8 | 0.99× | 1.91× |
| mem_stream | 75.6 | 79.0 | 1.04× | 3.13× |
| mem_chase | 524.1 | 544.1 | 1.04× (noisy: stdev ≈ 195 for every executor) | 1.27× |
| branch | 738.1 | 784.5 | 1.06× | 1.38× |
| calls (fib 32) | 4.3 | 14.7 | 3.40× | 6.79× |
| indirect | 105.1 | 840.1 | 7.99× | 9.73× |
| simd_sse | 10.8 | 10.9 | 1.01× | 78× |
| simd_avx2 | 10.7 | 10.8 | 1.01× | 974× |

One native measurement, in run 4 or 5, overlapped an accidental `bench.native` invocation at about 14:27:55Z. The record is kept; its effect on the medians is within the stdev.

**[obs] One optimisation, one variable:** a flag-free indirect lookup (`lea` + `jrcxz` in place of `pushfq`/`cmp`/`popfq`). n=10 before and after:

| | before | after |
|---|---|---|
| calls | 36.1 ms | 14.7 ms |
| indirect | 1720 ms | 844 ms |

Everything else was unchanged. Raw data: `dbt-v0-before.jsonl`, `dbt-v1-after.jsonl`.

## 5. Real Linux application execution: demonstrated, narrow
**[obs]** `lkl-run` runs a static x86-64 Linux ELF (`lklapp.elf`) on the engine. LKL's ext4 serves its file syscalls through `abi::LklKernel`:
- guest pointers are bounds-checked, and guest fds go through a private fd table;
- fds 0–2 stay on the host console;
- each run makes 44 syscalls into LKL and 12 on the host side.

Each run does mkdir, openat, write, fsync, rename, read, getdents64 and uname. `uname` reports LKL's `6.18.0+`. The 1 MiB file the guest wrote has the same FNV hash when debugfs reads it straight from the image.

n=30 per profile, 30/30 ok, every image fsck-clean:

| Profile | Boot to halt | Guest portion |
|---|---|---|
| min | 56.7 ms | 8.2 ms |
| default | 77.1 ms | 8.8 ms |

What this does not cover: dynamic linking, TLS (FS-relative accesses are refused), fork/exec, signals, threads.

## 6. Native LKL vs AOT Wasm kernel: `r003-lkl-vs-wasm.md`
- LKL plus the engine wins on kernel latency and on compute.
- The Wasm kernel (Unkernel) wins on portability, isolation and having a process model.
- Both are GPL-2.0 combined-work questions. Static linking makes LKL the stronger case.

## 7. Not done (explicit)
- n=30 battery for TCG system, and UML to n=30. Commands: `research/r003/scripts/battery.sh` and `benchmarks/scripts/r002_bench.py --target uml|tcg`.
- LKL RSS re-measurement with the VmHWM fix.
- Root cause of the Darwin `lkl-validate` segfault. See the lldb step in `.github/workflows/r003-research.yml`.
- Any measurement on the reference Intel Mac. Steps:
  1. Build the guests on Linux (`make -C research/r003/guests`) or take the CI `r003-guests` artifact.
  2. Run `cargo build --release` in `research/r003/engine`.
  3. Run `engine_bench.py --executors native,dbt --runs 30`.
  4. Link `lkl-validate` against the Darwin `liblkl.a` once the segfault is fixed.
