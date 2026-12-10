# gfx benchmark summary — m004-drag-resolution

Meta: `{"stamp": "20261210T011423Z", "accel": "tcg", "runs_per_config": 1, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "6a70fe49124dcb42d26e4ff0658297da37c609bc3bc26e4f07a58a7eec395b5b", "initramfs-gfx.cpio.zst": "38c6e0e09ced7f05b7e99b36a3d5e94d421cb3130336fb903fab1bb101a9911f"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1168246, "initramfs-gfx.cpio.zst": 2397665}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [1.2265625, 1.564453125, 1.72265625]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| res-1920x1080 | 1/1 | 2.561 [2.561–2.561] | 2.16 [2.16–2.16] | 3.24 [3.24–3.24] | 2.88 [2.88–2.88] | 1.836e+05 [1.836e+05–1.836e+05] | 1.455e+04 [1.455e+04–1.455e+04] | 460 [460–460] | 1.936e+05 [1.936e+05–1.936e+05] | 1 [1–1] |
| res-640x480 | 1/1 | 1.759 [1.759–1.759] | 1.45 [1.45–1.45] | 13.59 [13.59–13.59] | 11.74 [11.74–11.74] | 2.094e+05 [2.094e+05–2.094e+05] | 5696 [5696–5696] | 484 [484–484] | 1.613e+05 [1.613e+05–1.613e+05] | 1 [1–1] |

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
