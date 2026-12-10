#!/usr/bin/env bash
# Build the temporary BusyBox-static benchmark base used when the canonical Buildroot image is not rebuilt.
# Inputs: the distribution busybox-static binary, guest/rootfs-overlay, musl aizo-init + aizo-guest-agent, and the
# pinned kernel's gen_init_cpio for device nodes. Ownership root, fixed epoch, sorted names, zstd -19.
# Usage: build_temp_base.sh <output.cpio.zst>
set -euo pipefail
[[ $# == 1 ]] || { echo "usage: $0 <output.cpio.zst>" >&2; exit 2; }
repo="$(cd "$(dirname "$0")/../.." && pwd)"
out="$(realpath -m "$1")"
bb="$(command -v busybox)"
file "$bb" | grep -q "statically linked" || { echo "busybox must be statically linked: $bb" >&2; exit 1; }
gen="$repo/build/kernel-min/usr/gen_init_cpio"
. "$repo/versions.env"
skel="$repo/build/src/buildroot-$BUILDROOT_VERSION"
[[ -f "$skel/package/skeleton-init-sysv/skeleton/etc/fstab" ]] || { echo "missing pinned Buildroot source: make fetch" >&2; exit 1; }
bin="$repo/runtime/target/x86_64-unknown-linux-musl/release"
[[ -x "$gen" ]] || { echo "missing $gen: build the min kernel first" >&2; exit 1; }
for b in aizo-init aizo-guest-agent; do [[ -x "$bin/$b" ]] || { echo "missing $bin/$b" >&2; exit 1; }; done
stage="$(mktemp -d)"; trap 'rm -rf "$stage"' EXIT
list="$stage/list"
{
  echo "nod /dev/console 0600 0 0 c 5 1"
  echo "nod /dev/null 0666 0 0 c 1 3"
  ( cd "$repo/guest/rootfs-overlay" && find . -mindepth 1 -type d | LC_ALL=C sort ) | while read -r d; do
    echo "dir ${d#.} 0755 0 0"; done
  ( cd "$repo/guest/rootfs-overlay" && find . -type f ! -name .keep | LC_ALL=C sort ) | while read -r f; do
    echo "file ${f#.} $repo/guest/rootfs-overlay/${f#./} 0644 0 0"; done
  for d in /bin /sbin /usr /usr/bin /usr/sbin /etc/init.d; do echo "dir $d 0755 0 0"; done
  # Buildroot's sysv skeleton fstab and account files from the pinned source.
  echo "file /etc/fstab $skel/package/skeleton-init-sysv/skeleton/etc/fstab 0644 0 0"
  for f in passwd group shadow hosts; do
    [[ -f "$skel/system/skeleton/etc/$f" ]] && echo "file /etc/$f $skel/system/skeleton/etc/$f 0644 0 0"
  done
  echo "file /bin/busybox $bb 0755 0 0"
  # BusyBox's own install layout (bin/sh, sbin/init, usr/bin/...), as Buildroot installs it.
  for a in $("$bb" --list-full | LC_ALL=C sort); do
    [[ "$a" == bin/busybox ]] || echo "slink /$a /bin/busybox 0777 0 0"
  done
  echo "file /sbin/aizo-init $bin/aizo-init 0755 0 0"
  echo "file /sbin/aizo-guest-agent $bin/aizo-guest-agent 0755 0 0"
} | awk '!seen[$2]++' > "$list"
printf '#!/bin/sh\n' > "$stage/rc"; chmod 755 "$stage/rc"
echo "file /etc/init.d/rcS $stage/rc 0755 0 0" >> "$list"
echo "file /etc/init.d/rcK $stage/rc 0755 0 0" >> "$list"
"$gen" -t "${SOURCE_DATE_EPOCH:-1796531416}" "$list" | zstd -19 -q -f -o "$out"
echo "$out $(stat -c %s "$out") bytes sha256 $(sha256sum "$out" | cut -d' ' -f1) busybox=$("$bb" | head -1)"
