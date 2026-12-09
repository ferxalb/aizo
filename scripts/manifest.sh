#!/usr/bin/env bash
# Write artifacts/MANIFEST.sha256 and verify it (artifact availability + hashes).
. "$(dirname "$0")/common.sh"
cd "$ART"
files=$(ls bzImage-* initramfs-*.cpio.zst 2>/dev/null) || { echo "no artifacts" >&2; exit 1; }
sha256sum $files > MANIFEST.sha256
sha256sum -c --quiet MANIFEST.sha256 && cat MANIFEST.sha256
