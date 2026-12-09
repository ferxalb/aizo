#!/usr/bin/env bash
# usage: repeat_variant.sh <N> <tag> [ksft_variant.py args...]  -> $OUTDIR/<tag>-runK.log + <tag>-summary.tsv
OUTDIR="${OUTDIR:-tests/kernel/memcg}"; export OUTDIR; N="$1"; TAG="$2"; shift 2; cd "$(dirname "$0")/../.."
for k in $(seq 1 "$N"); do python3 tests/kernel/ksft_variant.py --outdir "$OUTDIR" --tag "$TAG-run$k" "$@" >/dev/null; done
python3 - "$TAG" "$OUTDIR" <<'PY'
import glob, re, sys, collections
tag = sys.argv[1]; OUT = sys.argv[2]; cnt = collections.defaultdict(lambda: collections.Counter()); runs = 0
for f in sorted(glob.glob(f"{OUT}/{tag}-run*.log")):
    runs += 1
    for l in open(f, errors="replace"):
        m = re.match(r"(ok|not ok) \d+ (?:# SKIP )?(\S+)", l)
        if m: cnt[m[2]]["SKIP" if "# SKIP" in l else ("pass" if m[1] == "ok" else "FAIL")] += 1
with open(f"{OUT}/{tag}-summary.tsv", "w") as o:
    o.write(f"# runs={runs}\ntest\tpass\tFAIL\tSKIP\n")
    for t, c in cnt.items(): o.write(f"{t}\t{c['pass']}\t{c['FAIL']}\t{c['SKIP']}\n")
print(open(f"{OUT}/{tag}-summary.tsv").read())
PY
