#!/usr/bin/env python3
"""Generate the Mafia Empire app icons (PNG sizes + Windows ICO).

Uses only the Python standard library. The mark follows UI_DESIGN_SYSTEM.md:
a gold crown on a burgundy rounded square with a thin gold border.
"""

import struct
import sys
import zlib
from pathlib import Path

TOP = (163, 22, 42)      # #A3162A
BOTTOM = (94, 15, 27)    # #5E0F1B
GOLD = (210, 165, 72)    # #D2A548
GOLD_DARK = (107, 81, 36)  # #6B5124
TRANSPARENT = (0, 0, 0, 0)

CROWN = [
    (0.24, 0.60), (0.19, 0.34), (0.35, 0.46), (0.50, 0.24),
    (0.65, 0.46), (0.81, 0.34), (0.76, 0.60),
]
CROWN_BASE = (0.22, 0.64, 0.78, 0.72)  # x0, y0, x1, y1


def in_polygon(x, y, points):
    inside = False
    count = len(points)
    for i in range(count):
        x1, y1 = points[i]
        x2, y2 = points[(i + 1) % count]
        if (y1 > y) != (y2 > y):
            x_cross = x1 + (y - y1) * (x2 - x1) / (y2 - y1)
            if x < x_cross:
                inside = not inside
    return inside


def in_rounded_rect(x, y, radius):
    if x < 0 or y < 0 or x > 1 or y > 1:
        return False
    cx = min(max(x, radius), 1 - radius)
    cy = min(max(y, radius), 1 - radius)
    return (x - cx) ** 2 + (y - cy) ** 2 <= radius * radius


def render(size):
    rows = []
    radius = 0.2
    border = max(1.5 / size, 0.018)
    for py in range(size):
        row = bytearray()
        for px in range(size):
            x = (px + 0.5) / size
            y = (py + 0.5) / size
            if not in_rounded_rect(x, y, radius):
                row.extend(TRANSPARENT)
                continue
            # Border ring.
            inner = in_rounded_rect(x, y, radius) and in_rounded_rect(
                (x - radius) / (1 - 2 * radius) * (1 - 2 * (radius - border)) + (radius - border),
                (y - radius) / (1 - 2 * radius) * (1 - 2 * (radius - border)) + (radius - border),
                radius - border,
            )
            if not inner:
                color = GOLD_DARK if size < 48 else GOLD
            else:
                t = y
                color = tuple(int(TOP[i] + (BOTTOM[i] - TOP[i]) * t) for i in range(3))
                crown = in_polygon(x, y, CROWN)
                bx0, by0, bx1, by1 = CROWN_BASE
                base = bx0 <= x <= bx1 and by0 <= y <= by1
                if crown or base:
                    color = GOLD
            row.extend((color[0], color[1], color[2], 255))
        rows.append(bytes(row))
    return rows


def png_bytes(size):
    rows = render(size)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    raw = b"".join(b"\x00" + row for row in rows)
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def ico_bytes(pngs):
    count = len(pngs)
    header = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    entries = b""
    data = b""
    for size, blob in pngs:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset)
        data += blob
        offset += len(blob)
    return header + entries + data


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "src-tauri" / "icons"
    out.mkdir(parents=True, exist_ok=True)

    plain = [(32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png"), (512, "icon.png")]
    for size, name in plain:
        (out / name).write_bytes(png_bytes(size))
        print(f"wrote {out / name} ({size}x{size})")

    ico_sizes = [16, 24, 32, 48, 64, 128, 256]
    ico = ico_bytes([(size, png_bytes(size)) for size in ico_sizes])
    (out / "icon.ico").write_bytes(ico)
    print(f"wrote {out / 'icon.ico'} ({', '.join(str(s) for s in ico_sizes)})")


if __name__ == "__main__":
    main()
