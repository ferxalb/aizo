#!/usr/bin/env python3
"""Interleaved matched graphics benchmark (M004.1). Runs gfx_bench.one_run for several shell variants that share one
kernel, base and graphics overlay apart from the shell binary (see build_gfx_variant.sh), rotating through
variant x blur setting inside every round so host drift spreads evenly over all configurations. Each round runs an
idle (static desktop, no input) and an active pass per configuration. Raw JSONL only; nothing is estimated.

usage: gfx_matched.py <output-dir> <rounds> <name=artifact-dir>...
env:   AIZO_GFX_RES (default 1024x768), AIZO_GFX_BLUR (default "1,0"), AIZO_GFX_KINDS (default "idle,active"),
       plus gfx_bench.py's AIZO_GFX_IDLE / AIZO_GFX_PHASE / AIZO_GFX_LEGACY_TERMINAL / AIZO_ACCEL."""
import hashlib, json, os, platform, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfx_bench as gb  # noqa: E402

FILES = ("bzImage-min", "initramfs-min.cpio.zst", "initramfs-gfx-overlay.cpio.zst", "initramfs-gfx.cpio.zst")


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    out, rounds = os.path.abspath(sys.argv[1]), int(sys.argv[2])
    variants = [a.split("=", 1) for a in sys.argv[3:]]
    if rounds <= 0 or any(len(v) != 2 or not os.path.isdir(v[1]) for v in variants):
        sys.exit("need a positive round count and name=artifact-dir pairs")
    res = os.environ.get("AIZO_GFX_RES", "1024x768")
    blurs = [b == "1" for b in os.environ.get("AIZO_GFX_BLUR", "1,0").split(",")]
    kinds = os.environ.get("AIZO_GFX_KINDS", "idle,active").split(",")
    os.makedirs(out, exist_ok=True)
    gb.OUT = out
    meta = {"accel": gb.ACCEL, "rounds": rounds, "preliminary": rounds < 30, "host": platform.platform(),
            "cpu_count": os.cpu_count(), "cpu_model": next((ln.split(":", 1)[1].strip() for ln in open("/proc/cpuinfo")
                                                            if ln.startswith("model name")), None),
            "qemu": os.popen("qemu-system-x86_64 --version | head -1").read().strip(), "idle_s": gb.IDLE,
            "phase_s": gb.PH, "legacy_terminal": gb.LEGACY_TERMINAL, "res": res, "kinds": kinds, "guest_vcpus": 1,
            "loadavg_start": os.getloadavg(), "variants": {
                name: {"dir": d, "sha256": {p: hashlib.sha256(open(os.path.join(d, p), "rb").read()).hexdigest()
                                            for p in FILES}} for name, d in variants}}
    json.dump(meta, open(os.path.join(out, "meta.json"), "w"), indent=1)
    failed = 0
    with open(os.path.join(out, "runs.jsonl"), "a") as f:
        for rnd in range(rounds):
            for name, d in variants:
                for blur in blurs:
                    gb.ART = os.path.abspath(d)
                    cfg = {"name": f"{name}-blur-{'on' if blur else 'off'}", "res": res, "blur": blur}
                    for kind in kinds:
                        r = gb.one_run(cfg, rnd, kind)
                        r.update(variant=name, round=rnd)
                        f.write(json.dumps(r) + "\n")
                        f.flush()
                        failed += not r["ok"]
                        print(rnd, cfg["name"], kind, "ok" if r["ok"] else "FAILED " + str(r.get("error")), flush=True)
    print("results:", out, "failed runs:", failed)
    sys.exit(int(failed > 0))


if __name__ == "__main__":
    main()
