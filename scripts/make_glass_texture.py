#!/usr/bin/env python3
"""Writes the glass block face texture.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). The glass block
is clear inside with a visible edge (specification/BLOCKS.md, Glass block), so
its face is a 16 by 16 pixel picture (game-mechanics/ART-STYLE.md) with:
- a one pixel frame round the face, pale blue-white and fully opaque, so the
  edge of every glass block can be seen;
- a short diagonal glint near the upper left corner, white and fully opaque;
- every other pixel fully clear, so the game draws the face cut out and the
  player sees through the glass.
Every pixel is fully clear or fully covered, as the game draws the face with a
hard cut (like leaves). The colours were picked by hand. Uses only the
standard library. Run it from the repository root:

    python3 scripts/make_glass_texture.py
"""

import struct
import zlib
from pathlib import Path

OUT = Path("assets/textures/blocks/glass.png")
SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face

FRAME = (196, 226, 236, 255)  # the one pixel edge: pale blue-white, opaque
GLINT = (255, 255, 255, 255)  # the diagonal highlight: white, opaque
CLEAR = (0, 0, 0, 0)

# The glint: three pixels running down to the right, just inside the frame.
GLINT_PIXELS = {(3, 3), (4, 4), (5, 5)}


def colour(x: int, y: int) -> tuple[int, int, int, int]:
    if x in (0, SIZE - 1) or y in (0, SIZE - 1):
        return FRAME
    if (x, y) in GLINT_PIXELS:
        return GLINT
    return CLEAR


def png(rows: list[bytes]) -> bytes:
    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)  # 8 bit RGBA
    raw = b"".join(b"\x00" + row for row in rows)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main() -> None:
    rows = [b"".join(bytes(colour(x, y)) for x in range(SIZE)) for y in range(SIZE)]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(png(rows))
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
