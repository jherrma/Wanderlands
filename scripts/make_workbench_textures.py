#!/usr/bin/env python3
"""Builds the workbench face textures with MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). It reuses the
graph builder of `make_stone_textures.py` and the shape helpers of
`make_furnace_textures.py`: for each face it makes a MaterialCraft graph of
our own (one pixel processor and one output, no library nodes or bundled
presets), saves it as the editable source
`assets-src/textures/blocks/<face>.mcraft`, and exports the 16 by 16 pixel
face texture `assets/textures/blocks/<face>.png`
(game-mechanics/ART-STYLE.md).

The faces:
- workbench_top: a work surface of light boards in a dark wooden frame, cut
  by dark grooves into a grid of three by three squares, the crafting grid
  the workbench opens (specification/BLOCKS.md, Workbench);
- workbench_side: the thick edge of the work surface over a darker panel
  between two legs, with a hammer hanging on the panel, so the block reads
  as a bench for making things and not as planks.
The bottom of the workbench is plain oak planks. Colours were picked by
hand, in the range of the oak planks. Needs `materialcraft-cli` (TOOLS.md,
MaterialCraft). Run it from the repository root:

    python3 scripts/make_workbench_textures.py
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from make_furnace_textures import between, coords, either  # noqa: E402
from make_stone_textures import OUT, SRC, Function, build  # noqa: E402

# Light boards, dark boards, the frame and the grooves.
BOARD_DARK, BOARD_LIGHT = "#9a7646", "#c49a62"
PANEL_DARK, PANEL_LIGHT = "#6e5232", "#8a6a40"
FRAME_DARK, FRAME_LIGHT = "#3e2c18", "#54401f"
GROOVE = "#2e2012"
IRON_DARK, IRON_LIGHT = "#5c5c62", "#a8a8b0"


def boards(fn: Function, pixel: int, x: int, y: int, dark: str, light: str) -> int:
    """Boards running across, two pixels high, each with a tone of its own
    and a fine grain along it."""
    board = fn.floor(fn.mul(y, fn.f1(0.5)))
    tone = fn.steps(fn.hash1(fn.add(board, fn.f1(5.0)), 41.1), 3)
    grain_cell = fn.add(fn.floor(fn.mul(x, fn.f1(0.25))), fn.mul(y, fn.f1(17.0)))
    grain = fn.steps(fn.hash1(grain_cell, 12.9898), 3)
    return fn.lerp(fn.colour(dark), fn.colour(light), fn.add(fn.mul(tone, fn.f1(0.6)), fn.mul(grain, fn.f1(0.4))))


def frame_wood(fn: Function, pixel: int) -> int:
    return fn.lerp(fn.colour(FRAME_DARK), fn.colour(FRAME_LIGHT), fn.steps(fn.hash(pixel, (31.4, 57.9)), 3))


def top_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    surface = boards(fn, pixel, x, y, BOARD_DARK, BOARD_LIGHT)
    # Grooves between the three by three squares inside the frame: the
    # squares are the pixels 1-4, 6-9 and 11-14 of each axis.
    groove_x = either(fn, between(fn, x, 5, 5), between(fn, x, 10, 10))
    groove_y = either(fn, between(fn, y, 5, 5), between(fn, y, 10, 10))
    surface = fn.lerp(surface, fn.colour(GROOVE), either(fn, groove_x, groove_y))
    inner = fn.mul(between(fn, x, 1, 14), between(fn, y, 1, 14))
    return fn.result(fn.lerp(frame_wood(fn, pixel), surface, inner))


def side_function() -> dict:
    fn = Function()
    pixel, x, y = coords(fn)
    panel = boards(fn, pixel, x, y, PANEL_DARK, PANEL_LIGHT)
    # The legs: two pixels wide at each edge.
    legs = either(fn, between(fn, x, 0, 1), between(fn, x, 14, 15))
    face = fn.lerp(panel, frame_wood(fn, pixel), legs)
    # The edge of the work surface: three rows of light boards, a dark row
    # under them.
    top_edge = between(fn, y, 0, 2)
    face = fn.lerp(face, boards(fn, pixel, x, y, BOARD_DARK, BOARD_LIGHT), top_edge)
    face = fn.lerp(face, fn.colour(GROOVE), between(fn, y, 3, 3))
    # The hammer: an iron head across rows 6 and 7, lit along its top row,
    # on a wooden handle down the middle.
    head = fn.mul(between(fn, x, 5, 10), between(fn, y, 6, 7))
    iron = fn.lerp(fn.colour(IRON_DARK), fn.colour(IRON_LIGHT), between(fn, y, 6, 6))
    handle = fn.mul(between(fn, x, 7, 8), between(fn, y, 8, 13))
    wood = fn.lerp(fn.colour(BOARD_LIGHT), fn.colour(FRAME_LIGHT), between(fn, x, 8, 8))
    face = fn.lerp(face, wood, handle)
    return fn.result(fn.lerp(face, iron, head))


if __name__ == "__main__":
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    functions = {"workbench_top": top_function(), "workbench_side": side_function()}
    with tempfile.TemporaryDirectory() as tmp:
        for name, function in functions.items():
            build(name, function, Path(tmp))
