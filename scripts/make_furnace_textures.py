#!/usr/bin/env python3
"""Builds the furnace face textures with MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). It reuses the
graph builder of `make_stone_textures.py`: for each face it makes a
MaterialCraft graph of our own (one pixel processor and one output, no
library nodes or bundled presets), saves it as the editable source
`assets-src/textures/blocks/<face>.mcraft`, and exports the 16 by 16 pixel
face texture `assets/textures/blocks/<face>.png`
(game-mechanics/ART-STYLE.md).

The faces:
- furnace: a panel of dressed grey stone in a dark frame, for the faces
  without the opening;
- furnace_front: the same panel with a dark, barred fire opening, for a cold
  furnace;
- furnace_front_lit: the opening full of fire, for a burning furnace
  (specification/BLOCKS.md, Furnace: it looks lit while it burns);
- furnace_top: the panel with a small square smoke vent behind a grate, for
  the top and the bottom.
Colours were picked by hand. Needs `materialcraft-cli` (TOOLS.md,
MaterialCraft). Run it from the repository root:

    python3 scripts/make_furnace_textures.py [face ...]

With face names, only those faces are built.
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from make_stone_textures import OUT, SRC, Function, build  # noqa: E402

# The opening of the front face, in whole pixels, ends included.
OPEN_X = (4, 11)
OPEN_Y = (8, 13)

# The smoke vent of the top face, in whole pixels, ends included.
VENT = (5, 10)


def at_least(fn: Function, v: int, a: int) -> int:
    """1 where the whole number `v` (0 to 15) is at least `a`, else 0."""
    return fn.floor(fn.mul(fn.add(fn.sub(v, a), fn.f1(32.0)), fn.f1(1 / 32)))


def between(fn: Function, v: int, lo: float, hi: float) -> int:
    """1 where the whole number `v` lies in lo..=hi, else 0."""
    return fn.mul(at_least(fn, v, fn.f1(lo)), at_least(fn, fn.f1(hi), v))


def either(fn: Function, a: int, b: int) -> int:
    """1 where `a` or `b` is 1 (both 0 or 1), else 0."""
    return fn.sub(fn.add(a, b), fn.mul(a, b))


def panel(fn: Function, pixel: int, x: int, y: int) -> int:
    """Dressed stone in two courses, framed by a dark rim with a light inner
    edge, so the furnace reads as one built block, not as cobblestone."""
    grain = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 4)
    course = fn.floor(fn.mul(y, fn.f1(0.125)))  # two courses of eight rows
    tone = fn.steps(fn.hash1(fn.add(course, fn.f1(3.0)), 61.7), 3)
    mixed = fn.add(fn.mul(grain, fn.f1(0.35)), fn.mul(tone, fn.f1(0.25)))
    # A light top row and a dark bottom row on each course.
    course_top = either(fn, between(fn, y, 1, 1), between(fn, y, 8, 8))
    course_bottom = either(fn, between(fn, y, 7, 7), between(fn, y, 14, 14))
    mixed = fn.add(fn.add(mixed, fn.mul(course_top, fn.f1(0.3))), fn.mul(course_bottom, fn.f1(-0.25)))
    rock = fn.lerp(fn.colour("#5a5a5e"), fn.colour("#a4a4a8"), mixed)
    inner = fn.mul(between(fn, x, 1, 14), between(fn, y, 1, 14))
    return fn.lerp(fn.colour("#2e2e32"), rock, inner)


def opening(fn: Function, x: int, y: int) -> int:
    """1 inside the fire opening of the front face, else 0."""
    return fn.mul(between(fn, x, *OPEN_X), between(fn, y, *OPEN_Y))


def lintel(fn: Function, x: int, y: int) -> int:
    """1 on the dark stone ring round the opening, else 0."""
    ring_x = between(fn, x, OPEN_X[0] - 1, OPEN_X[1] + 1)
    ring_y = between(fn, y, OPEN_Y[0] - 1, OPEN_Y[1] + 1)
    return fn.sub(fn.mul(ring_x, ring_y), opening(fn, x, y))


def coords(fn: Function) -> tuple[int, int, int]:
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    return pixel, x, y


def side_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    return fn.result(panel(fn, pixel, x, y))


def front_function(lit: bool) -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    face = fn.lerp(panel(fn, pixel, x, y), fn.colour("#3a3a3e"), lintel(fn, x, y))
    if lit:
        # Fire: yellow at the bottom, through orange to red at the top, each
        # pixel nudged by its own hash so the flames look ragged.
        height = fn.mul(fn.sub(fn.f1(float(OPEN_Y[1])), y), fn.f1(1 / (OPEN_Y[1] - OPEN_Y[0])))
        flicker = fn.mul(fn.steps(fn.hash(pixel, (39.71, 11.13)), 3), fn.f1(0.35))
        heat = fn.add(fn.mul(height, fn.f1(0.8)), flicker)
        low = fn.lerp(fn.colour("#fff2a0"), fn.colour("#ffb020"), fn.mul(heat, fn.f1(1.6)))
        fire = fn.lerp(low, fn.colour("#c83410"), fn.mul(fn.sub(heat, fn.f1(0.6)), fn.f1(2.0)))
        # Embers glow on the bottom row.
        ember = fn.mul(between(fn, y, OPEN_Y[1], OPEN_Y[1]), fn.chance(fn.hash(pixel, (7.7, 3.1)), 0.5))
        inside = fn.lerp(fire, fn.colour("#ff6018"), ember)
    else:
        # Cold: a dark hollow behind two iron bars.
        bars = either(fn, between(fn, x, 6, 6), between(fn, x, 9, 9))
        bars = fn.mul(bars, between(fn, y, OPEN_Y[0], OPEN_Y[1] - 1))
        hollow = fn.lerp(fn.colour("#141416"), fn.colour("#222226"), fn.steps(fn.hash(pixel, (39.71, 11.13)), 2))
        inside = fn.lerp(hollow, fn.colour("#4a4a50"), bars)
    return fn.result(fn.lerp(face, inside, opening(fn, x, y)))


def top_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    lo, hi = VENT
    ring = fn.mul(between(fn, x, lo - 1, hi + 1), between(fn, y, lo - 1, hi + 1))
    vent = fn.mul(between(fn, x, lo, hi), between(fn, y, lo, hi))
    face = fn.lerp(panel(fn, pixel, x, y), fn.colour("#3a3a3e"), fn.sub(ring, vent))
    # A soot-dark hollow crossed by an iron grate, one bar each way.
    grate = either(fn, between(fn, x, 7, 8), between(fn, y, 7, 8))
    hollow = fn.lerp(fn.colour("#141416"), fn.colour("#222226"), fn.steps(fn.hash(pixel, (23.19, 47.83)), 2))
    inside = fn.lerp(hollow, fn.colour("#4a4a50"), grate)
    return fn.result(fn.lerp(face, inside, vent))


if __name__ == "__main__":
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    functions = {
        "furnace": side_function(),
        "furnace_front": front_function(lit=False),
        "furnace_front_lit": front_function(lit=True),
        "furnace_top": top_function(),
    }
    wanted = sys.argv[1:] or list(functions)
    unknown = [name for name in wanted if name not in functions]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            build(name, functions[name], Path(tmp))
