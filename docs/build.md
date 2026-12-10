# Building and running AiZO (Milestone 001)

## Host prerequisites

Debian/Ubuntu: `sudo apt-get install build-essential bison flex bc libelf-dev libssl-dev cpio zstd rsync file unzip
perl python3 curl gnupg qemu-system-x86 musl-tools libcap-dev` plus rustup (`curl https://sh.rustup.rs | sh`; uses
latest `stable` with Edition 2024 / MSRV 1.88 via `runtime/rust-toolchain.toml`; `make guest-rust` additionally requires
`rustup target add x86_64-unknown-linux-musl`).
macOS Intel: Homebrew `qemu` (must show `hvf` in `qemu-system-x86_64 -accel help`), `bison flex gnu-sed coreutils`;
the *kernel and Buildroot builds are Linux-hosted* — build them on Linux (or in a Linux VM/container) and copy
`artifacts/` to the Mac; the Rust CLI and QEMU run natively on macOS.
`make doctor` reports anything missing.

## Pipeline

| Command | What it really does |
| --- | --- |
| `make fetch` | downloads Linux + Buildroot into `build/dl`, verifies sha256 pins and kernel.org's PGP-signed sums, extracts to `build/src` |
| `make configure` | resolves kernel configs for `min`, `debug`, `baseline` (tinyconfig/defconfig + fragments) and audits dropped options |
| `make kernel` | builds `artifacts/bzImage-min` (`kernel-debug`, `kernel-baseline` build the other profiles) |
| `make guest-rust` / `make rust` | static musl guest binaries / host `aizo` CLI |
| `make rootfs` | Buildroot (BR2_EXTERNAL=`buildroot-external`) musl+BusyBox rootfs → `artifacts/initramfs-min.cpio.zst` |
| `make build` | all of the above + `artifacts/MANIFEST.sha256` (verified) |
| `make boot` | boots the guest with `PROFILE` (default `virtualization/profiles/tcg-min-128.toml`), waits for structured readiness, shuts down |
| `make test` | rust (fmt/clippy/test) + boot + isolation + negative + gfx + kernel (config audit + KUnit) |
| `scripts/kselftest.sh && python3 tests/kernel/test_kselftest.py` | upstream kselftests against the production kernel (slow under TCG) |
| `make benchmark && make report` | raw JSONL + `benchmarks/results/<stamp>/summary.md` |

Reproducibility: kernel builds export fixed `KBUILD_BUILD_{TIMESTAMP,USER,HOST,VERSION}` and `SOURCE_DATE_EPOCH`.
`make repro-check` (scripts/repro-check.sh) rebuilds the min kernel in a second directory and compares bzImage hashes.

## Hardware-accelerated profiles

Copy a profile and set `accel = "hvf"` (macOS Intel) or `"kvm"` (Linux), `allow_emulation = false`. Requesting an
accelerator the host cannot provide fails with exit code 3; it never falls back to TCG.
