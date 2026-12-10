#!/usr/bin/env bash
# Acceptance smoke of an assembled AiZO.app: boots the real graphical guest from the *bundle* (headless presenter),
# asserts desktop rendered + input accepted + graceful shutdown + no orphan processes. Appends the raw JSON report
# (one line) to benchmarks/results/m005-app-smoke.jsonl. Usage: app-smoke.sh [<AiZO.app>] [--compat-tcg]
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="$ROOT/build/macos/AiZO.app"; EXTRA=()
for a in "$@"; do case "$a" in *.app|*.app/) APP="$a" ;; *) EXTRA+=("$a") ;; esac; done
BIN="$APP/Contents/MacOS/AiZO"
[ -x "$BIN" ] || { echo "missing $BIN" >&2; exit 2; }
T="$(mktemp -d /tmp/aizo-smoke.XXXXXX)"
before="$(pgrep -f 'AiZO Display.app' | sort | tr '\n' ' ')"
AIZO_STATE_DIR="$T" "$BIN" --smoke ${EXTRA[@]+"${EXTRA[@]}"} > "$T/report.json"; rc=$?
cat "$T/report.json"
after="$(pgrep -f 'AiZO Display.app' | sort | tr '\n' ' ')"
if [ "$before" != "$after" ]; then echo "FAIL: leftover AiZO Display processes: before='$before' after='$after'" >&2; rc=1; fi
mkdir -p "$ROOT/benchmarks/results"
python3 - "$T/report.json" "$ROOT/benchmarks/results/m005-app-smoke.jsonl" <<'PY'
import json, sys, time
try:
    r = json.load(open(sys.argv[1]))
except Exception:
    sys.exit(0)
r["ts"] = int(time.time()); r["runs_in_record"] = 1
open(sys.argv[2], "a").write(json.dumps(r, sort_keys=True) + "\n")
PY
rm -rf "$T"
exit $rc
