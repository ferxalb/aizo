"""Helpers for graphical validation: boot the real guest under QEMU (virtio-gpu + virtio keyboard/tablet),
talk QMP, take screendumps of the guest's actual scanout, inject input. stdlib only. Accelerator is TCG unless
AIZO_ACCEL=kvm|hvf is exported (then allow_emulation is irrelevant and the accelerator is used or QEMU fails: no silent fallback)."""
import json, os, re, socket, subprocess, tempfile, time
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ACCEL = os.environ.get("AIZO_ACCEL", "tcg")

class Guest:
    def __init__(self, res=(1024, 768), mem=256, smp=1, initrd="artifacts/initramfs-gfx.cpio.zst", kernel="artifacts/bzImage-min",
                 extra_cmdline="", services="/sbin/aizo-pulse,/sbin/aizo-shell", present=None, tag="gfx", logdir=None):
        self.res, self.mem, self.tag = res, mem, tag
        self.dir = tempfile.mkdtemp(prefix="aizo-gfx-")
        self.serial = os.path.join(logdir or self.dir, f"{tag}.serial.log")
        os.makedirs(os.path.dirname(self.serial), exist_ok=True)
        self.qmp_path = os.path.join(self.dir, "qmp.sock")
        k = f"console=ttyS0 panic=-1 loglevel=4 rdinit=/sbin/aizo-init aizo.services={services} {extra_cmdline}"
        if present: k += f" aizo.present={present}"
        self.cmd = ["qemu-system-x86_64", "-nodefaults", "-no-user-config", "-no-reboot", "-display", "none",
                    "-machine", f"pc,accel={ACCEL}", "-cpu", "qemu64" if ACCEL == "tcg" else "host", "-smp", str(smp), "-m", str(mem),
                    "-kernel", os.path.join(ROOT, kernel), "-initrd", os.path.join(ROOT, initrd), "-append", k, "-nic", "none",
                    "-serial", "file:" + self.serial, "-qmp", f"unix:{self.qmp_path},server=on,wait=off",
                    "-device", f"virtio-gpu-pci,xres={res[0]},yres={res[1]}", "-device", "virtio-keyboard-pci", "-device", "virtio-tablet-pci"]
        self.t0 = time.time(); self.proc = None; self.sock = None; self.f = None

    def start(self):
        self.proc = subprocess.Popen(self.cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        for _ in range(100):
            if os.path.exists(self.qmp_path): break
            if self.proc.poll() is not None:
                raise RuntimeError(self.proc.stderr.read().decode(errors="replace").strip())
            time.sleep(0.05)
        self.sock = socket.socket(socket.AF_UNIX); self.sock.settimeout(30); self.sock.connect(self.qmp_path)
        self.f = self.sock.makefile("rw"); self.f.readline()
        self.qmp("qmp_capabilities")
        return self

    def qmp(self, cmd, **args):
        self.f.write(json.dumps({"execute": cmd, "arguments": args}) + "\n"); self.f.flush()
        while True:
            r = json.loads(self.f.readline())
            if "return" in r or "error" in r: return r

    def text(self):
        try:
            with open(self.serial, errors="replace") as f: return f.read()
        except FileNotFoundError: return ""

    def wait_for(self, pattern, timeout=120):
        rx = re.compile(pattern); t = time.time()
        while time.time() - t < timeout:
            m = rx.search(self.text())
            if m: return m
            if self.proc.poll() is not None: return None
            time.sleep(0.1)
        return None

    def screendump(self, path=None):
        path = path or os.path.join(self.dir, "shot.ppm")
        r = self.qmp("screendump", filename=path, format="ppm")
        assert "error" not in r, r
        return read_ppm(path), path

    # ---- input (QMP input-send-event -> virtio-input devices)
    def move(self, x, y):
        w, h = self.res
        self.qmp("input-send-event", events=[{"type": "abs", "data": {"axis": "x", "value": int(x * 32767 / (w - 1))}},
                                             {"type": "abs", "data": {"axis": "y", "value": int(y * 32767 / (h - 1))}}])
    def click(self, x=None, y=None):
        if x is not None: self.move(x, y); time.sleep(0.15)
        self.qmp("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": True}}]); time.sleep(0.1)
        self.qmp("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": False}}])
    def btn(self, down):
        self.qmp("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": down}}])
    def key(self, *keys):
        r = self.qmp("send-key", keys=[{"type": "qcode", "data": k} for k in keys], **{"hold-time": 60})
        if "error" in r:  # an unknown qcode must not silently drop a keystroke
            raise RuntimeError(f"send-key {keys}: {r['error']}")
    def typ(self, s):
        keys = {" ": ("spc",), "-": ("minus",), ".": ("dot",), "/": ("slash",), "|": ("shift", "backslash")}
        for ch in s:
            self.key(*keys.get(ch, (ch,))); time.sleep(0.12)

    def shutdown_wait(self, timeout=60):
        try: self.proc.wait(timeout=timeout); return True
        except subprocess.TimeoutExpired: return False

    def kill(self):
        if self.proc and self.proc.poll() is None:
            self.proc.kill(); self.proc.wait()
        if self.f:
            try: self.f.close(); self.sock.close()
            except OSError: pass
        if self.proc and self.proc.stderr:
            self.proc.stderr.close()

def read_ppm(path):
    with open(path, "rb") as f: data = f.read()
    m = re.match(rb"P6\s+(\d+)\s+(\d+)\s+(\d+)\s", data)
    w, h = int(m[1]), int(m[2]); px = data[m.end():]
    assert len(px) == w * h * 3, (len(px), w, h)
    return w, h, px

def pixel(img, x, y):
    w, h, px = img; o = (y * w + x) * 3; return px[o], px[o + 1], px[o + 2]

def count_color(img, rgb, tol=0):
    w, h, px = img; n = 0; r, g, b = rgb
    for i in range(0, len(px), 3):
        if abs(px[i] - r) <= tol and abs(px[i + 1] - g) <= tol and abs(px[i + 2] - b) <= tol: n += 1
    return n

def distinct_colors(img, limit=64):
    w, h, px = img; s = set()
    for i in range(0, len(px), 3):
        s.add(px[i:i + 3])
        if len(s) > limit: break
    return len(s)

def save_png(img, path):
    import zlib, struct
    w, h, px = img
    raw = b"".join(b"\x00" + px[y * w * 3:(y + 1) * w * 3] for y in range(h))
    def chunk(t, d): c = struct.pack(">I", len(d)) + t + d; return c + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    with open(path, "wb") as f: f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))
