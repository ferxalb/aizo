#!/usr/bin/env python3
"""AiZO graphics benchmark driver (M002 §13). One QEMU boot per run; phases run back to back inside it:
  boot -> static desktop (idle window) -> window movement -> terminal activity -> file browsing -> rendering workload.
Raw measurements go to benchmarks/results/<stamp>-gfx/<config>.jsonl (one JSON object per run); nothing is aggregated here
(see gfx_report.py) and nothing is estimated. Accelerator, host and run count are recorded; <30 runs per config = PRELIMINARY.

Host-side numbers (QEMU process CPU seconds, RSS/HWM) come from /proc/<qemu pid>; guest-side numbers come from the guest's own
markers (aizo-shell `metrics`/`stats`, Pulse). Host and guest memory are reported separately and never summed.
Env: AIZO_GFX_RUNS (default 5)  AIZO_GFX_SUITE (comma list of: res,blur,pulse,present,mem; default res,pulse,present,mem)  AIZO_GFX_IDLE (s, default 8)
     AIZO_GFX_PHASE (s per active phase, default 6)
     AIZO_GFX_ARTIFACT_DIR (default: artifacts)  AIZO_GFX_OUTPUT (default: timestamped results directory)
     AIZO_GFX_LEGACY_TERMINAL=1 reproduces the M004-and-earlier terminal input, whose "|" was never delivered"""
import datetime, hashlib, json, os, platform, re, sys, time
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../tests/gfx"))
from gfxlib import *

RUNS = int(os.environ.get("AIZO_GFX_RUNS", "5")); IDLE = int(os.environ.get("AIZO_GFX_IDLE", "8")); PH = int(os.environ.get("AIZO_GFX_PHASE", "6"))
SUITE = os.environ.get("AIZO_GFX_SUITE", "res,pulse,present,mem").split(",")
STAMP = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
OUT = os.path.abspath(os.environ.get("AIZO_GFX_OUTPUT", os.path.join(ROOT, "benchmarks/results", STAMP + "-gfx")))
ART = os.path.abspath(os.environ.get("AIZO_GFX_ARTIFACT_DIR", os.path.join(ROOT, "artifacts")))
HZ = os.sysconf("SC_CLK_TCK")
RES = os.environ.get("AIZO_GFX_RESOLUTIONS", "640x480,1024x768,1280x800,1600x900,1920x1080").split(",")
IDLE_ONLY = os.environ.get("AIZO_GFX_IDLE_ONLY") == "1"
TERMINAL_COMMAND = "yes aizo | head -n 600"
LEGACY_TERMINAL = os.environ.get("AIZO_GFX_LEGACY_TERMINAL") == "1"

def proc_cpu_s(pid):
    f = open(f"/proc/{pid}/stat").read(); r = f[f.rfind(")") + 2:].split()
    return (int(r[11]) + int(r[12])) / HZ
def proc_mem(pid):
    d = {}
    for l in open(f"/proc/{pid}/status"):
        if l.startswith(("VmRSS", "VmHWM")): d[l.split(":")[0]] = int(l.split()[1])
    return d
def kv(line):
    return {k: (float(v) if re.fullmatch(r"-?\d+\.\d+", v) else int(v) if re.fullmatch(r"-?\d+", v) else v) for k, v in re.findall(r"(\w+)=(\S+)", line)}

def stats(g, n_before):
    """Press F12 (global stats hotkey) and wait for a new `stats` marker."""
    g.key("f12")
    t = time.time()
    while time.time() - t < 20:
        ms = re.findall(r"AIZO-SHELL stats ([^\r\n]*wakeups=\d+[^\r\n]*full_frame_bytes=\d+[^\r\n]*)\r?\n", g.text())
        if len(ms) > n_before: return kv(ms[-1]), len(ms)
        time.sleep(0.1)
    return {}, n_before

def phase(g, name, secs, fn, nstats, prev):
    """prev = guest cumulative (cpu_busy, cpu_total) at the previous stats marker; returns (result, nstats, new_prev)."""
    pid = g.proc.pid; c0 = proc_cpu_s(pid); t0 = time.time(); fn()
    rest = secs - (time.time() - t0)
    if rest > 0: time.sleep(rest)
    wall = time.time() - t0; c1 = proc_cpu_s(pid)
    st, nstats = stats(g, nstats)
    cur = (st.get("guest_cpu_busy", 0), st.get("guest_cpu_total", 0))
    dt = cur[1] - prev[1]
    gp = round(100 * (cur[0] - prev[0]) / dt, 2) if dt > 0 else None
    return {"wall_s": round(wall, 3), "qemu_cpu_s": round(c1 - c0, 3), "qemu_cpu_pct_of_one_core": round(100 * (c1 - c0) / wall, 2),
            "guest_cpu_pct": gp, "guest": st}, nstats, cur

def drag(g, x0, y0, dx, dy, steps, delay):
    g.move(x0, y0); time.sleep(0.15); g.btn(True)
    for i in range(steps):
        s = 1 if (i // 4) % 2 == 0 else -1
        g.move(x0 + s * dx * ((i % 4) + 1) // 4, y0 + s * dy * ((i % 4) + 1) // 4); time.sleep(delay)
    g.btn(False)

def one_run(cfg, run, kind):
    """kind='idle': static desktop only (no input at all). kind='active': interactive probe + active phases."""
    w, h = map(int, cfg["res"].split("x"))
    services = "/sbin/aizo-pulse,/sbin/aizo-shell" if cfg.get("pulse", True) else "/sbin/aizo-shell"
    extra = f"aizo.shell.metrics={IDLE}" if kind == "idle" else ""
    if cfg.get("blur") is not None:
        extra = (extra + f" aizo.blur={1 if cfg['blur'] else 0}").strip()
    g = Guest(res=(w, h), mem=cfg.get("mem", 256), smp=cfg.get("smp", 1), tag=f"bench-{cfg['name']}-{kind}-{run}", services=services,
              extra_cmdline=extra, present=cfg.get("present"), logdir=os.path.join(OUT, "serial"),
              kernel=os.path.join(ART, "bzImage-min"), initrd=os.path.join(ART, "initramfs-gfx.cpio.zst"))
    r = {"config": cfg["name"], "kind": kind, "run": run, "accel": ACCEL, "res": cfg["res"], "mem_mib": cfg.get("mem", 256),
         "pulse": cfg.get("pulse", True), "present": cfg.get("present") or "flip", "blur": cfg.get("blur", True), "ok": False}
    try:
        g.start()
        m = g.wait_for(r"AIZO-SHELL ready[^\r\n]*modes=\d+", 180)
        if not m: r["error"] = "not ready"; return r
        ready = kv(m[0]); t_ready = time.time(); pid = g.proc.pid
        r["host_wall_to_ready_s"] = round(t_ready - g.t0, 3); r["first_frame_guest_uptime_s"] = ready["uptime"]
        r["ready_guest_cpu"] = [ready.get("guest_cpu_busy"), ready.get("guest_cpu_total")]
        if kind == "idle":
            c0 = proc_cpu_s(pid)
            mm = g.wait_for(r"AIZO-SHELL metrics [^\r\n]*latency_us_max=\d+[^\r\n]*\r?\n", IDLE + 90)
            c1 = proc_cpu_s(pid); wall = time.time() - t_ready
            gst = kv(mm[0]) if mm else {}
            dt = gst.get("guest_cpu_total", 0) - (ready.get("guest_cpu_total") or 0)
            gp = round(100 * (gst.get("guest_cpu_busy", 0) - (ready.get("guest_cpu_busy") or 0)) / dt, 2) if dt > 0 else None
            r["static"] = {"wall_s": round(wall, 3), "qemu_cpu_s": round(c1 - c0, 3), "qemu_cpu_pct_of_one_core": round(100 * (c1 - c0) / wall, 2), "guest_cpu_pct": gp, "guest": gst}
            r["host_mem_after_static_kb"] = proc_mem(pid)
            r["ok"] = bool(mm); return r
        # ---- time to interactive: first pointer click the guest acts on
        g.click(36, 14); ok = g.wait_for(r"AIZO-SHELL event launcher open", 30)
        if not ok:
            r["error"] = "launcher input not observed"
            return r
        r["interactive_host_wall_s"] = round(time.time() - g.t0, 3)
        g.click(w - 10, h - 10)   # close the launcher by clicking the wallpaper
        # ---- Console window, then the active phases
        g.click(36, 14); g.wait_for(r"launcher open", 20); g.click(80, 103); g.wait_for(r"window-open Console", 20); time.sleep(1.0)
        st0, n = stats(g, len(re.findall(r"AIZO-SHELL stats", g.text())))  # reset counters, take the CPU baseline
        prev = (st0.get("guest_cpu_busy", 0), st0.get("guest_cpu_total", 0))
        r["window_move"], n, prev = phase(g, "window_move", PH, lambda: drag(g, 200, 70, 120, 80, 4 * PH, 0.25), n, prev)
        def term():
            if LEGACY_TERMINAL:  # M004 and earlier: the dropped "|" left `yes` running through later phases
                g.typ("yes aizo "); g.typ(" head -n 600")
            else:
                g.typ(TERMINAL_COMMAND)
            g.key("ret")
        r["terminal_command"] = "yes aizo  head -n 600" if LEGACY_TERMINAL else TERMINAL_COMMAND
        r["terminal"], n, prev = phase(g, "terminal", PH, term, n, prev)
        def files():
            g.click(36, 14); g.wait_for(r"launcher open", 20); g.click(80, 133); g.wait_for(r"window-open Files", 20); time.sleep(0.5)
            for i in range(10): g.click(280, 82 + 34 + 36 + 5 + (1 if i % 2 == 0 else 0) * 26 + 12); time.sleep(0.3)
        r["file_browse"], n, prev = phase(g, "file_browse", PH, files, n, prev)
        r["render_workload"], n, prev = phase(g, "render_workload", PH, lambda: drag(g, 240, 100, 200, 140, 40 * PH // 6 * 4, 0.04), n, prev)
        r["host_mem_end_kb"] = proc_mem(pid)
        r["ok"] = all(r[phase]["guest"] for phase in ("window_move", "terminal", "file_browse", "render_workload"))
        if not r["ok"]:
            r["error"] = "missing phase stats"
    except (OSError, RuntimeError) as error:
        r["error"] = str(error)
    finally:
        txt = g.text(); r["panic_markers"] = [b for b in ("Kernel panic", "Oops:", "BUG:") if b in txt]
        if r["panic_markers"]:
            r["ok"] = False
            r["error"] = f"kernel markers: {r['panic_markers']}"
        g.kill()
    return r

def configs():
    c = []
    if "res" in SUITE: c += [{"name": f"res-{x}", "res": x} for x in RES]
    for label, enabled in (("blur-on", True), ("blur-off", False)):
        if "blur" in SUITE or label in SUITE:
            c.append({"name": f"{label}-1024x768", "res": "1024x768", "blur": enabled})
    if "pulse" in SUITE: c += [{"name": "pulse-off-1280x800", "res": "1280x800", "pulse": False}]
    if "present" in SUITE: c += [{"name": "present-dirty-1280x800", "res": "1280x800", "present": "dirty"}]
    if "mem" in SUITE: c += [{"name": f"mem-{m}M-1024x768", "res": "1024x768", "mem": m, "idle_only": True} for m in (128, 512)]
    return c

if __name__ == "__main__":
    os.makedirs(OUT)
    if not configs() or RUNS <= 0:
        sys.exit("select a graphics benchmark suite and a positive run count")
    failed = False
    meta = {"stamp": STAMP, "accel": ACCEL, "runs_per_config": RUNS, "preliminary": RUNS < 30, "host": platform.platform(), "cpu_count": os.cpu_count(),
            "qemu": os.popen("qemu-system-x86_64 --version | head -1").read().strip(), "idle_s": IDLE, "phase_s": PH, "legacy_terminal": LEGACY_TERMINAL,
            "artifacts": {p: hashlib.sha256(open(os.path.join(ART, p), "rb").read()).hexdigest() for p in ("bzImage-min", "initramfs-min.cpio.zst", "initramfs-gfx-overlay.cpio.zst", "initramfs-gfx.cpio.zst")},
            "sizes": {p: os.path.getsize(os.path.join(ART, p)) for p in ("bzImage-min", "initramfs-min.cpio.zst", "initramfs-gfx-overlay.cpio.zst", "initramfs-gfx.cpio.zst")},
            "cpu_quota": open("/sys/fs/cgroup/cpu.max").read().strip() if os.path.isfile("/sys/fs/cgroup/cpu.max") else None,
            "guest_vcpus": 1, "loadavg_start": os.getloadavg()}
    json.dump(meta, open(os.path.join(OUT, "meta.json"), "w"), indent=1)
    for cfg in configs():
        with open(os.path.join(OUT, cfg["name"] + ".jsonl"), "w") as f:
            for run in range(RUNS):
                for kind in ("idle", "active"):
                    if kind == "active" and (IDLE_ONLY or cfg.get("idle_only")): continue
                    r = one_run(cfg, run, kind); f.write(json.dumps(r) + "\n"); f.flush()
                    failed |= not r["ok"]
                    print(cfg["name"], kind, run, "ok" if r["ok"] else "FAILED " + str(r.get("error")), flush=True)
    print("results:", OUT)
    sys.exit(int(failed))
