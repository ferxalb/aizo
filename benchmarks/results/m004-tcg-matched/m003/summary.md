# gfx benchmark summary — m003

Meta: `{"stamp": "20261210T010153Z", "accel": "tcg", "runs_per_config": 3, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "c8e165a01af5e4ac016a600dc9814aabfe2f79a0e2a85acd42d0368692af06fa", "initramfs-gfx.cpio.zst": "9040536b8c56654cbfe9b5bda132c13b6c2c853839ce641973d1c19da86bc692"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1161584, "initramfs-gfx.cpio.zst": 2391003}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [2.82861328125, 3.85009765625, 2.4111328125]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 3/3 | 1.956 [1.955–1.96] | 1.63 [1.57–1.64] | 9.6 [9.49–11.45] | 9.57 [8.42–9.64] | 2.009e+05 [2.009e+05–2.01e+05] | 1.028e+04 [1.024e+04–1.032e+04] | 396 [396–460] | 1.696e+05 [1.672e+05–1.712e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 7.37 [5.84–8.9] | 5.245 [4.36–6.13] | 26.5 [26–27] | 7542 [7092–7993] | 1.016e+04 [8821–1.15e+04] | 8016 [7684–8348] | 1.11e+04 [9904–1.23e+04] | 35.5 [35–36] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 60.91 [60.5–61.33] | 58.71 [58.48–58.94] | 237.5 [228–247] | 8222 [7806–8638] | 1.207e+04 [1.116e+04–1.298e+04] | 9562 [9053–1.007e+04] | 2.233e+04 [2.17e+04–2.297e+04] | 273 [263–283] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 101.8 [101.7–101.9] | 100 [100–100] | 347.5 [347–348] | 1.12e+04 [1.111e+04–1.128e+04] | 1.602e+04 [1.527e+04–1.676e+04] | 3.169e+04 [3.147e+04–3.19e+04] | 4.967e+04 [4.931e+04–5.004e+04] | 620.5 [611–630] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 2 | 102.1 [102–102.2] | 100 [100–100] | 308.5 [297–320] | 1.379e+04 [1.334e+04–1.423e+04] | 2.007e+04 [2.001e+04–2.013e+04] | 3.281e+04 [3.144e+04–3.418e+04] | 4.401e+04 [4.104e+04–4.699e+04] | 929 [927–931] |
