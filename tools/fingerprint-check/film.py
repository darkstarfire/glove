#!/usr/bin/env python3
"""film.py FRAMEBUFFER SECONDS X Y W H [OUT]: watches a part of the screen of an Xvfb (-fbdir)
and tells when it changed (time, mean brightness); with OUT, a picture with the frames tiled
(at most 24, evenly chosen)."""
import mmap, struct, sys, time, zlib

fb, seconds, (X, Y, W, H) = sys.argv[1], float(sys.argv[2]), map(int, sys.argv[3:7])
f = open(fb, "rb")
m = mmap.mmap(f.fileno(), 0, prot=mmap.PROT_READ)
h = struct.unpack(">25I", m[:100])
start, line = h[0] + h[19] * 12, h[12]
frames, last, t0 = [], None, time.time()
while time.time() - t0 < seconds:
    d = b"".join(m[start + (Y + y) * line + X * 4 : start + (Y + y) * line + (X + W) * 4] for y in range(H))
    if d != last:
        frames.append((time.time(), d))
        last = d
    time.sleep(0.004)
for i, (t, d) in enumerate(frames):
    print(f"{i:3} {t - t0:6.3f} {t:.3f} {sum(d[1::4]) / (W * H):8.3f}")
if len(sys.argv) > 7 and frames:
    n = min(24, len(frames))
    pick = [frames[i * (len(frames) - 1) // max(n - 1, 1)][1] for i in range(n)]
    cols, rows = 4, []
    for g in range(0, n, cols):
        for y in range(H):
            r = b"".join(d[y * W * 4 : (y + 1) * W * 4] for d in pick[g : g + cols]).ljust(cols * W * 4, b"\xff")
            rows.append(b"\0" + b"".join(r[p + 2 : p + 3] + r[p + 1 : p + 2] + r[p : p + 1] for p in range(0, len(r), 4)))
    part = lambda k, b: struct.pack(">I", len(b)) + k + b + struct.pack(">I", zlib.crc32(k + b))
    open(sys.argv[7], "wb").write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", cols * W, len(rows), 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(b"".join(rows), 6)) + part(b"IEND", b""))
