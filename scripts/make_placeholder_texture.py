#!/usr/bin/env python3
"""Writes the placeholder grass block texture, a 16 by 16 pixel PNG.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). It uses only
the Python standard library and is deterministic: the same script always
writes the same file. Run it from the repository root:

    python3 scripts/make_placeholder_texture.py
"""

import struct
import zlib
from pathlib import Path

SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face
OUT = Path("assets/textures/grass_block.png")

# A few shades of green, picked by hand for this placeholder.
SHADES = [
    (78, 140, 52),
    (88, 154, 58),
    (98, 166, 64),
    (70, 128, 46),
]


def shade(x: int, y: int) -> tuple[int, int, int]:
    """A fixed, noisy-looking pattern from a small integer hash."""
    h = (x * 73856093) ^ (y * 19349663)
    h = (h ^ (h >> 13)) * 0x5BD1E995
    return SHADES[(h >> 7) % len(SHADES)]


def chunk(kind: bytes, data: bytes) -> bytes:
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))


def png() -> bytes:
    rows = b""
    for y in range(SIZE):
        rows += b"\x00"  # filter type: none
        for x in range(SIZE):
            rows += bytes(shade(x, y))
    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 2, 0, 0, 0)  # 8-bit RGB
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


if __name__ == "__main__":
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(png())
    print(f"wrote {OUT}")
