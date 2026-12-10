# M004.1 matched graphics benchmark evidence

**Host:** Intel Xeon @ 2.10 GHz cloud VM with 4 CPUs (no `/dev/kvm`), Linux 6.18.44 and QEMU 8.2.2. Every guest run used
**QEMU TCG** with one vCPU, 256 MiB of RAM, 1024×768, virtio-gpu page flips and networking off. KVM/HVF were not run.

## `matched-1024x768/`: interleaved M003 / M004 / M004.1, blur on and off

- `runs.jsonl` holds the raw per-run records written by `gfx_bench.one_run`. `meta.json` records the host, QEMU and
  the SHA-256 of every archive. `summary.md` is the output of `benchmarks/scripts/gfx_matched_report.py`. `serial/`
  holds every guest's serial log.
- The three variants share one kernel (`dcb4def0…`), one temporary BusyBox-static base (`2d83de7b…`), and the init,
  Pulse and font files. Only the shell binary differs (`build_gfx_variant.sh`). M003 is
  `7a9efcedc01a030f08eb7b03dbdfa206b026afd7`, M004 is `d61327890d10a868e88563187786e81e8f19802d`, and M004.1 is this
  branch.
- Every round runs variant × blur in a fixed rotation. Each configuration gets an idle pass (8 s, no input) and an
  active pass (window_move, terminal, file_browse, render_workload, 6 s each).
- **Run count: 8 complete rounds (8 idle and 8 active runs per configuration). PRELIMINARY.** The planned 30 rounds were
  stopped after round 7 so the session could finish. Round 8 has one extra M003 blur-on idle run, which is kept in the
  raw data. No run failed.
- This harness sends the corrected terminal command `yes aizo | head -n 600`. The M004 harness dropped the `|` key, a
  QEMU `send-key` qcode error that it ignored, so `yes` ran through the later phases. That affected M003 and M004 alike.
  These numbers therefore cannot be compared with `../m004-tcg-matched/`, which also used a different host and QEMU
  10.0.13. `AIZO_GFX_LEGACY_TERMINAL=1` reproduces the old input.

Headline medians, 8 rounds, TCG:

| render_workload | frame mean ms | frame p95 ms | input→present p95 ms | guest CPU % |
|---|---:|---:|---:|---:|
| M003 blur on | 18.50 | 26.77 | 27.65 | 54.1 |
| M004 blur on | 17.23 | 25.02 | 25.52 | 50.0 |
| **M004.1 blur on** | **10.83** | **16.81** | **17.21** | **36.5** |
| M003 blur off | 15.08 | 22.30 | 23.10 | 46.2 |
| M004 blur off | 13.87 | 18.83 | 19.30 | 42.4 |
| **M004.1 blur off** | **9.62** | **15.16** | **15.66** | **33.3** |

In every configuration and every idle run, the shell rendered zero frames and woke up once per 8-second window.
Per-workload tables, cache counters and paired per-round ratios are in `matched-1024x768/summary.md`.

## Related evidence

- [`../m004.1-replay-tcg/`](../m004.1-replay-tcg/): in-guest replay under system TCG (`guest_replay.py`). M004 (with
  replay instrumentation only) and M004.1 were each run 5 times per blur setting, with 3 render repetitions per run.
- [`../m004.1-profile/`](../m004.1-profile/): output of `m004_1_profile.sh`.
  - qemu-user TCG replays, 3 interleaved runs per build and blur setting, with per-frame compose and filter times.
  - callgrind instruction totals for one blur-on replay. The binaries are stripped, so per-function rows are
    unsymbolized.
  - The exact-color wallpaper probe, run natively and under qemu-user.
  - Material contrast for M004 and M004.1. The probe is deterministic, so no accelerator applies.
