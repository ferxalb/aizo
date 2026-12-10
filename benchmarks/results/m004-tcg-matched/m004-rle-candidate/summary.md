# gfx benchmark summary — m004-rle-candidate

Meta: `{"stamp": "20261210T010428Z", "accel": "tcg", "runs_per_config": 3, "preliminary": true, "host": "Linux-6.18.64-x86_64-with-glibc2.41", "cpu_count": 3, "qemu": "QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1)", "idle_s": 8, "phase_s": 6, "artifacts": {"bzImage-min": "1d7b0ec70512f496a5f7f526bc19cbced48565d175aeb2974d8b804534a82b38", "initramfs-min.cpio.zst": "c99136e52cb088a0585918594b290923557dd72585df8e68d1f9a11a64bd60e5", "initramfs-gfx-overlay.cpio.zst": "2a0a074ecb613034e39189673579c625d8136a5025896781831a782eae8e9634", "initramfs-gfx.cpio.zst": "ed8cad5cfcdabb231e6da3d662a53e2587eb0e22b42b17485abf1e8ac56095da"}, "sizes": {"bzImage-min": 4236288, "initramfs-min.cpio.zst": 1229419, "initramfs-gfx-overlay.cpio.zst": 1165787, "initramfs-gfx.cpio.zst": 2395206}, "cpu_quota": "200000 100000", "guest_vcpus": 1, "loadavg_start": [0.880859375, 2.56103515625, 2.138671875]}`

All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.

## Idle (static desktop, no input)

| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |
|---|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 3/3 | 1.973 [1.955–2.062] | 1.61 [1.57–1.69] | 10.48 [9.59–14.07] | 9.47 [8.65–11.2] | 2.052e+05 [2.036e+05–2.053e+05] | 7512 [7488–7528] | 460 [400–460] | 1.695e+05 [1.67e+05–1.713e+05] | 1 [1–1] |

## Active phase: window_move

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 3 | 9.24 [9.07–10.65] | 7.59 [7.09–7.88] | 26 [26–26] | 1.228e+04 [1.22e+04–1.317e+04] | 1.9e+04 [1.67e+04–2.496e+04] | 1.263e+04 [1.257e+04–1.35e+04] | 2.037e+04 [1.72e+04–2.596e+04] | 35 [35–35] |

## Active phase: terminal

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 3 | 63.33 [62–64.99] | 61.37 [60.56–62.07] | 144 [141–145] | 1.781e+04 [1.762e+04–1.822e+04] | 2.281e+04 [2.214e+04–2.312e+04] | 1.636e+04 [1.542e+04–1.74e+04] | 4.184e+04 [4.035e+04–4.334e+04] | 179 [176–180] |

## Active phase: file_browse

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 3 | 101.3 [101–101.5] | 100 [100–100] | 200 [194–204] | 2.398e+04 [2.353e+04–2.436e+04] | 3.044e+04 [2.968e+04–3.093e+04] | 5.186e+04 [5.063e+04–5.287e+04] | 6.954e+04 [6.757e+04–7.009e+04] | 380 [370–383] |

## Active phase: render_workload

| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |
|---|---|---|---|---|---|---|---|---|---|
| blur-on-1024x768 | 3 | 101.8 [101.7–102.1] | 100 [100–100] | 171 [168–177] | 2.983e+04 [2.918e+04–3.016e+04] | 3.484e+04 [3.469e+04–3.546e+04] | 5.364e+04 [5.202e+04–6.012e+04] | 7.46e+04 [6.606e+04–7.75e+04] | 551 [538–560] |
