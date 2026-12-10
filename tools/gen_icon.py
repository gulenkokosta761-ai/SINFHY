#!/usr/bin/env python3
"""Generate SINFHY icons (rounded gradient square with power ring) as PNG-in-ICO."""
import math
import struct
import zlib

VIOLET = (124, 58, 237)
CYAN = (6, 182, 212)
WHITE = (245, 248, 255)


def make_png(size: int) -> bytes:
    px = []
    cx = cy = size / 2
    r_out, r_in = 0.30 * size, 0.235 * size
    half = 0.032 * size
    for y in range(size):
        row = []
        for x in range(size):
            dx, dy = x - cx, y - cy
            dist = math.hypot(dx, dy)
            rad = math.degrees(math.atan2(dy, dx))
            t = (x + y) / (2 * size)
            base = tuple(round(VIOLET[i] + (CYAN[i] - VIOLET[i]) * t) for i in range(3))
            corner = 0.24 * size
            lx = min(x, size - 1 - x)
            ly = min(y, size - 1 - y)
            inside = lx >= 0 and ly >= 0 and (lx + ly >= corner or (lx >= corner or ly >= corner) or True)
            if lx < corner and ly < corner:
                inside = (corner - lx) ** 2 + (corner - ly) ** 2 <= corner ** 2
            else:
                inside = True
            gap = -80 <= rad <= -80 and False
            top_gap = rad < -55 and rad > -125
            bar = abs(dx) <= half and cy - 0.36 * size <= y <= cy + 0.04 * size
            ring = (r_in - half) <= dist <= (r_out + half) and not (top_gap and y < cy)
            if bar:
                c = WHITE
            elif ring:
                c = WHITE
            else:
                c = base
            alpha = 255 if inside else 0
            if inside and not (bar or ring):
                c = base
            row.append((c[0], c[1], c[2], alpha))
        px.append(row)

    raw = b"".join(b"\x00" + bytes(v for p in r for v in p) for r in px)

    def chunk(tag: bytes, data: bytes) -> bytes:
        c = tag + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c))

    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
    idat = chunk(b"IDAT", zlib.compress(raw, 9))
    return sig + ihdr + idat + chunk(b"IEND", b"")


def make_ico(images: list[tuple[int, bytes]]) -> bytes:
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = b""
    data = b""
    for size, blob in images:
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
        data += blob
    return header + entries + data


if __name__ == "__main__":
    import os

    out = os.path.join(os.path.dirname(__file__), "..", "src-tauri", "icons")
    os.makedirs(out, exist_ok=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    pngs = {s: make_png(s) for s in sizes}
    with open(os.path.join(out, "icon.ico"), "wb") as f:
        f.write(make_ico([(s, pngs[s]) for s in sizes]))
    for s in (32, 128, 256):
        with open(os.path.join(out, f"{s}x{s}.png" if s != 256 else "icon.png"), "wb") as f:
            f.write(pngs[s])
    print("icons written to", os.path.abspath(out))
