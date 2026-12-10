# gfx benchmark summary — m004-drag-candidate

Meta: `{"stamp": "20261210T011303Z", "accel": "tcg", "runs_per_config": 2, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "6a70fe49124dcb42d26e4ff0658297da37c609bc3bc26e4f07a58a7eec395b5b", "initramfs-gfx.cpio.zst": "38c6e0e09ced7f05b7e99b36a3d5e94d421cb3130336fb903fab1bb101a9911f"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1168246, "initramfs-gfx.cpio.zst": 2397665}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [2.74462890625, 1.8681640625, 1.830078125]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2/2 | 2.276 [1.965–2.587] | 1.91 [1.63–2.19] | 11.02 [10.71–11.32] | 9.385 [9.06–9.71] | 2.028e+05 [2.01e+05–2.046e+05] | 8090 [8064–8116] | 400 [400–400] | 1.693e+05 [1.672e+05–1.715e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 8.41 [7.78–9.04] | 6.06 [5.81–6.31] | 26 [26–26] | 9295 [9181–9409] | 1.425e+04 [1.226e+04–1.624e+04] | 9678 [9472–9885] | 1.503e+04 [1.267e+04–1.74e+04] | 35 [35–35] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 61.09 [61–61.17] | 58.9 [58.78–59.02] | 265.5 [260–271] | 6568 [6552–6583] | 9858 [9631–1.008e+04] | 8660 [8578–8741] | 2.147e+04 [2.095e+04–2.2e+04] | 300.5 [295–306] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 102 [102–102] | 100 [100–100] | 361 [346–376] | 1.075e+04 [1.032e+04–1.118e+04] | 1.523e+04 [1.441e+04–1.604e+04] | 3.386e+04 [3.271e+04–3.501e+04] | 7.776e+04 [7.346e+04–8.206e+04] | 661.5 [641–682] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 102.3 [102.1–102.5] | 100 [100–100] | 227.5 [221–234] | 2.046e+04 [1.964e+04–2.129e+04] | 3.318e+04 [3.152e+04–3.485e+04] | 4.374e+04 [4.297e+04–4.451e+04] | 6.427e+04 [6.201e+04–6.653e+04] | 889 [862–916] |
