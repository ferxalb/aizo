#!/usr/bin/env bash
# Build a curated set of upstream kselftests (static) and pack them as an extra initramfs segment.
# Targets relevant to AiZO: seccomp, cgroup v2, landlock, clone3, mount_setattr, namespaces (see ADR-0010).
. "$(dirname "$0")/common.sh"
SRC="$BUILD/src/linux-$KERNEL_VERSION"; KOUT="$BUILD/kernel-min"; H="$BUILD/khdr"; O="$BUILD/kselftest${KSFT_TAG:-}"
TESTS="seccomp/seccomp_bpf cgroup/test_core cgroup/test_pids cgroup/test_kill cgroup/test_freezer cgroup/test_memcontrol cgroup/test_cpu landlock/base_test landlock/fs_test clone3/clone3 mount_setattr/mount_setattr_test"
make -C "$SRC" O="$KOUT" ARCH=x86_64 headers_install INSTALL_HDR_PATH="$H" -j"$JOBS" >/dev/null
rm -rf "$O"; mkdir -p "$O/root/ksft"
for t in $TESTS; do
  d="${t%/*}"; n="${t#*/}"
  # Build inside a private copy of the selftests tree so the pinned source stays pristine.
  [ -d "$O/src" ] || { mkdir -p "$O/src"; cp -r "$SRC/tools" "$O/src/tools"; mkdir -p "$O/src/include"; cp -r "$SRC/include/uapi" "$O/src/include/" 2>/dev/null || true
    # Optional diagnostic selftest patches (stderr-only instrumentation; assertions unchanged). KSFT_DIAG=0 disables.
    if [ "${KSFT_DIAG:-1}" = 1 ]; then for p in "$ROOT"/kernel/patches/selftests/*.patch; do [ -e "$p" ] && patch -s -d "$O/src" -p1 <"$p"; done; fi; }
  if make -C "$O/src/tools/testing/selftests/$d" CC="gcc" LDFLAGS="-static" KHDR_INCLUDES="-isystem $H/include" -k all >>"$O/build-$d.log" 2>&1 \
     ; [ -x "$O/src/tools/testing/selftests/$d/$n" ]; then
    cp "$O/src/tools/testing/selftests/$d/$n" "$O/root/ksft/$d.$n"; echo "built   $t"
    # Static helper programs some tests exec by relative name from the cwd (landlock: ./true, wait-pipe, ...).
    for hlp in true wait-pipe wait-pipe-sandbox sandbox-and-launch; do
      [ "$d" = landlock ] && [ -x "$O/src/tools/testing/selftests/$d/$hlp" ] && cp "$O/src/tools/testing/selftests/$d/$hlp" "$O/root/ksft/$hlp"
    done; true
  else echo "UNAVAILABLE (build failed: see $O/build-$d.log) $t"; fi
done
cat > "$O/root/ksft/run.sh" <<'RUN'
#!/bin/sh
mount -t proc proc /proc; mount -t sysfs sysfs /sys; mount -t devtmpfs devtmpfs /dev 2>/dev/null
mount -t tmpfs tmpfs /tmp; mount -t cgroup2 none /sys/fs/cgroup 2>/dev/null
echo +cpu +memory +pids > /sys/fs/cgroup/cgroup.subtree_control 2>/dev/null
cd /ksft
ONLY=$(sed -n 's/.*ksft\.only=\([^ ]*\).*/\1/p' /proc/cmdline | tr ',' ' ')
LIST=$(ls /ksft | grep -v run.sh)
[ -n "$ONLY" ] && LIST="$ONLY"
for t in $LIST; do
  echo "KSFT-BEGIN $t"; "/ksft/$t"; echo "KSFT-END $t rc=$?"
done
echo KSFT-DONE
poweroff -f
RUN
chmod +x "$O/root/ksft/run.sh"
( cd "$O/root" && find . | sort | cpio -o -H newc --owner 0:0 --quiet ) | zstd -19 -q -f -o "$ART/initramfs-kselftest${KSFT_TAG:-}.cpio.zst"
echo "kselftest segment: $(stat -c %s "$ART/initramfs-kselftest${KSFT_TAG:-}.cpio.zst") bytes"
