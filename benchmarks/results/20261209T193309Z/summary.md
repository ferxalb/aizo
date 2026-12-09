# AiZO benchmark summary (20261209T193309Z)

- accelerator: **tcg** (SOFTWARE EMULATION - not comparable to HVF/KVM)
- host: Intel(R) Xeon(R) Processor @ 2.30GHz | 4 logical CPUs | 16087 MiB | Linux-6.18.44-fc-v1422-x86_64-with-glibc2.39
- QEMU: 8.2.2 | runs per configuration: 30 (>=30: publishable)

## Artifacts

| file | bytes | MiB |
|---|---:|---:|
| bzImage-baseline | 12366848 | 11.79 |
| bzImage-debug | 4416512 | 4.21 |
| bzImage-min | 4125696 | 3.93 |
| bzImage-min-gzip | 4580352 | 4.37 |
| bzImage-min-xz | 3425280 | 3.27 |
| initramfs-kselftest.cpio.zst | 1471525 | 1.40 |
| initramfs-min.cpio.gz | 1375460 | 1.31 |
| initramfs-min.cpio.xz | 1031872 | 0.98 |
| initramfs-min.cpio.zst | 1097851 | 1.05 |

## Boot and footprint (each cell: median / p95 / stdev)

| config | n | ready ms (host wall) | guest uptime at ready ms | shutdown ms | guest used MiB | host RSS MiB (after) | host peak RSS MiB | idle host CPU % of total |
|---|---:|---|---|---|---|---|---|---|
| baseline-busybox-128 | 30 | 3203.5 / 3349.7 / 75.7 | 2400.0 / 2505.5 / 53.7 | 2052.5 / 2064.9 / 6.1 | 24.8 / 24.8 / 0.0 | 207.3 / 209.3 / 1.0 | 209.0 / 211.0 / 1.0 | 0.1 / 0.2 / 0.0 |
| min-busybox-128 | 30 | 2293.5 / 2401.0 / 72.7 | 1960.0 / 2071.0 / 72.1 | 2050.8 / 2065.0 / 6.8 | 18.1 / 18.1 / 0.0 | 138.1 / 138.5 / 1.0 | 138.1 / 138.5 / 1.0 | 0.1 / 0.1 / 0.0 |
| min-aizoinit-128 | 30 | 2100.4 / 2253.9 / 70.5 | 1770.0 / 1907.5 / 60.6 | 36.9 / 45.9 / 6.0 | 18.1 / 18.1 / 0.0 | 129.5 / 129.8 / 0.7 | 129.5 / 129.8 / 0.7 | 0.1 / 0.1 / 0.0 |
| min-aizoinit-256 | 30 | 2074.2 / 2159.5 / 48.9 | 1770.0 / 1860.0 / 46.6 | 33.7 / 44.1 / 6.0 | 18.6 / 18.7 / 0.0 | 133.6 / 133.8 / 0.6 | 133.6 / 133.8 / 0.6 | 0.1 / 0.1 / 0.0 |
| min-aizoinit-512 | 30 | 2118.4 / 2183.4 / 46.6 | 1815.0 / 1870.0 / 40.1 | 34.0 / 48.6 / 7.3 | 21.5 / 21.5 / 0.0 | 137.6 / 137.8 / 0.4 | 137.6 / 137.8 / 0.4 | 0.1 / 0.1 / 0.0 |
| min-aizoinit-1024 | 30 | 2147.4 / 2269.2 / 66.5 | 1835.0 / 1905.5 / 52.4 | 36.0 / 47.1 / 6.5 | 24.2 / 24.2 / 0.1 | 143.6 / 143.7 / 0.1 | 143.6 / 143.7 / 0.1 | 0.1 / 0.1 / 0.0 |
| opt-kernel-gzip-128 | 30 | 2106.1 / 2179.9 / 58.0 | 1795.0 / 1866.5 / 57.3 | 33.4 / 47.4 / 7.0 | 18.1 / 18.1 / 0.0 | 129.9 / 130.1 / 0.6 | 129.9 / 130.1 / 0.6 | 0.1 / 0.1 / 0.0 |
| opt-kernel-xz-128 | 30 | 2790.4 / 2889.2 / 64.0 | 1805.0 / 1931.0 / 59.7 | 41.3 / 52.6 / 6.7 | 18.1 / 18.1 / 0.0 | 128.7 / 129.2 / 0.9 | 128.7 / 129.2 / 0.9 | 0.1 / 0.1 / 0.0 |
| opt-initramfs-gz-128 | 30 | 2085.7 / 2204.0 / 61.3 | 1740.0 / 1860.0 / 57.3 | 33.9 / 49.3 / 6.9 | 18.4 / 18.4 / 0.0 | 129.7 / 130.0 / 0.9 | 129.7 / 130.0 / 0.9 | 0.1 / 0.1 / 0.0 |
| opt-initramfs-xz-128 | 30 | 2310.2 / 2452.0 / 81.0 | 2009.0 / 2121.0 / 68.6 | 36.2 / 50.2 / 7.2 | 20.7 / 20.9 / 0.2 | 183.6 / 184.7 / 0.9 | 183.6 / 184.7 / 0.9 | 0.1 / 0.1 / 0.1 |
| opt-cmdline-verbose-128 | 30 | 2139.4 / 2257.9 / 75.1 | 1805.0 / 1910.0 / 62.3 | 32.4 / 47.0 / 6.9 | 18.1 / 18.1 / 0.0 | 129.5 / 129.8 / 0.9 | 129.5 / 129.8 / 0.9 | 0.1 / 0.1 / 0.0 |

## AiZO Space lifecycle (guest, microseconds; median / p95 / stdev)

- create: 158928.5 / 205592.0 / 28303.7 us (n=30, failures=0)
- destroy: 21899.5 / 32915.7 / 7810.1 us

Guest memory = MemTotal-MemAvailable inside the guest; host RSS = QEMU process. These overlap and must not be added.

> TCG results measure QEMU software emulation and are NOT comparable to HVF/KVM results.
