#!/usr/bin/env python3
"""Builds the icons of the health bar, the hunger bar and the row of air
bubbles.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). The icons are
drawn in code and written as 16 by 16 pixel PNG files (8 bit sRGB with alpha,
fully clear around the shape) to `assets/ui/icons/<name>@16.png`, using only
the standard library. Each bar has three icons: full, half (the left half of
the shape full, the rest empty) and empty (the outline alone). The hunger bar
has the same three again with the saturation border.

The icons:
- heart_*: a heart with a dark red edge, red fill and a little
  shine on the upper left.
- hunger_*: a loaf of bread seen from the side, with a brown edge, a tan
  crust and three light cuts across the top.
- hunger_*_saturated: the same loaf with a thicker yellow-brown edge, two
  pixels wide, for an icon of the hunger bar that has saturation on it
  (`specification/PLAYER.md`, Hunger).
- air_bubble: a round bubble with a blue edge, a pale see-through blue
  fill and a little white shine on the upper left, for the row of air
  bubbles (`specification/PLAYER.md`, Air). It has no half or empty form.
- air_bubble_burst: eight small light-blue sparks in a ring, the picture of
  a bubble that is used up.
Colours were picked by hand.

Run it from the repository root:

    python3 scripts/make_hud_icons.py
"""

import struct
import zlib
from pathlib import Path

OUT = Path("assets/ui/icons")
SIZE = 16
# The columns up to and including this one are the filled part of a half icon.
HALF_LAST_COLUMN = 7

Pixel = tuple[int, int, int, int]
CLEAR: Pixel = (0, 0, 0, 0)

# `X` marks a pixel of the shape; row 0 is the top row.
HEART_SHAPE = [
    "................",
    "..XXXX....XXXX..",
    ".XXXXXX..XXXXXX.",
    "XXXXXXXXXXXXXXXX",
    "XXXXXXXXXXXXXXXX",
    "XXXXXXXXXXXXXXXX",
    "XXXXXXXXXXXXXXXX",
    ".XXXXXXXXXXXXXX.",
    ".XXXXXXXXXXXXXX.",
    "..XXXXXXXXXXXX..",
    "...XXXXXXXXXX...",
    "....XXXXXXXX....",
    ".....XXXXXX.....",
    "......XXXX......",
    ".......XX.......",
    "................",
]
LOAF_SHAPE = [
    "................",
    "................",
    "................",
    "....XXXXXXXX....",
    "..XXXXXXXXXXXX..",
    ".XXXXXXXXXXXXXX.",
    "XXXXXXXXXXXXXXXX",
    "XXXXXXXXXXXXXXXX",
    "XXXXXXXXXXXXXXXX",
    "XXXXXXXXXXXXXXXX",
    ".XXXXXXXXXXXXXX.",
    "..XXXXXXXXXXXX..",
    "....XXXXXXXX....",
    "................",
    "................",
    "................",
]

BUBBLE_SHAPE = [
    "................",
    "................",
    ".....XXXXXX.....",
    "....XXXXXXXX....",
    "...XXXXXXXXXX...",
    "..XXXXXXXXXXXX..",
    "..XXXXXXXXXXXX..",
    "..XXXXXXXXXXXX..",
    "..XXXXXXXXXXXX..",
    "..XXXXXXXXXXXX..",
    "..XXXXXXXXXXXX..",
    "...XXXXXXXXXX...",
    "....XXXXXXXX....",
    ".....XXXXXX.....",
    "................",
    "................",
]
# Every pixel of the sparks is an edge pixel, so the burst is drawn in its
# edge colour alone.
BURST_SHAPE = [
    "................",
    ".......XX.......",
    "..X....XX....X..",
    "...X........X...",
    "................",
    "................",
    "................",
    ".XX..........XX.",
    ".XX..........XX.",
    "................",
    "................",
    "................",
    "...X........X...",
    "..X....XX....X..",
    ".......XX.......",
    "................",
]

SHINE = (255, 160, 170, 255)
CUT = (240, 200, 130, 255)
HEART = {
    "edge": (110, 14, 28, 255),
    "fill": (214, 40, 57, 255),
    "empty": (40, 14, 22, 170),
    "marks": {(2, 3): SHINE, (3, 3): SHINE, (2, 4): SHINE},
}
LOAF = {
    "edge": (107, 63, 20, 255),
    "fill": (200, 136, 58, 255),
    "empty": (44, 31, 20, 170),
    "marks": {
        (x + step, 8 - step): CUT for x in (4, 7, 10) for step in range(3)
    },
}
SATURATED_LOAF = {**LOAF, "edge": (222, 168, 24, 255), "edge_width": 2}
BUBBLE_SHINE = (235, 248, 255, 255)
BUBBLE = {
    "edge": (38, 108, 186, 255),
    "fill": (150, 205, 245, 200),
    "empty": CLEAR,
    "marks": {(5, 4): BUBBLE_SHINE, (4, 5): BUBBLE_SHINE, (4, 6): BUBBLE_SHINE},
}
BURST = {"edge": (170, 220, 250, 255), "fill": CLEAR, "empty": CLEAR, "marks": {}}


def inside(shape: list[str], x: int, y: int) -> bool:
    return 0 <= x < SIZE and 0 <= y < SIZE and shape[y][x] == "X"


def is_edge(shape: list[str], x: int, y: int, width: int) -> bool:
    """A pixel of the shape with a pixel outside it at most `width` steps away
    in a straight line (not diagonal)."""
    return any(
        not inside(shape, x + dx * step, y + dy * step)
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
        for step in range(1, width + 1)
    )


def icon(shape: list[str], look: dict, amount: str) -> list[list[Pixel]]:
    """The rows of an icon: `amount` is "full", "half" or "empty"."""
    rows = []
    for y in range(SIZE):
        row = []
        for x in range(SIZE):
            if not inside(shape, x, y):
                row.append(CLEAR)
                continue
            if is_edge(shape, x, y, look.get("edge_width", 1)):
                row.append(look["edge"])
                continue
            filled = amount == "full" or (amount == "half" and x <= HALF_LAST_COLUMN)
            if not filled:
                row.append(look["empty"])
            else:
                row.append(look["marks"].get((x, y), look["fill"]))
        rows.append(row)
    return rows


def png(rows: list[list[Pixel]]) -> bytes:
    """An 8 bit RGBA PNG of the rows, no interlacing, no filtering."""

    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = b"".join(b"\x00" + bytes(c for pixel in row for c in pixel) for row in rows)
    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, shape, look, kind in (
        ("heart", HEART_SHAPE, HEART, ""),
        ("hunger", LOAF_SHAPE, LOAF, ""),
        ("hunger", LOAF_SHAPE, SATURATED_LOAF, "_saturated"),
    ):
        for amount in ("full", "half", "empty"):
            path = OUT / f"{name}_{amount}{kind}@{SIZE}.png"
            path.write_bytes(png(icon(shape, look, amount)))
            print(f"wrote {path}")
    for name, shape, look in (
        ("air_bubble", BUBBLE_SHAPE, BUBBLE),
        ("air_bubble_burst", BURST_SHAPE, BURST),
    ):
        path = OUT / f"{name}@{SIZE}.png"
        path.write_bytes(png(icon(shape, look, "full")))
        print(f"wrote {path}")


if __name__ == "__main__":
    main()
