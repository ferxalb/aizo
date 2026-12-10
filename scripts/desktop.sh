#!/usr/bin/env bash
# Launch the interactive AiZO graphical desktop (aizo-shell + aizo-pulse) in a native host window.
# Uses HVF + Cocoa on macOS and KVM on Linux by default; never falls back silently to TCG.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KERNEL="${KERNEL:-$ROOT/artifacts/bzImage-min}"
INITRD="${INITRD:-$ROOT/artifacts/initramfs-gfx.cpio.zst}"
XRES="${XRES:-1280}"
YRES="${YRES:-800}"
MEM="${MEM:-512}"
SMP="${SMP:-2}"
EXTRA_CMDLINE="${EXTRA_CMDLINE:-}"

OS="$(uname -s)"
if [ "$OS" = "Darwin" ]; then
    ACCEL="${ACCEL:-hvf}"
    DISPLAY_BACKEND="${DISPLAY_BACKEND:-cocoa}"
else
    ACCEL="${ACCEL:-kvm}"
    DISPLAY_BACKEND="${DISPLAY_BACKEND:-default}"
fi

case "$ACCEL" in
    hvf|kvm) CPU="host" ;;
    tcg)     CPU="qemu64" ;;
    *)       echo "unsupported ACCEL='$ACCEL' (expected hvf, kvm, or tcg)" >&2; exit 2 ;;
esac

command -v qemu-system-x86_64 >/dev/null 2>&1 || {
    echo "qemu-system-x86_64 not found in PATH" >&2
    exit 3
}
[ -f "$KERNEL" ] || { echo "missing kernel: $KERNEL" >&2; exit 2; }
[ -f "$INITRD" ] || { echo "missing gfx initramfs: $INITRD" >&2; exit 2; }

CMDLINE="console=ttyS0 panic=-1 loglevel=4 rdinit=/sbin/aizo-init aizo.services=/sbin/aizo-pulse,/sbin/aizo-shell"
if [ -n "$EXTRA_CMDLINE" ]; then
    CMDLINE="$CMDLINE $EXTRA_CMDLINE"
fi

echo "Launching AiZO desktop: accel=$ACCEL cpu=$CPU smp=$SMP mem=${MEM}M res=${XRES}x${YRES} display=$DISPLAY_BACKEND"
exec qemu-system-x86_64 \
    -name aizo-desktop \
    -nodefaults \
    -no-user-config \
    -no-reboot \
    -display "$DISPLAY_BACKEND" \
    -machine "pc,accel=$ACCEL" \
    -cpu "$CPU" \
    -smp "$SMP" \
    -m "${MEM}M" \
    -kernel "$KERNEL" \
    -initrd "$INITRD" \
    -append "$CMDLINE" \
    -nic none \
    -serial stdio \
    -device "virtio-gpu-pci,xres=${XRES},yres=${YRES}" \
    -device virtio-keyboard-pci \
    -device virtio-tablet-pci
