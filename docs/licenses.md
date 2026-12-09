# Third-party licenses (Milestone 001)

AiZO's own code is GPL-2.0-only (repository `LICENSE`).

| Component | Version | License | Notes |
|---|---|---|---|
| Linux kernel | 6.18.67 | GPL-2.0 WITH Linux-syscall-note | Redistributed as `bzImage`; **corresponding source = the pinned upstream tarball + `kernel/configs/*` + (empty) `kernel/patches/`**. Any redistribution of a built image must ship or offer that source (GPL §3). |
| BusyBox | 1.37.0 | GPL-2.0 (+ bzip2-1.0.4) | in initramfs; source offer required for redistribution |
| musl libc | 1.2.6 | MIT | in initramfs |
| Linux UAPI headers (toolchain) | 6.18.33 | GPL-2.0 WITH Linux-syscall-note | build-time only |
| GCC 14.3.0 / binutils (cross toolchain) | — | GPL-3.0 (+GCC runtime exception) | build-time only; musl-linked output is not GPL-encumbered by the runtime exception |
| Rust std + crates | see `docs/licenses/rust-crates.csv` | MIT/Apache-2.0 (+ Unicode-3.0 data) | statically linked into `aizo-init` / `aizo-guest-agent` / `aizo` |

Full machine-generated inventories: `docs/licenses/buildroot-target-manifest.csv`, `buildroot-host-manifest.csv`
(from `make legal-info`; the license texts and source archives are regenerated into `build/br-out/legal-info/`, not committed).
Not yet done: SPDX SBOM, per-file license scan of the repo, audit of Rust crates' transitive notices for a binary distribution.
