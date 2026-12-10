# gfx benchmark summary — m003-resolution

Meta: `{"stamp": "20261210T010958Z", "accel": "tcg", "runs_per_config": 1, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "c8e165a01af5e4ac016a600dc9814aabfe2f79a0e2a85acd42d0368692af06fa", "initramfs-gfx.cpio.zst": "9040536b8c56654cbfe9b5bda132c13b6c2c853839ce641973d1c19da86bc692"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1161584, "initramfs-gfx.cpio.zst": 2391003}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [0.669921875, 1.29248046875, 1.69091796875]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| res-1920x1080 | 1/1 | 2.663 [2.663–2.663] | 2.32 [2.32–2.32] | 3.12 [3.12–3.12] | 2.49 [2.49–2.49] | 1.778e+05 [1.778e+05–1.778e+05] | 2.038e+04 [2.038e+04–2.038e+04] | 464 [464–464] | 1.998e+05 [1.998e+05–1.998e+05] | 1 [1–1] |
| res-640x480 | 1/1 | 1.755 [1.755–1.755] | 1.39 [1.39–1.39] | 12.71 [12.71–12.71] | 12.05 [12.05–12.05] | 2.084e+05 [2.084e+05–2.084e+05] | 6468 [6468–6468] | 464 [464–464] | 1.613e+05 [1.613e+05–1.613e+05] | 1 [1–1] |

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
