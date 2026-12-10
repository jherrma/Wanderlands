#!/usr/bin/env python3
"""Writes the texture of the placeholder creature.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). The placeholder
creature is a plain box that stands in for real creatures until they have
models. Its texture is 16 by 16 pixels (game-mechanics/ART-STYLE.md: creature
textures are multiples of 16 pixels): a light square inside a darker rim, so
the edges of the box read clearly, with a few spots so the faces are not
flat. Colours were picked by hand. Uses only the standard library. Run it
from the repository root:

    python3 scripts/make_placeholder_creature_texture.py
"""

import struct
import zlib
from pathlib import Path

OUT = Path("assets/textures/mobs/placeholder_cube/skin.png")
SIZE = 16

RIM = (92, 58, 120)
BODY = (168, 128, 196)
SPOT = (132, 94, 162)
SPOTS = {(4, 4), (11, 5), (6, 10), (10, 11), (3, 12), (12, 2)}


def pixel(x: int, y: int) -> tuple[int, int, int]:
    if x in (0, SIZE - 1) or y in (0, SIZE - 1):
        return RIM
    if (x, y) in SPOTS:
        return SPOT
    return BODY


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
    rows = [
        b"".join(bytes((*pixel(x, y), 255)) for x in range(SIZE)) for y in range(SIZE)
    ]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(png(rows))


if __name__ == "__main__":
    main()
