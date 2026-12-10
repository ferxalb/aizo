#!/usr/bin/env python3
"""R003 execution-engine benchmark: same kernels, same binary, several executors; raw JSONL, one line per kernel per run.

Executors (each skipped with a recorded reason when unavailable on this host):
  native      bench.native  - same C source against host libc (Linux or Darwin): the baseline
  elf-native  bench.elf     - the guest ELF executed directly by the Linux kernel (Linux hosts only)
  dbt         dbt-run bench.elf - R003 same-ISA engine (portable core; host passthrough kernel)
  tcg-user    qemu-x86_64 bench.elf - QEMU user-mode TCG (Linux hosts only; QEMU has no Darwin user mode)

Correctness: every (kernel, result) must equal the native result; a mismatch marks the record ok=false and the
script exits 1. Nothing is estimated: `ns` is measured by the guest with CLOCK_MONOTONIC around the kernel only;
`wall_ms` is the host-measured process lifetime (includes load + translation).
Usage: engine_bench.py --guests DIR --dbt PATH --runs N --out FILE [--label L] [--executors a,b,c]
"""
import argparse, hashlib, json, os, platform, shutil, subprocess, sys, time

def sha(p):
    h = hashlib.sha256(); h.update(open(p, "rb").read()); return h.hexdigest()

def cpu():
    if platform.system() == "Darwin":
        return subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"], capture_output=True, text=True).stdout.strip()
    try:
        return next(l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name"))
    except (OSError, StopIteration):
        return platform.processor()

def virt():
    """Is this host itself a VM? (affects comparability; recorded, never hidden)."""
    if platform.system() == "Darwin":
        return subprocess.run(["sysctl", "-n", "kern.hv_vmm_present"], capture_output=True, text=True).stdout.strip() == "1"
    try:
        return " hypervisor" in open("/proc/cpuinfo").read()
    except OSError:
        return None

def parse(out):
    res = {}
    for line in out.splitlines():
        parts = line.split()
        if len(parts) >= 2 and "=" in parts[1]:
            kv = dict(p.split("=", 1) for p in parts[1:])
            res[parts[0]] = kv
    return res

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--guests", required=True); ap.add_argument("--dbt", required=True)
    ap.add_argument("--runs", type=int, default=5); ap.add_argument("--out", required=True)
    ap.add_argument("--label", default=""); ap.add_argument("--executors", default="native,elf-native,dbt,tcg-user")
    ap.add_argument("--timeout", type=float, default=600)
    a = ap.parse_args()
    G = a.guests
    linux = platform.system() == "Linux"
    qemu = shutil.which("qemu-x86_64")
    ex = {
        "native": ([f"{G}/bench.native"], None),
        "elf-native": ([f"{G}/bench.elf"], None if linux else "guest ELF cannot run natively on a non-Linux host"),
        "dbt": ([a.dbt, f"{G}/bench.elf"], None),
        "tcg-user": ([qemu or "qemu-x86_64", f"{G}/bench.elf"],
                     None if (linux and qemu) else "qemu-x86_64 (user-mode TCG) unavailable on this host"),
    }
    meta = {"host": {"os": platform.system(), "arch": platform.machine(), "cpu": cpu(), "logical_cpus": os.cpu_count(),
                     "is_vm": virt(), "release": platform.release()},
            "label": a.label, "harness": "engine_bench.py",
            "provenance": {"bench_elf_sha256": sha(f"{G}/bench.elf"), "bench_native_sha256": sha(f"{G}/bench.native"),
                           "dbt_sha256": sha(a.dbt)}}
    if qemu:
        meta["qemu"] = subprocess.run([qemu, "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    names = [x for x in a.executors.split(",") if x]
    bad = 0
    with open(a.out, "a") as f:
        for run in range(1, a.runs + 1):
            ref = None
            for name in names:
                argv, skip = ex[name]
                if skip:
                    if run == 1:
                        f.write(json.dumps({**meta, "executor": name, "skipped": skip}) + "\n")
                    continue
                t0 = time.perf_counter()
                p = subprocess.run(argv, capture_output=True, text=True, timeout=a.timeout)
                wall = (time.perf_counter() - t0) * 1e3
                got = parse(p.stdout)
                if name == "native":
                    ref = got
                for k, kv in got.items():
                    rec = {**meta, "executor": name, "run": run, "runs_planned": a.runs, "kernel": k, "exit": p.returncode,
                           "wall_ms": wall, "ts": int(time.time())}
                    if "skipped" in kv:
                        rec["skipped"] = kv["skipped"]
                    else:
                        rec["ns"] = int(kv["ns"]); rec["result"] = kv["result"]
                        rec["ok"] = p.returncode == 0 and ref is not None and ref.get(k, {}).get("result") == kv["result"]
                        bad += not rec["ok"]
                    f.write(json.dumps(rec, sort_keys=True) + "\n")
                if p.returncode != 0 or not got:
                    bad += 1
                    f.write(json.dumps({**meta, "executor": name, "run": run, "exit": p.returncode, "ok": False,
                                        "stderr": p.stderr[-400:]}) + "\n")
                if name == "dbt" and run == 1:
                    s = subprocess.run([a.dbt, "--stats", f"{G}/bench.elf"], capture_output=True, text=True, timeout=a.timeout)
                    line = next((l for l in s.stderr.splitlines() if l.startswith("{")), "{}")
                    f.write(json.dumps({**meta, "executor": "dbt", "engine_stats": json.loads(line)}) + "\n")
                f.flush()
            print(f"run {run}/{a.runs} done", flush=True)
    if bad:
        print(f"engine_bench: {bad} failed/mismatched records", file=sys.stderr); sys.exit(1)

if __name__ == "__main__":
    main()
