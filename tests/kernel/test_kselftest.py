"""Upstream kselftests (seccomp, cgroup v2, landlock, clone3, mount_setattr) run against the *production* AiZO kernel
inside QEMU. Reports passed / failed / skipped / unavailable separately per binary.
Build the segment first with scripts/kselftest.sh. Env: AIZO_KSFT_TIMEOUT (seconds, default 1500)."""
import json, os, re, subprocess, sys, tempfile, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from common import *

SEG = os.path.join(ROOT, "artifacts/initramfs-kselftest.cpio.zst")
WANT = ["seccomp.seccomp_bpf", "cgroup.test_core", "cgroup.test_pids", "cgroup.test_kill", "cgroup.test_freezer",
        "cgroup.test_memcontrol", "cgroup.test_cpu", "landlock.base_test", "landlock.fs_test", "clone3.clone3", "mount_setattr.mount_setattr_test"]

def parse(txt):
    res = {}
    cur = None
    for line in txt.splitlines():
        line = re.sub(r"^\[\s*\d+\.\d+\]\s*", "", line.rstrip("\r"))
        m = re.match(r"KSFT-BEGIN (\S+)", line)
        if m: cur = res.setdefault(m[1], {"ok": 0, "not_ok": 0, "skip": 0, "xfail": 0, "rc": None, "failed": []}); continue
        m = re.match(r"KSFT-END (\S+) rc=(\d+)", line)
        if m and m[1] in res: res[m[1]]["rc"] = int(m[2]); cur = None; continue
        if cur is None: continue
        m = re.match(r"\s*(ok|not ok) \d+ (.*)$", line)
        if not m: continue
        body = m[2]
        if "# SKIP" in body.upper(): cur["skip"] += 1
        elif "# XFAIL" in body.upper(): cur["xfail"] += 1
        elif m[1] == "ok": cur["ok"] += 1
        else: cur["not_ok"] += 1; cur["failed"].append(body.split(" # ")[0][:80])
    return res

@unittest.skipUnless(os.path.isfile(SEG) and have_artifacts(), "run scripts/kselftest.sh and make build")
class Kselftest(unittest.TestCase):
    def test_kselftests(self):
        with tempfile.NamedTemporaryFile(suffix=".zst", delete=False) as t:
            for p in ("artifacts/initramfs-min.cpio.zst", "artifacts/initramfs-kselftest.cpio.zst"):
                with open(os.path.join(ROOT, p), "rb") as f: t.write(f.read())   # concatenated cpio segments are unpacked in order
            initrd = t.name
        tag = os.environ.get("AIZO_KSFT_TAG", "")
        log = os.path.join(ROOT, f"tests/kernel/last-kselftest{tag}.log")
        cmd = ["qemu-system-x86_64", "-nodefaults", "-no-user-config", "-no-reboot", "-display", "none", "-machine", "pc,accel=tcg", "-cpu", "qemu64",
               "-smp", os.environ.get("AIZO_KSFT_SMP", "2"), "-m", os.environ.get("AIZO_KSFT_MEM", "512M"), "-kernel", os.path.join(ROOT, "artifacts/bzImage-min"), "-initrd", initrd, "-nic", "none",
               "-append", "console=ttyS0 panic=-1 loglevel=4 rdinit=/ksft/run.sh " + os.environ.get("AIZO_KSFT_ARGS", ""), "-serial", "file:" + log]
        try:
            subprocess.run(cmd, timeout=int(os.environ.get("AIZO_KSFT_TIMEOUT", "1500")))
        except subprocess.TimeoutExpired:
            pass
        finally:
            os.unlink(initrd)
        with open(log, errors="replace") as f: txt = f.read()
        res = parse(txt)
        unavailable = [w for w in WANT if w not in res]
        summary = {"results": res, "unavailable": unavailable, "completed": "KSFT-DONE" in txt}
        with open(os.path.join(ROOT, f"tests/kernel/last-kselftest{tag}-summary.json"), "w") as f: json.dump(summary, f, indent=2)
        for n, r in res.items():
            print(f"{n:42s} ok={r['ok']:3d} fail={r['not_ok']:3d} skip={r['skip']:3d} xfail={r['xfail']} rc={r['rc']}")
        print("unavailable:", unavailable, "| completed:", summary["completed"])
        self.assertTrue(summary["completed"], "kselftest run did not finish (timeout or crash); see tests/kernel/last-kselftest.log")
        # Gate: any failure not in the reviewed baseline (ksft-known-failures.json) is a regression.
        with open(os.path.join(ROOT, "tests/kernel/ksft-known-failures.json")) as f: known = json.load(f)
        new = {n: [t for t in r["failed"] if t not in known.get(n, {})] for n, r in res.items()}
        new = {n: t for n, t in new.items() if t}
        print("new failures vs baseline:", new or "none")
        self.assertEqual(new, {}, "kselftest regressions (not in ksft-known-failures.json)")
        for bad in ("Kernel panic", "Oops:", "BUG:"): self.assertNotIn(bad, txt)

if __name__ == "__main__":
    unittest.main(verbosity=2)
