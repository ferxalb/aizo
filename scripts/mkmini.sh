#!/usr/bin/env bash
# DEV helper: tiny initramfs (Rust binaries only, no BusyBox) for fast boot iteration.
. "$(dirname "$0")/common.sh"
R=$ROOT/runtime/target/x86_64-unknown-linux-musl/release
cat > "$BUILD/mini.list" <<L
dir /dev 0755 0 0
nod /dev/console 0600 0 0 c 5 1
nod /dev/null 0666 0 0 c 1 3
dir /proc 0755 0 0
dir /sys 0755 0 0
dir /tmp 1777 0 0
dir /run 0755 0 0
dir /persist 0755 0 0
dir /sbin 0755 0 0
file /sbin/aizo-init $R/aizo-init 0755 0 0
file /sbin/aizo-guest-agent $R/aizo-guest-agent 0755 0 0
L
"$BUILD/kernel-min/usr/gen_init_cpio" "$BUILD/mini.list" > "$BUILD/mini.cpio"
zstd -19 -q -f "$BUILD/mini.cpio" -o "$ART/initramfs-min.cpio.zst"
