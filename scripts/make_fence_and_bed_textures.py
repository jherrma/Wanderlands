#!/usr/bin/env python3
"""Builds the face textures of the fence, the fence gate and the bed with MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). It reuses the
graph builder of `make_stone_textures.py` and the pixel helpers of
`make_furnace_textures.py`: for each face it makes a MaterialCraft graph of
our own (one pixel processor and one output, no library nodes or bundled
presets), saves it as the editable source
`assets-src/textures/blocks/<face>.mcraft`, and exports the 16 by 16 pixel
face texture `assets/textures/blocks/<face>.png` (game-mechanics/ART-STYLE.md).

The faces:
- fence: a post in the middle and two rails across, in the oak wood of the
  fence item, on a dark ground, so a row of fences reads as one fence;
- fence_gate: a frame of two posts and two rails with a diagonal brace, in
  the same wood, so a gate is told apart from the fence;
- bed_top: a pale blanket with a turned-down edge and soft folds;
- bed_side: the blanket over a wooden frame with a leg at each end.
The bed's bottom shows the oak planks. Colours were picked by hand; the wood
tones are those of the oak planks (`make_wood_textures.py`). Needs
`materialcraft-cli` (TOOLS.md, MaterialCraft). Run it from the repository
root:

    python3 scripts/make_fence_and_bed_textures.py [face ...]

With face names, only those faces are built.
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from make_furnace_textures import between, coords, either  # noqa: E402
from make_stone_textures import OUT, SRC, Function, build  # noqa: E402

# Oak, as the oak planks: dark, light and seam.
WOOD_DARK = "#8c6a3e"
WOOD_LIGHT = "#b48a54"
WOOD_SEAM = "#5a4226"
# The dark ground behind the fence and the gate.
GROUND_DARK = "#2a1e12"
GROUND_LIGHT = "#3a2a1a"


def wood(fn: Function, pixel: int) -> int:
    """Oak with a fine grain, a tone per pixel."""
    grain = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    return fn.lerp(fn.colour(WOOD_DARK), fn.colour(WOOD_LIGHT), fn.add(fn.mul(grain, fn.f1(0.6)), fn.f1(0.2)))


def ground(fn: Function, pixel: int) -> int:
    """The dark ground seen between the posts and rails."""
    shade = fn.steps(fn.hash(pixel, (41.3, 17.9)), 2)
    return fn.lerp(fn.colour(GROUND_DARK), fn.colour(GROUND_LIGHT), shade)


def rails(fn: Function, y: int) -> int:
    """1 on the two rails, rows 3 to 5 and 10 to 12, else 0."""
    return either(fn, between(fn, y, 3, 5), between(fn, y, 10, 12))


def edged(fn: Function, face: int, wood_mask: int, edge_mask: int) -> int:
    """`face` with the seam colour on `edge_mask` where there is wood."""
    return fn.lerp(face, fn.colour(WOOD_SEAM), fn.mul(wood_mask, edge_mask))


def fence_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    post = between(fn, x, 6, 9)
    mask = either(fn, post, rails(fn, y))
    face = fn.lerp(ground(fn, pixel), wood(fn, pixel), mask)
    # A dark line along the sides of the post and under each rail.
    post_edge = either(fn, between(fn, x, 6, 6), between(fn, x, 9, 9))
    rail_edge = fn.mul(either(fn, between(fn, y, 5, 5), between(fn, y, 12, 12)), fn.sub(fn.f1(1.0), post))
    return fn.result(edged(fn, face, mask, either(fn, post_edge, rail_edge)))


def fence_gate_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    posts = either(fn, between(fn, x, 0, 2), between(fn, x, 13, 15))
    # The brace runs from the lower left to the upper right between the
    # rails: two pixels wide, where x + y is 15 or 16.
    inner = fn.mul(between(fn, x, 3, 12), between(fn, y, 6, 9))
    brace = fn.mul(inner, between(fn, fn.add(x, y), 14, 16))
    mask = either(fn, either(fn, posts, rails(fn, y)), brace)
    face = fn.lerp(ground(fn, pixel), wood(fn, pixel), mask)
    post_edge = either(fn, between(fn, x, 2, 2), between(fn, x, 13, 13))
    rail_edge = fn.mul(either(fn, between(fn, y, 5, 5), between(fn, y, 12, 12)), fn.sub(fn.f1(1.0), posts))
    return fn.result(edged(fn, face, mask, either(fn, post_edge, rail_edge)))


def blanket(fn: Function, pixel: int, y: int) -> int:
    """A pale blanket with soft folds: a lighter or darker row now and then."""
    fold = fn.steps(fn.hash1(fn.add(y, fn.f1(5.0)), 27.3), 3)
    fleck = fn.steps(fn.hash(pixel, (63.1, 9.7)), 3)
    return fn.lerp(fn.colour("#cfcac0"), fn.colour("#f4f1ea"), fn.add(fn.mul(fold, fn.f1(0.6)), fn.mul(fleck, fn.f1(0.3))))


def bed_top_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    face = blanket(fn, pixel, y)
    # The turned-down edge: a band of sheet across rows 3 and 4, a shade
    # line under it, and a darker hem along both long sides.
    face = fn.lerp(face, fn.colour("#ffffff"), between(fn, y, 3, 4))
    face = fn.lerp(face, fn.colour("#a8a298"), between(fn, y, 5, 5))
    hem = either(fn, between(fn, x, 0, 0), between(fn, x, 15, 15))
    return fn.result(fn.lerp(face, fn.colour("#b8b2a6"), hem))


def bed_side_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    # The blanket hangs over rows 0 to 7; under it the frame, rows 8 to 11,
    # and below that a leg at each end, with the dark ground between.
    sheet = blanket(fn, pixel, y)
    sheet = fn.lerp(sheet, fn.colour("#a8a298"), between(fn, y, 7, 7))
    frame = fn.lerp(wood(fn, pixel), fn.colour(WOOD_SEAM), either(fn, between(fn, y, 8, 8), between(fn, y, 11, 11)))
    legs = either(fn, between(fn, x, 0, 2), between(fn, x, 13, 15))
    lower = fn.lerp(ground(fn, pixel), wood(fn, pixel), legs)
    face = fn.lerp(lower, frame, between(fn, y, 8, 11))
    return fn.result(fn.lerp(face, sheet, between(fn, y, 0, 7)))


if __name__ == "__main__":
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    functions = {
        "fence": fence_function(),
        "fence_gate": fence_gate_function(),
        "bed_top": bed_top_function(),
        "bed_side": bed_side_function(),
    }
    wanted = sys.argv[1:] or list(functions)
    unknown = [name for name in wanted if name not in functions]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            build(name, functions[name], Path(tmp))
