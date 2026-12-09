"""Boot validation: structured readiness, no panics, graceful shutdown, repeated cycles.
AIZO_BOOT_CYCLES (default 5) controls repetitions; the milestone target is 30."""
import json, os, shutil, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from common import *

CYCLES = int(os.environ.get("AIZO_BOOT_CYCLES", "5"))
SKIP = not have_artifacts()

@unittest.skipIf(SKIP, "artifacts missing: run `make build`")
class Boot(unittest.TestCase):
    def boot_once(self, init):
        cfg = write_cfg(init=f'"{init}"', cmdline_extra='"loglevel=7"')
        try:
            r = aizo("boot", cfg, "--json", "--keep")
        finally:
            os.unlink(cfg)
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        res = json.loads(r.stdout.strip().splitlines()[-1])
        bad, txt = serial_problems(res["serial_log"])
        shutil.rmtree(os.path.dirname(res["serial_log"]), ignore_errors=True)
        return res, bad, txt

    def check(self, init, expect_pid1):
        res, bad, txt = self.boot_once(init)
        self.assertTrue(all(c["ok"] for c in res["checks"]), res["checks"])
        self.assertEqual(res["pid1"], expect_pid1)
        self.assertTrue(res["shutdown_graceful"])
        self.assertEqual(bad, [], f"kernel problems in serial log: {bad}")
        self.assertIn("AIZO_READY", txt)           # console marker AND structured event are both required
        self.assertIn("aizo-m001", res["kernel"])  # CONFIG_LOCALVERSION identifies the experimental build
        for name in ("cgroup2", "namespaces", "seccomp", "agent_port", "devtmpfs"):
            self.assertIn(name, [c["name"] for c in res["checks"]])

    def test_busybox_init(self):
        self.check("busybox", "init")

    def test_aizo_init(self):
        self.check("aizo", "aizo-init")

    def test_repeated_boots(self):
        for i in range(CYCLES):
            with self.subTest(cycle=i):
                res, bad, _ = self.boot_once("aizo" if i % 2 else "busybox")
                self.assertEqual(bad, [])
                self.assertTrue(res["shutdown_graceful"])

if __name__ == "__main__":
    unittest.main(verbosity=2)
