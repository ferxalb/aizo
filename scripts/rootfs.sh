#!/usr/bin/env bash
# Build the minimal userspace with Buildroot (BR2_EXTERNAL=buildroot-external).
. "$(dirname "$0")/common.sh"
BR="$BUILD/src/buildroot-$BUILDROOT_VERSION"; OUT="$BUILD/br-out"
export BR2_DL_DIR="$DL/br" BR2_JLEVEL="$JOBS"
export AIZO_GUEST_BIN="$ROOT/runtime/target/x86_64-unknown-linux-musl/release"
# Buildroot refuses to run with PATH containing spaces/relative entries; keep it clean.
mkdir -p "$OUT"
make -C "$BR" O="$OUT" BR2_EXTERNAL="$ROOT/buildroot-external" aizo_x86_64_defconfig >/dev/null
if [ "${1:-}" = toolchain ]; then make -C "$BR" O="$OUT" toolchain; exit; fi
[ -x "$AIZO_GUEST_BIN/aizo-init" ] || { echo "run 'make guest-rust' first" >&2; exit 1; }
make -C "$BR" O="$OUT"
cp "$OUT/images/rootfs.cpio" "$BUILD/rootfs.cpio"
echo "rootfs.cpio: $(stat -c %s "$BUILD/rootfs.cpio") bytes"
