# gfx benchmark summary — m004-packed-resolution

Meta: `{"stamp": "20261210T011018Z", "accel": "tcg", "runs_per_config": 1, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "778724685b455f00301fc3fdc6e2e6b0eb214ae40334edc033a18f32fdfab79b", "initramfs-gfx.cpio.zst": "4052717cd2d2e15b0f40bb4858ba6daf495248f423c657becb53ec4b7b71cd89"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1166547, "initramfs-gfx.cpio.zst": 2395966}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [0.47900390625, 1.2080078125, 1.65380859375]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| res-1920x1080 | 1/1 | 2.557 [2.557–2.557] | 2.19 [2.19–2.19] | 2.74 [2.74–2.74] | 1.63 [1.63–1.63] | 1.836e+05 [1.836e+05–1.836e+05] | 1.45e+04 [1.45e+04–1.45e+04] | 400 [400–400] | 1.936e+05 [1.936e+05–1.936e+05] | 1 [1–1] |
| res-640x480 | 1/1 | 1.86 [1.86–1.86] | 1.43 [1.43–1.43] | 10.85 [10.85–10.85] | 10.8 [10.8–10.8] | 2.081e+05 [2.081e+05–2.081e+05] | 5640 [5640–5640] | 464 [464–464] | 1.614e+05 [1.614e+05–1.614e+05] | 1 [1–1] |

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
