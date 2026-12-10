#!/usr/bin/env python3
"""compare_results.py EXPECTED ACTUAL: every '<kernel> result=R ...' line must have the same R in both."""
import sys
def res(p):
    out = {}
    for line in open(p):
        f = line.split()
        kv = dict(x.split("=", 1) for x in f[1:] if "=" in x)
        if "result" in kv:
            out[f[0]] = kv["result"]
    return out
e, a = res(sys.argv[1]), res(sys.argv[2])
bad = [k for k in e if a.get(k) != e[k]]
print(f"{len(e)} kernels, {len(bad)} mismatches {bad}")
sys.exit(1 if bad or not e else 0)
