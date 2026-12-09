"""AiZO graphical validation (M002). Boots the real guest (virtio-gpu, virtio keyboard + tablet) and checks, from the host:
real guest-rendered pixels (QMP screendump of the guest scanout), screenshot integrity, desktop readiness, window creation,
application rendering, keyboard + pointer input, window dragging, Pulse telemetry, graceful shutdown, resolutions and repeated
boot cycles. Input is injected through QMP `input-send-event`/`send-key` into the guest's virtio-input devices, so the guest
kernel sees genuine evdev events. Screenshots are written to docs/screenshots/m002/ (override: AIZO_GFX_SHOTS).
Env: AIZO_GFX_CYCLES (repeated-boot cycles, default 3), AIZO_GFX_RESOLUTIONS ("640x480,1024x768,..." default all five)."""
import json, os, re, sys, time, unittest
sys.path.insert(0, os.path.dirname(__file__))
from gfxlib import *

SHOTS = os.environ.get("AIZO_GFX_SHOTS", os.path.join(ROOT, "docs/screenshots/m002"))
BAD = ("Kernel panic", "Oops:", "BUG:", "general protection fault", "Call Trace:")
VOID, CARBON, STEEL, PULSE, LIGHT = (11, 13, 16), (23, 29, 37), (88, 106, 125), (145, 185, 171), (232, 236, 240)
MENU_X, MENU_Y = 100, {"Console": 43, "Files": 71, "Diagnostics": 99, "About": 127, "Shutdown": 155}
HAVE = all(os.path.exists(os.path.join(ROOT, p)) for p in ("artifacts/bzImage-min", "artifacts/initramfs-gfx.cpio.zst"))

def shot(g, name):
    img, _ = g.screendump()
    os.makedirs(SHOTS, exist_ok=True)
    save_png(img, os.path.join(SHOTS, name + ".png"))
    return img

def region_diff(a, b, x0, y0, x1, y1):
    n = 0
    for y in range(y0, y1):
        ra = a[2][(y * a[0] + x0) * 3:(y * a[0] + x1) * 3]; rb = b[2][(y * b[0] + x0) * 3:(y * b[0] + x1) * 3]
        if ra != rb: n += sum(1 for i in range(0, len(ra), 3) if ra[i:i + 3] != rb[i:i + 3])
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
            self.assertIn("res=1024x768", m[0]); self.assertIn("Virtio Keyboard", m[0]); self.assertIn("Virtio Tablet", m[0])
            # --- display init + real pixels + integrity
            img0 = shot(g, "01-desktop-ready")
            self.assertEqual((img0[0], img0[1]), (1024, 768))
            self.assertEqual(len(img0[2]), 1024 * 768 * 3)
            self.assertEqual(pixel(img0, 500, 10), CARBON, "panel colour")
            self.assertEqual(pixel(img0, 500, 400), VOID, "wallpaper colour")
            self.assertEqual(pixel(img0, 500, 27), STEEL, "panel rule")
            self.assertGreaterEqual(distinct_colors(img0), 5, "framebuffer is not a flat colour")
            # --- pointer: open launcher
            g.click(36, 14)
            self.assertTrue(ev(g, "launcher open"), "launcher did not open on a real pointer click")
            time.sleep(1.0)
            img1 = shot(g, "02-launcher-open")
            self.assertEqual(pixel(img1, 150, 80), CARBON); self.assertEqual(pixel(img1, 1, 100), CARBON)
            self.assertNotEqual(region_diff(img0, img1, 0, 28, 202, 190), 0, "menu pixels did not change")
            # --- window creation + application rendering
            g.click(MENU_X, MENU_Y["Console"])
            self.assertTrue(ev(g, r"window-open Console"))
            time.sleep(1.0)
            img2 = shot(g, "03-console-window")
            self.assertEqual(pixel(img2, 40, 200), PULSE, "focused window border")
            self.assertEqual(pixel(img2, 300, 200), CARBON, "window body")
            # --- keyboard: type a command and run it
            g.typ("echo aizo-ok"); g.key("ret")
            self.assertTrue(ev(g, r"console-run echo aizo-ok"), "keyboard events did not reach the console")
            self.assertTrue(ev(g, r"console-out aizo-ok"), "command output missing")
            time.sleep(1.0)
            img3 = shot(g, "04-console-output")
            self.assertGreater(region_diff(img2, img3, 41, 80, 599, 370), 50, "console text was not rendered")
            # --- window drag with the pointer
            g.move(200, 62); time.sleep(0.2); g.btn(True); time.sleep(0.2); g.move(260, 122); time.sleep(0.3); g.move(300, 162); time.sleep(0.3); g.btn(False)
            time.sleep(1.0)
            img4 = shot(g, "05-window-dragged")
            self.assertEqual(pixel(img4, 140, 240), PULSE, "window did not follow the drag (left border expected at x=140)")
            self.assertEqual(pixel(img4, 40, 200), VOID, "old window position not repainted")
            # --- Pulse telemetry (real numbers, read inside the guest)
            g.typ("cat /run/aizo/pulse.json"); g.key("ret")
            m = ev(g, r"console-out \{\"schema\"")
            self.assertIsNotNone(m, "no pulse snapshot")
            pulse = json.loads(m[0].split("console-out ", 1)[1])
            print("PULSE:", json.dumps(pulse))
            self.assertGreater(pulse["mem_total_kb"], 150_000); self.assertLess(pulse["mem_total_kb"], 262_144)
            self.assertGreater(pulse["mem_used_kb"], 1000); self.assertGreater(pulse["procs"], 3)
            self.assertEqual(pulse["display"], [1024, 768]); self.assertIn("aizo-shell", pulse["compositor"])
            self.assertTrue(pulse["kernel"].startswith("6.18.67")); self.assertEqual(pulse["arch"], "x86_64")
            self.assertEqual(pulse["pulse"]["samples"] >= 1, True)
            # --- Diagnostics window + Files window
            g.click(36, 14); ev(g, "launcher open"); g.click(MENU_X, MENU_Y["Diagnostics"])
            self.assertTrue(ev(g, r"window-open Diagnostics"))
            time.sleep(3.0)
            img5 = shot(g, "06-diagnostics")
            g.click(36, 14); g.click(MENU_X, MENU_Y["Files"])
            self.assertTrue(ev(g, r"window-open Files")); time.sleep(1.0)
            shot(g, "07-files")
            # --- graceful shutdown from the UI
            g.click(36, 14); g.click(MENU_X, MENU_Y["Shutdown"])
            m = g.wait_for(r"AIZO-SHELL shutdown requested[^\r\n]*", 40)
            self.assertIsNotNone(m); print(m[0])
            self.assertTrue(g.shutdown_wait(90), "guest did not power off")
            txt = g.text()
            self.assertIn("powering off", txt)
            for bad in BAD: self.assertNotIn(bad, txt)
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
                self.assertEqual(pixel(img, w // 2, 10), CARBON); self.assertEqual(pixel(img, w // 2, h // 2 + 100), VOID)
                for bad in BAD: self.assertNotIn(bad, g.text())
                print(f"{r}: ready {m[0].split('uptime=')[1].split()[0]} s guest uptime")
            finally:
                g.kill()

    def test_repeated_boot_cycles(self):
        n = int(os.environ.get("AIZO_GFX_CYCLES", "3"))
        for i in range(n):
            g = Guest(tag=f"cycle-{i}", logdir=os.path.join(ROOT, "tests/gfx/logs")).start()
            try:
                self.assertIsNotNone(g.wait_for(r"AIZO-SHELL ready[^\r\n]*modes=\d+", 150), f"cycle {i}: not ready")
                img, _ = g.screendump(); self.assertEqual(pixel(img, 500, 10), CARBON)
                g.click(36, 14); self.assertTrue(ev(g, "launcher open")); g.click(MENU_X, MENU_Y["Shutdown"])
                self.assertTrue(g.wait_for(r"AIZO-SHELL shutdown requested", 40)); self.assertTrue(g.shutdown_wait(90), f"cycle {i}: no poweroff")
                for bad in BAD: self.assertNotIn(bad, g.text())
            finally:
                g.kill()

if __name__ == "__main__":
    unittest.main(verbosity=2)
