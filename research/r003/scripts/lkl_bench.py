#!/usr/bin/env python3
"""R003 LKL battery: per run, on a fresh ext4 image (a file, never a host device):
  lkl-validate write -> e2fsck -fn -> lkl-validate verify (new process) -> e2fsck -fn -> lkl-run lklapp.elf -> e2fsck -fn
Writes one JSONL record per step; exits 1 if any step fails. Every record carries host, profile and provenance.

usage: lkl_bench.py --profile NAME --validate BIN --run BIN --app lklapp.elf --runs N --out FILE
"""
import argparse, json, os, platform, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from engine_bench import sha, cpu, virt  # noqa: E402

def last_json(text):
    for line in reversed(text.splitlines()):
        line = line.strip()
        if line.startswith("{"):
            try:
                return json.loads(line)
            except ValueError:
                pass
    return None

def fsck(img):
    r = subprocess.run(["e2fsck", "-fn", img], capture_output=True, text=True)
    return r.returncode

def main():
    ap = argparse.ArgumentParser()
    for k in ("profile", "validate", "run", "app", "out"):
        ap.add_argument("--" + k, required=True)
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--image-mib", type=int, default=64)
    ap.add_argument("--liblkl", default="", help="liblkl.a, for provenance")
    a = ap.parse_args()
    host = {"os": platform.system(), "release": platform.release(), "arch": platform.machine(), "cpu": cpu(),
            "logical_cpus": os.cpu_count(), "is_vm": virt()}
    prov = {"lkl_validate_sha256": sha(a.validate), "lkl_run_sha256": sha(a.run), "app_sha256": sha(a.app)}
    if a.liblkl:
        prov["liblkl_sha256"] = sha(a.liblkl)
    failures = 0
    with open(a.out, "a") as out, tempfile.TemporaryDirectory() as td:
        for i in range(1, a.runs + 1):
            img = os.path.join(td, "r.img")
            if os.path.exists(img):
                os.remove(img)
            with open(img, "wb") as f:
                f.truncate(a.image_mib << 20)
            subprocess.run(["mkfs.ext4", "-q", "-F", img], check=True)
            steps = [("validate-write", [a.validate, "write", img], "stdout"),
                     ("validate-verify", [a.validate, "verify", img], "stdout"),
                     ("lkl-run", [a.run, img, a.app, "@MNT"], "stderr")]
            for name, argv, stream in steps:
                t = time.monotonic()
                r = subprocess.run(argv, capture_output=True, text=True, timeout=120)
                wall = (time.monotonic() - t) * 1e3
                j = last_json(r.stdout if stream == "stdout" else r.stderr)
                fc = fsck(img)
                ok = r.returncode == 0 and j is not None and fc == 0 and (j.get("ok", True) is True)
                if name == "lkl-run":
                    ok = ok and "OK" in r.stdout and j.get("status") == 0
                failures += not ok
                rec = {"harness": "lkl_bench.py", "profile": a.profile, "step": name, "run": i, "runs_planned": a.runs,
                       "exit": r.returncode, "fsck_rc": fc, "ok": ok, "wall_ms": round(wall, 3), "result": j,
                       "host": host, "provenance": prov, "accelerator": "none (no VM; native host process)",
                       "ts": time.time()}
                if not ok:
                    rec["stderr_tail"] = r.stderr[-2000:]
                out.write(json.dumps(rec) + "\n"); out.flush()
            print(f"run {i}/{a.runs} done", file=sys.stderr)
    sys.exit(1 if failures else 0)

if __name__ == "__main__":
    main()
