#!/usr/bin/env python3
"""Summarise R003 raw JSONL: engine.jsonl (engine_bench.py) and lkl-*.jsonl (lkl_bench.py).
Prints median / p95 / stdev over runs. usage: r003_report.py [--engine F] [--lkl F ...]"""
import argparse, collections, json, statistics as st

def fmt(v, nd=1):
    if not v: return "n/a"
    s = sorted(v); p95 = s[max(0, int(round(0.95 * len(s))) - 1)]
    return f"{st.median(s):.{nd}f} / {p95:.{nd}f} / {st.pstdev(s) if len(s) > 1 else 0:.{nd}f}"

def engine(path):
    rs = [json.loads(l) for l in open(path)]
    d = collections.defaultdict(list); bad = collections.Counter(); runs = collections.Counter(); skip = {}
    for r in rs:
        if "skipped" in r: skip[r["executor"]] = r["skipped"]; continue
        if "ns" not in r: continue
        runs[r["executor"]] += 1
        if not r.get("ok"): bad[(r["executor"], r["kernel"])] += 1; continue
        d[(r["executor"], r["kernel"])].append(r["ns"] / 1e6)
    h = next(r["host"] for r in rs if "host" in r)
    exs = [e for e in ["native", "elf-native", "dbt", "tcg-user"] if any(k[0] == e for k in d)]
    ks = sorted({k for _, k in d})
    print(f"\n### {path.split('/')[-1]}: same-ISA engine vs native vs QEMU user TCG")
    print(f"host: {h['cpu']} | {h['logical_cpus']} logical | {h['os']} {h['release']} | VM={h['is_vm']} | no hardware accelerator involved")
    print(f"records per executor: {dict(runs)}; result mismatches: {dict(bad) or 'none'}; skipped: {skip or 'none'}")
    print("\nms, median / p95 / stdev; ratio = median / native median\n")
    print("| kernel | " + " | ".join(exs) + " | " + " | ".join(f"{e}/native" for e in exs if e != "native") + " |")
    print("|---" * (1 + 2 * len(exs) - 1) + "|")
    for k in ks:
        nat = st.median(d[("native", k)])
        cells = [fmt(d[(e, k)], 1) for e in exs]
        rat = [f"{st.median(d[(e, k)]) / nat:.2f}x" for e in exs if e != "native"]
        print(f"| {k} | " + " | ".join(cells) + " | " + " | ".join(rat) + " |")

def lkl(path):
    rs = [json.loads(l) for l in open(path)]
    prof = rs[0]["profile"]; h = rs[0]["host"]
    by = collections.defaultdict(list)
    for r in rs: by[r["step"]].append(r)
    print(f"\n### {path.split('/')[-1]}: LKL profile `{prof}` (plain host process inside the cloud VM; no guest VM, no accelerator)")
    print(f"host: {h['cpu']} | {h['logical_cpus']} logical | {h['os']} {h['release']} | VM={h['is_vm']}")
    print(f"provenance: {rs[0]['provenance']}")
    for step, xs in by.items():
        ok = [x for x in xs if x["ok"]]
        print(f"- {step}: ok {len(ok)}/{len(xs)}, e2fsck -fn clean {sum(x['fsck_rc'] == 0 for x in xs)}/{len(xs)}, process wall ms {fmt([x['wall_ms'] for x in ok], 1)}")
    w = [x for x in by["validate-write"] if x["ok"]]
    print("\n| lkl-validate write metric | median / p95 / stdev |\n|---|---|")
    for k in w[0]["result"]["metrics"]:
        print(f"| {k} | {fmt([x['result']['metrics'][k] for x in w], 3 if k.endswith('_ms') else 0)} |")
    lr = [x for x in by["lkl-run"] if x["ok"]]
    print("\n| lkl-run (lklapp.elf on the engine, file syscalls in LKL) | median / p95 / stdev |\n|---|---|")
    for k in ["boot_ms", "guest_ms", "umount_ms", "total_ms", "max_rss_kib", "syscalls_to_lkl", "syscalls_host_side"]:
        print(f"| {k} | {fmt([x['result'][k] for x in lr], 3 if k.endswith('_ms') else 0)} |")

ap = argparse.ArgumentParser(); ap.add_argument("--engine"); ap.add_argument("--lkl", nargs="*", default=[])
a = ap.parse_args()
if a.engine: engine(a.engine)
for f in a.lkl: lkl(f)
