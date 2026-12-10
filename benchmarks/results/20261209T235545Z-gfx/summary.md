# gfx benchmark summary — 20261209T235545Z-gfx

Meta: `{"stamp": "20261209T235545Z", "accel": "tcg", "runs_per_config": 5, "preliminary": true, "host": "Linux-6.18.65-x86_64-with-glibc2.39", "cpu_count": 2, "qemu": "QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)", "idle_s": 8, "phase_s": 6, "artifacts": {"artifacts/bzImage-min": "a00fe228b686a823d3934d1f0e3343067ef4c98ee92bb9328bdf5e9dd978bf57", "artifacts/initramfs-gfx.cpio.zst": "1ea3d99d04d3ed138bd83bb0d6e2762f644d13c09ea91810bce14f312d13e2a3"}, "sizes": {"artifacts/bzImage-min": 4125696, "artifacts/initramfs-min.cpio.zst": 1270124, "artifacts/initramfs-gfx-overlay.cpio.zst": 1162510, "artifacts/initramfs-gfx.cpio.zst": 2432634}, "loadavg_start": [2.0361328125, 3.04833984375, 1.98291015625]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5/5 | 6.783 [6.691–6.987] | 5.78 [5.65–5.93] | 7.97 [7.47–8.73] | 4.1 [3.94–4.71] | 2.069e+05 [2.069e+05–2.069e+05] | 7080 [7056–7084] | 396 [396–460] | 1.62e+05 [1.618e+05–1.621e+05] | 1 [1–1] |
| blur-on-1024x768 | 5/5 | 6.787 [6.486–7.297] | 5.87 [5.72–5.99] | 8.34 [7.99–8.85] | 3.72 [3.47–4.57] | 2.069e+05 [2.069e+05–2.069e+05] | 7208 [7172–7248] | 464 [400–464] | 1.62e+05 [1.618e+05–1.62e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5 | 76.71 [75.42–78] | 74.6 [72.99–76.04] | 26 [26–26] | 1.742e+05 [1.701e+05–1.783e+05] | 2.466e+05 [2.355e+05–2.552e+05] | 1.896e+05 [1.76e+05–1.949e+05] | 2.653e+05 [2.359e+05–3.103e+05] | 32 [32–32] |
| blur-on-1024x768 | 5 | 76.11 [75.29–84.94] | 76.01 [72.76–82.11] | 26 [25–26] | 1.788e+05 [1.698e+05–1.928e+05] | 2.567e+05 [2.425e+05–2.871e+05] | 1.921e+05 [1.847e+05–2.124e+05] | 2.881e+05 [2.643e+05–2.942e+05] | 32 [31–32] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5 | 100.5 [99.66–101.2] | 98.35 [97.34–99.08] | 33 [31–33] | 1.832e+05 [1.808e+05–1.871e+05] | 2.897e+05 [2.827e+05–3.18e+05] | 2.442e+05 [2.126e+05–2.469e+05] | 4.609e+05 [3.568e+05–6.123e+05] | 65 [63–65] |
| blur-on-1024x768 | 5 | 100.5 [99.33–101.3] | 98.34 [97.68–98.49] | 32 [31–34] | 1.838e+05 [1.775e+05–1.882e+05] | 2.899e+05 [2.725e+05–3.041e+05] | 2.502e+05 [2.244e+05–2.578e+05] | 4.11e+05 [3.92e+05–5.766e+05] | 64 [63–65] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5 | 101.3 [101.1–101.8] | 100 [100–100] | 10 [10–11] | 7.622e+05 [6.801e+05–7.948e+05] | 9.152e+05 [8.336e+05–1.017e+06] | 1.541e+06 [1.337e+06–1.582e+06] | 1.819e+06 [1.696e+06–1.918e+06] | 75 [74–75] |
| blur-on-1024x768 | 5 | 101.7 [101.5–102.5] | 100 [100–100] | 11 [10–11] | 7.031e+05 [6.886e+05–7.858e+05] | 8.722e+05 [8.531e+05–9.407e+05] | 1.482e+06 [1.406e+06–1.602e+06] | 1.753e+06 [1.643e+06–1.985e+06] | 74 [73–76] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5 | 104.4 [102.1–104.9] | 100 [100–100] | 9 [9–10] | 8.589e+05 [8.088e+05–9.243e+05] | 1.074e+06 [9.565e+05–1.158e+06] | 1.88e+06 [1.719e+06–2.038e+06] | 2.11e+06 [1.948e+06–2.222e+06] | 84 [83–84] |
| blur-on-1024x768 | 5 | 104.7 [103.5–105.2] | 100 [100–100] | 9 [9–9] | 8.613e+05 [8.263e+05–8.764e+05] | 1.039e+06 [9.717e+05–1.145e+06] | 1.884e+06 [1.816e+06–1.988e+06] | 2.05e+06 [1.943e+06–2.222e+06] | 83 [82–85] |
