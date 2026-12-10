# gfx benchmark summary — m003-blur-off

Meta: `{"stamp": "20261210T010628Z", "accel": "tcg", "runs_per_config": 1, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "c8e165a01af5e4ac016a600dc9814aabfe2f79a0e2a85acd42d0368692af06fa", "initramfs-gfx.cpio.zst": "9040536b8c56654cbfe9b5bda132c13b6c2c853839ce641973d1c19da86bc692"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1161584, "initramfs-gfx.cpio.zst": 2391003}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [0.71630859375, 1.94140625, 1.95947265625]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1/1 | 2.167 [2.167–2.167] | 1.67 [1.67–1.67] | 14.79 [14.79–14.79] | 11.52 [11.52–11.52] | 2.009e+05 [2.009e+05–2.009e+05] | 1.014e+04 [1.014e+04–1.014e+04] | 400 [400–400] | 1.669e+05 [1.669e+05–1.669e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1 | 9.38 [9.38–9.38] | 6.61 [6.61–6.61] | 26 [26–26] | 7552 [7552–7552] | 1.101e+04 [1.101e+04–1.101e+04] | 8016 [8016–8016] | 1.168e+04 [1.168e+04–1.168e+04] | 35 [35–35] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1 | 63.66 [63.66–63.66] | 60.3 [60.3–60.3] | 206 [206–206] | 9267 [9267–9267] | 1.42e+04 [1.42e+04–1.42e+04] | 1.203e+04 [1.203e+04–1.203e+04] | 2.528e+04 [2.528e+04–2.528e+04] | 241 [241–241] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1 | 102.1 [102.1–102.1] | 100 [100–100] | 336 [336–336] | 1.13e+04 [1.13e+04–1.13e+04] | 1.633e+04 [1.633e+04–1.633e+04] | 3.097e+04 [3.097e+04–3.097e+04] | 5.179e+04 [5.179e+04–5.179e+04] | 577 [577–577] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-off-1024x768 | 1 | 102.7 [102.7–102.7] | 100 [100–100] | 327 [327–327] | 1.259e+04 [1.259e+04–1.259e+04] | 1.783e+04 [1.783e+04–1.783e+04] | 3.092e+04 [3.092e+04–3.092e+04] | 4.036e+04 [4.036e+04–4.036e+04] | 904 [904–904] |
