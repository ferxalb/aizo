#!/usr/bin/env bash
# M004.1 profiling evidence. usage: m004_1_profile.sh <output-dir> <runs> <name=shell-binary>...
# For every shell binary (x86_64 musl, built with the replay instrumentation of aizo-shell `--replay`):
#   * qemu-user TCG replays (qemu-x86_64), blur on and off, <runs> interleaved runs, one JSON line per phase per run,
#     with per-frame compose and material-filter times (AIZO_REPLAY_FRAMES=1);
#   * callgrind instruction counts for one blur-on replay and the inclusive cost of the composition functions.
# Then the native exact-wallpaper probe (native and qemu-user) and the material contrast probe.
# Raw output only; host noise is reduced by interleaving, not removed. Fails on the first failing command.
set -euo pipefail
out=$1; runs=$2; shift 2
root=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$out/callgrind"
{ uname -srm; grep -m1 'model name' /proc/cpuinfo; nproc; qemu-x86_64 --version | head -1; valgrind --version; } > "$out/host.txt"
: > "$out/binaries.txt"
for nb in "$@"; do sha256sum "${nb#*=}" | sed "s|^|${nb%%=*} |" >> "$out/binaries.txt"; done

for run in $(seq 1 "$runs"); do
  for blur in 1 0; do
    for nb in "$@"; do
      name=${nb%%=*}; bin=${nb#*=}
      AIZO_REPLAY_FRAMES=1 qemu-x86_64 "$bin" --replay "$blur" 1 2>/dev/null |
        python3 -c 'import json,sys
for l in sys.stdin:
    if l.startswith("{\"phase\""):
        r=json.loads(l); r.update(build=sys.argv[1], blur=sys.argv[2]=="1", run=int(sys.argv[3]), accel="qemu-user-tcg"); print(json.dumps(r))' \
        "$name" "$blur" "$run" >> "$out/qemu-user-replay.jsonl"
    done
  done
done

for nb in "$@"; do
  name=${nb%%=*}; bin=${nb#*=}
  valgrind --tool=callgrind --callgrind-out-file="$out/callgrind/$name.cg" "$bin" --replay 1 1 > /dev/null 2> "$out/callgrind/$name.log"
  callgrind_annotate --inclusive=yes "$out/callgrind/$name.cg" > "$out/callgrind/$name.tmp" 2>/dev/null; sed -n 1,60p "$out/callgrind/$name.tmp" > "$out/callgrind/$name.inclusive.txt"
  callgrind_annotate "$out/callgrind/$name.cg" > "$out/callgrind/$name.tmp" 2>/dev/null; sed -n 1,45p "$out/callgrind/$name.tmp" > "$out/callgrind/$name.self.txt"; rm "$out/callgrind/$name.tmp"
  rm "$out/callgrind/$name.cg"
done

cd "$root/runtime"
cargo build -q --release --target x86_64-unknown-linux-musl -p aizo-ui --example wallpaper_probe --example material_contrast
ex=target/x86_64-unknown-linux-musl/release/examples
"$ex/wallpaper_probe" | sed 's/^{/{"accel":"native",/' > "$out/wallpaper-probe.jsonl"
qemu-x86_64 "$ex/wallpaper_probe" | sed 's/^{/{"accel":"qemu-user-tcg",/' >> "$out/wallpaper-probe.jsonl"
"$ex/material_contrast" > "$out/material-contrast.jsonl"
