# gfx benchmark summary — m004-packed-blur-off

Meta: `{"stamp": "20261210T010918Z", "accel": "tcg", "runs_per_config": 1, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "778724685b455f00301fc3fdc6e2e6b0eb214ae40334edc033a18f32fdfab79b", "initramfs-gfx.cpio.zst": "4052717cd2d2e15b0f40bb4858ba6daf495248f423c657becb53ec4b7b71cd89"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1166547, "initramfs-gfx.cpio.zst": 2395966}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [0.76220703125, 1.40673828125, 1.74462890625]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1/1 | 1.961 [1.961–1.961] | 1.52 [1.52–1.52] | 10.23 [10.23–10.23] | 9.16 [9.16–9.16] | 2.048e+05 [2.048e+05–2.048e+05] | 7888 [7888–7888] | 460 [460–460] | 1.67e+05 [1.67e+05–1.67e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1 | 9.4 [9.4–9.4] | 7.26 [7.26–7.26] | 26 [26–26] | 1.079e+04 [1.079e+04–1.079e+04] | 1.41e+04 [1.41e+04–1.41e+04] | 1.111e+04 [1.111e+04–1.111e+04] | 1.431e+04 [1.431e+04–1.431e+04] | 35 [35–35] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1 | 62.17 [62.17–62.17] | 60.03 [60.03–60.03] | 243 [243–243] | 7734 [7734–7734] | 1.176e+04 [1.176e+04–1.176e+04] | 1.186e+04 [1.186e+04–1.186e+04] | 2.409e+04 [2.409e+04–2.409e+04] | 278 [278–278] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1 | 101.1 [101.1–101.1] | 100 [100–100] | 352 [352–352] | 1.136e+04 [1.136e+04–1.136e+04] | 1.619e+04 [1.619e+04–1.619e+04] | 3.171e+04 [3.171e+04–3.171e+04] | 4.674e+04 [4.674e+04–4.674e+04] | 630 [630–630] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1 | 102 [102–102] | 100 [100–100] | 278 [278–278] | 1.616e+04 [1.616e+04–1.616e+04] | 2.61e+04 [2.61e+04–2.61e+04] | 3.702e+04 [3.702e+04–3.702e+04] | 4.9e+04 [4.9e+04–4.9e+04] | 908 [908–908] |
