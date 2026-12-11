#!/usr/bin/env python3
"""Writes the crack textures shown while a block is being broken.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). A break shows 15
crack stages (game-mechanics/BREAKING-TIMES.md, Break progress), drawn over
the faces of the block, so each stage is a 16 by 16 pixel picture
(game-mechanics/ART-STYLE.md) that is clear where there is no crack.

One crack network is drawn once: a few main branches that wander out from
near the middle of the face, each with short side branches. Every crack pixel
gets the step at which the crack reaches it, counted from the middle, and the
pixels are put in that order. Stage k shows the first k fifteenths of them,
rounded up, so every stage holds the whole crack of the stage before it and
grows from the middle towards the edges. Each crack pixel is dark and mostly
opaque; the pixel just below it, where it is not itself a crack, gets a faint
light edge, so the crack looks cut into the face. The branches come from a
fixed seeded generator, so the script always draws the same pictures. Colours
and sizes were picked by hand. Uses only the standard library. Run it from the
repository root:

    python3 scripts/make_crack_textures.py
"""

import math
import struct
import zlib
from pathlib import Path

OUT = Path("assets/textures/env")
SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face
STAGES = 15  # game-mechanics/BREAKING-TIMES.md, Break progress: Stages

CRACK = (22, 17, 13, 215)  # the crack itself: dark, mostly opaque
EDGE = (236, 230, 218, 70)  # the light edge below a crack pixel: faint
CLEAR = (0, 0, 0, 0)

START = (7.5, 8.5)  # where the crack begins, near the middle of the face
# Main branches: the direction each leaves the start in, in degrees, and how
# many steps it takes. Side branches: (main branch, step it leaves at, turn
# in degrees, steps).
MAIN = [(20, 11), (115, 9), (200, 11), (290, 10)]
SIDE = [(0, 5, -50, 4), (1, 4, 55, 3), (2, 6, 45, 4), (3, 4, -50, 4), (0, 8, 45, 3), (2, 3, -55, 3)]
WOBBLE = 24.0  # how far, in degrees, each step may turn from the last


class Seeded:
    """A small linear congruential generator with a fixed seed."""

    def __init__(self, seed: int) -> None:
        self.state = seed

    def unit(self) -> float:
        """The next number in [-1, 1)."""
        self.state = (self.state * 1103515245 + 12345) % 2**31
        return self.state / 2**30 - 1.0


def walk(start: tuple[float, float], angle: float, steps: int, rng: Seeded) -> list[tuple[int, int]]:
    """The pixels a branch crosses, one step of one pixel at a time, turning a
    little at each step. Stops at the edge of the face."""
    x, y = start
    pixels = []
    for _ in range(steps):
        angle += rng.unit() * WOBBLE
        x += math.cos(math.radians(angle))
        y -= math.sin(math.radians(angle))
        pixel = (math.floor(x), math.floor(y))
        if not (0 <= pixel[0] < SIZE and 0 <= pixel[1] < SIZE):
            break
        pixels.append(pixel)
    return pixels


def crack_order() -> list[tuple[int, int]]:
    """Every crack pixel, in the order the crack reaches it."""
    rng = Seeded(395)
    reached: dict[tuple[int, int], tuple[int, int]] = {}  # pixel: (step, order)

    def reach(pixel: tuple[int, int], step: int) -> None:
        if pixel not in reached or reached[pixel][0] > step:
            reached[pixel] = (step, len(reached))

    reach((math.floor(START[0]), math.floor(START[1])), 0)
    branches = []
    for angle, steps in MAIN:
        path = walk(START, angle, steps, rng)
        branches.append((angle, path))
        for step, pixel in enumerate(path, start=1):
            reach(pixel, step)
    for main, at, turn, steps in SIDE:
        angle, path = branches[main]
        if at > len(path):
            continue
        x, y = path[at - 1]
        for step, pixel in enumerate(walk((x + 0.5, y + 0.5), angle + turn, steps, rng), start=at + 1):
            reach(pixel, step)
    return sorted(reached, key=lambda pixel: reached[pixel])


def stage_pixels(order: list[tuple[int, int]], stage: int) -> set[tuple[int, int]]:
    """The crack pixels of `stage`: the first `stage` fifteenths, rounded up."""
    return set(order[: -(-len(order) * stage // STAGES)])


def picture(crack: set[tuple[int, int]]) -> list[bytes]:
    def colour(x: int, y: int) -> tuple[int, int, int, int]:
        if (x, y) in crack:
            return CRACK
        if (x, y - 1) in crack:
            return EDGE
        return CLEAR

    return [b"".join(bytes(colour(x, y)) for x in range(SIZE)) for y in range(SIZE)]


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
    order = crack_order()
    if len(order) < STAGES:
        raise SystemExit(f"the crack has {len(order)} pixels, fewer than {STAGES} stages")
    OUT.mkdir(parents=True, exist_ok=True)
    for stage in range(1, STAGES + 1):
        path = OUT / f"crack_{stage}.png"
        path.write_bytes(png(picture(stage_pixels(order, stage))))
        print(f"wrote {path}")


if __name__ == "__main__":
    main()
