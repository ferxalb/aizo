#!/usr/bin/env python3
"""Aggregate raw gfx_bench JSONL into a Markdown table. Reports only what was measured; labels accelerator, run count, host.
usage: gfx_report.py <results-dir>   (writes <dir>/summary.md)"""
import glob, json, os, statistics as st, sys
d = sys.argv[1]; meta = json.load(open(os.path.join(d, "meta.json")))
rows = {}
for f in sorted(glob.glob(os.path.join(d, "*.jsonl"))):
    for l in open(f):
        r = json.loads(l); rows.setdefault((r["config"], r["kind"]), []).append(r)
def agg(vals):
    vals = [v for v in vals if v is not None]
    if not vals: return "n/a"
    return f"{st.median(vals):.4g} [{min(vals):.4g}–{max(vals):.4g}]"
def get(r, *p):
    for k in p:
        if not isinstance(r, dict) or k not in r: return None
        r = r[k]
    return r
out = [f"# gfx benchmark summary — {os.path.basename(d)}", "", f"Meta: `{json.dumps(meta)}`", "",
       "All values: median [min–max] over runs. Accelerator is TCG unless stated; fewer than 30 runs = PRELIMINARY.", "",
       "## Idle (static desktop, no input)", "",
       "| config | runs ok/total | wall→ready s (host) | guest uptime at first frame s | QEMU CPU % of 1 core | guest CPU % | guest MemAvail kB | shell RSS kB | pulse RSS kB | QEMU host RSS kB | wakeups/idle window |", "|---|---|---|---|---|---|---|---|---|---|---|"]
for (c, k), rs in rows.items():
    if k != "idle": continue
    ok = [r for r in rs if r.get("ok")]
    out.append(f"| {c} | {len(ok)}/{len(rs)} | {agg([r.get('host_wall_to_ready_s') for r in ok])} | {agg([r.get('first_frame_guest_uptime_s') for r in ok])} | "
               f"{agg([get(r,'static','qemu_cpu_pct_of_one_core') for r in ok])} | {agg([get(r,'static','guest_cpu_pct') for r in ok])} | "
               f"{agg([get(r,'static','guest','mem_available_kb') for r in ok])} | {agg([get(r,'static','guest','shell_rss_kb') for r in ok])} | "
               f"{agg([get(r,'static','guest','pulse_rss_kb') for r in ok])} | {agg([get(r,'host_mem_after_static_kb','VmRSS') for r in ok])} | {agg([get(r,'static','guest','wakeups') for r in ok])} |")
for ph in ["window_move", "terminal", "file_browse", "render_workload"]:
    out += ["", f"## Active phase: {ph}", "", "| config | runs | QEMU CPU % | guest CPU % | frames | frame µs mean | frame µs p95 | input latency µs mean | latency p95 | page flips |", "|---|---|---|---|---|---|---|---|---|---|"]
    for (c, k), rs in rows.items():
        if k != "active": continue
        ok = [r for r in rs if r.get("ok") and ph in r]
        if not ok: continue
        g = lambda *p: agg([get(r, ph, *p) for r in ok])
        out.append(f"| {c} | {len(ok)} | {g('qemu_cpu_pct_of_one_core')} | {g('guest_cpu_pct')} | {g('guest','frames')} | {g('guest','frame_us_mean')} | {g('guest','frame_us_p95')} | {g('guest','latency_us_mean')} | {g('guest','latency_us_p95')} | {g('guest','page_flips')} |")
open(os.path.join(d, "summary.md"), "w").write("\n".join(out) + "\n"); print("\n".join(out))
