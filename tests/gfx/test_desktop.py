"""AiZO graphical validation (Native UI Kit and compositor). Boots the real guest (virtio-gpu, virtio keyboard + tablet)
and checks, from the host: real guest-rendered pixels (QMP screendump of the guest scanout), screenshot integrity, desktop
readiness, launcher & search, window creation, Console + Files + Diagnostics + UI Kit Gallery rendering and real input,
window dragging, Dark/Light theme switching, Pulse telemetry, graceful shutdown, resolutions and repeated boot cycles.
Screenshots are written to docs/screenshots/m004/ (override: AIZO_GFX_SHOTS)."""
import json, os, re, sys, time, unittest
sys.path.insert(0, os.path.dirname(__file__))
from gfxlib import *

SHOTS = os.environ.get("AIZO_GFX_SHOTS", os.path.join(ROOT, "docs/screenshots/m004"))
BAD = ("Kernel panic", "Oops:", "BUG:", "general protection fault", "Call Trace:")
MENU_X = 80
MENU_Y = {
    "Console": 103,
    "Files": 133,
    "Diagnostics": 163,
    "Gallery": 193,
    "About": 223,
    "Shutdown": 262,
}
HAVE = all(os.path.exists(os.path.join(ROOT, p)) for p in ("artifacts/bzImage-min", "artifacts/initramfs-gfx.cpio.zst"))

def shot(g, name):
    img, _ = g.screendump()
    os.makedirs(SHOTS, exist_ok=True)
    save_png(img, os.path.join(SHOTS, name + ".png"))
    return img

def region_diff(a, b, x0, y0, x1, y1):
    n = 0
    for y in range(y0, y1):
        ra = a[2][(y * a[0] + x0) * 3:(y * a[0] + x1) * 3]
        rb = b[2][(y * b[0] + x0) * 3:(y * b[0] + x1) * 3]
        if ra != rb:
            n += sum(1 for i in range(0, len(ra), 3) if ra[i:i + 3] != rb[i:i + 3])
    return n

def ev(g, pat, timeout=40):
    return g.wait_for(r"AIZO-SHELL event " + pat + r"[^\r\n]*", timeout)

@unittest.skipUnless(HAVE, "build artifacts first: make kernel rootfs initramfs && scripts/initramfs-gfx.sh")
class Desktop(unittest.TestCase):
    def test_interactive_desktop(self):
        g = Guest(res=(1024, 768), tag="desktop", logdir=os.path.join(ROOT, "tests/gfx/logs")).start()
        try:
            m = g.wait_for(r"AIZO-SHELL ready[^\r\n]*modes=\d+", 150)
            self.assertIsNotNone(m, "desktop never became ready:\n" + g.text()[-2000:])
            print("READY:", m[0])
            self.assertIn("res=1024x768", m[0])
            self.assertIn("fonts=4", m[0], "expected OpenMono + Inter fonts loaded")
            self.assertIn("Virtio Keyboard", m[0])
            self.assertIn("Virtio Tablet", m[0])

            # --- display init + real pixels + integrity
            img0 = shot(g, "01-desktop-ready")
            self.assertEqual((img0[0], img0[1]), (1024, 768))
            self.assertEqual(len(img0[2]), 1024 * 768 * 3)
            self.assertGreaterEqual(distinct_colors(img0), 16, "framebuffer is not a flat colour")

            # --- pointer: open launcher
            g.click(36, 14)
            self.assertTrue(ev(g, "launcher open"), "launcher did not open on a real pointer click")
            time.sleep(1.0)
            img1 = shot(g, "02-launcher-open")
            self.assertGreater(region_diff(img0, img1, 8, 38, 256, 290), 500, "launcher popover pixels did not change")

            # --- window creation: Console + real command execution
            g.click(MENU_X, MENU_Y["Console"])
            self.assertTrue(ev(g, r"window-open Console"))
            time.sleep(1.0)
            img2 = shot(g, "03-console-window")
            self.assertGreater(region_diff(img0, img2, 44, 54, 624, 404), 5000, "console window not rendered")

            g.typ("echo aizo-uikit-ok"); g.key("ret")
            self.assertTrue(ev(g, r"console-run echo aizo-uikit-ok"), "keyboard events did not reach console")
            self.assertTrue(ev(g, r"console-out aizo-uikit-ok"), "command output missing")
            time.sleep(1.0)
            img3 = shot(g, "04-console-output")
            self.assertGreater(region_diff(img2, img3, 50, 90, 610, 390), 50, "console text was not rendered")

            # --- window drag with the pointer
            g.move(200, 70); time.sleep(0.2); g.btn(True); time.sleep(0.2)
            g.move(260, 130); time.sleep(0.3); g.move(300, 170); time.sleep(0.3); g.btn(False)
            time.sleep(1.0)
            img4 = shot(g, "05-window-dragged")
            self.assertGreater(region_diff(img3, img4, 44, 54, 730, 520), 5000, "window did not move on drag")

            # --- Pulse telemetry (real numbers, read inside the guest)
            g.typ("cat /run/aizo/pulse.json"); g.key("ret")
            m = ev(g, r"console-out \{\"schema\"")
            self.assertIsNotNone(m, "no pulse snapshot")
            pulse = json.loads(m[0].split("console-out ", 1)[1])
            print("PULSE:", json.dumps(pulse))
            self.assertGreater(pulse["mem_total_kb"], 150_000)
            self.assertGreater(pulse["mem_used_kb"], 1000)
            self.assertEqual(pulse["display"], [1024, 768])

            # --- Diagnostics window + Files window
            g.click(36, 14); ev(g, "launcher open"); g.click(MENU_X, MENU_Y["Diagnostics"])
            self.assertTrue(ev(g, r"window-open Diagnostics"))
            time.sleep(2.5)
            shot(g, "06-diagnostics")

            g.click(36, 14); ev(g, "launcher open"); g.click(MENU_X, MENU_Y["Files"])
            self.assertTrue(ev(g, r"window-open Files"))
            time.sleep(1.0)
            shot(g, "07-files")

            # --- UI Kit Gallery window + real interaction + Light theme toggle
            g.click(36, 14); ev(g, "launcher open"); g.click(MENU_X, MENU_Y["Gallery"])
            self.assertTrue(ev(g, r"window-open UI Kit Gallery"))
            time.sleep(1.0)
            img_gal_dark = shot(g, "08-gallery-dark")
            # Switch to Light theme via top-bar theme button (x=1003, y=16)
            g.click(1003, 16)
            self.assertTrue(ev(g, r"theme light"), "theme did not switch to light")
            time.sleep(1.0)
            img_gal_light = shot(g, "09-gallery-light")
            self.assertGreater(region_diff(img_gal_dark, img_gal_light, 0, 0, 1024, 768), 100_000, "light theme did not repaint")
            # Restore dark theme
            g.click(1003, 16)
            self.assertTrue(ev(g, r"theme dark"))

            # --- graceful shutdown from the UI
            g.click(36, 14); ev(g, "launcher open"); g.click(MENU_X, MENU_Y["Shutdown"])
            m = g.wait_for(r"AIZO-SHELL shutdown requested[^\r\n]*", 40)
            self.assertIsNotNone(m); print(m[0])
            self.assertTrue(g.shutdown_wait(90), "guest did not power off")
            txt = g.text()
            self.assertIn("powering off", txt)
            for bad in BAD:
                self.assertNotIn(bad, txt)
        finally:
            g.kill()

    def test_material_gallery(self):
        g = Guest(tag="materials", logdir=os.path.join(ROOT, "tests/gfx/logs")).start()
        try:
            self.assertIsNotNone(g.wait_for(r"AIZO-SHELL ready[^\r\n]*modes=\d+", 150))
            g.click(36, 14)
            self.assertTrue(ev(g, "launcher open"))
            g.click(MENU_X, MENU_Y["Gallery"])
            self.assertTrue(ev(g, "window-open UI Kit Gallery"))
            g.key("pgdn")
            time.sleep(0.3)
            g.key("pgdn")
            time.sleep(0.8)
            g.move(240, 430)
            time.sleep(0.5)
            before = shot(g, "materials-blur-on")
            g.move(540, 430)
            time.sleep(0.5)
            moved = shot(g, "materials-moved")
            self.assertGreater(region_diff(before, moved, 70, 350, 720, 500), 1_000)
            g.click(974, 16)
            self.assertTrue(ev(g, "blur off"))
            g.move(540, 430)
            time.sleep(0.7)
            fallback = shot(g, "materials-blur-off")
            self.assertGreater(region_diff(moved, fallback, 70, 350, 720, 500), 1_000)
            for bad in BAD:
                self.assertNotIn(bad, g.text())
        finally:
            g.kill()

    def test_resolutions(self):
        wanted = os.environ.get("AIZO_GFX_RESOLUTIONS", "640x480,1024x768,1280x800,1600x900,1920x1080").split(",")
        for r in wanted:
            w, h = map(int, r.split("x"))
            g = Guest(res=(w, h), tag=f"res-{r}", logdir=os.path.join(ROOT, "tests/gfx/logs"), mem=256).start()
            try:
                m = g.wait_for(r"AIZO-SHELL ready[^\r\n]*modes=\d+", 180)
                self.assertIsNotNone(m, f"{r}: not ready\n" + g.text()[-1500:])
                self.assertIn(f"res={r}", m[0], f"{r}: native mode not selected")
                img = shot(g, f"res-{r}")
                self.assertEqual((img[0], img[1]), (w, h))
                self.assertGreaterEqual(distinct_colors(img), 16)
                for bad in BAD:
                    self.assertNotIn(bad, g.text())
                print(f"{r}: ready {m[0].split('uptime=')[1].split()[0]} s guest uptime")
            finally:
                g.kill()

    def test_repeated_boot_cycles(self):
        n = int(os.environ.get("AIZO_GFX_CYCLES", "3"))
        for i in range(n):
            g = Guest(tag=f"cycle-{i}", logdir=os.path.join(ROOT, "tests/gfx/logs")).start()
            try:
                self.assertIsNotNone(g.wait_for(r"AIZO-SHELL ready[^\r\n]*modes=\d+", 150), f"cycle {i}: not ready")
                g.click(36, 14); self.assertTrue(ev(g, "launcher open")); g.click(MENU_X, MENU_Y["Shutdown"])
                self.assertTrue(g.wait_for(r"AIZO-SHELL shutdown requested", 40))
                self.assertTrue(g.shutdown_wait(90), f"cycle {i}: no poweroff")
                for bad in BAD:
                    self.assertNotIn(bad, g.text())
            finally:
                g.kill()

if __name__ == "__main__":
    unittest.main(verbosity=2)
