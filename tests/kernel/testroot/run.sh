#!/bin/busybox sh
# AiZO diagnostic test PID 1 (test rootfs only; never part of the production image).
# Cmdline knobs: ksft.only=a,b  ksft.cwd=/ksft|/tmp  ksft.diag=1  ksft.strace=1
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
mount -t proc proc /proc; mount -t sysfs sysfs /sys; mount -t devtmpfs devtmpfs /dev 2>/dev/null
mkdir -p /tmp; mount -t tmpfs tmpfs /tmp; mount -t cgroup2 none /sys/fs/cgroup 2>/dev/null
echo +cpu +memory +pids > /sys/fs/cgroup/cgroup.subtree_control 2>/dev/null
arg() { sed -n "s/.*$1=\([^ ]*\).*/\1/p" /proc/cmdline; }
ONLY=$(arg ksft.only | tr ',' ' '); CWD=$(arg ksft.cwd); [ -n "$CWD" ] || CWD=/ksft
LIST=$(ls /ksft | grep -v run.sh); [ -n "$ONLY" ] && LIST="$ONLY"
[ "$(arg ksft.lo)" = 0 ] || ifconfig lo up 2>/dev/null
echo "DIAG-BEGIN"
echo "lo: $(ip -o link show lo 2>/dev/null | cut -d: -f2- | cut -c1-80)"
echo "kernel: $(uname -r) | $(cat /proc/cmdline)"
echo "root fs: $(stat -f -c %T /) | cwd=$CWD fs: $(stat -f -c %T "$CWD")"
echo "cgroup.controllers: $(cat /sys/fs/cgroup/cgroup.controllers)"
echo "cgroup.subtree_control: $(cat /sys/fs/cgroup/cgroup.subtree_control)"
echo "/proc/swaps: $(wc -l < /proc/swaps) line(s)"; cat /proc/swaps
echo "THP: $(cat /sys/kernel/mm/transparent_hugepage/enabled 2>&1)"
grep -E 'MemTotal|MemFree|MemAvailable|Cached|Shmem|SwapTotal' /proc/meminfo
mkdir /sys/fs/cgroup/aizo-probe && { echo "probe cgroup files:"; ls /sys/fs/cgroup/aizo-probe | tr '\n' ' '; echo; rmdir /sys/fs/cgroup/aizo-probe; }
echo "DIAG-END"
cd "$CWD" || exit 1
for t in $LIST; do
  echo "KSFT-BEGIN $t"
  exe="/ksft/$t"; [ -x "/ksft/${t%%.*}/${t#*.}" ] && exe="/ksft/${t%%.*}/${t#*.}"   # original basename keeps comm == test name
  if [ "$(arg ksft.strace)" = 1 ] && [ -x /usr/bin/strace ]; then strace -f -qq -e trace=write,openat,mkdir -o /tmp/strace.$t "$exe"; else "$exe"; fi
  echo "KSFT-END $t rc=$?"
done
echo KSFT-DONE
sync; poweroff -f
