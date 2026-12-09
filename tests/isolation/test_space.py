"""AiZO Space lifecycle: create / write / limit / OOM / terminate / state removed / explicit persist."""
import os, re, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from common import *

REQUIRED = ["space_cgroup_limits", "space_pidns_init", "space_tmpfs_mounted", "space_write_file", "space_tmpfs_bounded",
            "space_explicit_export", "space_pids_limit", "space_created", "space_host_view_isolated", "space_uts_isolated",
            "space_terminated", "space_cgroup_removed", "space_state_removed", "space_persist_survives",
            "oom_contained", "oom_guest_healthy", "oom_cgroup_removed"]

@unittest.skipIf(not have_artifacts(), "artifacts missing: run `make build`")
class Space(unittest.TestCase):
    def run_space(self, init):
        cfg = write_cfg(init=f'"{init}"', memory_mib=256)
        try:
            r = aizo("test", cfg, "space")
        finally:
            os.unlink(cfg)
        return r

    def check(self, init):
        r = self.run_space(init)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        passed = dict(re.findall(r"^PASS (\w+): (.*)$", r.stdout, re.M))
        self.assertNotIn("FAIL ", r.stdout)
        for name in REQUIRED:
            self.assertIn(name, passed, f"missing PASS for {name}")
        t = dict((k, int(v)) for k, v in re.findall(r"^TIME (\w+) = (\d+) us", r.stdout, re.M))
        self.assertIn("space_create_us", t); self.assertIn("space_destroy_us", t)

    def test_space_busybox_init(self): self.check("busybox")
    def test_space_aizo_init(self): self.check("aizo")

if __name__ == "__main__":
    unittest.main(verbosity=2)
