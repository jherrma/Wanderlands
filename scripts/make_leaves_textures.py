#!/usr/bin/env python3
"""Builds the leaves face textures of the four tree types with MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). For each tree
type it makes a MaterialCraft graph of our own (one pixel processor and one
output, no library nodes or bundled presets), saves it as the editable
source `assets-src/textures/blocks/<tree>_leaves.mcraft`, and exports the 16
by 16 pixel face texture `assets/textures/blocks/<tree>_leaves.png`
(game-mechanics/ART-STYLE.md). It reuses the graph helpers of
`scripts/make_stone_textures.py`.

Every picture comes from fixed position hashes, so the same script always
draws the same picture:
- oak, birch and beech leaves: clumps of two by two pixels, each with its own
  tone and a fine shade per pixel, with small ragged gaps of one to four
  pixels; a leaf pixel just under a gap is in shadow; the beech crown is
  dense, so it has few gaps;
- pine needles: short slanted strokes, one per pixel row piece, between dark
  twigs and gaps.
Every gap is fully clear and every other pixel fully covered, so the game
draws leaves cut out: the player sees through the gaps
(specification/BLOCKS.md, Block properties: leaves are transparent in part).
The look follows the tree descriptions of specification/BLOCKS.md (Trees):
the birch crown is light, the beech crown dense, the pine dark. Colours were
picked by hand. Needs `materialcraft-cli` (TOOLS.md, MaterialCraft). Run it
from the repository root:

    python3 scripts/make_leaves_textures.py
"""

import tempfile
from pathlib import Path

from make_stone_textures import OUT, SIZE, SRC, Function, build

# tree type: (leaf dark, leaf light, shadow or twig, how open the leaves are
# (the larger, the more gaps), gap hash key)
TREES = {
    "oak": ("#2f5a1e", "#4e8a2e", "#1c3a12", 0.38, (13.1, 71.7)),
    "birch": ("#5e8c2c", "#94c050", "#3c5c1a", 0.38, (29.3, 11.9)),
    "beech": ("#24501c", "#3e7430", "#16341a", 0.24, (53.9, 37.3)),
    "pine": ("#1e4632", "#3a7656", "#122a1e", 0.34, (41.9, 5.3)),
}


def wrap(fn: Function, v: int) -> int:
    """A pixel position moved back into the face, so a neighbour across an
    edge is the pixel on the far side: the face tiles."""
    return fn.sub(v, fn.mul(fn.floor(fn.mul(v, fn.f2(1 / SIZE, 1 / SIZE))), fn.f2(float(SIZE), float(SIZE))))


def open_at(fn: Function, pixel: int, share: float, key: tuple[float, float]) -> int:
    """1 where the pixel is a hole through the leaves, else 0. Holes gather
    where both the two by two clump and the pixel draw high, so they come as
    small ragged gaps of one to four pixels, not as single specks."""
    clump = fn.floor(fn.mul(pixel, fn.f2(0.5, 0.5)))
    mix = fn.add(
        fn.mul(fn.hash(clump, key), fn.f1(0.6)),
        fn.mul(fn.hash(pixel, (key[1], key[0])), fn.f1(0.4)),
    )
    return fn.chance(mix, share)


def clear(fn: Function) -> int:
    """No colour at all: the hole lets the view through."""
    return fn.node("const_float4", value={"t": "float4", "v": [0.0, 0.0, 0.0, 0.0]})


def broadleaf_function(tree: str) -> dict:
    """Clumps of two by two pixels with a tone each and a fine shade per
    pixel, in several greens; a leaf pixel under a hole is in shadow. Some
    pixels are holes, fully clear, through which the view and the light
    pass. Every period divides 16, so the face tiles."""
    dark, light, shadow, share, key = TREES[tree]
    fn = Function()
    pixel = fn.pixel()
    clump = fn.floor(fn.mul(pixel, fn.f2(0.5, 0.5)))
    tone = fn.steps(fn.hash(clump, (41.3, 17.9)), 3)
    shade = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    leaf = fn.lerp(fn.colour(dark), fn.colour(light), fn.add(fn.mul(tone, fn.f1(0.6)), fn.mul(shade, fn.f1(0.4))))
    above = wrap(fn, fn.sub(pixel, fn.f2(0.0, 1.0)))
    shaded = fn.lerp(leaf, fn.colour(shadow), open_at(fn, above, share, key))
    return fn.result(fn.lerp(shaded, clear(fn), open_at(fn, pixel, share, key)))


def needles_function() -> dict:
    """Slanted needle strokes: a pixel is a needle where (x + y) falls on a
    stroke line, every fourth diagonal, shifted per four-pixel row band and
    broken into pieces. Between the needles lie dark twigs, and holes, fully
    clear, through which the view and the light pass. Every period divides
    16, so the face tiles."""
    dark, light, ground, share, key = TREES["pine"]
    fn = Function()
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    band = fn.floor(fn.mul(y, fn.f1(0.25)))
    offset = fn.floor(fn.mul(fn.hash1(band, 19.3), fn.f1(4.0)))
    on_line = fn.is_zero_mod(fn.add(fn.add(x, y), offset), 4)
    piece = fn.floor(fn.mul(x, fn.f1(0.25)))
    shown = fn.chance(fn.hash1(fn.add(piece, fn.mul(band, fn.f1(5.0))), 33.7), 0.85)
    needle = fn.mul(on_line, shown)
    shade = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    green = fn.lerp(fn.colour(dark), fn.colour(light), shade)
    twig = fn.lerp(fn.colour(ground), fn.colour(dark), fn.mul(shade, fn.f1(0.5)))
    # Only the space between the needles opens: a needle is never cut.
    gap = fn.mul(open_at(fn, pixel, share, key), fn.sub(fn.f1(1.0), needle))
    between = fn.lerp(twig, clear(fn), gap)
    return fn.result(fn.lerp(between, green, needle))


if __name__ == "__main__":
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for tree in TREES:
            function = needles_function() if tree == "pine" else broadleaf_function(tree)
            build(f"{tree}_leaves", function, Path(tmp))
