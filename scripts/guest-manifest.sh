#!/usr/bin/env bash
# Record the sha256 of the two guest artifacts the app embeds. Run on the Linux builder after `make build` +
# `scripts/initramfs-gfx.sh`; the macOS assembler refuses to run if the artifacts do not match this file.
set -euo pipefail
ART="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/artifacts"
cd "$ART"
for f in bzImage-min initramfs-gfx.cpio.zst; do [ -f "$f" ] || { echo "missing artifacts/$f" >&2; exit 1; }; done
shasum -a 256 bzImage-min initramfs-gfx.cpio.zst > GUEST.sha256 2>/dev/null || sha256sum bzImage-min initramfs-gfx.cpio.zst > GUEST.sha256
cat GUEST.sha256
