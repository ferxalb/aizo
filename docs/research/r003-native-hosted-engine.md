# R003 — Native hosted Linux engine (LKL + same-ISA x86-64 execution)

**Verdict: REJECTED as AiZO's execution foundation** (ADR-0019). Real Linux kernel code runs without QEMU or HVF, and the engine runs real Linux programs at near-native compute speed. Two things are missing: a user-process boundary and an isolation boundary. Building both means rewriting a UML- or gVisor-class layer, which the brief excludes.

LKL stays open in one narrower role: an out-of-process tool on the host side for building and checking ext4 images.

**Host for every number below:** cloud Linux x86-64 VM, Intel Xeon @ 2.30 GHz, 4 vCPU, Linux 6.18.44. No hardware accelerator: LKL and the engine run as plain host processes, and TCG is QEMU 8.2.2 software emulation.
- **These are not reference-Intel-Mac results.** The Mac was unavailable.
- Run counts are stated per table. Fewer than 30 runs means preliminary (AGENTS.md #1).
- Raw data: `benchmarks/results/r003-cloud/raw/`. Labels: **[obs]** measured, **[src]** from source inspection, **[hyp]** not tested.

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

**LKL results:**
- **[obs] LKL on Linux, Rust host (`r003-lkl`):**
  - Steps verified: boot, ext4 mount, 4 MiB write + fsync, rename, readback, 300 small files, mount of /proc, unmount (waiting for superblock release), halt.
  - Every image passed `e2fsck -fn`. Data persisted to a second process, and a read-only mount refused writes.
  - Upstream boot tests: 35/35.
- **[obs] Two kernel profiles:**

  | | default | min (`CONFIG_NET=n`; no PCI, FAT, XFS, Btrfs) |
  |---|---|---|
  | kernel text | 7.49 MB | 2.97 MB (−60%) |
  | boot | 42–50 ms | 15 ms |
  | RSS after boot | 19 MiB | 13.6 MiB |
  | getpid | 35–50 µs | 15 µs |

  These are early lkl-validate runs (n = 1–3). The n=30 battery numbers will replace them.
- **[obs] The ext4 unmount trap:** LKL host tasks are kernel threads, so unmount returns before `ext4_put_super` runs. Halting at that point left the journal dirty. The fix is to wait for the superblock's sysfs node to disappear (about 15 ms).
- **[pending]** Darwin: CI job `macos-lkl` builds the pinned Darwin fork with LLVM 19, then links and runs `lkl-validate` on macOS 15 Intel (a CI VM). Its result is not yet in.

**UML and TCG, n=1 (preliminary), same bench initramfs:**

| | UML | TCG (bzImage-min) |
|---|---|---|
| boot | 232 ms | 1701 ms |
| fork+exec | 8.0 ms | 5.9 ms |
| memory | 16–19 MiB PSS | 143 MiB RSS |

UML runs only on a Linux host. It is a reference point, not a candidate.

## 3. The user-process boundary (detail: `r003-process-boundary.md`)
**[src]** LKL has none of the following:
- user address spaces (`switch_mm` is a no-op);
- user-mode exec (`start_thread` is empty);
- user signal delivery (the code comment says so explicitly);
- copy-on-write fork.

Every syscall also serialises on one LKL CPU lock. The engine would have to supply processes, signals, threads and futexes, TLS translation, executable file mappings, and isolation.

## 4. Same-ISA engine (`r003-dbt`, trusted code only, NOT an isolation boundary)
**How it works:**
- iced-x86 decodes guest blocks and re-encodes them.
- Direct branches are chained.
- Indirect branches go through an in-cache lookup table.
- XSAVE preserves guest FP state.
- `syscall` exits to a Rust kernel interface.
- The guest's original text stays non-executable.
- All unsafe code is in `sys.rs`.

**[obs] Correctness:**
- 16 conformance probes produce identical stdout and exit status to native on Linux.
- On macOS 15 Intel CI, the engine tests pass and the same Linux ELF gives identical output on every probe except one. That probe is `cpuid_vendor`, and the mismatch was a CI design error: the baseline had been recorded on an AMD runner. The re-run with a native baseline built on the Mac is pending.
- Every bench result matches native in every run.

**[obs] Performance, n=25 of a 30-run battery (preliminary until complete).** Median ms; ratio = median / native median:

| kernel | native | engine | engine/native | QEMU user TCG/native |
|---|---|---|---|---|
| arith | 222.9 | 220.8 | 0.99× | 1.90× |
| mem_stream | 75.2 | 79.1 | 1.05× | 3.15× |
| mem_chase | 505.7 | 552.4 | 1.09× (noisy: stdev ≈200 for all executors) | 1.32× |
| branch | 739.8 | 786.2 | 1.06× | 1.38× |
| calls (fib 32) | 4.3 | 14.7 | 3.39× | 6.83× |
| indirect | 105.3 | 840.2 | 7.98× | 9.83× |
| simd_sse | 10.8 | 10.9 | 1.01× | 78× |
| simd_avx2 | 10.7 | 10.8 | 1.01× | 975× |

**[obs] One optimisation, one variable:** a flag-free indirect lookup (`lea` + `jrcxz` in place of `pushfq`/`cmp`/`popfq`). n=10 before and after:

| | before | after |
|---|---|---|
| calls | 36.1 ms | 14.7 ms |
| indirect | 1720 ms | 844 ms |

Everything else was unchanged. Raw data: `dbt-v0-before.jsonl`, `dbt-v1-after.jsonl`.

## 5. Real Linux application execution: demonstrated, narrow
**[obs]** `lkl-run` runs a static x86-64 Linux ELF (`lklapp.elf`) on the engine. LKL's ext4 serves its file syscalls through `abi::LklKernel`:
- the guest makes 44 syscalls into LKL;
- guest pointers are bounds-checked, and guest fds go through a private fd table;
- fds 0–2 stay on the host console.

`uname` reports LKL's `6.18.0+`. The 1 MiB file the guest wrote has the same FNV hash when debugfs reads it straight from the image. fsck is clean, and a second run passes.
- Whole run, boot to halt: 59 ms.
- Guest portion: 7.7 ms.

What this does not cover: dynamic linking, TLS (FS-relative accesses are refused), fork/exec, signals, threads.

## 6. Native LKL vs AOT Wasm kernel: `r003-lkl-vs-wasm.md`
- LKL plus the engine wins on kernel latency and on compute.
- The Wasm kernel (Unkernel) wins on portability, isolation and having a process model.
- Both are GPL-2.0 combined-work questions. Static linking makes LKL the stronger case.

## 7. Pending (reproducible; nothing here is claimed)
- **Battery completion:** `research/r003/scripts/battery.sh` with n=30 for the engine, LKL default and min, UML and TCG. Results go to `benchmarks/results/r003-cloud/raw/`.
- **CI run 48569425544:** the macOS engine conformance re-run and the Darwin LKL build.
- **Reference Intel Mac:** run `make -C research/r003/guests` (from a Linux job artifact, or with a cross gcc). Then `cargo build --release` in `research/r003/engine`, then `battery.sh` minus UML/TCG, using `engine_bench.py --executors native,dbt`.
