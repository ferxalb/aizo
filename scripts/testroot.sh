#!/usr/bin/env bash
# Build the TEST-ONLY root filesystems (never shipped; production rootfs is unchanged, AGENTS.md #8):
#   artifacts/testroot-initramfs.cpio.zst  - same diagnostics + kselftests on an initramfs (ramfs/tmpfs rootfs)
#   artifacts/testroot-ext4.img            - same content on an ext4 virtio-blk root (needs e2fsprogs on the host; no root, no loop mount)
# Contents come from host packages (busybox-static, e2fsprogs, strace, glibc libs) + the static kselftests of scripts/kselftest.sh.
. "$(dirname "$0")/common.sh"
TAG="${KSFT_TAG:-}"; K="$BUILD/kselftest$TAG/root/ksft"; S="$BUILD/testroot$TAG"
[ -d "$K" ] || { echo "run scripts/kselftest.sh first" >&2; exit 1; }
rm -rf "$S"; mkdir -p "$S"/{bin,sbin,usr/bin,usr/sbin,lib,lib64,dev,proc,sys,tmp,ksft,etc,mnt,media,root,var/tmp}
cp "$(command -v busybox)" "$S/bin/busybox"; for a in $(busybox --list); do [ "$a" = busybox ] && continue; ln -sf busybox "$S/bin/$a"; done
copy_dyn() { # copy a dynamic binary + its libraries
  local b="$1" d="$2"; cp "$b" "$S/$d/"
  ldd "$b" | awk '/=>/ {print $3} /ld-linux/ {print $1}' | while read -r l; do [ -f "$l" ] && install -D "$l" "$S$l"; done
}
copy_dyn "$(command -v mke2fs)" sbin; ln -sf mke2fs "$S/sbin/mkfs.ext4"; ln -sf mke2fs "$S/sbin/mkfs.ext2"
copy_dyn "$(command -v strace)" usr/bin
cp -a "$K"/. "$S/ksft/"; gcc -O1 -static -o "$S/ksft/aizo.memcg_probe" "$ROOT/tests/kernel/testroot/memcg_probe.c"; cp "$ROOT/tests/kernel/testroot/run.sh" "$S/ksft/run.sh"; chmod +x "$S/ksft/run.sh"
# Some tests match their own process name (audit regex ".*_test"): also install every binary under its ORIGINAL name in /ksft/<dir>/.
for f in "$K"/*.*; do b="$(basename "$f")"; [ "$b" = run.sh ] && continue; mkdir -p "$S/ksft/${b%%.*}"; cp "$f" "$S/ksft/${b%%.*}/${b#*.}"; done
printf 'testroot (diagnostic, test-only)\n' > "$S/etc/os-release"
# test_memcg_sock resolves "localhost" via getaddrinfo(); that needs /etc/hosts (test-environment assumption, not a kernel feature)
[ "${KSFT_NO_HOSTS:-0}" = 1 ] || printf '127.0.0.1 localhost\n::1 localhost\n' > "$S/etc/hosts"
# initramfs variant
( cd "$S" && find . | sort | cpio -o -H newc --owner 0:0 --quiet ) | zstd -19 -q -f -o "$ART/testroot$TAG-initramfs.cpio.zst"
# ext4 variant: device nodes need root (mknod); devtmpfs is mounted by run.sh, console node is needed before that.
mknod -m 600 "$S/dev/console" c 5 1 2>/dev/null || echo "WARN: cannot mknod /dev/console (init will have no stdio before devtmpfs)" >&2
rm -f "$ART/testroot$TAG-ext4.img"; truncate -s 192M "$ART/testroot$TAG-ext4.img"
mke2fs -q -t ext4 -d "$S" -L aizo-test -E root_owner=0:0 "$ART/testroot$TAG-ext4.img"
ls -l "$ART"/testroot$TAG-*
