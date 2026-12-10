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
  tone, with dark gaps between some clumps; the beech crown is dense, so it
  has few gaps;
- pine needles: short slanted strokes, one per pixel row piece, on a dark
  ground.
The look follows the tree descriptions of specification/BLOCKS.md (Trees):
the birch crown is light, the beech crown dense, the pine dark. Colours were
picked by hand. Needs `materialcraft-cli` (TOOLS.md, MaterialCraft). Run it
from the repository root:

    python3 scripts/make_leaves_textures.py
"""

import tempfile
from pathlib import Path

from make_stone_textures import OUT, SRC, Function, build

# tree type: (leaf dark, leaf light, gap, share of clumps that are gaps, gap hash key)
TREES = {
    "oak": ("#2f5a1e", "#4e8a2e", "#16280c", 0.3, (7.7, 63.1)),
    "birch": ("#5e8c2c", "#94c050", "#2c4012", 0.3, (29.3, 11.9)),
    "beech": ("#24501c", "#3e7430", "#122a0c", 0.12, (53.9, 37.3)),
    "pine": ("#1e4632", "#3a7656", "#122a1e", 0.0, (0.0, 0.0)),
}


def broadleaf_function(tree: str) -> dict:
    """Clumps of two by two pixels with a tone each and a fine shade per
    pixel; some clumps are dark gaps. Every period divides 16, so the face
    tiles."""
    dark, light, gap, share, key = TREES[tree]
    fn = Function()
    pixel = fn.pixel()
    clump = fn.floor(fn.mul(pixel, fn.f2(0.5, 0.5)))
    tone = fn.steps(fn.hash(clump, (41.3, 17.9)), 3)
    shade = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    leaf = fn.lerp(fn.colour(dark), fn.colour(light), fn.add(fn.mul(tone, fn.f1(0.6)), fn.mul(shade, fn.f1(0.4))))
    hole = fn.chance(fn.hash(clump, key), share)
    return fn.result(fn.lerp(leaf, fn.colour(gap), hole))


def needles_function() -> dict:
    """Slanted needle strokes: a pixel is a needle where (x + y) falls on a
    stroke line, every fourth diagonal, shifted per four-pixel row band and
    broken into pieces; the rest is dark ground. Every period divides 16, so
    the face tiles."""
    dark, light, ground, *_ = TREES["pine"]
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
    soil = fn.lerp(fn.colour(ground), fn.colour(dark), fn.mul(shade, fn.f1(0.5)))
    return fn.result(fn.lerp(soil, green, needle))


if __name__ == "__main__":
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for tree in TREES:
            function = needles_function() if tree == "pine" else broadleaf_function(tree)
            build(f"{tree}_leaves", function, Path(tmp))
