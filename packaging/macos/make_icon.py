#!/usr/bin/env python3
"""Generate AiZO.icns from code (stdlib only; placeholder artwork: dark rounded square + luminous diamond)."""
import math, os, struct, subprocess, sys, tempfile, zlib

def png(size):
    px = bytearray()
    c, r = size / 2, size * 0.225
    for y in range(size):
        px.append(0)
        for x in range(size):
            dx, dy = abs(x + .5 - c) - (c - r), abs(y + .5 - c) - (c - r)
            d = math.hypot(max(dx, 0), max(dy, 0)) + min(max(dx, dy), 0) - r
            a = max(0.0, min(1.0, 0.5 - d))
            t = y / size
            R, G, B = int(18 + 20 * t), int(22 + 30 * t), int(40 + 60 * t)
            m = abs(x + .5 - c) + abs(y + .5 - c)
            glow = max(0.0, 1.0 - abs(m - size * 0.26) / (size * 0.05))
            R, G, B = [min(255, int(v + glow * k)) for v, k in ((R, 90), (G, 200), (B, 215))]
            px += bytes((R, G, B, int(255 * a)))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes(px), 9)) + chunk(b"IEND", b""))

out = sys.argv[1]
with tempfile.TemporaryDirectory() as t:
    iconset = os.path.join(t, "AiZO.iconset"); os.makedirs(iconset)
    for base in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            name = f"icon_{base}x{base}{'@2x' if scale == 2 else ''}.png"
            open(os.path.join(iconset, name), "wb").write(png(base * scale))
    subprocess.run(["iconutil", "-c", "icns", iconset, "-o", out], check=True)
print("icon:", out)
