"""Negative tests: invalid configs, missing files, unsupported accelerators, timeouts, crashes."""
import os, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from common import *

ART = have_artifacts()

def run_cfg(*args, **vm):
    cfg = write_cfg(**vm)
    try:
        return aizo(*args[:1], cfg, *args[1:])
    finally:
        os.unlink(cfg)

class Negative(unittest.TestCase):
    def test_invalid_memory(self):
        r = run_cfg("validate", memory_mib=8); self.assertEqual(r.returncode, 2); self.assertIn("guest memory", r.stderr)
    def test_invalid_vcpus(self):
        r = run_cfg("validate", vcpus=0); self.assertEqual(r.returncode, 2); self.assertIn("vcpus", r.stderr)
    def test_unknown_field(self):
        r = run_cfg("validate", bogus=1); self.assertEqual(r.returncode, 2)
    def test_tcg_needs_opt_in(self):
        r = run_cfg("validate", allow_emulation="false"); self.assertEqual(r.returncode, 2); self.assertIn("allow_emulation", r.stderr)
    def test_missing_kernel(self):
        r = run_cfg("validate", kernel='"/nonexistent/bzImage"'); self.assertEqual(r.returncode, 2); self.assertIn("kernel image not found", r.stderr)
    def test_missing_config_file(self):
        r = aizo("validate", "/nonexistent.toml"); self.assertEqual(r.returncode, 2)
    def test_unsupported_accel_is_not_silently_emulated(self):
        # HVF cannot exist on a Linux host; KVM may. Either way a *requested* accel must never degrade to TCG.
        r = run_cfg("boot", accel='"hvf"', allow_emulation="true")
        self.assertEqual(r.returncode, 3, r.stderr); self.assertIn("unavailable", r.stderr)
    def test_auto_without_hardware_refuses_tcg(self):
        h = aizo("host"); import json
        if json.loads(h.stdout)["kvm_usable"] or json.loads(h.stdout)["hvf_usable"]:
            self.skipTest("hardware accelerator present")
        r = run_cfg("boot", accel='"auto"', allow_emulation="false")
        self.assertEqual(r.returncode, 3, r.stderr); self.assertIn("refusing silent TCG fallback", r.stderr)

    @unittest.skipUnless(ART, "artifacts missing")
    def test_boot_timeout(self):
        r = run_cfg("boot", _extra="[timeouts]\nboot_secs = 1\n")
        self.assertEqual(r.returncode, 1); self.assertIn("guest not ready after 1s", r.stderr)
    @unittest.skipUnless(ART, "artifacts missing")
    def test_guest_without_init_exits_early(self):
        r = run_cfg("boot", cmdline_extra='"rdinit=/does/not/exist"')
        self.assertEqual(r.returncode, 1); self.assertIn("exited early", r.stderr)
    @unittest.skipUnless(ART, "artifacts missing")
    def test_garbage_kernel_rejected(self):
        junk = os.path.join(ROOT, "build", "junk.bin"); os.makedirs(os.path.dirname(junk), exist_ok=True)
        open(junk, "wb").write(os.urandom(4096))
        r = run_cfg("boot", kernel=f'"{junk}"')
        self.assertEqual(r.returncode, 1); self.assertIn("exited early", r.stderr)
    @unittest.skipUnless(ART, "artifacts missing")
    def test_failed_readiness_is_not_ready(self):
        # Memory cgroup disabled on the kernel cmdline: the guest answers Hello but cgroup2 lacks the
        # memory controller, so readiness must be reported as failed (a reply alone is not "ready").
        r = run_cfg("boot", cmdline_extra='"cgroup_disable=memory"')
        self.assertEqual(r.returncode, 1); self.assertIn("failed readiness checks", r.stderr)
    @unittest.skipUnless(ART, "artifacts missing")
    def test_unexpected_vm_termination_detected(self):
        r = run_cfg("test", "killvm"); self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
    @unittest.skipUnless(ART, "artifacts missing")
    def test_agent_crash_recovered_aizo_init(self):
        r = run_cfg("test", "crash", init='"aizo"', cmdline_extra='"aizo.debug=1"'); self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
    @unittest.skipUnless(ART, "artifacts missing")
    def test_agent_crash_recovered_busybox_init(self):
        r = run_cfg("test", "crash", init='"busybox"', cmdline_extra='"aizo.debug=1"'); self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

if __name__ == "__main__":
    unittest.main(verbosity=2)
