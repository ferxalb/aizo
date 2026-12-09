# AiZO benchmark summary (20261209T181133Z+20261209T184401Z)

- accelerator: **tcg** (SOFTWARE EMULATION - not comparable to HVF/KVM)
- host: Intel(R) Xeon(R) Processor @ 2.30GHz | 4 logical CPUs | 16087 MiB | Linux-6.18.44-fc-v1422-x86_64-with-glibc2.39
- QEMU: 8.2.2 | runs per configuration: 30 (>=30: publishable)

## Artifacts

| file | bytes | MiB |
|---|---:|---:|
| bzImage-baseline | 12366848 | 11.79 |
| bzImage-debug | 4416512 | 4.21 |
| bzImage-min | 4125696 | 3.93 |
| initramfs-kselftest.cpio.zst | 1471525 | 1.40 |
| initramfs-min.cpio.zst | 1098150 | 1.05 |
| bzImage-min-gzip | 4580352 | 4.37 |
| bzImage-min-xz | 3425280 | 3.27 |
| initramfs-min.cpio.gz | 1375500 | 1.31 |
| initramfs-min.cpio.xz | 1031356 | 0.98 |

## Boot and footprint (each cell: median / p95 / stdev)

| config | n | ready ms (host wall) | guest uptime at ready ms | shutdown ms | guest used MiB | host RSS MiB (after) | host peak RSS MiB | idle host CPU % of total |
|---|---:|---|---|---|---|---|---|---|
| baseline-busybox-128 | 30 | 3223.9 / 3320.6 / 53.8 | 2440.0 / 2520.0 / 55.1 | 2050.9 / 2069.9 / 8.5 | 24.8 / 24.8 / 0.0 | 207.2 / 209.2 / 1.0 | 209.1 / 210.9 / 1.0 | 0.1 / 0.1 / 0.0 |
| min-busybox-128 | 30 | 2278.9 / 2407.0 / 68.0 | 1970.0 / 2061.0 / 58.7 | 2050.6 / 2062.3 / 5.9 | 18.1 / 18.1 / 0.0 | 138.3 / 138.5 / 1.5 | 138.3 / 138.5 / 1.5 | 0.1 / 0.1 / 0.0 |
| min-aizoinit-128 | 30 | 2186.8 / 2288.9 / 67.6 | 1850.0 / 1955.5 / 68.4 | 42.4 / 48.2 / 6.6 | 18.1 / 18.1 / 0.0 | 129.5 / 129.8 / 0.9 | 129.5 / 129.8 / 0.9 | 0.1 / 0.1 / 0.0 |
| min-aizoinit-256 | 30 | 2170.3 / 2313.8 / 68.7 | 1835.0 / 1946.5 / 66.7 | 39.7 / 51.1 / 6.3 | 18.6 / 18.7 / 0.2 | 133.5 / 133.7 / 0.6 | 133.5 / 133.7 / 0.6 | 0.1 / 0.2 / 0.0 |
| min-aizoinit-512 | 30 | 2231.9 / 2374.4 / 71.4 | 1895.0 / 2031.0 / 72.4 | 43.7 / 53.3 / 8.1 | 21.5 / 21.5 / 0.0 | 137.6 / 137.8 / 0.5 | 137.6 / 137.8 / 0.5 | 0.1 / 0.1 / 0.0 |
| min-aizoinit-1024 | 30 | 2225.9 / 2360.9 / 69.1 | 1890.0 / 2016.0 / 58.8 | 40.8 / 50.9 / 7.3 | 24.2 / 24.2 / 0.0 | 143.6 / 143.8 / 0.1 | 143.6 / 143.8 / 0.1 | 0.1 / 0.2 / 0.0 |
| opt-kernel-gzip-128 | 30 | 2110.6 / 2234.7 / 67.2 | 1820.0 / 1922.0 / 55.2 | 34.6 / 46.9 / 6.3 | 18.1 / 18.1 / 0.0 | 129.9 / 130.1 / 0.6 | 129.9 / 130.1 / 0.6 | 0.1 / 0.1 / 0.0 |
| opt-kernel-xz-128 | 30 | 2797.3 / 2908.2 / 84.7 | 1820.0 / 1930.0 / 59.0 | 34.3 / 53.3 / 8.5 | 18.1 / 18.1 / 0.0 | 128.8 / 129.1 / 0.6 | 128.8 / 129.1 / 0.6 | 0.1 / 0.1 / 0.0 |
| opt-initramfs-gz-128 | 30 | 2146.6 / 2301.1 / 82.4 | 1820.0 / 1972.0 / 83.4 | 43.2 / 49.9 / 6.6 | 18.3 / 18.4 / 0.0 | 129.8 / 129.9 / 0.6 | 129.8 / 129.9 / 0.6 | 0.1 / 0.1 / 0.0 |
| opt-initramfs-xz-128 | 30 | 2405.1 / 2513.8 / 56.1 | 2080.0 / 2151.0 / 63.1 | 35.9 / 50.9 / 7.4 | 20.7 / 21.6 / 0.3 | 183.4 / 183.8 / 0.9 | 183.4 / 183.8 / 0.9 | 0.1 / 0.2 / 0.0 |
| opt-cmdline-verbose-128 | 30 | 2203.4 / 2361.3 / 73.9 | 1870.0 / 1977.5 / 60.9 | 43.3 / 52.8 / 8.0 | 18.1 / 18.1 / 0.0 | 129.6 / 129.8 / 0.7 | 129.6 / 129.8 / 0.7 | 0.1 / 0.1 / 0.0 |

## AiZO Space lifecycle (guest, microseconds; median / p95 / stdev)

- create: 156926.0 / 210377.1 / 32008.5 us (n=30, failures=0)
- destroy: 22826.0 / 27389.1 / 2995.0 us

Guest memory = MemTotal-MemAvailable inside the guest; host RSS = QEMU process. These overlap and must not be added.

> TCG results measure QEMU software emulation and are NOT comparable to HVF/KVM results.
