#!/usr/bin/env bash
# Pair two already-built shells with exactly the same kernel, userspace and fonts.
set -euo pipefail
if [[ $# != 3 ]]; then
    echo "usage: $0 <M003-worktree> <base-initramfs.cpio.zst> <output-directory>" >&2
    exit 2
fi
repo="$(cd "$(dirname "$0")/../.." && pwd)"
baseline="$(realpath "$1")"
base="$(realpath "$2")"
out="$(realpath -m "$3")"
expected=7a9efcedc01a030f08eb7b03dbdfa206b026afd7
if [[ "$(git -C "$baseline" rev-parse HEAD)" != "$expected" ]]; then
    echo "M003 worktree must point to $expected" >&2
    exit 2
fi
target=runtime/target/x86_64-unknown-linux-musl/release
epoch=1796531416
umask 077
mkdir -p "$out"
stage="$(mktemp -d "$out/.stage.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
for version in m003 m004; do
    source_dir="$repo"
    if [[ "$version" = m003 ]]; then
        source_dir="$baseline"
    fi
    tree="$stage/$version"
    dst="$out/$version"
    mkdir -p "$tree"/{sbin,usr/share/fonts/aizo} "$dst"
    install -m 0755 "$repo/$target/"{aizo-init,aizo-pulse} "$tree/sbin/"
    install -m 0755 "$source_dir/$target/aizo-shell" "$tree/sbin/"
    install -m 0644 "$repo"/graphics/fonts/{*.ttf,*-OFL.txt} "$tree/usr/share/fonts/aizo/"
    (
        cd "$tree"
        find . -mindepth 1 -exec touch -h -d "@$epoch" {} +
        find . -mindepth 1 | LC_ALL=C sort | cpio -o -H newc --owner 0:0 --reproducible --quiet
    ) | zstd -19 -q -f -o "$dst/initramfs-gfx-overlay.cpio.zst"
    install -m 0644 "$repo/artifacts/bzImage-min" "$dst/"
    install -m 0644 "$base" "$dst/initramfs-min.cpio.zst"
    cat "$dst/initramfs-min.cpio.zst" "$dst/initramfs-gfx-overlay.cpio.zst" > "$dst/initramfs-gfx.cpio.zst"
done
