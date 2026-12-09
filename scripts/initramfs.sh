#!/usr/bin/env bash
# Compress Buildroot's rootfs.cpio into the boot initramfs (zstd -19; see ADR-0005 for the comparison).
. "$(dirname "$0")/common.sh"
[ -f "$BUILD/rootfs.cpio" ] || { echo "no rootfs.cpio: run 'make rootfs'" >&2; exit 1; }
zstd -19 -q -f "$BUILD/rootfs.cpio" -o "$ART/initramfs-min.cpio.zst"
echo "initramfs-min.cpio.zst: $(stat -c %s "$ART/initramfs-min.cpio.zst") bytes"

# Compression experiment artifacts (not used by default; see ADR-0005): gzip -9 and xz -9e variants.
if [ "${AIZO_INITRAMFS_VARIANTS:-0}" = 1 ]; then
  gzip -9 -c "$BUILD/rootfs.cpio" > "$ART/initramfs-min.cpio.gz"
  xz -9e --check=crc32 -c "$BUILD/rootfs.cpio" > "$ART/initramfs-min.cpio.xz"
  ls -l "$ART"/initramfs-min.cpio.*
fi
