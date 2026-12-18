#!/usr/bin/env python3
"""Writes the glass pane item texture.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). The glass pane is
a thin upright sheet of glass (specification/BLOCKS.md, Glass pane), so its
item shows a 16 by 16 pixel picture (game-mechanics/ART-STYLE.md) of an
upright sheet, taller than it is wide, on a clear background:
- a one pixel frame round the sheet, pale blue-white and fully opaque, the
  same colour as the edge of the glass block;
- a short diagonal glint near the sheet's upper left corner, white;
- every other pixel fully clear.
The square glass block shows a frame round the whole face, so the narrow
sheet tells the two items apart. Every pixel is fully clear or fully covered.
Uses only the standard library. Run it from the repository root:

    python3 scripts/make_glass_pane_icon.py
"""

import struct
import zlib
from pathlib import Path

OUT = Path("assets/textures/items/glass_pane.png")
SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels

FRAME = (196, 226, 236, 255)  # the sheet's edge: pale blue-white, opaque
GLINT = (255, 255, 255, 255)  # the diagonal highlight: white, opaque
CLEAR = (0, 0, 0, 0)

# The sheet: columns 4 to 11 and every row, so it stands taller than wide.
LEFT, RIGHT = 4, 11
# The glint: three pixels running down to the right, just inside the frame.
GLINT_PIXELS = {(6, 3), (7, 4), (8, 5)}


def colour(x: int, y: int) -> tuple[int, int, int, int]:
    if not LEFT <= x <= RIGHT:
        return CLEAR
    if x in (LEFT, RIGHT) or y in (0, SIZE - 1):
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
