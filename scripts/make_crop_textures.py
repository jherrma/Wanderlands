#!/usr/bin/env python3
"""Builds the textures of farming with MaterialCraft (issue #712).

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). It reuses the
pixel-map painter of `make_item_textures.py` and the graph builder of
`make_stone_textures.py`: for each texture it makes a MaterialCraft graph of
our own (one pixel processor and one output, no library nodes or bundled
presets), saves it as the editable source `assets-src/textures/<kind>/<name>.mcraft`
and exports the 16 by 16 pixel texture `assets/textures/<kind>/<name>.png`.

The textures:
- tilled_dirt (block): the top of tilled dirt, dirt worked into furrows
  that run across the block, dark in their hollows and lit on their ridges,
  in the colours of the dirt block.
- potato_crop_0 to _3, carrot_crop_0 to _3, wheat_crop_0 to _3 (block):
  the four looks of each crop as it grows, drawn on the clear background of
  a plant: shoots that grow taller look by look; the potato grows broad dark
  leaves and white flowers, the carrot fine feathery fronds and an orange
  top at the ground, wheat thin stalks whose ears turn gold when grown.
- wheat and wheat_seeds (item): a sheaf of three golden stalks with ears,
  and a scatter of small seeds.

A pixel map is 16 rows of 16 letters, one letter per pixel; "." is clear.
The crop maps are made by the functions below from the look's height, so
each crop keeps one shape as it grows. Needs `materialcraft-cli`
(TOOLS.md, MaterialCraft). Run it from the repository root, naming the
textures to build, or none to build them all:

    python3 scripts/make_crop_textures.py [name ...]
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import make_stone_textures  # noqa: E402
from make_item_textures import sprite_function  # noqa: E402
from make_stone_textures import build  # noqa: E402

BLOCK_SRC = Path("assets-src/textures/blocks")
BLOCK_OUT = Path("assets/textures/blocks")
ITEM_SRC = Path("assets-src/textures/items")
ITEM_OUT = Path("assets/textures/items")

# Tilled dirt: furrows two pixels apart, each a lit ridge row ("l"), a body
# row ("m") and a dark hollow row ("d"), with a few specks ("s") of the
# dirt's darkest tone.
TILLED_DIRT = [
    "llmllllmlllllmll",
    "mmmmdmmmmmmdmmmm",
    "ddddddsdddddddds",
    "dsddddddddsddddd",
    "llllmlllllllmlll",
    "mmmmmmmdmmmmmmmm",
    "dddsdddddddddsdd",
    "dddddddddsdddddd",
    "lmllllllmllllllm",
    "mmmdmmmmmmmmdmmm",
    "ddddddddsddddddd",
    "sddddddddddddsdd",
    "lllllmllllllllml",
    "mmmmmmmmmdmmmmmm",
    "dddsdddddddddddd",
    "ddddddddddsddddd",
]
DIRT = {"l": "#8a6141", "m": "#7d5739", "d": "#5a3b24", "s": "#4a301c"}

# Where each crop's shoots stand, by column, and how much taller or shorter
# than the look's height each one is.
SHOOTS = [(2, -1), (5, 0), (8, -2), (11, 0), (14, -1)]


def blank() -> list[list[str]]:
    return [["."] * 16 for _ in range(16)]


def rows(grid: list[list[str]]) -> list[str]:
    return ["".join(row) for row in grid]


def put(grid: list[list[str]], x: int, y: int, letter: str) -> None:
    if 0 <= x < 16 and 0 <= y < 16:
        grid[y][x] = letter


def wheat(look: int) -> list[str]:
    """Thin stalks ("s") that grow taller look by look; from the third look
    each carries an ear ("e" with a lit edge "E") at its top."""
    height = [4, 7, 10, 13][look]
    grid = blank()
    for column, change in SHOOTS:
        top = 16 - max(2, height + change)
        for y in range(top, 16):
            put(grid, column, y, "s")
        if look >= 2:
            for y in range(top, top + 3):
                put(grid, column, y, "e")
                put(grid, column - 1, y + 1, "E")
        else:
            put(grid, column - 1, top + 1, "s")
            put(grid, column + 1, top + 2, "s")
    return rows(grid)


def potato(look: int) -> list[str]:
    """Short stems ("s") with broad leaves ("l" lit, "d" dark) on each side;
    the grown look has white flowers ("w")."""
    height = [3, 6, 8, 10][look]
    grid = blank()
    for column, change in SHOOTS[::2] + SHOOTS[1::2]:
        top = 16 - max(2, height + change)
        for y in range(top, 16):
            put(grid, column, y, "s")
        for y in range(top, 15, 2):
            put(grid, column - 1, y, "l")
            put(grid, column + 1, y + 1, "d")
            if look >= 2:
                put(grid, column - 1, y + 1, "d")
                put(grid, column + 1, y, "l")
        if look == 3:
            put(grid, column, top - 1, "w")
    return rows(grid)


def carrot(look: int) -> list[str]:
    """Fine fronds ("f" and "F") that fan out from each shoot; the grown
    look shows the orange top of the root ("o") at the ground."""
    height = [3, 5, 7, 9][look]
    grid = blank()
    for column, change in SHOOTS:
        top = 16 - max(2, height + change)
        for y in range(top, 16):
            put(grid, column, y, "f")
        for step, y in enumerate(range(top, 16 - 2, 2)):
            put(grid, column - 1 - step % 2, y, "F")
            put(grid, column + 1 + step % 2, y + 1, "F")
        if look == 3:
            put(grid, column, 15, "o")
            put(grid, column, 14, "o")
    return rows(grid)


GREEN = {"s": "#4f7a2c", "l": "#6a9a3a", "d": "#3c6224", "e": "#7ea444", "E": "#9cc05a"}
GOLD = {"s": "#a08a3a", "e": "#d8b44a", "E": "#f0d478"}
POTATO = {"s": "#3c6224", "l": "#5c8a35", "d": "#2e4e1c", "w": "#f4f2ea"}
CARROT = {"f": "#5aa03a", "F": "#7cc04a", "o": "#e8862a"}

WHEAT_ITEM = [
    "................",
    "..........E.E...",
    ".........eEeE.E.",
    "........eEeEeEe.",
    "........eeEeEe..",
    ".......eEeeEe...",
    "........eesee...",
    ".........sSs....",
    "........sSs.....",
    ".......sSs......",
    "......sSs.......",
    ".....sSs........",
    "....sSs.........",
    "...sSs..........",
    "..sS............",
    "................",
]
WHEAT_COLOURS = {"e": "#d8b44a", "E": "#f0d478", "s": "#a08a3a", "S": "#7a6628"}

SEEDS_ITEM = [
    "................",
    "................",
    "................",
    "................",
    "................",
    ".........d......",
    "....d...dmd.....",
    "...dmd...l...d..",
    "....l.......dmd.",
    "......d......l..",
    ".....dmd........",
    "......l....d....",
    "..d.......dmd...",
    ".dmd.......l....",
    "..l.............",
    "................",
]
SEEDS_COLOURS = {"d": "#6a5a2a", "m": "#a8924a", "l": "#d0bc6e"}


def textures() -> dict:
    """Every texture: its kind ("blocks" or "items") and its graph function."""
    made = {"tilled_dirt": ("blocks", sprite_function(TILLED_DIRT, DIRT))}
    for look in range(4):
        made[f"wheat_crop_{look}"] = (
            "blocks",
            sprite_function(wheat(look), GOLD if look == 3 else GREEN),
        )
        made[f"potato_crop_{look}"] = ("blocks", sprite_function(potato(look), POTATO))
        made[f"carrot_crop_{look}"] = ("blocks", sprite_function(carrot(look), CARROT))
    made["wheat"] = ("items", sprite_function(WHEAT_ITEM, WHEAT_COLOURS))
    made["wheat_seeds"] = ("items", sprite_function(SEEDS_ITEM, SEEDS_COLOURS))
    return made


if __name__ == "__main__":
    for folder in (BLOCK_SRC, BLOCK_OUT, ITEM_SRC, ITEM_OUT):
        folder.mkdir(parents=True, exist_ok=True)
    made = textures()
    wanted = sys.argv[1:] or list(made)
    unknown = [name for name in wanted if name not in made]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            kind, function = made[name]
            # The builder writes to the folders its module names.
            make_stone_textures.SRC = BLOCK_SRC if kind == "blocks" else ITEM_SRC
            make_stone_textures.OUT = BLOCK_OUT if kind == "blocks" else ITEM_OUT
            build(name, function, Path(tmp))
