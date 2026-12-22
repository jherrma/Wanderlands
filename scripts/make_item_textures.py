#!/usr/bin/env python3
"""Builds the textures of the items that are not blocks with MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). It reuses the
graph builder of `materialcraft_graph.py`: for each item it makes a MaterialCraft graph of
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
- the pickaxe, the axe, the shovel, the hoe and the sword in each tool
  material (wood, stone, copper, iron, gold and diamond): one pixel map per
  kind, with the handle lying like the stick and the head in the colours of
  the material, outlined in its darkest tone;
- the other items that are not blocks drawn as a pixel map each: the
  ingots, the raw metals, the diamond, coal, charcoal, the bone, bonemeal,
  the torch, wool, the scissors, the wooden and stone stairs, the fence, the
  fence gate, the wooden door, the bed, and the raw foods: raw beef, raw pork, raw chicken,
  raw mutton, the fish, the egg, the potato and the carrot; the cooked
  foods, drawn like their raw forms in cooked colours, the boiled egg, bread
  and dough; string, the snowball and the arrow; the wood and iron
  buckets, empty, with water and (iron only) with lava; the fishing rod; wheat and wheat seeds;
  the sapling of each tree type, in the colours of its leaves (the pine a
  small conifer).
A pixel map is 16 rows of 16 letters, one letter per pixel; "." is clear
and every other letter is a colour of the item's palette. The graph paints
each run of one letter in a row with that letter's colour. Colours were
picked by hand: the wood in the range of the oak wood, the metals and the
diamond near the specks of their ores, the stone near the cobblestone. Needs
`materialcraft-cli` (TOOLS.md, MaterialCraft). Run it from the repository
root, naming the items to build, or none to build them all:

    python3 scripts/make_item_textures.py [name ...]
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from materialcraft_graph import Function, between, build, coords  # noqa: E402

SRC = Path("assets-src/textures/items")
OUT = Path("assets/textures/items")


def clear(fn: Function) -> int:
    """No colour at all: the background around the item."""
    return fn.node("const_float4", value={"t": "float4", "v": [0.0, 0.0, 0.0, 0.0]})


# The pixel maps of the tools: o is the head's outline, m its body and l its
# lit edge; h and H are the lit and the shaded side of the handle.
TOOL_SHAPES = {
    "pickaxe": [
        "................",
        ".....ooommo.....",
        "...ooolllllmoo..",
        "..olmo....ollmo.",
        "..olo......holmo",
        "..oo......hH.olo",
        ".........hH...oo",
        "........hH.....o",
        ".......hH.......",
        "......hH........",
        ".....hH.........",
        "....hH..........",
        "...hH...........",
        "..hH............",
        "..H.............",
        "................",
    ],
    "axe": [
        "................",
        "........ooo.....",
        ".......ollmo.hH.",
        "......ollmmohHo.",
        "......olmmmoHo..",
        "......ollmoH....",
        ".......oooH.....",
        "........hH......",
        ".......hH.......",
        "......hH........",
        ".....hH.........",
        "....hH..........",
        "...hH...........",
        "..hH............",
        "..H.............",
        "................",
    ],
    "shovel": [
        "................",
        "............ooo.",
        "...........ollmo",
        "..........ollmmo",
        "..........olmmmo",
        "..........ommmo.",
        ".........hHooo..",
        "........hH......",
        ".......hH.......",
        "......hH........",
        ".....hH.........",
        "....hH..........",
        "...hH...........",
        "..hH............",
        "..H.............",
        "................",
    ],
    "hoe": [
        "................",
        ".........oooo...",
        "........ollmmoH.",
        "........ooo.ho..",
        "...........hH...",
        "..........hH....",
        ".........hH.....",
        "........hH......",
        ".......hH.......",
        "......hH........",
        ".....hH.........",
        "....hH..........",
        "...hH...........",
        "..hH............",
        "..H.............",
        "................",
    ],
    "sword": [
        "................",
        ".............oo.",
        "............olo.",
        "...........olmo.",
        "..........olmo..",
        ".........olmo...",
        "........olmo....",
        "...oo..olmo.....",
        "...omoolmo......",
        "....omlmo.......",
        ".....omo........",
        "....hHoom.......",
        "...hH...om......",
        "..hH............",
        "..H.............",
        "................",
    ],
}

# The pixel maps of the other items; each item's palette names its letters.
ITEM_SHAPES = {
    "ingot": [
        "................",
        "................",
        "................",
        "................",
        "................",
        ".....ooooooo....",
        "....olllllllo...",
        "...olllllllllo..",
        "...ommmmmmmmmo..",
        "...ommmmmmmmmo..",
        "...odddddddddo..",
        "...ooooooooooo..",
        "................",
        "................",
        "................",
        "................",
    ],
    "raw": [
        "................",
        "................",
        "................",
        "................",
        "......oooooo....",
        ".....olmmmmmo...",
        "....odmdmmmmo...",
        "....ommdmmdmo...",
        "...oddmmmdmmo...",
        "...odmmmmmmdo...",
        "...ommmmmddo....",
        "...ommmmmdo.....",
        "....oooooo......",
        "................",
        "................",
        "................",
    ],
    "diamond": [
        "................",
        "................",
        "................",
        ".....oooooo.....",
        "....olmmmmmo....",
        "...olmmmmmmmo...",
        "..oloooooooodo..",
        "...ommmmmmmdo...",
        "....ommmdddo....",
        ".....ommddo.....",
        "......omdo......",
        ".......oo.......",
        "................",
        "................",
        "................",
        "................",
    ],
    "coal": [
        "................",
        "................",
        "................",
        "......ooooo.....",
        ".....olmlmlo....",
        "....olmlmmmlo...",
        "...olmmmmmmmo...",
        "...olmmmmlmmo...",
        "...ommlmmllmo...",
        "...ommmmmlmmo...",
        "....ommlmmldo...",
        ".....ollmmdo....",
        "......ooooo.....",
        "................",
        "................",
        "................",
    ],
    "charcoal": [
        "................",
        "................",
        "................",
        "................",
        "....ooooooooo...",
        "...oldmmmmdmmo..",
        "..odmmmmdmmmmo..",
        "..ommmdmmmmdmo..",
        "..omdmmmmdmmmo..",
        "..ommmmdmmmmdo..",
        "...omdmmmmdmdo..",
        "....ommmdmmdo...",
        ".....ooooooo....",
        "................",
        "................",
        "................",
    ],
    "bone": [
        "................",
        "...........ooo..",
        "...........omo..",
        "..........olmmo.",
        ".........olmmmo.",
        "........olmdooo.",
        ".......olmdo....",
        "......olmdo.....",
        ".....olmdo......",
        "....olmdo.......",
        ".ooolmdo........",
        ".ommmdo.........",
        ".ommdo..........",
        "..omo...........",
        "..ooo...........",
        "................",
    ],
    "bonemeal": [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "......oooo......",
        "....oolmmloo....",
        "...olmmdmdmlo...",
        "..olllmmmldmdo..",
        "..odmdmmmmmmmo..",
        "..omllllmllmlo..",
        "..oooooooooooo..",
        "................",
        "................",
    ],
    "torch": [
        "................",
        ".......f........",
        ".......FF.......",
        "......fFFf......",
        ".......ff.......",
        ".......kK.......",
        ".......kK.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        "................",
    ],
    "wool": [
        "................",
        "................",
        "................",
        "....oooooooo....",
        "...oldlmmmmmo...",
        "..ollmmmdmmldo..",
        "...odmmmmlmdo...",
        "..olmmmdmmmmmo..",
        "..odmlmmmmdmlo..",
        "..olmmdmmmlmdo..",
        "...ommmmldmmo...",
        "...omdlmmmmdo...",
        "....ommmdmdo....",
        ".....oooooo.....",
        "................",
        "................",
    ],
    "stairs": [
        "................",
        "................",
        "..........oooo..",
        "..........ommo..",
        "..........ommo..",
        "..........ommo..",
        "......oooolmmo..",
        "......ommmmmmo..",
        "......ommmmmmo..",
        "......ommmmmmo..",
        "..oooolmmmmmmo..",
        "..ommmmmmmmmmo..",
        "..ommmmmmmmmmo..",
        "..oooooooooooo..",
        "................",
        "................",
    ],
    "fence": [
        "................",
        "...ooo....ooo...",
        "...omo....omo...",
        "...omo....omo...",
        "...ommoooolmo...",
        "...ommoooommo...",
        "...omo....omo...",
        "...omo....omo...",
        "...omo....omo...",
        "...ommoooolmo...",
        "...ommoooommo...",
        "...omo....omo...",
        "...omo....omo...",
        "...omo....omo...",
        "...ooo....ooo...",
        "................",
    ],
    "wooden_door": [
        "....oooooooo....",
        "....olmmmmdo....",
        "....olWwwwdo....",
        "....olwwwwdo....",
        "....olwwwwdo....",
        "....olmmmmdo....",
        "....olmmmmdo....",
        "....olmmmmdo....",
        "....olmmmkdo....",
        "....oldddddo....",
        "....oldmmmdo....",
        "....oldmmmdo....",
        "....oldmmmdo....",
        "....oldddddo....",
        "....olmmmmdo....",
        "....oooooooo....",
    ],
    "fence_gate": [
        "................",
        "................",
        ".oo..........oo.",
        ".omoooooooooolo.",
        ".omoooommoooomo.",
        ".oo....oo....oo.",
        ".oo....oo....oo.",
        ".oo....oo....oo.",
        ".oo....oo....oo.",
        ".oo....oo....oo.",
        ".omoooolmoooolo.",
        ".omoooooooooomo.",
        ".oo..........oo.",
        ".oo..........oo.",
        ".oo..........oo.",
        "................",
    ],
    "bed": [
        "................",
        "................",
        "................",
        "................",
        ".P............P.",
        ".P............P.",
        ".PwwwRRRRRRRRRP.",
        ".PwwwrrrrrrrrrP.",
        ".PWWWsssssssssP.",
        ".PPPPPPPPPPPPPP.",
        ".PPPPPPPPPPPPPP.",
        ".QQQQQQQQQQQQQQ.",
        ".PP..........PP.",
        ".PP..........PP.",
        "................",
        "................",
    ],
    "scissors": [
        "................",
        "................",
        ".............l..",
        "............l...",
        "...........l.mm.",
        "..........l.mm..",
        ".........l.mm...",
        "........l.mm....",
        ".......odmm.....",
        "...oooo.om......",
        "..oo.oo.o.......",
        "..o...oooo......",
        "..oo.ooo.oo.....",
        "...oooo...o.....",
        "......oo.oo.....",
        ".......ooo......",
    ],
    "steak": [
        "................",
        "................",
        "................",
        ".....oooooo.....",
        "...ooffffffoo...",
        "..ofFlllmmmffo..",
        "..ofllmmmmmmfo..",
        ".ofFlmmdmmmmmfo.",
        ".oflmmmmmmdmmfo.",
        ".ofmmdmmmmmmmFo.",
        "..ofmmmmmdmmdfo.",
        "..oFfmmmmmmmFo..",
        "...ooFffffFoo...",
        ".....oooooo.....",
        "................",
        "................",
    ],
    "chop": [
        "................",
        "................",
        "......oooooo....",
        "....ooffffffoo..",
        "...ofFllmmmmffo.",
        "..ofFlmmmmmmmfo.",
        "..oflmmdmmmmmfo.",
        "..ofmmmmmmdmmFo.",
        "...ofmmdmmmmFo..",
        "....oFmmmmmFo...",
        ".....oofmmFo....",
        "......obbFoo....",
        ".....obBo.......",
        "....obBo........",
        "....ooo.........",
        "................",
    ],
    "drumstick": [
        "................",
        "................",
        "......ooooo.....",
        ".....ollmmmo....",
        "....ollmmmmdo...",
        "....olmmmdmmdo..",
        "....ommmmmmmdo..",
        "....odmmdmmddo..",
        ".....odmmmddo...",
        "......odddoo....",
        ".......obbo.....",
        "......obBo......",
        ".....obBo.......",
        "...oobBo........",
        "...obbBo........",
        "...ooo..........",
    ],
    "leg": [
        "................",
        "...........oo...",
        "..........obbo..",
        ".........obBbo..",
        "........ooBoo...",
        ".......ofFo.....",
        "......ofllmo....",
        ".....ofllmmmo...",
        "....ofllmmdmo...",
        "...oflmmmmmmdo..",
        "...ofmmdmmmmdo..",
        "..ofmmmmmmdmdo..",
        "..ofmmmdmmmmdo..",
        "..oFmmmmmmddo...",
        "...ooFFdddoo....",
        ".....ooooo......",
    ],
    "fish": [
        "................",
        "................",
        "................",
        "................",
        "......ooooo.....",
        "....ooldllloo.oo",
        "...ollllllllloto",
        "..olellmmmmmmtto",
        "..olllmmmmmmmtto",
        "...odmmmmmmddoto",
        "....oodddddoo.oo",
        "......ooooo.....",
        "................",
        "................",
        "................",
        "................",
    ],
    "egg": [
        "................",
        "................",
        "................",
        "......oooo......",
        ".....ollmmo.....",
        "....ollmmmmo....",
        "....olmmmmmo....",
        "...olmmmmmmmo...",
        "...olmmmmmmdo...",
        "...ommmmmmmdo...",
        "...ommmmmmddo...",
        "....ommmmddo....",
        "....oddddddo....",
        ".....oooooo.....",
        "................",
        "................",
    ],
    "potato": [
        "................",
        "................",
        "................",
        "................",
        "......ooooo.....",
        "....oollmmmoo...",
        "...ollmmmemmmo..",
        "..ollmmmmmmmmdo.",
        "..olemmmmmmdmdo.",
        "..ommmmmmemmmdo.",
        "...odmmmmmmmddo.",
        "....oodmmdddoo..",
        "......ooooooo...",
        "................",
        "................",
        "................",
    ],
    "carrot": [
        "................",
        "...........G.g..",
        "..........gG.Gg.",
        "...........GgG..",
        "..........ooGgG.",
        ".........olmmo..",
        "........olmmmo..",
        ".......olmmmdo..",
        "......olmmdmo...",
        ".....olmmmdo....",
        "....olmdmmo.....",
        "...olmmmdo......",
        "...ommdoo.......",
        "..ommoo.........",
        "..ooo...........",
        "................",
    ],
    "boiled_egg": [
        "................",
        "................",
        "................",
        "................",
        ".....oooooo.....",
        "...oollllllloo..",
        "..ollllyyyllllo.",
        "..olllyYYyyllmo.",
        "..ollyYyyyyymmo.",
        "..ollyyyyyyymmo.",
        "..olllyyyyymmmo.",
        "...odmmmmmmmdo..",
        "....oodddddoo...",
        "......ooooo.....",
        "................",
        "................",
    ],
    "bread": [
        "................",
        "................",
        "................",
        "................",
        "......ooooo.....",
        "....oollllloo...",
        "...ollldllldlo..",
        "..ollmdlmmdlmmo.",
        "..olmdlmmdlmmdo.",
        ".olmmmmmmmmmmdo.",
        ".ommmmmmmmmmddo.",
        ".odmmmmmmmmdddo.",
        "..oddddddddddo..",
        "...oooooooooo...",
        "................",
        "................",
    ],
    "dough": [
        "................",
        "................",
        "................",
        "................",
        "................",
        "......oooo......",
        "....oollllooo...",
        "...ollllmmmllo..",
        "..ollmmmmmmmmlo.",
        "..olmmmmmmmmmmo.",
        ".olmmmmmmmmmmdo.",
        ".ommmmmmmmmmddo.",
        ".oddmmmmmmddddo.",
        "..oddddddddddo..",
        "...oooooooooo...",
        "................",
    ],
    "string": [
        "................",
        "................",
        ".....mmmm.......",
        "....m....m......",
        "...m..ll..m.....",
        "...m.l..l.m.....",
        "...m.l..l.m.....",
        "....m.ll.m......",
        ".....mmmm.......",
        "........m.......",
        ".........m......",
        "..........m.....",
        "...........m....",
        "............l...",
        "................",
        "................",
    ],
    "snowball": [
        "................",
        "................",
        "................",
        "................",
        "......oooo......",
        ".....ollllo.....",
        "....ollllmmo....",
        "....olllmmmo....",
        "....ollmmmdo....",
        "....ommmmddo....",
        ".....odddddo....",
        "......oooo......",
        "................",
        "................",
        "................",
        "................",
    ],
    "arrow": [
        "................",
        "...........ooo..",
        "..........ollo..",
        ".........olmmo..",
        "..........hmo...",
        ".........hH.....",
        "........hH......",
        ".......hH.......",
        "......hH........",
        ".....hH.........",
        "..f.hH..........",
        "..ffH...........",
        "..Fff...........",
        ".FFfff..........",
        "..F.............",
        "................",
    ],
    "bucket": [
        "................",
        "................",
        "................",
        "...oooooooooo...",
        "..oHhhhhhhhhHo..",
        "..ooFFFFFFFFoo..",
        "..olmmmmmmmmdo..",
        "...olmmmmmmdo...",
        "...oBBBBBBBBo...",
        "...olmmmmmmdo...",
        "...olmmmmmmdo...",
        "....olmmmmdo....",
        "....oBBBBBBo....",
        "....oooooooo....",
        "................",
        "................",
    ],
    "fishing_rod": [
        "................",
        "............hH..",
        "...........hHt..",
        "..........hH.t..",
        ".........hH..t..",
        "........hH...t..",
        ".......hH....t..",
        "......hH.....t..",
        ".....hH......t..",
        "....hH.......t..",
        "...hH........t..",
        "..hH........kt..",
        "..H.........kk..",
        "................",
        "................",
        "................",
    ],
    "sapling": [
        "................",
        "................",
        "......oo........",
        ".....olmo.oo....",
        "....olmmoolmo...",
        "....ommdoomdo...",
        ".....ood.lmmo...",
        "...oo..hHoddo...",
        "..olmo.hH.oo....",
        "..ommdohH.......",
        "...oddhH.oo.....",
        "....oohH.olmo...",
        "......hHoommdo..",
        "......hH..odo...",
        "......hH........",
        ".....hHHH.......",
    ],
    "pine_sapling": [
        "................",
        ".......oo.......",
        "......olmo......",
        "......ommo......",
        ".....olmmdo.....",
        ".....ommmdo.....",
        "....olmmmddo....",
        "....oommmdoo....",
        "....olmmmmdo....",
        "...olmmmmmddo...",
        "...ommmmmmddo...",
        "...oooohHoooo...",
        ".......hH.......",
        ".......hH.......",
        ".......hH.......",
        "......hHHH......",
    ],
    "wheat": [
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
    ],
    "wheat_seeds": [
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
    ],
}

HANDLE = {"h": "#b48a55", "H": "#684a2a"}

# The head colours of each tool material: outline, body, lit edge.
MATERIALS = {
    "wood": {"o": "#4e3620", "m": "#a7804b", "l": "#d0ac72"},
    "stone": {"o": "#36363a", "m": "#828286", "l": "#acacb0"},
    "copper": {"o": "#5a2c12", "m": "#c06a34", "l": "#eea066"},
    "iron": {"o": "#4a4a50", "m": "#c4c4cc", "l": "#ececf2"},
    "gold": {"o": "#6a4e06", "m": "#e8c02c", "l": "#fff08a"},
    "diamond": {"o": "#1c5a58", "m": "#4cd0c8", "l": "#bcf8f2"},
}

def tones(o: str, d: str, m: str, light: str) -> dict:
    """A palette of four tones: outline, shade, body and lit."""
    return {"o": o, "d": d, "m": m, "l": light}


OAK = tones("#5a3e22", "#8a6438", "#b08250", "#c9a46a")
WOOL = tones("#a8a8a4", "#d0d0cc", "#e6e6e2", "#f8f8f6")

# The fat rim and the bone of the meats.
FAT = {"f": "#f0e0d0", "F": "#c8b4a0"}
BONE = {"b": "#f2eee0", "B": "#c4bea8"}
MEAT_RAW = tones("#4a1416", "#9a2a2c", "#c43c3e", "#e86a68")
FAT_COOKED = {"f": "#d8b890", "F": "#a88660"}

# The buckets: the wood one with iron bands, the iron one plain; the
# letter F is what shows inside: dark when empty, water or lava.
WOOD_BUCKET = {**tones("#4e3620", "#8a6438", "#b08250", "#c9a46a"), "h": "#c9a46a", "H": "#5a3e22", "B": "#6a6a72"}
IRON_BUCKET = {**tones("#4a4a50", "#8c8c94", "#c4c4cc", "#ececf2"), "h": "#ececf2", "H": "#6a6a72", "B": "#8c8c94"}
WATER = "#3a6ad0"

# The stem of a sapling: lit and shaded bark.
SAPLING_STEM = {"h": "#8a6438", "H": "#4e3620"}

# Each item: its pixel map and its palette.
ITEMS = {
    "iron_ingot": ("ingot", tones("#4a4a50", "#8c8c94", "#c4c4cc", "#ececf2")),
    "copper_ingot": ("ingot", tones("#5a2c12", "#9a4e22", "#c87038", "#eea066")),
    "gold_ingot": ("ingot", tones("#6a4e06", "#b48a14", "#e8c02c", "#fff08a")),
    "raw_iron": ("raw", tones("#4a3e34", "#8a7462", "#b8a28c", "#dccab4")),
    "raw_copper": ("raw", tones("#5a2c12", "#8a4a22", "#b8683a", "#d89060")),
    "raw_gold": ("raw", tones("#6a4e06", "#a07c14", "#d4ac2c", "#f4d850")),
    "diamond": ("diamond", tones("#1c5a58", "#3ca8a4", "#5cd4cc", "#bcf8f2")),
    "coal": ("coal", tones("#101012", "#1c1c1e", "#2a2a2e", "#48484e")),
    "charcoal": ("charcoal", tones("#1a120c", "#2a1e14", "#3e2e22", "#5a4636")),
    "bone": ("bone", tones("#8a8676", "#c4bfa8", "#e2dcc8", "#f6f2e4")),
    "bonemeal": ("bonemeal", tones("#9a9688", "#c8c4b4", "#ece8dc", "#fbfaf4")),
    "torch": (
        "torch",
        {"h": "#c49a62", "H": "#5e4226", "k": "#1c1c1e", "K": "#38383c", "f": "#f09a28", "F": "#ffe27a"},
    ),
    "wool": ("wool", WOOL),
    "scissors": ("scissors", tones("#3a3a40", "#6a6a72", "#b4b4bc", "#e4e4ea")),
    "wooden_stairs": ("stairs", OAK),
    "stone_stairs": ("stairs", tones("#36363a", "#6a6a6e", "#8e8e92", "#aaaaae")),
    "fence": ("fence", OAK),
    "fence_gate": ("fence_gate", OAK),
    "wooden_door": ("wooden_door", {**OAK, "w": "#2e3a46", "W": "#7c90a4", "k": "#2a2a2e"}),
    "bed": (
        "bed",
        {
            "P": "#a07a48",
            "Q": "#6e5030",
            "r": "#e6e6e2",
            "R": "#f8f8f6",
            "s": "#c8c8c4",
            "w": "#fbfbf9",
            "W": "#d6d6d2",
        },
    ),
    "raw_beef": ("steak", {**MEAT_RAW, **FAT}),
    "raw_pork": ("chop", {**tones("#5a2a2c", "#c86a70", "#e8949a", "#f8bcc0"), **FAT, **BONE}),
    "raw_chicken": ("drumstick", {**tones("#6a4a3a", "#d8a890", "#f0c8b0", "#fce4d4"), **BONE}),
    "raw_mutton": ("leg", {**tones("#4a1a1c", "#8a2c30", "#b04448", "#d47074"), **FAT, **BONE}),
    "fish": ("fish", {**tones("#1e3a4a", "#4a7088", "#7aa4bc", "#b8d8e8"), "e": "#101014", "t": "#5a88a0"}),
    "egg": ("egg", tones("#8a7458", "#d8c4a4", "#f0e2c8", "#fcf6ea")),
    "potato": ("potato", {**tones("#5a3e1e", "#a07a40", "#c8a060", "#e2c486"), "e": "#6a4a24"}),
    "carrot": ("carrot", {**tones("#7a3a0a", "#d06818", "#f08a2a", "#ffb860"), "g": "#5ab03a", "G": "#2e7a22"}),
    "cooked_beef": ("steak", {**tones("#2e1408", "#5a2c14", "#7a4222", "#a0623a"), **FAT_COOKED}),
    "cooked_pork": ("chop", {**tones("#3a1e10", "#8a5a3a", "#b07a52", "#d0a074"), **FAT_COOKED, **BONE}),
    "cooked_chicken": ("drumstick", {**tones("#4a2a10", "#a8642a", "#c88440", "#e8b068"), **BONE}),
    "cooked_mutton": ("leg", {**tones("#2e1810", "#603620", "#80502e", "#a87048"), **FAT_COOKED, **BONE}),
    "cooked_fish": ("fish", {**tones("#3a2412", "#9a6a3a", "#c89458", "#e8c080"), "e": "#101014", "t": "#8a5a30"}),
    "boiled_egg": ("boiled_egg", {**tones("#8a7458", "#d8ccb4", "#eee6d6", "#fcfaf4"), "y": "#f0b828", "Y": "#ffd860"}),
    "baked_potato": ("potato", {**tones("#4a2a0e", "#9a6020", "#c88a38", "#e8b45a"), "e": "#5a3410"}),
    "bread": ("bread", tones("#5a3410", "#a86a28", "#d09040", "#ecbc6a")),
    "dough": ("dough", tones("#9a8a68", "#d8ccb0", "#ece4d0", "#faf6ec")),
    "string": ("string", {"l": "#f4f2ec", "m": "#cfcbc0"}),
    "snowball": ("snowball", tones("#8a98a8", "#c8d4e0", "#e8eef4", "#fbfdff")),
    "arrow": ("arrow", {**tones("#3a3a40", "#6a6a72", "#a4a4ac", "#d8d8e0"), **HANDLE, "f": "#f4f2ec", "F": "#b8b4a8"}),
    "wood_bucket": ("bucket", {**WOOD_BUCKET, "F": "#3a2816"}),
    "wood_water_bucket": ("bucket", {**WOOD_BUCKET, "F": WATER}),
    "iron_bucket": ("bucket", {**IRON_BUCKET, "F": "#2a2a2e"}),
    "iron_water_bucket": ("bucket", {**IRON_BUCKET, "F": WATER}),
    "iron_lava_bucket": ("bucket", {**IRON_BUCKET, "F": "#f07a1a"}),
    "fishing_rod": ("fishing_rod", {**HANDLE, "t": "#e8e8e8", "k": "#6a6a72"}),
    "oak_sapling": ("sapling", {**tones("#1c3a12", "#2e5a1c", "#3e7025", "#5a9038"), **SAPLING_STEM}),
    "birch_sapling": ("sapling", {**tones("#3c5c1a", "#6e9a36", "#8bb74a", "#b4d870"), "h": "#e8e4d8", "H": "#5a5a50"}),
    "beech_sapling": ("sapling", {**tones("#1e3a14", "#4a7a2a", "#6aa040", "#9ccc64"), "h": "#a8a094", "H": "#5e5850"}),
    "pine_sapling": ("pine_sapling", {**tones("#0e2218", "#163324", "#1f4a32", "#2e6446"), **SAPLING_STEM}),
    "wheat": ("wheat", {"e": "#d8b44a", "E": "#f0d478", "s": "#a08a3a", "S": "#7a6628"}),
    "wheat_seeds": ("wheat_seeds", {"d": "#6a5a2a", "m": "#a8924a", "l": "#d0bc6e"}),
}


def sprite_function(rows: list[str], palette: dict) -> dict:
    """The picture of a pixel map: every run of one letter in a row is a
    rectangle one pixel high, painted in that letter's colour over the clear
    background."""
    fn = Function()
    _pixel, x, y = coords(fn)
    row_masks: dict[int, int] = {}
    column_masks: dict[tuple[int, int], int] = {}
    masks: dict[str, int] = {}
    for row, line in enumerate(rows):
        column = 0
        while column < len(line):
            letter = line[column]
            end = column
            while end + 1 < len(line) and line[end + 1] == letter:
                end += 1
            if letter != ".":
                if row not in row_masks:
                    row_masks[row] = between(fn, y, row, row)
                if (column, end) not in column_masks:
                    column_masks[(column, end)] = between(fn, x, column, end)
                run = fn.mul(row_masks[row], column_masks[(column, end)])
                masks[letter] = fn.add(masks[letter], run) if letter in masks else run
            column = end + 1
    picture = clear(fn)
    for letter, mask in masks.items():
        picture = fn.lerp(picture, fn.colour(palette[letter]), mask)
    return fn.result(picture)


def functions() -> dict:
    """The graph function of every item texture, by name."""
    made = {"stick": stick_function()}
    for material, colours in MATERIALS.items():
        for kind, rows in TOOL_SHAPES.items():
            made[f"{material}_{kind}"] = sprite_function(rows, {**HANDLE, **colours})
    for name, (shape, palette) in ITEMS.items():
        made[name] = sprite_function(ITEM_SHAPES[shape], palette)
    return made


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
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    made = functions()
    wanted = sys.argv[1:] or list(made)
    unknown = [name for name in wanted if name not in made]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            build(name, made[name], Path(tmp), SRC, OUT)
