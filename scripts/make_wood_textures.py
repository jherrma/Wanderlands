#!/usr/bin/env python3
"""Builds the log and planks face textures of the four tree types with MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). For each block
it makes a MaterialCraft graph of our own (one pixel processor and one
output, no library nodes or bundled presets), saves it as the editable
source `assets-src/textures/blocks/<block>.mcraft`, and exports the 16 by 16
pixel face texture `assets/textures/blocks/<block>.png`
(game-mechanics/ART-STYLE.md). It reuses the graph helpers of
`scripts/make_stone_textures.py`.

Every picture comes from fixed position hashes, so the same script always
draws the same picture:
- log side (`<tree>_log_side`): bark in strips that run along the log, each
  strip with its own tone, with dark furrows; the birch log has dark dashes
  across its pale bark;
- log top (`<tree>_log_top`), the two ends of the log: rings of light and
  dark wood around a dark pith, inside a rim of bark one pixel wide;
- planks: four boards, four pixels high, with a dark seam under each and one
  joint per board at a place of its own, and a fine grain along the board.
The look follows the tree descriptions of specification/BLOCKS.md (Trees):
the birch is pale, the beech smooth and grey, the pine dark. Colours were
picked by hand. Needs `materialcraft-cli` (TOOLS.md, MaterialCraft). Run it
from the repository root:

    python3 scripts/make_wood_textures.py
"""

import tempfile
from pathlib import Path

from make_stone_textures import OUT, SRC, Function, build

# tree type: (bark dark, bark light, furrow, planks dark, planks light, seam)
TREES = {
    "oak": ("#4a3620", "#6e5434", "#2e2214", "#8c6a3e", "#b48a54", "#5a4226"),
    "birch": ("#c8c4b8", "#ecebe4", "#3a3632", "#c8b482", "#e4d4a4", "#9a865a"),
    "beech": ("#7a7a74", "#a4a49c", "#58584f", "#b07e5e", "#d0a07c", "#7c563c"),
    "pine": ("#3a2418", "#563626", "#20140c", "#a0643a", "#c4844e", "#6a3e20"),
}


def log_function(tree: str) -> dict:
    """Bark: one tone per two-pixel strip, broken into short pieces down the
    strip, with dark furrows between some strips. The birch log has dark
    dashes across the bark instead of furrows, and the beech log has few
    furrows, so its bark looks smooth."""
    dark, light, furrow, *_ = TREES[tree]
    fn = Function()
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    strip = fn.floor(fn.mul(x, fn.f1(0.5)))
    piece = fn.floor(fn.mul(fn.add(y, fn.floor(fn.mul(fn.hash1(strip, 13.7), fn.f1(16.0)))), fn.f1(0.25)))
    tone = fn.steps(fn.hash1(fn.add(strip, fn.mul(piece, fn.f1(37.0))), 31.4), 3)
    grain = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    bark = fn.lerp(fn.colour(dark), fn.colour(light), fn.add(fn.mul(tone, fn.f1(0.7)), fn.mul(grain, fn.f1(0.3))))
    if tree == "birch":
        # A dash: two or three pixels wide, on a row picked per strip pair.
        pair = fn.floor(fn.mul(x, fn.f1(0.25)))
        row_hit = fn.is_zero_mod(fn.add(y, fn.floor(fn.mul(fn.hash1(pair, 57.3), fn.f1(16.0)))), 6)
        mark = fn.mul(row_hit, fn.chance(fn.hash1(fn.add(pair, fn.mul(y, fn.f1(5.0))), 7.1), 0.7))
    else:
        share = 0.2 if tree == "beech" else 0.55
        edge = fn.is_zero_mod(x, 2)
        mark = fn.mul(edge, fn.chance(fn.hash1(fn.add(strip, fn.mul(piece, fn.f1(37.0))), 3.3), share))
    return fn.result(fn.lerp(bark, fn.colour(furrow), mark))


def log_top_function(tree: str) -> dict:
    """The end of a log: rings around the middle of the face, one and a half
    pixels wide, each alternately light and dark wood, made a little uneven
    by a hash per pixel; a dark pith in the middle; and a rim of bark one
    pixel wide on the four edges, so the end meets the bark of the sides."""
    dark, light, furrow, wood_dark, wood_light, seam = TREES[tree]
    fn = Function()
    pixel = fn.pixel()
    centred = fn.add(pixel, fn.f2(-7.5, -7.5))
    distance = fn.node("sqrt", [fn.node("dot", [centred, centred])])
    wobble = fn.mul(fn.hash(pixel, (63.7, 10.3)), fn.f1(0.7))
    ring = fn.floor(fn.mul(fn.add(distance, wobble), fn.f1(1 / 1.5)))
    dark_ring = fn.is_zero_mod(ring, 2)
    grain = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    shade = fn.add(fn.mul(fn.sub(fn.f1(1.0), dark_ring), fn.f1(0.75)), fn.mul(grain, fn.f1(0.25)))
    wood = fn.lerp(fn.colour(wood_dark), fn.colour(wood_light), shade)
    # The pith: the four middle pixels (distance under 1).
    pith = fn.sub(fn.f1(1.0), fn.node("min", [fn.floor(distance), fn.f1(1.0)]))
    wood = fn.lerp(wood, fn.colour(seam), pith)
    # The rim: the outer row of pixels on every edge (7.5 from the middle).
    x = fn.node("abs", [fn.node("dot", [centred, fn.f2(1.0, 0.0)])])
    y = fn.node("abs", [fn.node("dot", [centred, fn.f2(0.0, 1.0)])])
    rim = fn.floor(fn.mul(fn.node("max", [x, y]), fn.f1(1 / 7.0)))
    bark_tone = fn.steps(fn.hash(pixel, (31.4, 57.9)), 3)
    bark = fn.lerp(fn.colour(dark), fn.colour(light), fn.mul(bark_tone, fn.f1(0.8)))
    if tree == "birch":
        bark = fn.lerp(bark, fn.colour(furrow), fn.chance(fn.hash(pixel, (7.1, 44.4)), 0.2))
    return fn.result(fn.lerp(wood, bark, rim))


def planks_function(tree: str) -> dict:
    """Four boards, each four pixels high: a dark seam on the bottom row of
    each board, one dark joint per board at a column picked per board, a tone
    per board piece and a grain along the board. Every period divides 16, so
    the face tiles."""
    *_, dark, light, seam = TREES[tree]
    fn = Function()
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    board = fn.floor(fn.mul(y, fn.f1(0.25)))
    joint_at = fn.floor(fn.mul(fn.hash1(board, 23.9), fn.f1(16.0)))
    shifted = fn.sub(x, joint_at)
    seam_row = fn.is_zero_mod(fn.add(y, fn.f1(1.0)), 4)
    joint_col = fn.is_zero_mod(fn.add(shifted, fn.f1(16.0)), 16)
    line = fn.sub(fn.add(seam_row, joint_col), fn.mul(seam_row, joint_col))
    # Left or right of the joint: a board piece with its own tone.
    side = fn.floor(fn.mul(fn.add(shifted, fn.f1(16.0)), fn.f1(1 / 16)))
    tone = fn.steps(fn.hash1(fn.add(board, fn.mul(side, fn.f1(37.0))), 41.1), 3)
    grain_cell = fn.add(fn.floor(fn.mul(x, fn.f1(0.25))), fn.mul(y, fn.f1(17.0)))
    grain = fn.steps(fn.hash1(grain_cell, 12.9898), 3)
    wood = fn.lerp(fn.colour(dark), fn.colour(light), fn.add(fn.mul(tone, fn.f1(0.6)), fn.mul(grain, fn.f1(0.4))))
    return fn.result(fn.lerp(wood, fn.colour(seam), line))


if __name__ == "__main__":
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for tree in TREES:
            build(f"{tree}_log_side", log_function(tree), Path(tmp))
            build(f"{tree}_log_top", log_top_function(tree), Path(tmp))
            build(f"{tree}_planks", planks_function(tree), Path(tmp))
