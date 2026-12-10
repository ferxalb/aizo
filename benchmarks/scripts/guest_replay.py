#!/usr/bin/env python3
"""In-guest composition profile (M004.1). Boots the graphics guest with `aizo.shell.replay=<blur>` so aizo-shell replays
the window_move and render_workload drags of gfx_bench.py without DRM, input or Pulse, and records the JSON lines it
prints (compose and scanout-copy time per frame, composed pixels, blur counters). The accelerator is TCG unless
AIZO_ACCEL says otherwise. Raw output only; nothing is estimated.

usage: guest_replay.py <artifact-dir> <blur 0|1> <runs> <output.jsonl>"""
import json, os, re, sys, time
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../tests/gfx"))
from gfxlib import ACCEL, Guest

art, blur, runs, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
with open(out, "a") as f:
    for run in range(runs):
        g = Guest(tag=f"replay-{blur}-{run}", services="/sbin/aizo-shell", extra_cmdline=f"aizo.shell.replay={blur}",
                  kernel=os.path.join(art, "bzImage-min"), initrd=os.path.join(art, "initramfs-gfx.cpio.zst"),
                  logdir=os.path.join(os.path.dirname(os.path.abspath(out)), "serial"))
        try:
            g.start()
            ok = g.wait_for(r"AIZO-SHELL replay done", 600)
            rows = [json.loads(m) for m in re.findall(r"^(\{\"phase\".*\})\r?$", g.text(), re.M)]
            for i, row in enumerate(rows):
                row.update(run=run, accel=ACCEL, blur=blur == "1", artifact_dir=os.path.basename(os.path.normpath(art)),
                           repetition=sum(r["phase"] == row["phase"] for r in rows[:i]))
                f.write(json.dumps(row) + "\n")
            print(os.path.basename(os.path.normpath(art)), "blur", blur, "run", run, "ok" if ok and rows else "FAILED", flush=True)
            if not (ok and rows):
                sys.exit(1)
        finally:
            g.kill()
