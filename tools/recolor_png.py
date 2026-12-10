#!/usr/bin/env python3
"""Recolor + resize icon PNGs (8-bit RGBA/GrayA) for bundling into the UI."""
import struct
import sys
import zlib


def read_png(path):
    d = open(path, "rb").read()
    assert d[:8] == b"\x89PNG\r\n\x1a\n"
    pos, idat, meta = 8, b"", {}
    while pos < len(d):
        ln = struct.unpack(">I", d[pos:pos + 4])[0]
        tag = d[pos + 4:pos + 8]
        data = d[pos + 8:pos + 8 + ln]
        if tag == b"IHDR":
            w, h, bd, ct, comp, filt, inter = struct.unpack(">IIBBBBB", data)
            meta = dict(w=w, h=h, bd=bd, ct=ct, inter=inter)
        elif tag == b"IDAT":
            idat += data
        elif tag == b"IEND":
            break
        pos += 12 + ln
    assert meta["bd"] == 8 and meta["inter"] == 0, "unsupported png"
    raw = zlib.decompress(idat)
    channels = {0: 1, 2: 3, 4: 2, 6: 4}[meta["ct"]]
    bpp = channels
    stride = meta["w"] * bpp
    out = bytearray(meta["h"] * stride)
    prev = bytearray(stride)
    pos = 0
    for y in range(meta["h"]):
        f = raw[pos]
        pos += 1
        line = bytearray(raw[pos:pos + stride])
        pos += stride
        if f == 1:
            for i in range(bpp, stride):
                line[i] = (line[i] + line[i - bpp]) & 0xFF
        elif f == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif f == 3:
            for i in range(stride):
                a = line[i - bpp] if i >= bpp else 0
                line[i] = (line[i] + ((a + prev[i]) >> 1)) & 0xFF
        elif f == 4:
            for i in range(stride):
                a = line[i - bpp] if i >= bpp else 0
                b = prev[i]
                c = prev[i - bpp] if i >= bpp else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 0xFF
        out[y * stride:(y + 1) * stride] = line
        prev = line
    px = [[tuple(line[i:i + channels]) for i in range(0, stride, bpp)] for line in
          (out[y * stride:(y + 1) * stride] for y in range(meta["h"]))]
    if meta["ct"] == 0:
        px = [[(p[0], p[0], p[0], 255) for p in row] for row in px]
    elif meta["ct"] == 2:
        px = [((*p, 255)) for row in px for p in row]
        px = [px[i * meta["w"]:(i + 1) * meta["w"]] for i in range(meta["h"])]
    elif meta["ct"] == 4:
        px = [[(p[0], p[0], p[0], p[1]) for p in row] for row in px]
    return px


def write_png(path, px):
    h, w = len(px), len(px[0])
    raw = b"".join(b"\x00" + bytes(v for p in row for v in p) for row in px)

    def chunk(tag, data):
        c = tag + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c))

    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
    return sig + ihdr + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def resize(px, size):
    h, w = len(px), len(px[0])
    out = []
    for y in range(size):
        sy0, sy1 = y * h // size, max((y + 1) * h // size, y * h // size + 1)
        row = []
        for x in range(size):
            sx0, sx1 = x * w // size, max((x + 1) * w // size, x * w // size + 1)
            r = g = b = a = n = 0
            for sy in range(sy0, sy1):
                for sx in range(sx0, sx1):
                    p = px[sy][sx]
                    r += p[0] * p[3]
                    g += p[1] * p[3]
                    b += p[2] * p[3]
                    a += p[3]
                    n += 1
            if a:
                row.append((r // a, g // a, b // a, a // n))
            else:
                row.append((0, 0, 0, 0))
        out.append(row)
    return out


def tint(px, rgb):
    return [[(rgb[0], rgb[1], rgb[2], p[3]) for p in row] for row in px]


if __name__ == "__main__":
    src, dst = sys.argv[1], sys.argv[2]
    size = int(sys.argv[3]) if len(sys.argv) > 3 else 128
    color = tuple(int(x) for x in sys.argv[4].split(",")) if len(sys.argv) > 4 else None
    px = read_png(src)
    if color:
        px = tint(px, color)
    if len(px) != size:
        px = resize(px, size)
    open(dst, "wb").write(write_png(dst, px))
    print("ok", dst)
