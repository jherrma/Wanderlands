#!/usr/bin/env python3
"""Writes every block texture and the crack stages from `block_art.py`.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Uses only the Python standard
library. It first checks each picture: its size, its letters and, for the faces of natural
materials, the rules for marks of game-mechanics/ART-STYLE.md (Block textures: look), measured
across the edges, because a face repeats. It writes `assets/textures/blocks/<name>.png` and
`assets/textures/env/crack_<stage>.png`. Run it from anywhere:

    python3 assets-src/textures/make_block_textures.py
"""

import struct
import sys
import zlib
from pathlib import Path

from block_art import PICTURES, SIZE, Picture, crack_pictures

TEXTURES = Path(__file__).resolve().parents[2] / "assets/textures"


def marks(picture: Picture) -> list[set[tuple[int, int]]]:
    """The marks of a natural face: pixels of one tone that touch, across the edges too."""
    left = {
        (x, y) for y in range(SIZE) for x in range(SIZE) if picture.rows[y][x] != picture.natural
    }
    found = []
    while left:
        todo = [left.pop()]
        mark = set(todo)
        for x, y in todo:
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                near = ((x + dx) % SIZE, (y + dy) % SIZE)
                if near in left and picture.rows[near[1]][near[0]] == picture.rows[y][x]:
                    left.remove(near)
                    mark.add(near)
                    todo.append(near)
        found.append(mark)
    return found


def gap(a: set[tuple[int, int]], b: set[tuple[int, int]]) -> int:
    """How many pixels lie between two marks, level, upright or at a corner."""

    def apart(p: int, q: int) -> int:
        return min((p - q) % SIZE, (q - p) % SIZE)

    return min(max(apart(x, u), apart(y, v)) for x, y in a for u, v in b) - 1


def problems(name: str, picture: Picture) -> list[str]:
    if len(picture.rows) != SIZE or any(len(row) != SIZE for row in picture.rows):
        return [f"{name}: not {SIZE} by {SIZE}: {[len(row) for row in picture.rows]}"]
    unknown = set("".join(picture.rows)) - set(picture.colours) - {"."}
    if unknown:
        return [f"{name}: letters without a colour: {sorted(unknown)}"]
    if not picture.natural:
        return []
    found = []
    share = "".join(picture.rows).count(picture.natural) / SIZE**2
    if share < 0.8:
        found.append(f"{name}: the base tone covers only {share:.0%}")
    all_marks = marks(picture)
    for i, mark in enumerate(all_marks):
        at = min(mark, key=lambda p: (p[1], p[0]))
        width, height = len({x for x, _ in mark}), len({y for _, y in mark})
        if len(mark) != width * height or not 2 <= len(mark) <= 12:
            found.append(f"{name}: the mark at {at} is not a rectangle of 2 to 12 pixels")
        for other in all_marks[:i]:
            if gap(mark, other) < 2:
                to = min(other, key=lambda p: (p[1], p[0]))
                found.append(f"{name}: the marks at {at} and {to} are less than 2 pixels apart")
    return found


def png_file(pixels: bytes, size: int, height: int | None = None) -> bytes:
    """An 8 bit RGBA PNG of `pixels`, `size` pixels wide and `height` high, by default as high as
    wide."""

    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = b"".join(b"\x00" + pixels[at : at + 4 * size] for at in range(0, len(pixels), 4 * size))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, height or size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def png(picture: Picture) -> bytes:
    colours = [picture.colour(x, y) for y in range(SIZE) for x in range(SIZE)]
    pixels = b"".join(bytes.fromhex(colour.lstrip("#").ljust(8, "F")) for colour in colours)
    return png_file(pixels, SIZE)


def main() -> None:
    files = {f"blocks/{name}.png": picture for name, picture in PICTURES.items()}
    files |= {f"env/{name}.png": picture for name, picture in crack_pictures().items()}
    found = [line for name, picture in files.items() for line in problems(name, picture)]
    if found:
        sys.exit("\n".join(found))
    for name, picture in files.items():
        path = TEXTURES / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(png(picture))
    print(f"wrote {len(files)} textures to {TEXTURES}")


if __name__ == "__main__":
    main()
