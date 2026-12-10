# R003 — The user-process execution boundary (what LKL does *not* provide)

Source: lkl/linux at `642b93a` (pins.env), read directly; UML from mainline 6.18.67. Statements marked **[src]** are from
source inspection, **[obs]** were observed in this repository's experiments, **[hyp]** are hypotheses not yet tested.

## 1. What LKL is
LKL is Linux built as `ARCH=lkl`, a library. Host threads enter the kernel through `lkl_syscall(nr, long[6])`.
- **[src]** On a thread's first call, `lkl_syscall` creates a *host task* with `kernel_thread(host_task_stub, …, CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_THREAD|CLONE_SIGHAND)`.
  - The task is a kernel thread: PF_KTHREAD.
  - Every call takes the single LKL CPU (`lkl_cpu_get`) and then switches to that task (`arch/lkl/kernel/syscalls.c`).
- **[obs]** One consequence: `mntput` from a host task defers `cleanup_mnt`, so umount returns before `ext4_put_super` runs. lkl-validate and lkl-run wait for `/sysfs/fs/ext4/<dev>` to disappear before halting. Without that wait, the journal was left `needs_recovery`.
- **[obs]** Even a trivial syscall (getpid) is slow, measured in lkl-validate: about 15 µs in the min profile and 35–50 µs in the default profile. Native Linux takes about 0.1 µs.
  - **[hyp]** The cost is the CPU-lock handoff plus a host-task switch on every call. This has not been profiled.

## 2. The boundary, item by item

| Concern | LKL (default, CONFIG_MMU=n) | Who must provide it in an LKL-based engine | R003 status |
|---|---|---|---|
| ELF loading | **[src]** No user mode to `execve` into. `start_thread` is empty; `task_pt_regs()` is NULL | Host-side loader | **[obs]** `r003-elf`: static ET_EXEC only. No PT_INTERP, ET_DYN or PT_TLS |
| Address spaces | **[src]** "We don't have strict user/kernel spaces" (TASK_SIZE = -1). Even with CONFIG_MMU=y, `switch_mm` is a no-op: "doesn't support multiple user-mode address spaces" | Host: one host process per guest process, or software fault isolation (SFI) in the translator | One address space, guest mapped at its linked address (≥ 4 GiB) |
| Memory protection | Kernel `mprotect` / `mmap(PROT_EXEC)` do not reach host page tables | Host mmap/mprotect, plus translator invalidation for executable mappings | **[obs]** Anonymous mmap/brk only; never executable; original text kept non-executable (W^X) |
| Syscall dispatch | **[src]** asm-generic numbers through `lkl_syscall` | Engine: x86-64 → asm-generic map, pointer validation, fd table | **[obs]** `abi::LklKernel`: file-system subset; 44 calls of `lklapp.elf` served by LKL ext4 |
| Task switching / threads | Each host thread is an LKL host task. All of them serialise on one LKL CPU | Host threads per guest thread, futex, `clone` with user stacks, a per-thread translator context | Not implemented: single-threaded guests only |
| fork / exec | No user copy-on-write mm. `fork` of a host task clones a kernel thread | Host `fork` (Linux/Darwin) of the engine process, with LKL state outside it (IPC), or an emulated mm | Not implemented |
| Signals | **[src]** "LKL doesn't support thread signal handling in user-space" (`syscalls.c`: SIGCHLD ignored) | The engine: queue signals, deliver at block boundaries, build `rt_sigframe`, `rt_sigreturn`, map host faults (SIGSEGV/SIGFPE) to guest signals | `rt_sig*` answered 0 (stub) |
| TLS (`fs:`) | n/a | Translator must rewrite FS-relative accesses. Darwin user code cannot set the FS base | **[obs]** FS/GS-prefixed instructions are refused (test `os_boundary_and_tls_instructions_are_refused`). This blocks glibc/musl binaries (stack protector reads `fs:0x28`) |
| Isolation | None: LKL, the engine and the guest share one host process | SFI or hardware (process + OS sandbox) | **None. Trusted code only.** |

UML differs. **[src/obs]** Guest processes are real host processes, controlled with ptrace (and a seccomp mode in newer kernels). UML provides every row above, but only on a **Linux host**: it cannot run on Darwin.
- In the cloud run it booted in 232 ms (n=1), but fork+exec cost ~8 ms, slower than TCG's 5.9 ms.
- UML is a measurement reference, not a candidate.

## 3. Size of the gap
Running unmodified dynamically linked, multi-process Linux software (shell pipelines, coreutils, Xorg) on LKL means building, outside Linux:
- a process model (mm, fork, exec, wait);
- signals;
- threads and futex;
- TLS translation;
- file-backed executable mappings with translation invalidation;
- an isolation boundary.

That is the core of a gVisor-Sentry-class or UML-class layer. Linux already contains it, but LKL deliberately leaves it out. R003 demonstrates the narrow end: a static, single-threaded, trusted program doing real file I/O. The rest is engineering of a size this brief excludes ("do not rewrite Linux").
