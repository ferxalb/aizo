#!/usr/bin/env python3
"""Compare requested fragment symbols against the resolved .config.
Kconfig silently drops options whose dependencies are unmet; this makes that visible.
Usage: checkconfig.py .config frag...   Exit 0 always (informational); prints DROPPED lines."""
import re, sys
cfg = {}
for l in open(sys.argv[1]):
    m = re.match(r'(CONFIG_\w+)=(.*)', l)
    if m: cfg[m[1]] = m[2]
    m = re.match(r'# (CONFIG_\w+) is not set', l)
    if m: cfg[m[1]] = 'n'
want = {}
for f in sys.argv[2:]:
    for l in open(f):
        m = re.match(r'(CONFIG_\w+)=(.*)', l.strip())
        if m: want[m[1]] = m[2]
bad = [(k, v, cfg.get(k, 'absent')) for k, v in want.items() if cfg.get(k, 'n') != v and not (v == 'n' and cfg.get(k, 'n') == 'n')]
print(f"requested={len(want)} satisfied={len(want)-len(bad)} dropped={len(bad)}")
for k, v, g in bad: print(f"DROPPED {k}: wanted {v}, got {g}")
