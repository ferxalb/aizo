#!/usr/bin/env python3
"""Summarize gfx_matched.py output as Markdown: median [interquartile range] over successful runs per configuration,
plus the per-round paired change of each variant against the first one named. Reads raw runs.jsonl only.

usage: gfx_matched_report.py <result-dir> [baseline-variant]"""
import collections, json, os, statistics as st, sys

PHASES = ("window_move", "terminal", "file_browse", "render_workload")


def q(xs):
    xs = sorted(x for x in xs if x is not None)
    if not xs:
        return "n/a"
    qs = st.quantiles(xs, n=4) if len(xs) > 1 else [xs[0]] * 3
    return f"{st.median(xs):,.2f} [{qs[0]:,.2f}–{qs[2]:,.2f}]"


def main():
    d = sys.argv[1]
    meta = json.load(open(os.path.join(d, "meta.json")))
    rows = [json.loads(line) for line in open(os.path.join(d, "runs.jsonl"))]
    configs = list(dict.fromkeys(r["config"] for r in rows))
    by = collections.defaultdict(list)
    for r in rows:
        by[(r["config"], r["kind"])].append(r)
    print(f"# Matched graphics benchmark — {os.path.basename(os.path.normpath(d))}\n")
    per_round = collections.Counter(r["round"] for r in rows if r["ok"])
    done = sum(1 for n in per_round.values() if n == max(per_round.values()))
    print(f"Accelerator **{meta['accel']}**, {done} complete interleaved rounds of {meta['rounds']} planned "
          f"({'PRELIMINARY: fewer than 30' if done < 30 else '30 or more'}), host `{meta['host']}`, "
          f"{meta.get('cpu_model')}, {meta['cpu_count']} CPUs, {meta['qemu']}, one guest vCPU, {meta['res']}, "
          f"legacy terminal input: {meta['legacy_terminal']}. Values are median [IQR] over successful runs.\n")
    if any(k == "idle" for _, k in by):
        print("## Static idle (no input)\n")
        print("| config | ok/total | rendered frames (max) | wakeups (max) | shell RSS KiB | shell PSS KiB | wall→ready s | QEMU CPU % of one core |")
        print("|---|---|---:|---:|---|---|---|---|")
        for c in configs:
            rs = by.get((c, "idle"), [])
            ok = [r for r in rs if r["ok"]]
            g = [r["static"]["guest"] for r in ok]
            print(f"| {c} | {len(ok)}/{len(rs)} | {max((x.get('frames', 0) for x in g), default='n/a')} | "
                  f"{max((x.get('wakeups', 0) for x in g), default='n/a')} | {q([x.get('shell_rss_kb') for x in g])} | "
                  f"{q([x.get('shell_pss_kb') for x in g])} | {q([r['host_wall_to_ready_s'] for r in ok])} | "
                  f"{q([r['static']['qemu_cpu_pct_of_one_core'] for r in ok])} |")
        print()
    for p in PHASES:
        print(f"## Active phase: {p}\n")
        print("| config | ok/total | frame ms mean | frame ms p95 | input→present ms mean | input p95 ms | compose ms/frame | present ms/frame | composed px/frame | guest CPU % |")
        print("|---|---|---|---|---|---|---|---|---|---|")
        for c in configs:
            rs = by.get((c, "active"), [])
            ok = [r for r in rs if r["ok"]]
            g = [r[p]["guest"] for r in ok]
            per = lambda k: [x[k] / x["frames"] if x.get("frames") and k in x else None for x in g]
            print(f"| {c} | {len(ok)}/{len(rs)} | {q([x['frame_us_mean'] / 1e3 for x in g])} | {q([x['frame_us_p95'] / 1e3 for x in g])} | "
                  f"{q([x['latency_us_mean'] / 1e3 for x in g])} | {q([x['latency_us_p95'] / 1e3 for x in g])} | "
                  f"{q([v / 1e3 if v is not None else None for v in per('compose_us')])} | "
                  f"{q([v / 1e3 if v is not None else None for v in per('present_us')])} | {q(per('composed_pixels'))} | "
                  f"{q([r[p].get('guest_cpu_pct') for r in ok])} |")
        print()
    print("## Blur cache at the end of render_workload (cumulative since boot)\n")
    print("| config | hit rate % | misses | fallbacks | 4× reductions | blur cache bytes | scratch bytes |")
    print("|---|---|---|---|---|---|---|")
    for c in configs:
        g = [r["render_workload"]["guest"] for r in by.get((c, "active"), []) if r["ok"]]
        g = [x for x in g if x.get("blur") == "true"]
        if not g:
            print(f"| {c} | blur off | | | | | |")
            continue
        print(f"| {c} | {q([100 * x['blur_hits'] / max(1, x['blur_hits'] + x['blur_misses']) for x in g])} | {q([x['blur_misses'] for x in g])} | "
              f"{q([x.get('blur_fallbacks') for x in g])} | {q([x.get('blur_reduced_4x') for x in g])} | {q([x.get('blur_cache_bytes') for x in g])} | "
              f"{q([x.get('blur_scratch_bytes') for x in g])} |")
    print()
    variants = list(dict.fromkeys(r["variant"] for r in rows))
    base = sys.argv[2] if len(sys.argv) > 2 else variants[0]
    print(f"## Paired change against {base} (median of per-round ratios, same round and blur setting)\n")
    print("| variant | blur | phase | frame mean ratio | frame p95 ratio | rounds |")
    print("|---|---|---|---|---|---|")
    act = {(r["variant"], r["blur"], r["round"]): r for r in rows if r["kind"] == "active" and r["ok"]}
    for v in variants:
        if v == base:
            continue
        for blur in (True, False):
            for p in PHASES:
                pairs = [(act[(v, blur, n)][p]["guest"], act[(base, blur, n)][p]["guest"]) for (vv, b, n) in act
                         if vv == v and b == blur and (base, blur, n) in act]
                if not pairs:
                    continue
                m = st.median(a["frame_us_mean"] / b["frame_us_mean"] for a, b in pairs)
                p95 = st.median(a["frame_us_p95"] / b["frame_us_p95"] for a, b in pairs)
                print(f"| {v} | {'on' if blur else 'off'} | {p} | {m:.3f} | {p95:.3f} | {len(pairs)} |")


if __name__ == "__main__":
    main()
