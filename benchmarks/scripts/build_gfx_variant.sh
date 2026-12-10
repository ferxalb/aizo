#!/usr/bin/env bash
# Package one already-built aizo-shell with exactly the same kernel, base archive, init, Pulse and fonts as every
# other variant, so paired graphics benchmarks differ only in the shell binary.
# Usage: build_gfx_variant.sh <aizo-shell binary> <base-initramfs.cpio.zst> <output-directory>
set -euo pipefail
[[ $# == 3 ]] || { echo "usage: $0 <aizo-shell> <base-initramfs.cpio.zst> <output-directory>" >&2; exit 2; }
repo="$(cd "$(dirname "$0")/../.." && pwd)"
shell="$(realpath "$1")"; base="$(realpath "$2")"; dst="$(realpath -m "$3")"
target="$repo/runtime/target/x86_64-unknown-linux-musl/release"
epoch=1796531416
mkdir -p "$dst"
tree="$(mktemp -d)"; trap 'rm -rf "$tree"' EXIT
mkdir -p "$tree"/{sbin,usr/share/fonts/aizo}
install -m 0755 "$target/"{aizo-init,aizo-pulse} "$shell" "$tree/sbin/"
[[ "$(basename "$shell")" == aizo-shell ]] || mv "$tree/sbin/$(basename "$shell")" "$tree/sbin/aizo-shell"
install -m 0644 "$repo"/graphics/fonts/{*.ttf,*-OFL.txt} "$tree/usr/share/fonts/aizo/"
( cd "$tree" && find . -mindepth 1 -exec touch -h -d "@$epoch" {} + &&
  find . -mindepth 1 | LC_ALL=C sort | cpio -o -H newc --owner 0:0 --reproducible --quiet ) |
  zstd -19 -q -f -o "$dst/initramfs-gfx-overlay.cpio.zst"
install -m 0644 "$repo/artifacts/bzImage-min" "$dst/"
install -m 0644 "$base" "$dst/initramfs-min.cpio.zst"
cat "$dst/initramfs-min.cpio.zst" "$dst/initramfs-gfx-overlay.cpio.zst" > "$dst/initramfs-gfx.cpio.zst"
sha256sum "$dst"/*.zst "$dst/bzImage-min" "$shell"
