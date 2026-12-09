"""Kernel validation.
 1. Config capability audit of the generated production config (every spec capability resolved, nothing silently dropped).
 2. KUnit suites built into the debug kernel, executed at boot under QEMU; passed/failed/skipped/unavailable reported separately.
KUnit is selected per-subsystem (mm: slub/memcpy/usercopy/fortify; fs: ext4/string helpers; core: list/bits/overflow/...).
"""
import json, os, re, shutil, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from common import *

def read_cfg(path):
    d = {}
    for l in open(path):
        m = re.match(r"(CONFIG_\w+)=(.*)", l.strip())
        if m: d[m[1]] = m[2]
    return d

MIN = os.path.join(ROOT, "kernel/configs/generated-min.config")
DBG = os.path.join(ROOT, "kernel/configs/generated-debug.config")
REQUIRED_Y = """64BIT SMP SERIAL_8250_CONSOLE BINFMT_ELF BLK_DEV_INITRD PROC_FS SYSFS DEVTMPFS TMPFS UNIX FUTEX
VIRTIO_PCI VIRTIO_BLK VIRTIO_NET VIRTIO_CONSOLE HW_RANDOM_VIRTIO VIRTIO_BALLOON DRM DRM_VIRTIO_GPU DRM_FBDEV_EMULATION VIRTIO_INPUT INPUT_EVDEV
CGROUPS MEMCG CGROUP_PIDS CGROUP_SCHED NAMESPACES PID_NS UTS_NS IPC_NS NET_NS USER_NS SECCOMP SECCOMP_FILTER SECURITY SECURITY_LANDLOCK SECURITY_YAMA
OVERLAY_FS EXT4_FS EROFS_FS SQUASHFS STACKPROTECTOR_STRONG RANDOMIZE_BASE STRICT_KERNEL_RWX HARDENED_USERCOPY FORTIFY_SOURCE VMAP_STACK
SLAB_FREELIST_HARDENED INIT_ON_ALLOC_DEFAULT_ON MITIGATION_PAGE_TABLE_ISOLATION MITIGATION_RETPOLINE""".split()
MUST_BE_OFF = ["DEVMEM", "MODULES", "KUNIT", "DEBUG_VM", "PROVE_LOCKING", "KASAN", "DEBUG_LIST"]  # production: no /dev/mem, no module loading, no test/debug facilities (DEBUG_KERNEL itself is only a menu gate selected by EXPERT)

@unittest.skipUnless(os.path.isfile(MIN), "run `make configure` first")
class ConfigAudit(unittest.TestCase):
    def test_required_capabilities_enabled(self):
        c = read_cfg(MIN)
        missing = [k for k in REQUIRED_Y if c.get("CONFIG_" + k) != "y"]
        self.assertEqual(missing, [], f"capabilities not enabled in production config: {missing}")
    def test_production_has_no_debug_surface(self):
        c = read_cfg(MIN)
        on = [k for k in MUST_BE_OFF if c.get("CONFIG_" + k) in ("y", "m")]
        self.assertEqual(on, [])
    def test_localversion_identifies_aizo(self):
        self.assertEqual(read_cfg(MIN)["CONFIG_LOCALVERSION"], '"-aizo-m001"')
        self.assertEqual(read_cfg(DBG)["CONFIG_LOCALVERSION"], '"-aizo-m001-debug"')
    def test_no_dropped_options(self):
        for p in ("min", "debug"):
            f = os.path.join(ROOT, "build", f"kernel-{p}", "config-check.txt")
            if os.path.isfile(f):
                self.assertIn("dropped=0", open(f).read(), open(f).read())
    def test_rust_support_decision_recorded(self):
        self.assertNotIn("CONFIG_RUST", read_cfg(MIN))   # deferred: bindgen/rust-src missing (docs/adr/0006)

@unittest.skipUnless(os.path.isfile(os.path.join(ROOT, "artifacts/bzImage-debug")) and have_artifacts(), "debug kernel or initramfs missing: `make kernel-debug`")
class KUnit(unittest.TestCase):
    def test_kunit_suites(self):
        cfg = write_cfg(kernel='"artifacts/bzImage-debug"', init='"aizo"', memory_mib=512, cmdline_extra='"loglevel=8 kunit.enable=1"',
                        _extra="[timeouts]\nboot_secs = 240\n")
        try:
            r = aizo("boot", cfg, "--json", "--keep", timeout=400)
        finally:
            os.unlink(cfg)
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        res = json.loads(r.stdout.strip().splitlines()[-1])
        txt = open(res["serial_log"], errors="replace").read()
        out = os.path.join(ROOT, "tests/kernel/last-kunit.log")
        open(out, "w").write(txt)
        shutil.rmtree(os.path.dirname(res["serial_log"]), ignore_errors=True)
        # KTAP: top-level lines "ok N - suite" / "not ok N - suite"; per-suite totals "# suite: pass:A fail:B skip:C total:D".
        suites = re.findall(r"^\[\s*[\d.]+\]\s+(not ok|ok) \d+ (\S+)(?: # SKIP.*)?$", txt, re.M)
        totals = re.findall(r"# (\S+): pass:(\d+) fail:(\d+) skip:(\d+) total:(\d+)", txt)
        passed = sum(int(t[1]) for t in totals); failed = sum(int(t[2]) for t in totals); skipped = sum(int(t[3]) for t in totals)
        requested = [k for k in read_cfg(DBG) if k.endswith(("KUNIT_TEST", "KUNIT_TESTS", "_TEST", "KUNIT")) and k != "CONFIG_KUNIT"]
        summary = {"suites_reported": len(totals), "cases_passed": passed, "cases_failed": failed, "cases_skipped": skipped,
                   "suites_not_ok": [n for s, n in suites if s == "not ok"], "kunit_configs_built": len(requested)}
        json.dump(summary, open(os.path.join(ROOT, "tests/kernel/last-kunit-summary.json"), "w"), indent=2)
        print("KUnit:", summary)
        self.assertGreaterEqual(len(totals), 8, "too few KUnit suites ran; is kunit.enable honoured?")
        self.assertEqual(failed, 0, summary)
        for bad in ("Kernel panic", "Oops:", "BUG:"):
            self.assertNotIn(bad, txt)

if __name__ == "__main__":
    unittest.main(verbosity=2)
