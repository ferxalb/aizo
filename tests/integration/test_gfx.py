"""Graphical smoke test: guest draws into virtio-gpu fbdev, host verifies a real QMP screendump."""
import os, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from common import *

@unittest.skipIf(not have_artifacts(), "artifacts missing")
class Gfx(unittest.TestCase):
    def test_gfx_smoke(self):
        cfg = write_cfg(memory_mib=256, init='"aizo"')
        try:
            r = aizo("gfx-test", cfg)
        finally:
            os.unlink(cfg)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("PASS host_screendump", r.stdout)

if __name__ == "__main__":
    unittest.main(verbosity=2)
