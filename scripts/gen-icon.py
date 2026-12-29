#!/usr/bin/env python3
"""Write a simple 512x512 app icon as an uncompressed-deflate PNG (no deps)."""
import struct, zlib
from pathlib import Path

W = H = 512
ROWS = []
for y in range(H):
    row = bytearray([0])  # filter type 0
    for x in range(W):
        # rounded-ish book glyph: background indigo, lighter page block
        inside = 96 <= x < 416 and 96 <= y < 416
        page = 136 <= x < 376 and 136 <= y < 376
        spine = inside and x < 156
        if not inside:
            rgba = (30, 27, 58, 255)
        elif page and not spine:
            rgba = (244, 241, 232, 255)
        elif spine:
            rgba = (89, 84, 168, 255)
        else:
            rgba = (60, 56, 120, 255)
        row += bytes(rgba)
    ROWS.append(bytes(row))
raw = b"".join(ROWS)

def chunk(tag, data):
    c = struct.pack(">I", len(data)) + tag + data
    return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

png = b"\x89PNG\r\n\x1a\n"
png += chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(raw, 9))
png += chunk(b"IEND", b"")
Path("src-tauri/icons/app-icon.png").write_bytes(png)
print("wrote src-tauri/icons/app-icon.png", len(png))
