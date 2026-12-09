#!/usr/bin/env python3
"""Aggregate the newest benchmarks/results/<stamp>/ into summary.md (median, p95, stdev, n).
Host and guest metrics are reported separately and never summed."""
import json, math, os, statistics, sys
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RES = os.path.join(ROOT, "benchmarks/results")

def pct(xs, p):
    xs = sorted(xs)
    if not xs: return float("nan")
    k = (len(xs) - 1) * p / 100
    f, c = math.floor(k), math.ceil(k)
    return xs[f] + (xs[c] - xs[f]) * (k - f)

def stat(xs):
    xs = [x for x in xs if x is not None]
    if not xs: return "n/a"
    sd = statistics.stdev(xs) if len(xs) > 1 else 0.0
    return f"{statistics.median(xs):.1f} / {pct(xs, 95):.1f} / {sd:.1f}"

def get(r, *path):
    for p in path:
        r = r.get(p) if isinstance(r, dict) else None
    return r

def main():
    stamps = sorted(d for d in os.listdir(RES) if os.path.isfile(os.path.join(RES, d, "meta.json")))
    if not stamps: sys.exit("no benchmark results: run `make benchmark`")
    # `report.py A [B ...]` merges several result sets (e.g. a re-run of one configuration) into the first one's summary.
    names = sys.argv[1:] or [stamps[-1]]
    dirs = [os.path.join(RES, n) for n in names]
    d = dirs[0]
    metas = [json.load(open(os.path.join(x, "meta.json"))) for x in dirs]
    meta = dict(metas[0])
    byl = {}
    for m, x in zip(metas, dirs):          # later result sets override earlier ones with the same label (re-runs)
        for r in m["results"]:
            byl[r["label"]] = dict(r, _dir=x)
    meta["results"] = list(byl.values())
    meta["stamp"] = "+".join(m["stamp"] for m in metas)
    meta["artifacts"] = {k: v for m in metas for k, v in m["artifacts"].items()}
    L = [f"# AiZO benchmark summary ({meta['stamp']})", ""]
    L += [f"- accelerator: **{meta['accel']}** ({'hardware' if meta['hardware_accelerated'] else 'SOFTWARE EMULATION - not comparable to HVF/KVM'})",
          f"- host: {meta['host']['cpu_model']} | {meta['host']['logical_cpus']} logical CPUs | {meta['host']['mem_total_mib']} MiB | {meta['platform']}",
          f"- QEMU: {meta['host'].get('qemu', {}).get('version')} | runs per configuration: {meta['runs_per_config']} "
          f"({'>=30: publishable' if meta['runs_per_config'] >= 30 else '<30: PRELIMINARY, no published claims'})", ""]
    L += ["## Artifacts", "", "| file | bytes | MiB |", "|---|---:|---:|"]
    for n, a in meta["artifacts"].items(): L.append(f"| {n} | {a['bytes']} | {a['bytes']/2**20:.2f} |")
    L += ["", "## Boot and footprint (each cell: median / p95 / stdev)", "",
          "| config | n | ready ms (host wall) | guest uptime at ready ms | shutdown ms | guest used MiB | host RSS MiB (after) | host peak RSS MiB | idle host CPU % of total |",
          "|---|---:|---|---|---|---|---|---|---|"]
    for r in meta["results"]:
        if r["label"] == "space": continue
        fp = os.path.join(r["_dir"], r["file"])
        if not os.path.exists(fp):
            L.append(f"| {r['label']} | 0 | **no successful runs (rc={r.get('rc')}); see run log** | | | | | | |")
            continue
        with open(fp) as f:
            rows = [json.loads(l) for l in f]
        mib = lambda k: [x / 1024 for x in k]
        L.append("| {} | {} | {} | {} | {} | {} | {} | {} | {} |".format(
            r["label"], len(rows),
            stat([x["boot_to_ready_ms"] for x in rows]), stat([x["guest_uptime_ms_at_ready"] for x in rows]),
            stat([x["shutdown_ms"] for x in rows]),
            stat(mib([get(x, "guest", "mem_used_kb") for x in rows if get(x, "guest", "mem_used_kb") is not None])),
            stat(mib([get(x, "host_process", "rss_kb") for x in rows if get(x, "host_process", "rss_kb") is not None])),
            stat(mib([get(x, "host_process", "peak_rss_kb") for x in rows if get(x, "host_process", "peak_rss_kb") is not None])),
            stat([x["host_idle_cpu_pct_of_total"] for x in rows])))
    for r in meta["results"]:
        if r["label"] == "space":
            with open(os.path.join(r["_dir"], r["file"])) as f:
                rows = [json.loads(l) for l in f]
            L += ["", "## AiZO Space lifecycle (guest, microseconds; median / p95 / stdev)", "",
                  f"- create: {stat([x.get('space_create_us') for x in rows])} us (n={len(rows)}, failures={sum(1 for x in rows if x['rc'])})",
                  f"- destroy: {stat([x.get('space_destroy_us') for x in rows])} us"]
    L += ["", "Guest memory = MemTotal-MemAvailable inside the guest; host RSS = QEMU process. These overlap and must not be added.", ""]
    if meta.get("caveat"): L += [f"> {meta['caveat']}", ""]
    out = os.path.join(RES, "SUMMARY.md") if len(dirs) > 1 or len(sys.argv) == 1 else os.path.join(d, "summary.md")
    open(out, "w").write("\n".join(L))
    print("\n".join(L))
    print("wrote", out)

if __name__ == "__main__":
    main()
