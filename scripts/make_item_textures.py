#!/usr/bin/env python3
"""Builds the textures of the items that are not blocks with MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). It reuses the
graph builder of `make_stone_textures.py` and the shape helpers of
`make_furnace_textures.py`: for each item it makes a MaterialCraft graph of
our own (one pixel processor and one output, no library nodes or bundled
presets), saves it as the editable source
`assets-src/textures/items/<item>.mcraft`, and exports the 16 by 16 pixel
item texture `assets/textures/items/<item>.png`
(game-mechanics/ART-STYLE.md: every item texture is 16 by 16 pixels). The
pixels around the item are fully clear.

The items:
- stick: a thin stick lying from the lower left to the upper right, two
  pixels thick, lit along its upper edge and shaded along its lower one,
  with a knot near the middle.
Colours were picked by hand, in the range of the oak wood. Needs
`materialcraft-cli` (TOOLS.md, MaterialCraft). Run it from the repository
root, naming the items to build, or none to build them all:

    python3 scripts/make_item_textures.py [name ...]
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import make_stone_textures  # noqa: E402
from make_furnace_textures import between, coords  # noqa: E402
from make_stone_textures import Function, build  # noqa: E402

SRC = Path("assets-src/textures/items")
OUT = Path("assets/textures/items")


def clear(fn: Function) -> int:
    """No colour at all: the background around the item."""
    return fn.node("const_float4", value={"t": "float4", "v": [0.0, 0.0, 0.0, 0.0]})


def stick_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    # Row 0 is the top row: the stick runs from (2, 13) up to (13, 2), on
    # the pixels where x + y is 15 (its upper, lit edge) or 16 (its lower,
    # shaded edge).
    diagonal = fn.add(x, y)
    upper = between(fn, diagonal, 15, 15)
    lower = between(fn, diagonal, 16, 16)
    along = between(fn, x, 2, 13)
    wood = fn.lerp(fn.colour("#a07a48"), fn.colour("#c49a62"), fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3))
    shade = fn.lerp(fn.colour("#5e4226"), fn.colour("#74532e"), fn.steps(fn.hash(pixel, (31.4, 57.9)), 2))
    stick = fn.lerp(shade, wood, upper)
    # A knot: one darker pixel on the lit edge.
    knot = fn.mul(upper, between(fn, x, 7, 7))
    stick = fn.lerp(stick, fn.colour("#4a3420"), knot)
    on_stick = fn.mul(fn.add(upper, lower), along)
    return fn.result(fn.lerp(clear(fn), stick, on_stick))


if __name__ == "__main__":
    # The builder writes to the folders its module names.
    make_stone_textures.SRC = SRC
    make_stone_textures.OUT = OUT
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    functions = {"stick": stick_function()}
    wanted = sys.argv[1:] or list(functions)
    unknown = [name for name in wanted if name not in functions]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            build(name, functions[name], Path(tmp))
