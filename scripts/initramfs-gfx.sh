#!/usr/bin/env bash
# Graphics rootfs profile = production initramfs (unchanged) + an overlay segment with the desktop binaries & fonts.
# The kernel unpacks concatenated cpio segments in order, so the production artifact is never modified (AGENTS.md #8/M002 §7).
# Output: artifacts/initramfs-gfx.cpio.zst   (also writes artifacts/initramfs-gfx-overlay.cpio.zst, the overlay alone)
. "$(dirname "$0")/common.sh"
R="$ROOT/runtime/target/x86_64-unknown-linux-musl/release"
[ -f "$ART/initramfs-min.cpio.zst" ] || { echo "run 'make initramfs' first" >&2; exit 1; }
for b in aizo-init aizo-shell aizo-pulse; do [ -x "$R/$b" ] || { echo "missing $R/$b: build musl binaries first" >&2; exit 1; }; done
S="$BUILD/gfx-overlay"; rm -rf "$S"; mkdir -p "$S/sbin" "$S/usr/share/fonts/aizo"
install -m 0755 "$R/aizo-init" "$R/aizo-shell" "$R/aizo-pulse" "$S/sbin/"
# Bundle minimal OpenMono + Inter font variants and required SIL OFL 1.1 notices.
install -m 0644 "$ROOT"/graphics/fonts/*.ttf "$ROOT"/graphics/fonts/*-OFL.txt "$S/usr/share/fonts/aizo/"
# Reproducibility: fixed mtimes + sorted names -> deterministic archive.
( cd "$S" && find . -mindepth 1 -exec touch -h -d @"${SOURCE_DATE_EPOCH:-1796531416}" {} + && find . -mindepth 1 | LC_ALL=C sort | cpio -o -H newc --owner 0:0 --reproducible --quiet ) | zstd -19 -q -f -o "$ART/initramfs-gfx-overlay.cpio.zst"
cat "$ART/initramfs-min.cpio.zst" "$ART/initramfs-gfx-overlay.cpio.zst" > "$ART/initramfs-gfx.cpio.zst"
ls -l "$ART"/initramfs-gfx*.zst
