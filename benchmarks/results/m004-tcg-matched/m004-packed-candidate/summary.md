# gfx benchmark summary — m004-packed-candidate

Meta: `{"stamp": "20261210T010758Z", "accel": "tcg", "runs_per_config": 2, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "778724685b455f00301fc3fdc6e2e6b0eb214ae40334edc033a18f32fdfab79b", "initramfs-gfx.cpio.zst": "4052717cd2d2e15b0f40bb4858ba6daf495248f423c657becb53ec4b7b71cd89"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1166547, "initramfs-gfx.cpio.zst": 2395966}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [0.68408203125, 1.59521484375, 1.83154296875]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2/2 | 2.116 [2.062–2.171] | 1.705 [1.64–1.77] | 9.6 [9.6–9.6] | 9.21 [8.66–9.76] | 2.034e+05 [2.02e+05–2.047e+05] | 8084 [8072–8096] | 462 [460–464] | 1.68e+05 [1.67e+05–1.69e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 9.07 [8.9–9.24] | 7.535 [7.38–7.69] | 26 [26–26] | 1.399e+04 [1.384e+04–1.414e+04] | 1.768e+04 [1.723e+04–1.812e+04] | 1.426e+04 [1.409e+04–1.444e+04] | 1.799e+04 [1.745e+04–1.853e+04] | 35 [35–35] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 61.74 [61.66–61.83] | 59.57 [59.44–59.7] | 258 [255–261] | 7322 [7317–7328] | 1.018e+04 [9872–1.049e+04] | 1.068e+04 [1.059e+04–1.077e+04] | 2.053e+04 [1.703e+04–2.403e+04] | 293 [290–296] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 101.7 [101.7–101.8] | 100 [100–100] | 349.5 [347–352] | 1.135e+04 [1.104e+04–1.165e+04] | 1.591e+04 [1.499e+04–1.682e+04] | 3.453e+04 [3.41e+04–3.496e+04] | 5.756e+04 [5.418e+04–6.093e+04] | 642.5 [642–643] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 101.8 [101.8–101.8] | 100 [100–100] | 189.5 [187–192] | 2.665e+04 [2.636e+04–2.694e+04] | 3.906e+04 [3.902e+04–3.91e+04] | 5.258e+04 [5.119e+04–5.397e+04] | 7.077e+04 [6.981e+04–7.174e+04] | 832 [829–835] |
