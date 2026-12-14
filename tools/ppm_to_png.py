"""crop.py src.ppm dst.png x0 y0 x1 y1 k: crop a binary PPM (P6) and save it as PNG, scaled down by
the integer k (box filter). k=1 keeps the size."""
import struct
import sys
import zlib


def read_ppm(path):
    data = open(path, "rb").read()
    parts = []
    i = 0
    while len(parts) < 4:
        while data[i:i + 1].isspace():
            i += 1
        if data[i:i + 1] == b"#":
            while data[i:i + 1] != b"\n":
                i += 1
            continue
        j = i
        while not data[j:j + 1].isspace():
            j += 1
        parts.append(data[i:j])
        i = j
    i += 1
    assert parts[0] == b"P6"
    w, h = int(parts[1]), int(parts[2])
    return w, h, data[i:i + w * h * 3]


def write_png(path, w, h, rows):
    raw = b"".join(b"\x00" + bytes(r) for r in rows)

    def chunk(kind, body):
        c = struct.pack(">I", len(body)) + kind + body
        return c + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    open(path, "wb").write(png)


def main():
    src, dst = sys.argv[1], sys.argv[2]
    x0, y0, x1, y1, k = map(int, sys.argv[3:8])
    w, h, pix = read_ppm(src)
    x1, y1 = min(x1, w), min(y1, h)
    ow, oh = (x1 - x0) // k, (y1 - y0) // k
    rows = []
    for oy in range(oh):
        row = bytearray()
        for ox in range(ow):
            acc = [0, 0, 0]
            for dy in range(k):
                base = ((y0 + oy * k + dy) * w + x0 + ox * k) * 3
                for dx in range(k):
                    p = base + dx * 3
                    acc[0] += pix[p]
                    acc[1] += pix[p + 1]
                    acc[2] += pix[p + 2]
            n = k * k
            row += bytes((acc[0] // n, acc[1] // n, acc[2] // n))
        rows.append(row)
    write_png(dst, ow, oh, rows)


main()
