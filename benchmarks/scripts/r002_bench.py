#!/usr/bin/env python3
"""R002 hosted-kernel benchmark harness: drives a guest shell over a pty and timestamps on the HOST clock.

Targets (same workload text, same host clock, same pty console protocol):
  unkernel  - upstream `unkernel` CLI (pinned npm package, run as shipped) on Node. Guest = Alpine aarch64 on kwemu.
  tcg       - AiZO's existing guest (bzImage-min + busybox rootfs) under QEMU TCG. Guest = x86_64 on x86_64 host.

One JSON object per run is appended to --out (JSONL). Nothing is estimated: every number is a host-side timestamp,
`ps` sample or wait4() rusage. Each record carries accelerator / guest arch / versions / host so cells can be labelled.
Usage: r002_bench.py --target unkernel|tcg --runs N --out FILE [--label L] [--extra "cli args"]
"""
import argparse, hashlib, json, os, platform, pty, re, select, shlex, signal, subprocess, sys, time, tty, termios, fcntl, struct

# R003 audit fixes: (1) a run is ok only if the guest exited 0 within the shutdown timeout; (2) cleanup errors are
# recorded, not swallowed; (3) no developer-machine default paths: inputs come from env and are sha256-recorded;
# (4) the process exits non-zero if any run failed; (5) host facts work on Linux and macOS.
SHUTDOWN_TIMEOUT_S = 60

WORKLOADS = {
    # fork+exec+exit+wait via busybox applet symlink; ash loop (identical text both sides)
    "spawn_exec": ("i=0; while [ $i -lt {n} ]; do /bin/true; i=$((i+1)); done; echo PX$((6*7))", "PX42", 500),
    # fork+exit+wait, no exec
    "spawn_fork": ("i=0; while [ $i -lt {n} ]; do ( : ); i=$((i+1)); done; echo PF$((6*7))", "PF42", 1000),
}
GEN = ("seq 1 200000 > /tmp/in; echo G$((6*7))", "G42")
GZIP = ("gzip -c /tmp/in > /tmp/z; echo Z$((6*7))", "Z42")
GUNZIP = ("gunzip -c /tmp/z | md5sum; echo U$((6*7))", "U42")
FSOPS = ("mkdir -p /tmp/d; i=0; while [ $i -lt 300 ]; do echo $i > /tmp/d/f$i; i=$((i+1)); done; cat /tmp/d/f* | wc -l; rm -rf /tmp/d; echo FS$((6*7))", "FS42")
def _cpu_model():
    if platform.system() == "Darwin":
        return subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"], capture_output=True, text=True).stdout.strip()
    try:
        return next(l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name"))
    except (OSError, StopIteration):
        return platform.processor()


def _mem_mib():
    if platform.system() == "Darwin":
        return int(subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True, text=True).stdout) // 2**20
    return next(int(l.split()[1]) for l in open("/proc/meminfo") if l.startswith("MemTotal")) // 1024


HOST = {"os": platform.system(), "arch": platform.machine(), "mac": platform.mac_ver()[0], "cpu": _cpu_model()}


def need_env(name):
    v = os.environ.get(name)
    if not v or not os.path.isfile(v):
        sys.exit(f"r002_bench: set {name} to an existing file (got {v!r}); no machine-specific defaults")
    return v


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


UK_CLI = os.environ.get("UK_CLI", "")


class Session:
    def __init__(self, argv, env=None):
        self.m, s = pty.openpty()
        fcntl.ioctl(s, termios.TIOCSWINSZ, struct.pack("HHHH", 50, 160, 0, 0))
        self.t_spawn = time.perf_counter()
        self.p = subprocess.Popen(argv, stdin=s, stdout=s, stderr=s, env=env, close_fds=True, start_new_session=True)
        os.close(s)
        self.buf = b""
        self.ru = None; self.rc = None

    def alive(self):
        """Non-blocking reap via wait4 so the child's rusage (peak RSS, CPU) is kept; Popen.poll() would discard it."""
        if self.rc is not None:
            return False
        pid, status, ru = os.wait4(self.p.pid, os.WNOHANG)
        if pid == 0:
            return True
        self.ru, self.rc = ru, os.waitstatus_to_exitcode(status)
        return False

    def wait_for(self, needle, timeout):
        """Return host perf_counter at which `needle` (bytes) first appears at/after the current buffer position."""
        end = time.perf_counter() + timeout
        while True:
            i = self.buf.find(needle)
            if i >= 0:
                self.last_text = self.buf[:i].decode(errors="replace")
                self.buf = self.buf[i + len(needle):]
                return self.t_last
            rem = end - time.perf_counter()
            if rem <= 0:
                raise TimeoutError(f"timeout waiting for {needle!r}; tail={self.buf[-300:]!r}")
            r, _, _ = select.select([self.m], [], [], min(rem, 0.5))
            if r:
                try:
                    d = os.read(self.m, 65536)
                except OSError:
                    d = b""
                if not d:
                    if not self.alive():
                        raise EOFError(f"process exited rc={self.rc}; tail={self.buf[-300:]!r}")
                    continue
                self.t_last = time.perf_counter()
                self.buf += d

    def send(self, s):
        os.write(self.m, s.encode())

    def run_cmd(self, cmd, marker, timeout=300):
        self.buf = self.buf[-0:] if False else b""
        t0 = time.perf_counter()
        self.send(cmd + "\n")
        t1 = self.wait_for(marker.encode() + b"\r", timeout)
        return (t1 - t0) * 1000.0

    def ps(self, pid=None):
        """(rss_kb, cpu_seconds). Linux: whole process tree, PSS (shared guest RAM counted once) and tick-exact CPU
        incl. reaped children; macOS: `ps` of the single process (R002 behaviour)."""
        pid = pid or self.p.pid
        if HOST["os"] == "Linux":
            return linux_tree_usage(pid)
        o = subprocess.run(["ps", "-o", "rss=,time=", "-p", str(pid)], capture_output=True, text=True).stdout.split()
        if len(o) < 2:
            return None
        mm, ss = o[1].split(":")
        return int(o[0]), float(mm) * 60 + float(ss)


def linux_tree_usage(root):
    tck = os.sysconf("SC_CLK_TCK")
    kids, stats = {}, {}
    for d in os.listdir("/proc"):
        if not d.isdigit():
            continue
        try:
            f = open(f"/proc/{d}/stat").read().rsplit(")", 1)[1].split()
        except OSError:
            continue
        kids.setdefault(int(f[1]), []).append(int(d))
        stats[int(d)] = f
    if root not in stats:
        return None
    tree, q = [], [root]
    while q:
        p = q.pop(); tree.append(p); q.extend(kids.get(p, []))
    pss, cpu = 0, 0
    for p in tree:
        f = stats[p]
        cpu += int(f[11]) + int(f[12]) + int(f[13]) + int(f[14])  # utime stime cutime cstime
        try:
            for l in open(f"/proc/{p}/smaps_rollup"):
                if l.startswith("Pss:"):
                    pss += int(l.split()[1])
        except OSError:
            pass
    return pss, cpu / tck


def unkernel_argv(extra):
    return ["node", UK_CLI] + shlex.split(extra)


TCG_INITRAMFS = os.environ.get("TCG_INITRAMFS", "")
TCG_KERNEL = os.environ.get("TCG_KERNEL", "")
TCG_QEMU = os.environ.get("TCG_QEMU", "qemu-system-x86_64")


def tcg_argv(extra):
    return [TCG_QEMU, "-accel", "tcg", "-machine", "pc", "-cpu", "qemu64", "-smp", "1", "-m", "512M", "-display", "none", "-no-reboot",
            "-kernel", TCG_KERNEL, "-initrd", TCG_INITRAMFS, "-append", "console=ttyS0 panic=-1 loglevel=4 rdinit=/sbin/init",
            "-serial", "stdio", "-monitor", "none"] + shlex.split(extra)


UML_BIN = os.environ.get("UML_BIN", "")
UML_INITRAMFS = os.environ.get("UML_INITRAMFS", "")


def uml_argv(extra):
    # R003: User Mode Linux. Console on the pty (fd 0/1), no hostfs, no network, no ubd disks (AGENTS.md #6).
    return [UML_BIN, "mem=512M", f"initrd={UML_INITRAMFS}", "con0=fd:0,fd:1", "con=null", "ssl=null",
            "rdinit=/init", "loglevel=4", "panic=-1"] + shlex.split(extra)


def one_run(target, extra, idle_s, do_workloads, n_rt):
    argv = {"unkernel": unkernel_argv, "tcg": tcg_argv, "uml": uml_argv}[target](extra)
    env = dict(os.environ, UNKERNEL_CACHE_DIR=os.environ.get("UNKERNEL_CACHE_DIR", ""))
    s = Session(argv, env)
    rec = {"target": target, "argv": argv[:3] + ["..."] if len(argv) > 3 else argv}
    try:
        # boot: time to an interactive prompt that executes a command
        prompt = "⇒".encode() if target == "unkernel" else b"READY> "  # tcg + uml: research/r003 bench initramfs
        t_prompt = s.wait_for(prompt, 120)
        rec["boot_to_prompt_ms"] = (t_prompt - s.t_spawn) * 1000
        rt = s.run_cmd("echo B$((6*7))", "B42")
        rec["first_cmd_ms"] = rt
        rec["boot_to_first_cmd_done_ms"] = (time.perf_counter() - s.t_spawn) * 1000 - 0  # approx: spawn -> now
        time.sleep(0.5)
        ps = s.ps()
        rec["rss_after_boot_kb"] = ps[0] if ps else None
        # interactive responsiveness (host clock): hot = back-to-back; idle = 150 ms gap first (guest CPU idle -> wake latency)
        def stats(l):
            l = sorted(l); return {"n": len(l), "min": l[0], "median": l[len(l) // 2], "p95": l[max(0, int(len(l) * 0.95) - 1)], "max": l[-1]}
        rec["rtt_hot_ms"] = stats([s.run_cmd("echo L$((1+2))", "L3") for _ in range(n_rt)])
        idle_rtt, key_idle = [], []
        for _ in range(n_rt):
            time.sleep(0.15); idle_rtt.append(s.run_cmd("echo L$((1+2))", "L3"))
        rec["rtt_idle_ms"] = stats(idle_rtt)
        for _ in range(n_rt):
            time.sleep(0.15); s.buf = b""; t0 = time.perf_counter(); s.send("q"); t1 = s.wait_for(b"q", 5); key_idle.append((t1 - t0) * 1000)
            s.send("\x15")  # kill line
            time.sleep(0.05)
        rec["key_echo_idle_ms"] = stats(key_idle)
        if do_workloads:
            for k, (tmpl, mark, n) in WORKLOADS.items():
                ms = s.run_cmd(tmpl.format(n=n), mark, 600)
                rec[k] = {"total_ms": ms, "n": n, "per_op_us": ms * 1000 / n}
            s.run_cmd(GEN[0], GEN[1])
            s.send("wc -c < /tmp/in; md5sum < /tmp/in; echo W$((6*7))\n"); s.wait_for(b"W42\r", 60)
            rec["input_check"] = {"bytes": re.findall(r"^\s*(\d+)\s*$", s.last_text, re.M), "md5": re.findall(r"^([0-9a-f]{32})\s", s.last_text, re.M)}
            rec["compress"] = {}
            ms = s.run_cmd(GZIP[0], GZIP[1], 600)
            rec["compress"]["gzip_ms"] = ms
            s.send("wc -c < /tmp/z; echo S$((6*7))\n")
            s.wait_for(b"S42\r", 60)
            rec["compress"]["gz_bytes"] = re.findall(r"^\s*(\d+)\s*$", s.last_text, re.M)
            ms = s.run_cmd(GUNZIP[0], GUNZIP[1], 600)
            rec["compress"]["roundtrip_md5"] = re.findall(r"^([0-9a-f]{32})\s", s.last_text, re.M)
            rec["compress"]["gunzip_ms"] = ms
            rec["fsops_ms"] = s.run_cmd(FSOPS[0], FSOPS[1], 300)
            ps = s.ps()
            rec["rss_after_workloads_kb"] = ps[0] if ps else None
        # idle CPU: sample cpu-time delta across window
        time.sleep(1.0)
        a = s.ps(); ta = time.perf_counter()
        time.sleep(idle_s)
        b = s.ps(); tb = time.perf_counter()
        if a and b:
            rec["idle"] = {"window_s": tb - ta, "cpu_s": b[1] - a[1], "pct_of_one_cpu": 100 * (b[1] - a[1]) / (tb - ta), "pct_of_total": 100 * (b[1] - a[1]) / (tb - ta) / os.cpu_count(), "rss_kb": b[0]}
        # shutdown
        t0 = time.perf_counter()
        s.send("poweroff\n")
        while s.alive() and time.perf_counter() - t0 < SHUTDOWN_TIMEOUT_S:
            r, _, _ = select.select([s.m], [], [], 0.2)
            if r:
                try:
                    os.read(s.m, 65536)
                except OSError:
                    pass  # pty closes as the child exits; liveness is decided by wait4 above
        rec["shutdown_ms"] = (time.perf_counter() - t0) * 1000
        rec["shutdown_timed_out"] = s.rc is None
        rec["exit_rc"] = s.rc
        if s.rc is None:
            raise TimeoutError(f"guest did not exit within {SHUTDOWN_TIMEOUT_S}s of poweroff")
        if s.rc != 0:
            raise RuntimeError(f"guest process exited rc={s.rc}")
        rec["ok"] = True
    except Exception as e:  # noqa: BLE001 - record and continue; failures are data
        rec["ok"] = False
        rec["error"] = repr(e)[:400]
    finally:
        cleanup_errors = []
        if s.alive():
            rec["killed"] = True
            try:
                os.killpg(s.p.pid, signal.SIGKILL)
            except OSError as e:
                cleanup_errors.append(f"killpg: {e!r}")
            try:
                _, st_, s.ru = os.wait4(s.p.pid, 0); s.rc = os.waitstatus_to_exitcode(st_)
            except OSError as e:
                cleanup_errors.append(f"wait4: {e!r}")
        if cleanup_errors:
            rec["cleanup_errors"] = cleanup_errors
        if s.ru is not None:
            rec["peak_rss_kb"] = s.ru.ru_maxrss // 1024 if HOST["os"] == "Darwin" else s.ru.ru_maxrss  # macOS: bytes, Linux: KiB
            rec["rusage_user_s"] = s.ru.ru_utime; rec["rusage_sys_s"] = s.ru.ru_stime
        os.close(s.m)
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--target", required=True, choices=["unkernel", "tcg", "uml"])
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--out", required=True)
    ap.add_argument("--label", default="")
    ap.add_argument("--extra", default="")
    ap.add_argument("--idle", type=float, default=10.0)
    ap.add_argument("--no-workloads", action="store_true")
    ap.add_argument("--rtt", type=int, default=50)
    ap.add_argument("--pre-clear-cache", help="rm -rf this dir before every run (cold install; downloads distro again)")
    a = ap.parse_args()
    global UK_CLI, TCG_KERNEL, TCG_INITRAMFS, UML_BIN, UML_INITRAMFS
    meta = {"host": HOST, "logical_cpus": os.cpu_count(), "mem_total_mib": _mem_mib(), "harness": "r002_bench.py r003-audited"}
    if a.target == "unkernel":
        UK_CLI = need_env("UK_CLI")
        wasm = os.path.join(os.path.dirname(UK_CLI), "unkernel.wasm")
        meta["provenance"] = {"cli_sha256": sha256(UK_CLI), "wasm_sha256": sha256(wasm) if os.path.isfile(wasm) else None}
        meta["accel"] = "none (wasm: kernel native-wasm on V8, user code on kwemu aarch64 interpreter/JIT)"; meta["guest_arch"] = "aarch64"
        meta["node"] = subprocess.run(["node", "--version"], capture_output=True, text=True).stdout.strip()
        meta["unkernel"] = "0.3.0-261208-e33fa0c"
    elif a.target == "uml":
        UML_BIN, UML_INITRAMFS = need_env("UML_BIN"), need_env("UML_INITRAMFS")
        meta["provenance"] = {"uml_sha256": sha256(UML_BIN), "initramfs_sha256": sha256(UML_INITRAMFS)}
        meta["accel"] = "none (User Mode Linux: guest kernel is a host process; guest processes are host processes under ptrace/seccomp)"
        meta["guest_arch"] = "x86_64"
        meta["uml"] = subprocess.run(["file", "-b", UML_BIN], capture_output=True, text=True).stdout.strip()[:120]
    else:
        TCG_KERNEL, TCG_INITRAMFS = need_env("TCG_KERNEL"), need_env("TCG_INITRAMFS")
        meta["provenance"] = {"kernel_sha256": sha256(TCG_KERNEL), "initramfs_sha256": sha256(TCG_INITRAMFS)}
        meta["accel"] = "tcg"; meta["guest_arch"] = "x86_64"
        meta["qemu"] = subprocess.run([TCG_QEMU, "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    failed = 0
    with open(a.out, "a") as f:
        for i in range(a.runs):
            if a.pre_clear_cache:
                subprocess.run(["rm", "-rf", a.pre_clear_cache])
            r = one_run(a.target, a.extra, a.idle, not a.no_workloads, a.rtt)
            r.update(meta); r["label"] = a.label; r["run"] = i + 1; r["runs_planned"] = a.runs; r["ts"] = int(time.time())
            f.write(json.dumps(r, sort_keys=True) + "\n"); f.flush()
            print(i + 1, r.get("ok"), round(r.get("boot_to_prompt_ms", -1)), r.get("error", ""), flush=True)
            failed += not r.get("ok")
    if failed:
        print(f"r002_bench: {failed}/{a.runs} runs failed", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
