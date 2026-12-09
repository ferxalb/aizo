#!/usr/bin/env bash
# Compress Buildroot's rootfs.cpio into the boot initramfs (zstd -19; see ADR-0005 for the comparison).
. "$(dirname "$0")/common.sh"
[ -f "$BUILD/rootfs.cpio" ] || { echo "no rootfs.cpio: run 'make rootfs'" >&2; exit 1; }
zstd -19 -q -f "$BUILD/rootfs.cpio" -o "$ART/initramfs-min.cpio.zst"
echo "initramfs-min.cpio.zst: $(stat -c %s "$ART/initramfs-min.cpio.zst") bytes"
