# R003 results — cloud Linux x86-64 VM (NOT the reference Intel Mac)

Generated from `raw/*.jsonl` by `research/r003/scripts/r003_report.py` and `benchmarks/scripts/r002_report.py`.

**Host:** Intel Xeon @ 2.30 GHz, 4 vCPU, Linux 6.18.44, a VM.

**Accelerator:** none.
- `native`, `elf-native`, `dbt` and LKL run as plain host processes.
- `tcg-user` is qemu-x86_64 8.2.2 software emulation.
- UML is a guest kernel running as a host process.

**Battery status.** The run was stopped on request, after UML run 13 of 30.

| Battery | Runs |
|---|---|
| engine | 30/30 |
| LKL default | 30/30 |
| LKL min | 30/30 |
| UML | 13 runs, 10 ok (**preliminary**, <30) |
| TCG system | not run in this battery (n=1 earlier: see the report) |

**Known invalid metric:** `max_rss_kib*` in lkl-*.jsonl. `ru_maxrss` survives execve and included the harness's pre-exec memory, so the values are constant. A VmHWM fix is committed but was not re-measured.

**UML failures:** 3/13 runs timed out in the pty harness. busybox's line editor sends a cursor-position query (`ESC[6n`) that the pipe never answers. These are harness failures, kept as recorded.

**Optimisation:** `dbt-v0-before.jsonl` and `dbt-v1-after.jsonl` are the one-variable before/after (n=10 each) for the flag-free indirect lookup.

### engine.jsonl: same-ISA engine vs native vs QEMU user TCG
host: Intel(R) Xeon(R) Processor @ 2.30GHz | 4 logical | Linux 6.18.44-fc-v1478 | VM=True | no hardware accelerator involved
records per executor: {'native': 240, 'elf-native': 240, 'dbt': 240, 'tcg-user': 240}; result mismatches: none; skipped: none

ms, median / p95 / stdev; ratio = median / native median

| kernel | native | elf-native | dbt | tcg-user | elf-native/native | dbt/native | tcg-user/native |
|---|---|---|---|---|---|---|---|
| arith | 222.5 / 243.8 / 11.4 | 221.9 / 235.4 / 7.6 | 220.8 / 251.2 / 13.4 | 425.9 / 480.1 / 26.7 | 1.00x | 0.99x | 1.91x |
| branch | 738.1 / 778.6 / 19.5 | 731.5 / 771.1 / 21.6 | 784.5 / 826.4 / 31.7 | 1019.1 / 1049.7 / 35.8 | 0.99x | 1.06x | 1.38x |
| calls | 4.3 / 4.5 / 0.2 | 4.2 / 4.5 / 0.2 | 14.7 / 15.2 / 1.1 | 29.4 / 48.1 / 7.1 | 0.98x | 3.40x | 6.79x |
| indirect | 105.1 / 110.8 / 4.3 | 109.8 / 134.5 / 10.5 | 840.1 / 885.7 / 23.5 | 1022.7 / 1221.4 / 136.2 | 1.04x | 7.99x | 9.73x |
| mem_chase | 524.1 / 901.5 / 193.4 | 528.4 / 951.4 / 224.1 | 544.1 / 896.2 / 195.8 | 665.4 / 891.1 / 174.8 | 1.01x | 1.04x | 1.27x |
| mem_stream | 75.6 / 93.7 / 11.1 | 71.6 / 96.8 / 13.7 | 79.0 / 101.2 / 13.7 | 237.0 / 329.8 / 45.1 | 0.95x | 1.04x | 3.13x |
| simd_avx2 | 10.7 / 11.0 / 0.3 | 10.7 / 11.3 / 0.3 | 10.8 / 11.7 / 0.8 | 10444.7 / 10633.5 / 141.1 | 1.00x | 1.01x | 973.66x |
| simd_sse | 10.8 / 11.6 / 0.7 | 10.8 / 11.0 / 1.4 | 10.9 / 11.3 / 1.6 | 842.5 / 887.7 / 27.1 | 1.00x | 1.01x | 78.13x |

### lkl-default.jsonl: LKL profile `default` (plain host process inside the cloud VM; no guest VM, no accelerator)
host: Intel(R) Xeon(R) Processor @ 2.30GHz | 4 logical | Linux 6.18.44-fc-v1478 | VM=True
provenance: {'lkl_validate_sha256': 'b5105895632ca93e45fbcddf14ffc5ad56ea5fc3cd76c0c97b883e8853207c76', 'lkl_run_sha256': 'b337d20ea34377117a9467350f96644ea05cf4094b0e63276db64248d87bd1e1', 'app_sha256': 'a406332c38321d1a66f6e94820de38d195b450dc7438636ae7e17e5f779b1b8a', 'liblkl_sha256': '13aa0fd551e8a031d2772e65d8a1f2af591c7230027bd2a646470ac798569fa1'}
- validate-write: ok 30/30, e2fsck -fn clean 30/30, process wall ms 881.5 / 1212.5 / 372.5
- validate-verify: ok 30/30, e2fsck -fn clean 30/30, process wall ms 637.5 / 1186.8 / 365.5
- lkl-run: ok 30/30, e2fsck -fn clean 30/30, process wall ms 80.5 / 90.1 / 4.6

| lkl-validate write metric | median / p95 / stdev |
|---|---|
| boot_ms | 44.297 / 56.167 / 5.430 |
| getpid_ns | 37991 / 55213 / 18611 |
| ext4_mount_ms | 1.538 / 2.402 / 0.544 |
| ext4_write_4MiB_fsync_ms | 4.507 / 7.448 / 1.688 |
| ext4_read_4MiB_cached_ms | 2.400 / 2.967 / 0.398 |
| ext4_300_small_files_ms | 15.327 / 18.746 / 1.297 |
| ext4_umount_syscall_ms | 0.029 / 0.045 / 0.008 |
| ext4_umount_complete_ms | 17.973 / 20.179 / 2.622 |
| halt_ms | 2.530 / 3.358 / 0.583 |

| lkl-run (lklapp.elf on the engine, file syscalls in LKL) | median / p95 / stdev |
|---|---|
| boot_ms | 44.234 / 56.401 / 5.010 |
| guest_ms | 8.785 / 9.883 / 0.621 |
| umount_ms | 19.905 / 20.954 / 1.598 |
| total_ms | 77.056 / 86.547 / 4.465 |
| syscalls_to_lkl | 44 / 44 / 0 |
| syscalls_host_side | 12 / 12 / 0 |

### lkl-min.jsonl: LKL profile `min` (plain host process inside the cloud VM; no guest VM, no accelerator)
host: Intel(R) Xeon(R) Processor @ 2.30GHz | 4 logical | Linux 6.18.44-fc-v1478 | VM=True
provenance: {'lkl_validate_sha256': '9eb59631e2b13d1f32ddb4e6723dbb6b21f9b7aa4a221847594956c0dce66513', 'lkl_run_sha256': '450b31bf2f8ad35acf4c2ea7cf90627bbf76a3f0d78b1129b92c9ac1e350795e', 'app_sha256': 'a406332c38321d1a66f6e94820de38d195b450dc7438636ae7e17e5f779b1b8a', 'liblkl_sha256': '286bf6ecf2d2f0e02d594e487b98d4ce06adc9e18149c53feb0483b58eba8863'}
- validate-write: ok 30/30, e2fsck -fn clean 30/30, process wall ms 973.7 / 1169.8 / 346.1
- validate-verify: ok 30/30, e2fsck -fn clean 30/30, process wall ms 1084.8 / 1167.1 / 279.8
- lkl-run: ok 30/30, e2fsck -fn clean 30/30, process wall ms 59.6 / 63.9 / 2.5

| lkl-validate write metric | median / p95 / stdev |
|---|---|
| boot_ms | 17.079 / 21.901 / 2.368 |
| getpid_ns | 44759 / 54046 / 17297 |
| ext4_mount_ms | 1.884 / 2.377 / 1.234 |
| ext4_write_4MiB_fsync_ms | 4.536 / 6.276 / 1.093 |
| ext4_read_4MiB_cached_ms | 2.337 / 3.046 / 0.460 |
| ext4_300_small_files_ms | 15.254 / 17.448 / 2.643 |
| ext4_umount_syscall_ms | 0.034 / 0.043 / 0.162 |
| ext4_umount_complete_ms | 17.270 / 19.926 / 2.382 |
| halt_ms | 1.994 / 2.353 / 0.308 |

| lkl-run (lklapp.elf on the engine, file syscalls in LKL) | median / p95 / stdev |
|---|---|
| boot_ms | 17.078 / 21.438 / 2.397 |
| guest_ms | 8.188 / 9.493 / 0.797 |
| umount_ms | 27.138 / 28.691 / 1.459 |
| total_ms | 56.719 / 61.149 / 2.324 |
| syscalls_to_lkl | 44 / 44 / 0 |
| syscalls_host_side | 12 / 12 / 0 |

### uml.jsonl  label=r003-uml  runs ok=10/13  accel=none (User Mode Linux: guest kernel is a host process; guest processes are host processes under ptrace/seccomp)  guest=x86_64
host: Intel(R) Xeon(R) Processor @ 2.30GHz | 4 logical | 16087 MiB | UML vmlinux 6.18.67 (uml-aizo-min.config)
provenance: {'initramfs_sha256': 'd9410ab9611410f1561659eae8811f44f620df239845e2218410ec69114c9666', 'uml_sha256': 'acb63bb69e53c9d86be9495b7226480a62af71016951d1f1ce9f2fb5d29d79bb'}
| metric | median / p95 / stdev |
|---|---|
| boot: spawn -> first prompt (ms) | 150 / 173 / 19 |
| first command round trip after prompt (ms) | 28.7 / 40.6 / 5.6 |
| RSS after boot (MiB) | 16 / 16 / 0 |
| RSS after workloads (MiB) | 18 / 19 / 0 |
| peak RSS over lifetime (MiB, wait4) | 20 / 20 / 0 |
| idle CPU, % of one core (8-10 s window) | 0.40 / 0.70 / 0.12 |
| idle CPU, % of whole host (all logical CPUs) | 0.100 / 0.175 / 0.031 |
| cmd RTT hot, median per run (ms) | 2.13 / 2.58 / 0.23 |
| cmd RTT after 150 ms idle, median per run (ms) | 29.85 / 29.86 / 0.02 |
| cmd RTT after 150 ms idle, p95 per run (ms) | 30.07 / 31.53 / 0.44 |
| 1-char echo after 150 ms idle, median per run (ms) | 0.54 / 0.65 / 0.05 |
| spawn fork+exec+wait of /bin/true (us/op, n=500) | 10535 / 11510 / 780 |
| spawn fork+exit+wait, no exec (us/op, n=1000) | 5760 / 6457 / 451 |
| gzip -c of 1.29 MB text (ms) | 75 / 95 / 8 |
| gunzip -c | md5sum (ms) | 47 / 55 / 6 |
| 300 small file create + cat + rm (ms) | 220 / 245 / 20 |
| shutdown: poweroff -> process exit (ms) | 72 / 80 / 5 |

integrity: gz bytes [('428472',)]; input md5 [('0e10426a1d5bddffcef02f1345787128',)]; roundtrip md5 [('0e10426a1d5bddffcef02f1345787128',)]
