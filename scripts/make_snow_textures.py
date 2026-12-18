#!/usr/bin/env python3
"""Builds the textures of snow and the snow block with MaterialCraft (issue #715).

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). It reuses the
pixel-map painter of `make_item_textures.py` and the graph builder of
`make_stone_textures.py`: for each texture it makes a MaterialCraft graph of
our own (one pixel processor and one output, no library nodes or bundled
presets), saves it as the editable source `assets-src/textures/blocks/<name>.mcraft`
and exports the 16 by 16 pixel texture `assets/textures/blocks/<name>.png`.

The textures:
- snow: loose white snow with a scatter of pale blue-grey grains, chosen by
  a fixed hash of each pixel's place, so the texture is the same every run.
- snow_block: the same white, packed: faint grooves mark it into four
  blocks of eight by eight pixels, so it reads as a block apart from snow.

Needs `materialcraft-cli` (TOOLS.md, MaterialCraft). Run it from the
repository root, naming the textures to build, or none to build both:

    python3 scripts/make_snow_textures.py [name ...]
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import make_stone_textures  # noqa: E402
from make_item_textures import sprite_function  # noqa: E402
from make_stone_textures import build  # noqa: E402

SRC = Path("assets-src/textures/blocks")
OUT = Path("assets/textures/blocks")

COLOURS = {"w": "#f4f8fc", "v": "#e4ecf4", "g": "#c8d4e2", "l": "#d4dee8"}


def grain(x: int, y: int) -> int:
    """A fixed hash of a pixel's place, 0 to 15."""
    return ((x * 7 + y * 13) ^ (x * y * 3)) % 16


def snow() -> list[str]:
    rows = []
    for y in range(16):
        row = ""
        for x in range(16):
            g = grain(x, y)
            row += "g" if g == 0 else "v" if g < 5 else "w"
        rows.append(row)
    return rows


def snow_block() -> list[str]:
    rows = []
    for y in range(16):
        row = ""
        for x in range(16):
            if y % 8 == 7 or (x + (8 if y >= 8 else 0)) % 16 == 15:
                row += "l"
            else:
                row += "v" if grain(x, y) < 3 else "w"
        rows.append(row)
    return rows


def textures() -> dict:
    return {
        "snow": sprite_function(snow(), COLOURS),
        "snow_block": sprite_function(snow_block(), COLOURS),
    }


if __name__ == "__main__":
    make_stone_textures.SRC = SRC
    make_stone_textures.OUT = OUT
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    made = textures()
    wanted = sys.argv[1:] or list(made)
    unknown = [name for name in wanted if name not in made]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            build(name, made[name], Path(tmp))
