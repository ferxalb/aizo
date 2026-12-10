#!/usr/bin/env bash
# R003: reproducible benchmark initramfs (replaces R002's untracked scratchpad initramfs-bench.cpio.gz).
# Contents: one static busybox + /init that drops to an interactive `READY> ` shell on the console.
# The same image boots on QEMU TCG (AiZO bzImage-min) and on UML, so both run identical guest userland.
# Usage: mk-bench-initramfs.sh OUT.cpio.gz [BUSYBOX]   Exit: 0 ok | 2 busybox missing/not static
set -euo pipefail
OUT=$1; BB=${2:-$(command -v busybox || true)}
[ -x "$BB" ] && file -L "$BB" | grep -q 'statically linked' || { echo "need a static busybox (apt install busybox-static)" >&2; exit 2; }
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
mkdir -p "$T"/{bin,sbin,proc,sys,dev,tmp,root,etc}
install -m755 "$BB" "$T/bin/busybox"
for a in $("$BB" --list); do [ "$a" = busybox ] || ln -s busybox "$T/bin/$a"; done
# ash prefers its built-in applets over /bin scripts, and the built-in `poweroff` signals PID 1 (a shell here), so
# the console shell gets a function instead. QEMU runs with -no-reboot (a reboot exits QEMU with status 0); UML
# exits on power-off.
cat > "$T/etc-profile" <<'S'
poweroff() { sync; if grep -q 'User Mode Linux' /proc/cpuinfo; then busybox poweroff -f; else busybox reboot -f; fi; }
S
mkdir -p "$T/etc"; mv "$T/etc-profile" "$T/etc/shrc"
cat > "$T/init" <<'S'
#!/bin/busybox sh
mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev 2>/dev/null; mount -t tmpfs tmp /tmp
export PATH=/bin PS1='READY> ' HOME=/root ENV=/etc/shrc
cd /root
exec sh </dev/console >/dev/console 2>&1
S
chmod 755 "$T/init"
ln -s ../init "$T/sbin/init"  # r002_bench.py boots TCG with rdinit=/sbin/init
# Deterministic archive: sorted names, fixed mtime, root ownership.
( cd "$T" && find . -mindepth 1 -exec touch -h -d @1796531416 {} + && find . -mindepth 1 | LC_ALL=C sort | cpio --quiet --reproducible -o -H newc -R 0:0 ) | gzip -n -9 > "$OUT"
sha256sum "$OUT"
