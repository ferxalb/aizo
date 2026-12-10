#!/usr/bin/env python3
"""Summarise R002 raw JSONL (median / p95 / stdev over runs). Usage: r002_report.py FILE.jsonl [FILE2.jsonl ...]"""
import json, statistics as st, sys
def col(rs, f):
    out = []
    for r in rs:
        try:
            v = f(r)
            if v is not None: out.append(float(v))
        except (KeyError, TypeError, IndexError, ValueError): pass
    return out
def fmt(v, nd=1):
    if not v: return "n/a"
    s = sorted(v); p95 = s[max(0, int(round(0.95 * len(s))) - 1)]
    return f"{st.median(s):.{nd}f} / {p95:.{nd}f} / {st.pstdev(s) if len(s) > 1 else 0:.{nd}f}"
ROWS = [
 ("boot: spawn -> first prompt (ms)", lambda r: r["boot_to_prompt_ms"], 0),
 ("first command round trip after prompt (ms)", lambda r: r["first_cmd_ms"], 1),
 ("RSS after boot (MiB)", lambda r: r["rss_after_boot_kb"] / 1024, 0),
 ("RSS after workloads (MiB)", lambda r: r["rss_after_workloads_kb"] / 1024, 0),
 ("peak RSS over lifetime (MiB, wait4)", lambda r: r["peak_rss_kb"] / 1024, 0),
 ("idle CPU, % of one core (8-10 s window)", lambda r: r["idle"]["pct_of_one_cpu"], 2),
 ("idle CPU, % of whole host (all logical CPUs)", lambda r: r["idle"]["pct_of_total"], 3),
 ("cmd RTT hot, median per run (ms)", lambda r: r["rtt_hot_ms"]["median"], 2),
 ("cmd RTT after 150 ms idle, median per run (ms)", lambda r: r["rtt_idle_ms"]["median"], 2),
 ("cmd RTT after 150 ms idle, p95 per run (ms)", lambda r: r["rtt_idle_ms"]["p95"], 2),
 ("1-char echo after 150 ms idle, median per run (ms)", lambda r: r["key_echo_idle_ms"]["median"], 2),
 ("spawn fork+exec+wait of /bin/true (us/op, n=500)", lambda r: r["spawn_exec"]["per_op_us"], 0),
 ("spawn fork+exit+wait, no exec (us/op, n=1000)", lambda r: r["spawn_fork"]["per_op_us"], 0),
 ("gzip -c of 1.29 MB text (ms)", lambda r: r["compress"]["gzip_ms"], 0),
 ("gunzip -c | md5sum (ms)", lambda r: r["compress"]["gunzip_ms"], 0),
 ("300 small file create + cat + rm (ms)", lambda r: r["fsops_ms"], 0),
 ("shutdown: poweroff -> process exit (ms)", lambda r: r["shutdown_ms"], 0),
]
for path in sys.argv[1:]:
    rs = [json.loads(l) for l in open(path)]
    ok = [r for r in rs if r.get("ok")]
    m = ok[0] if ok else rs[0]
    print(f"\n### {path.split('/')[-1]}  label={m.get('label')}  runs ok={len(ok)}/{len(rs)}  accel={m.get('accel')}  guest={m.get('guest_arch')}")
    print(f"host: {m['host'].get('cpu')} | {m.get('logical_cpus')} logical | {m.get('mem_total_mib')} MiB | {m.get('qemu') or m.get('uml') or ('node ' + str(m.get('node')) + ' unkernel ' + str(m.get('unkernel')))}")
    if m.get("provenance"): print(f"provenance: {m['provenance']}")
    print("| metric | median / p95 / stdev |\n|---|---|")
    for name, f, nd in ROWS:
        print(f"| {name} | {fmt(col(ok, f), nd)} |")
    g = {tuple(r["compress"].get("gz_bytes", [])) for r in ok}; md = {tuple(r["input_check"]["md5"]) for r in ok}; rt = {tuple(r["compress"].get("roundtrip_md5", [])) for r in ok}
    print(f"\nintegrity: gz bytes {sorted(g)}; input md5 {sorted(md)}; roundtrip md5 {sorted(rt)}")
