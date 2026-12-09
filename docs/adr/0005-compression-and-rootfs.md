# ADR-0005 Rootfs and compression choices (evidence: benchmarks/results/SUMMARY.md, TCG, n=30 each)
**Rootfs:** Buildroot 2026.02.3, musl 1.2.6, BusyBox 1.37.0, `BR2_x86_x86_64` (no AVX2), `-Os`, cpio initramfs only,
no kernel/bootloader built by Buildroot (AiZO builds its kernel itself). Toolchain headers are 6.18.x (must not be newer than
the oldest kernel the image runs on; the first build wrongly used 6.19.14 and was redone).
**Compression experiments** (one variable at a time against `min-aizoinit-128`; medians of host-wall time to structured ready):

| variable | size | ready ms | verdict |
|---|---:|---:|---|
| kernel zstd (default) | 4,125,696 B | 2100 | **kept** |
| kernel gzip | 4,580,352 B (+11%) | 2106 | no measurable speed gain in the final run (an earlier run showed −77 ms; drift between runs ≈ 4%) |
| kernel xz | 3,425,280 B (−17%) | 2790 (+690) | rejected: decompression time is paid before guest uptime starts |
| initramfs zstd -19 (default) | 1,097,851 B | 2100 | **kept** |
| initramfs gzip -9 | 1,375,460 B (+25%) | 2086 | within noise (σ≈60 ms) |
| initramfs xz -9e | 1,031,872 B (−6%) | 2310 (+210) | rejected: +210 ms, and **+54 MiB host RSS** (xz decoder dictionary touches guest RAM) |
| cmdline `quiet` → `loglevel=7` | — | 2139 (+39) | borderline (≈2 standard errors); `quiet` stays the benchmark default |

These are **TCG** numbers: decompression runs on emulated CPU, so rankings may change under HVF/KVM. No default was changed
on this evidence; zstd remains because it is never the worst on size or time. Re-evaluate on HVF before any change.
