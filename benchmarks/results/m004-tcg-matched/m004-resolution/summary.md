# gfx benchmark summary — m004-resolution

Meta: `{"stamp": "20261210T011748Z", "accel": "tcg", "runs_per_config": 1, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "e0968daa824185c65178fb9419c3938775d3c463de830ae120de90a232328189", "initramfs-gfx.cpio.zst": "1fb552ff5b77543292ee863851bc2b96c07d0c38d0da223e3bc2180b4f661986"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1168956, "initramfs-gfx.cpio.zst": 2398375}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [0.580078125, 1.111328125, 1.51171875]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| res-1920x1080 | 1/1 | 2.578 [2.578–2.578] | 2.17 [2.17–2.17] | 6.11 [6.11–6.11] | 5.74 [5.74–5.74] | 1.844e+05 [1.844e+05–1.844e+05] | 1.454e+04 [1.454e+04–1.454e+04] | 392 [392–392] | 1.938e+05 [1.938e+05–1.938e+05] | 1 [1–1] |
| res-640x480 | 1/1 | 1.758 [1.758–1.758] | 1.41 [1.41–1.41] | 11.58 [11.58–11.58] | 11.06 [11.06–11.06] | 2.094e+05 [2.094e+05–2.094e+05] | 5648 [5648–5648] | 464 [464–464] | 1.615e+05 [1.615e+05–1.615e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
