#!/usr/bin/env python3
"""AiZO benchmark driver. Writes raw JSONL per configuration plus a meta.json into
benchmarks/results/<UTC-stamp>/. Never aggregates here (see report.py) and never invents numbers.

Env: AIZO_BENCH_RUNS (default 5 = preliminary; use 30 for publishable claims)
     AIZO_BENCH_SUITE  comma list of: baseline,min,min-aizo,mem,space   (default: all)
     AIZO_BENCH_IDLE   idle window seconds (default 5)
One variable changes per comparison: kernel (baseline vs min), PID 1 (busybox vs aizo), memory.
"""
import datetime, hashlib, json, os, platform, subprocess, sys, tempfile
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
AIZO = os.path.join(ROOT, "runtime/target/release/aizo")
RUNS = int(os.environ.get("AIZO_BENCH_RUNS", "5"))
IDLE = os.environ.get("AIZO_BENCH_IDLE", "5")
SUITE = os.environ.get("AIZO_BENCH_SUITE", "baseline,min,min-aizo,mem,space").split(",")
ACCEL = os.environ.get("AIZO_BENCH_ACCEL", "tcg")   # tcg|kvm|hvf ; tcg needs allow_emulation
STAMP = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
OUT = os.path.join(ROOT, "benchmarks/results", STAMP)

def sha(p):
    return hashlib.sha256(open(p, "rb").read()).hexdigest()

def cfg(kernel, init, mem, vcpus=1, extra_cmd="quiet", initrd="artifacts/initramfs-min.cpio.zst"):
    body = f'''[vm]
name = "bench"
memory_mib = {mem}
vcpus = {vcpus}
accel = "{ACCEL}"
allow_emulation = {"true" if ACCEL == "tcg" else "false"}
kernel = "{kernel}"
initrd = "{initrd}"
init = "{init}"
cmdline_extra = "{extra_cmd}"
[timeouts]
boot_secs = 120
'''
    fd, p = tempfile.mkstemp(suffix=".toml", prefix="aizo-bench-")
    os.write(fd, body.encode()); os.close(fd)
    return p

def bench(label, kernel, init, mem, vcpus=1, extra_cmd="quiet", initrd="artifacts/initramfs-min.cpio.zst"):
    c = cfg(kernel, init, mem, vcpus, extra_cmd, initrd)
    path = os.path.join(OUT, f"{label}.jsonl")
    print(f"== {label}: kernel={kernel} init={init} mem={mem}M vcpus={vcpus} accel={ACCEL} runs={RUNS}", flush=True)
    r = subprocess.run([AIZO, "bench", c, "--runs", str(RUNS), "--idle-secs", IDLE, "--out", path], cwd=ROOT, capture_output=True, text=True)
    os.unlink(c)
    if r.returncode != 0:
        print(r.stderr, file=sys.stderr)
    return {"label": label, "kernel": kernel, "init": init, "memory_mib": mem, "vcpus": vcpus, "file": os.path.basename(path), "rc": r.returncode}

def space_bench():
    rows = []
    c = cfg("artifacts/bzImage-min", "aizo", 256)
    for i in range(RUNS):
        r = subprocess.run([AIZO, "test", c, "space"], cwd=ROOT, capture_output=True, text=True)
        row = {"run": i, "rc": r.returncode}
        for line in r.stdout.splitlines():
            if line.startswith("TIME "):
                k, _, v = line[5:].partition(" = "); row[k] = int(v.split()[0])
        rows.append(row)
    os.unlink(c)
    with open(os.path.join(OUT, "space.jsonl"), "w") as f:
        for r in rows: f.write(json.dumps(r) + "\n")
    return {"label": "space", "file": "space.jsonl", "runs": len(rows)}

def main():
    os.makedirs(OUT, exist_ok=True)
    arts = {n: {"bytes": os.path.getsize(os.path.join(ROOT, "artifacts", n)), "sha256": sha(os.path.join(ROOT, "artifacts", n))}
            for n in sorted(os.listdir(os.path.join(ROOT, "artifacts"))) if n.startswith(("bzImage", "initramfs"))}
    host = json.loads(subprocess.run([AIZO, "host"], capture_output=True, text=True).stdout)
    runs = []
    if "baseline" in SUITE and "bzImage-baseline" in arts: runs.append(bench("baseline-busybox-128", "artifacts/bzImage-baseline", "busybox", 128))
    if "min" in SUITE: runs.append(bench("min-busybox-128", "artifacts/bzImage-min", "busybox", 128))
    if "min-aizo" in SUITE: runs.append(bench("min-aizoinit-128", "artifacts/bzImage-min", "aizo", 128))
    if "mem" in SUITE:
        for m in (128, 256, 512, 1024):
            if f"min-aizoinit-{m}" not in [r["label"] for r in runs]:
                runs.append(bench(f"min-aizoinit-{m}", "artifacts/bzImage-min", "aizo", m))
    # Optimization experiments: ONE variable per comparison against min-aizoinit-128 (zstd kernel, zstd initramfs, "quiet").
    if "opt" in SUITE:
        for comp in ("gzip", "xz"):
            if os.path.exists(os.path.join(ROOT, f"artifacts/bzImage-min-{comp}")):
                runs.append(bench(f"opt-kernel-{comp}-128", f"artifacts/bzImage-min-{comp}", "aizo", 128))
        for ext in ("gz", "xz"):
            if os.path.exists(os.path.join(ROOT, f"artifacts/initramfs-min.cpio.{ext}")):
                runs.append(bench(f"opt-initramfs-{ext}-128", "artifacts/bzImage-min", "aizo", 128, initrd=f"artifacts/initramfs-min.cpio.{ext}"))
        runs.append(bench("opt-cmdline-verbose-128", "artifacts/bzImage-min", "aizo", 128, extra_cmd="loglevel=7"))
    if "space" in SUITE: runs.append(space_bench())
    meta = {"stamp": STAMP, "runs_per_config": RUNS, "accel": ACCEL, "hardware_accelerated": ACCEL != "tcg",
            "host": host, "platform": platform.platform(), "artifacts": arts, "results": runs,
            "caveat": "TCG results measure QEMU software emulation and are NOT comparable to HVF/KVM results." if ACCEL == "tcg" else "",
            "background_load_note": "Run on an otherwise idle host; builds running concurrently invalidate timings."}
    json.dump(meta, open(os.path.join(OUT, "meta.json"), "w"), indent=2)
    print("wrote", OUT)

if __name__ == "__main__":
    main()
