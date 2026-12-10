"""AiZO.app host tests (stdlib only).

* Manifest/integrity tests run anywhere the Rust host binary can be built (synthetic Contents tree).
* Bundle tests run only on macOS when `make macos` produced build/macos/AiZO.app; they are SKIPPED (not passed) otherwise.
"""
import json, os, platform, shutil, subprocess, sys, tempfile, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MAKE_MANIFEST = os.path.join(ROOT, "packaging/macos/make_manifest.py")
APP = os.path.join(ROOT, "build/macos/AiZO.app")


def host_bin():
    env = os.environ.get("AIZO_APP_BIN")
    if env:
        return env
    for prof in ("release", "debug"):
        p = os.path.join(ROOT, "runtime/target", prof, "aizo-app")
        if os.path.isfile(p):
            return p
    subprocess.run(["cargo", "build", "-p", "aizo-host"], cwd=os.path.join(ROOT, "runtime"), check=True)
    return os.path.join(ROOT, "runtime/target/debug/aizo-app")


class ManifestIntegrity(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.bin = host_bin()

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="aizo-app-test-")
        self.c = os.path.join(self.tmp, "Contents")
        for rel, data in {"Resources/guest/bzImage": b"kernel", "Resources/guest/initramfs.cpio.zst": b"initrd",
                          "Resources/qemu/share/qemu/bios-256k.bin": b"bios",
                          "Helpers/AiZO Display.app/Contents/MacOS/qemu-system-x86_64": b"qemu",
                          "Frameworks/readme": b"x"}.items():
            p = os.path.join(self.c, rel)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            open(p, "wb").write(data)
        subprocess.run([sys.executable, MAKE_MANIFEST, self.c, "0.0.0", "11.1.4", "6.18.67"], check=True,
                       capture_output=True)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def verify(self):
        env = dict(os.environ, AIZO_STATE_DIR=os.path.join(self.tmp, "state"))
        return subprocess.run([self.bin, "--contents", self.c, "--verify"], capture_output=True, text=True, env=env)

    def test_pristine_bundle_verifies(self):
        r = self.verify()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("bundle OK", r.stdout)

    def test_modified_kernel_is_refused(self):
        open(os.path.join(self.c, "Resources/guest/bzImage"), "wb").write(b"kernEl")
        r = self.verify()
        self.assertEqual(r.returncode, 1)
        self.assertIn("sha256 differs", r.stderr)

    def test_missing_and_injected_files_are_refused(self):
        os.remove(os.path.join(self.c, "Resources/qemu/share/qemu/bios-256k.bin"))
        open(os.path.join(self.c, "Frameworks/evil.dylib"), "wb").write(b"x")
        r = self.verify()
        self.assertEqual(r.returncode, 1)
        self.assertIn("missing: Resources/qemu/share/qemu/bios-256k.bin", r.stderr)
        self.assertIn("file not in manifest: Frameworks/evil.dylib", r.stderr)

    def test_state_is_created_outside_the_bundle(self):
        self.verify()
        state = os.path.join(self.tmp, "state")
        self.assertTrue(os.path.isdir(os.path.join(state, "runs")))
        self.assertEqual(os.stat(state).st_mode & 0o777, 0o700)
        self.assertFalse(os.path.exists(os.path.join(self.c, "runs")))


@unittest.skipUnless(platform.system() == "Darwin" and os.path.isdir(APP),
                     "needs macOS and a built build/macos/AiZO.app (make macos)")
class AssembledBundle(unittest.TestCase):
    def test_static_verification(self):
        r = subprocess.run([os.path.join(ROOT, "scripts/app-verify.sh"), APP], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def _smoke(self, *extra):
        r = subprocess.run([os.path.join(ROOT, "scripts/app-smoke.sh"), APP, *extra], capture_output=True, text=True,
                           timeout=900)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return json.loads(r.stdout[r.stdout.index("{"):r.stdout.rindex("}") + 1])

    def test_smoke_accelerated(self):
        hv = subprocess.run(["sysctl", "-n", "kern.hv_support"], capture_output=True, text=True).stdout.strip()
        if hv != "1":
            self.skipTest("Hypervisor.framework unavailable on this host (BLOCKED, not passed)")
        rep = self._smoke()
        self.assertEqual(rep["accel"], "hvf")
        self.assertTrue(rep["scanout"]["desktop_rendered"] and rep["shutdown"]["graceful"])
        self.assertFalse(rep["cleanup"]["qemu_pid_still_alive"])

    def test_smoke_compat_tcg_is_labelled(self):
        rep = self._smoke("--compat-tcg")
        self.assertEqual(rep["accel"], "tcg")
        self.assertEqual(rep["mode"], "CompatTcg")


if __name__ == "__main__":
    unittest.main()
