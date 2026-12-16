#!/usr/bin/env python3
"""Builds the pictures of grass, high grass and the small flowers with
MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). For each plant
it makes a MaterialCraft graph of our own (one pixel processor and one
output, no library nodes or bundled presets), saves it as the editable
source `assets-src/textures/blocks/<plant>.mcraft`, and exports the 16 by 16
pixel picture `assets/textures/blocks/<plant>.png`
(game-mechanics/ART-STYLE.md). It reuses the graph helpers of
`scripts/make_stone_textures.py`.

A plant is drawn as two crossed upright pictures (game-mechanics/BLOCKS.md,
Blocks: plants), so every picture is clear where the plant is not: the game
draws it cut out, and the blocks behind show through.
- grass: a low tuft of blades in the lower half of the picture;
- high grass: taller blades that reach up to the top;
- each flower: a stem with leaves and a bloom of its own shape and colours,
  drawn by hand as a small pixel map below, one letter per pixel; each letter
  is a colour, shaded per pixel by a fixed position hash.
The blades come from fixed position hashes, so the same script always draws
the same picture. Colours were picked by hand. Needs `materialcraft-cli`
(TOOLS.md, MaterialCraft). Run it from the repository root, naming the
textures to build, or none to build them all:

    python3 scripts/make_plant_textures.py [name ...]
"""

import sys
import tempfile
from pathlib import Path

from make_stone_textures import OUT, SIZE, SRC, Function, build

# A whole number v is at most k (both whole, |v - k| below WIDE): 1, else 0.
WIDE = 1024.0


def at_most(fn: Function, v: int, k: float) -> int:
    return fn.floor(fn.add(fn.f1(1.0), fn.mul(fn.sub(fn.f1(k), v), fn.f1(1 / WIDE))))


def at_least(fn: Function, v: int, k: float) -> int:
    return fn.floor(fn.add(fn.f1(1.0), fn.mul(fn.sub(v, fn.f1(k)), fn.f1(1 / WIDE))))


def between(fn: Function, v: int, low: float, high: float) -> int:
    return fn.mul(at_least(fn, v, low), at_most(fn, v, high))


def clear(fn: Function) -> int:
    """No colour at all: the view passes through."""
    return fn.node("const_float4", value={"t": "float4", "v": [0.0, 0.0, 0.0, 0.0]})


def coords(fn: Function) -> tuple[int, int, int]:
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    return pixel, x, y


# Blades: (dark, light, least height, most height, share of columns with a
# blade, hash key). Heights are in pixels from the bottom of the picture.
BLADES = {
    "grass": ("#2f5c1e", "#78aa44", 3, 8, 0.45, 17.3),
    "high_grass": ("#2c5a1c", "#80b44a", 7, 15, 0.4, 31.7),
}


def blades_function(name: str) -> dict:
    """Two layers of thin blades, one leaning right as it rises and one
    leaning left, each blade one pixel wide with a height of its own, darker
    at its foot and lighter at its tip. Everything else is clear."""
    dark, light, least, most, share, key = BLADES[name]
    fn = Function()
    pixel, x, y = coords(fn)
    out = clear(fn)
    rise = fn.sub(fn.f1(SIZE - 1.0), y)  # 0 at the bottom row, 15 at the top
    for layer, (lean, k) in enumerate(((0.25, key), (-0.2, key + 7.7))):
        # The column the blade through this pixel stands on at the bottom.
        foot = fn.sub(x, fn.floor(fn.mul(rise, fn.f1(lean))))
        has = fn.chance(fn.hash1(fn.add(foot, fn.f1(3.0)), k), share)
        spread = fn.mul(fn.hash1(fn.add(foot, fn.f1(11.0)), k + 1.3), fn.f1(most - least + 1.0))
        height = fn.add(fn.f1(float(least)), fn.floor(spread))
        # A pixel is blade while it lies below the blade's tip.
        below_tip = at_most(fn, fn.sub(rise, height), -1.0)
        inside = between(fn, foot, 1.0, SIZE - 2.0)
        blade = fn.mul(fn.mul(has, below_tip), inside)
        # Lighter towards the tip of each blade, with a tone per blade.
        up = fn.mul(rise, fn.f1(1.0 / most))
        tone = fn.mul(fn.hash1(fn.add(foot, fn.f1(5.0 + layer)), k + 2.9), fn.f1(0.35))
        colour = fn.lerp(fn.colour(dark), fn.colour(light), fn.add(fn.mul(up, fn.f1(0.65)), tone))
        out = fn.lerp(out, colour, blade)
    return fn.result(out)


# The lower part of a flower: its stem and two leaves, rows 8 to 15. 'g' is
# the stem, 'L' a leaf.
STEM = [
    ".......g........",
    ".......g........",
    ".......g..L.....",
    "...L...g.LL.....",
    "...LL..gLL......",
    "....LL.gL.......",
    ".....LLg........",
    ".......g........",
]


def bloom(*rows: str) -> list[str]:
    """A bloom of up to eight rows, set above the stem."""
    top = ["." * SIZE] * (8 - len(rows))
    return top + list(rows) + STEM


# Each flower: its pixel map, top row first, and its colours by letter:
# (dark, light), the pixel's own hash picks a shade between them.
GREEN = {"g": ("#36682a", "#46782e"), "L": ("#4a8a2c", "#66a43c")}


def tulip(dark: str, light: str, deep: str) -> tuple[list[str], dict]:
    rows = bloom(
        ".....C.C.C......",
        ".....CCcCC......",
        ".....CcCCC......",
        ".....CCCcC......",
        "......CCC.......",
        ".......g........",
    )
    return rows, {"C": (dark, light), "c": (deep, deep)}


FLOWERS = {
    "dandelion": (
        bloom(
            "......yyy.......",
            ".....yYYYy......",
            ".....YYoYY......",
            ".....yYYYy......",
            "......yyy.......",
            ".......g........",
        ),
        {"y": ("#e2aa14", "#eebc22"), "Y": ("#f6d434", "#fde25c"), "o": ("#d8900e", "#e09a14")},
    ),
    "poppy": (
        bloom(
            "......rrr.......",
            "....rrRRRrr.....",
            "....rRRkRRr.....",
            "....rRkkkRr.....",
            ".....rRRRr......",
            ".......g........",
        ),
        {"r": ("#9c1a16", "#b0221c"), "R": ("#d43028", "#e64838"), "k": ("#1e1616", "#2c2020")},
    ),
    "azure_bluet": (
        [
            "." * SIZE,
            "." * SIZE,
            "." * SIZE,
            "." * SIZE,
            "....w.....w.....",
            "...wyw...wyw....",
            "....w..w..w.....",
            "....g.wyw.g.....",
            "....g..w..g.....",
            ".....g.g.g......",
            ".....g.g.g......",
            "......ggg.......",
            "..L...ggg...L...",
            "...LL.ggg.LL....",
            ".....LLgLL......",
            ".......g........",
        ],
        {"w": ("#d6deee", "#f0f4fc"), "y": ("#e4bc1c", "#f2d03a")},
    ),
    "red_tulip": tulip("#c42626", "#dc3c32", "#961a1a"),
    "orange_tulip": tulip("#dc6a1e", "#f08634", "#b85416"),
    "white_tulip": tulip("#e2e2da", "#f8f8f2", "#c4c8bc"),
    "pink_tulip": tulip("#e284aa", "#f2a4c4", "#c66290"),
    "oxeye_daisy": (
        bloom(
            ".......w........",
            "....w..w..w.....",
            ".....wyyyw......",
            "...wwwyyywww....",
            ".....wyyyw......",
            "....w..w..w.....",
            ".......g........",
        ),
        {"w": ("#e4e4dc", "#fafaf4"), "y": ("#e6b81c", "#f4cc34")},
    ),
    "cornflower": (
        bloom(
            "....b..b..b.....",
            ".....bbbbb......",
            "...bbBBpBBbb....",
            ".....bbbbb......",
            "....b..b..b.....",
            ".......g........",
        ),
        {"b": ("#3452c8", "#4466de"), "B": ("#5a82ee", "#7498f8"), "p": ("#4a2e96", "#5a3aa8")},
    ),
}


def map_function(rows: list[str], colours: dict) -> dict:
    """The pixel map drawn run by run: each run of one letter in a row is a
    small box, coloured by its letter and shaded per pixel. '.' is clear."""
    assert len(rows) == SIZE and all(len(row) == SIZE for row in rows), rows
    colours = {**GREEN, **colours}
    fn = Function()
    pixel, x, y = coords(fn)
    shade = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    paint = {
        letter: fn.lerp(fn.colour(dark), fn.colour(light), shade)
        for letter, (dark, light) in colours.items()
    }
    out = clear(fn)
    for row, line in enumerate(rows):
        on_row = between(fn, y, row, row)
        start = 0
        while start < SIZE:
            letter = line[start]
            end = start
            while end + 1 < SIZE and line[end + 1] == letter:
                end += 1
            if letter != ".":
                box = fn.mul(on_row, between(fn, x, start, end))
                out = fn.lerp(out, paint[letter], box)
            start = end + 1
    return fn.result(out)


if __name__ == "__main__":
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    functions = {name: blades_function(name) for name in BLADES}
    for name, (rows, colours) in FLOWERS.items():
        functions[name] = map_function(rows, colours)
    wanted = sys.argv[1:] or list(functions)
    unknown = [name for name in wanted if name not in functions]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            build(name, functions[name], Path(tmp))
