# gfx benchmark summary — 20261210T000623Z-gfx

Meta: `{"stamp": "20261210T000623Z", "accel": "tcg", "runs_per_config": 5, "preliminary": true, "host": "Linux-6.18.65-x86_64-with-glibc2.39", "cpu_count": 2, "qemu": "QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)", "idle_s": 8, "phase_s": 6, "artifacts": {"artifacts/bzImage-min": "a00fe228b686a823d3934d1f0e3343067ef4c98ee92bb9328bdf5e9dd978bf57", "artifacts/initramfs-gfx.cpio.zst": "aa680159adaff788eadcbd8fe9051135795d5ae7f6fbef01939a0862461a391c"}, "sizes": {"artifacts/bzImage-min": 4125696, "artifacts/initramfs-min.cpio.zst": 1270124, "artifacts/initramfs-gfx-overlay.cpio.zst": 1163103, "artifacts/initramfs-gfx.cpio.zst": 2433227}, "loadavg_start": [0.93310546875, 1.23046875, 1.51220703125]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5/5 | 6.883 [6.687–7.482] | 5.92 [5.83–6.19] | 7.97 [7.97–8.36] | 4.08 [3.83–4.45] | 2.03e+05 [2.03e+05–2.03e+05] | 1.016e+04 [1.012e+04–1.021e+04] | 456 [400–464] | 1.66e+05 [1.66e+05–1.662e+05] | 1 [1–1] |
| blur-on-1024x768 | 5/5 | 6.785 [6.686–7.297] | 5.93 [5.76–6.03] | 7.97 [7.72–8.59] | 3.98 [3.59–4.34] | 2.031e+05 [2.03e+05–2.031e+05] | 1.025e+04 [1.024e+04–1.033e+04] | 460 [396–460] | 1.66e+05 [1.659e+05–1.66e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5 | 17.66 [17.05–18.15] | 12.75 [12.42–13.21] | 27 [26–27] | 1.944e+04 [1.829e+04–2.039e+04] | 2.616e+04 [2.394e+04–3.909e+04] | 2.082e+04 [1.961e+04–2.116e+04] | 3.224e+04 [2.529e+04–3.948e+04] | 36 [35–36] |
| blur-on-1024x768 | 5 | 18.65 [18.01–19.75] | 14.08 [13.38–14.63] | 27 [27–27] | 2.239e+04 [2.201e+04–2.401e+04] | 2.93e+04 [2.661e+04–3.457e+04] | 2.396e+04 [2.351e+04–2.571e+04] | 3.85e+04 [2.995e+04–4.622e+04] | 36 [36–36] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5 | 68.5 [68.17–69.16] | 66.23 [65.73–66.78] | 79 [77–80] | 2.445e+04 [2.403e+04–2.487e+04] | 3.072e+04 [2.908e+04–3.242e+04] | 2.528e+04 [2.507e+04–2.701e+04] | 5.584e+04 [5.2e+04–6.391e+04] | 115 [113–115] |
| blur-on-1024x768 | 5 | 68.5 [67–69.33] | 66.45 [65.46–67.21] | 77 [74–79] | 2.527e+04 [2.422e+04–2.672e+04] | 3.351e+04 [2.979e+04–3.778e+04] | 2.663e+04 [2.56e+04–2.843e+04] | 6.052e+04 [5.412e+04–6.85e+04] | 113 [110–115] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5 | 102.3 [101.4–102.8] | 100 [100–100] | 93 [88–96] | 3.787e+04 [3.66e+04–4.012e+04] | 5.468e+04 [5.376e+04–5.932e+04] | 1.133e+05 [1.1e+05–1.192e+05] | 1.525e+05 [1.498e+05–1.636e+05] | 207 [201–211] |
| blur-on-1024x768 | 5 | 101.5 [99.85–102.1] | 100 [100–100] | 86 [84–90] | 4.201e+04 [4.045e+04–4.375e+04] | 7.678e+04 [7.662e+04–8.118e+04] | 1.232e+05 [1.187e+05–1.372e+05] | 1.701e+05 [1.585e+05–1.909e+05] | 199 [194–205] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 5 | 104.7 [102.9–105.8] | 100 [100–100] | 82 [79–89] | 5.227e+04 [4.784e+04–5.405e+04] | 6.683e+04 [5.566e+04–7.133e+04] | 1.533e+05 [1.393e+05–1.618e+05] | 1.883e+05 [1.623e+05–2.048e+05] | 288 [280–300] |
| blur-on-1024x768 | 5 | 104.1 [102.1–105.8] | 100 [100–100] | 70 [67–72] | 6.48e+04 [6.301e+04–6.758e+04] | 7.941e+04 [7.492e+04–9.193e+04] | 1.796e+05 [1.752e+05–1.925e+05] | 2.135e+05 [2.087e+05–2.34e+05] | 271 [263–277] |
