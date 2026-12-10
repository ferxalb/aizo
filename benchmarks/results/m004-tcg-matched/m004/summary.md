# gfx benchmark summary — m004

Meta: `{"stamp": "20261210T011628Z", "accel": "tcg", "runs_per_config": 2, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "e0968daa824185c65178fb9419c3938775d3c463de830ae120de90a232328189", "initramfs-gfx.cpio.zst": "1fb552ff5b77543292ee863851bc2b96c07d0c38d0da223e3bc2180b4f661986"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1168956, "initramfs-gfx.cpio.zst": 2398375}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [0.7158203125, 1.30126953125, 1.6064453125]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2/2 | 2.063 [1.956–2.171] | 1.675 [1.57–1.78] | 10.21 [9.34–11.07] | 9.62 [9.28–9.96] | 2.034e+05 [2.02e+05–2.047e+05] | 8126 [8108–8144] | 430 [396–464] | 1.671e+05 [1.67e+05–1.672e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 6.89 [6.49–7.29] | 4.92 [4.83–5.01] | 26 [26–26] | 7418 [7218–7618] | 9622 [8965–1.028e+04] | 7719 [7521–7917] | 9862 [9202–1.052e+04] | 35 [35–35] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 61.42 [61.17–61.67] | 59.08 [58.81–59.34] | 286 [279–293] | 5842 [5783–5902] | 9240 [9148–9332] | 9141 [8350–9932] | 2.074e+04 [1.986e+04–2.163e+04] | 321 [314–328] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 101.7 [101.4–101.9] | 100 [100–100] | 383 [368–398] | 9814 [9645–9982] | 1.481e+04 [1.451e+04–1.512e+04] | 3.014e+04 [2.986e+04–3.042e+04] | 4.538e+04 [4.495e+04–4.58e+04] | 704 [696–712] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 102.2 [102.1–102.4] | 100 [100–100] | 289.5 [286–293] | 1.535e+04 [1.493e+04–1.577e+04] | 2.689e+04 [2.685e+04–2.694e+04] | 3.624e+04 [3.541e+04–3.706e+04] | 4.773e+04 [4.557e+04–4.988e+04] | 993.5 [982–1005] |
