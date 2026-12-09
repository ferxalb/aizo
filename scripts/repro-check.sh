#!/usr/bin/env bash
# Rebuild the min kernel from scratch in a second build dir and compare bzImage hashes (reproducibility check).
. "$(dirname "$0")/common.sh"
A="$ART/bzImage-min"; [ -f "$A" ] || { echo "run 'make kernel' first" >&2; exit 1; }
rm -rf "$BUILD/kernel-repro"
# kernel.sh derives its output dir from the profile name, so run with a renamed copy of the min profile.
SRC="$BUILD/src/linux-$KERNEL_VERSION"
export KBUILD_BUILD_TIMESTAMP="Sun Dec  6 04:30:16 UTC 2026" KBUILD_BUILD_USER=aizo KBUILD_BUILD_HOST=aizo-build KBUILD_BUILD_VERSION=1 SOURCE_DATE_EPOCH=1796531416
OUT="$BUILD/kernel-repro"; mkdir -p "$OUT"
cp "$BUILD/kernel-min/.config" "$OUT/.config"
make -C "$SRC" O="$OUT" ARCH=x86_64 olddefconfig >/dev/null
make -C "$SRC" O="$OUT" ARCH=x86_64 -j"$JOBS" bzImage >/dev/null 2>&1
a=$(sha256sum "$A" | cut -d' ' -f1); b=$(sha256sum "$OUT/arch/x86/boot/bzImage" | cut -d' ' -f1)
echo "artifact : $a"; echo "rebuilt  : $b"
[ "$a" = "$b" ] && echo "REPRODUCIBLE: identical bzImage" || { echo "NOT reproducible (different build path or inputs)"; exit 1; }
