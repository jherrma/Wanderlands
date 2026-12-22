"""The pictures of every block, as data: the one source the block textures are drawn from.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Nothing here is sampled or traced.
The look and the palette are those of game-mechanics/ART-STYLE.md, Block textures. This module
only describes the pictures; `make_block_textures.py` writes them as PNG files. Another drawing
script (the item icons) imports it for the same pictures: `PICTURES[name]` holds one, `.colour(x,
y)` tells its colour at a pixel, and `MATERIALS` holds the tones.

A picture is a map of 16 rows of 16 letters, one letter per pixel; "." is clear. A letter names a
tone of a material, so one map serves several materials (the four tree types, the ores).
"""

from dataclasses import dataclass

SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face
CLEAR = "#00000000"


# ---------------------------------------------------------------- materials


def scaled(colour: str, factor: float) -> str:
    """`colour` lighter or darker in the same hue, as far as its strongest channel allows."""
    channels = [int(colour[i : i + 2], 16) for i in (1, 3, 5)]
    factor = min(factor, 255 / max(channels))
    return "#" + "".join(f"{round(c * factor):02X}" for c in channels)


@dataclass(frozen=True)
class Tones:
    """The three tones of a material. A material outside the tables of ART-STYLE.md gives its base
    only: dark is 15 % darker, light 12 % lighter. Very dark and very light materials name their
    other tones, because the rule's step cannot be seen on them."""

    base: str
    dark: str = ""
    light: str = ""

    def __post_init__(self) -> None:
        object.__setattr__(self, "dark", self.dark or scaled(self.base, 0.85))
        object.__setattr__(self, "light", self.light or scaled(self.base, 1.12))


TREES = ("oak", "birch", "beech", "pine")

MATERIALS = {
    # game-mechanics/ART-STYLE.md, Block textures: palette.
    "dirt": Tones("#8A5A3A", "#754A2E", "#9B6A47"),
    "tilled_dry": Tones("#A87650", "#946541", "#BA8A63"),
    "tilled_wet": Tones("#5C3A28", "#4A2D1F", "#6E4A35"),
    "grass": Tones("#4FA83E", "#3F9033", "#5FBF4A"),
    "stone": Tones("#8D949A", "#6F767C", "#A9B0B6"),
    "oak_bark": Tones("#7A5230", "#6B4428", "#8E6236"),
    "birch_bark": Tones("#DCD7CB", "#C2BAA5", "#F0EEE9"),
    "beech_bark": Tones("#9A9288", "#857C71", "#AAA39B"),
    "pine_bark": Tones("#6E4A32", "#5E3F2B", "#7B5338"),
    # The end of a log: heartwood, growth ring; its light tone is not used.
    "oak_heart": Tones("#C99A5B", "#B5864A"),
    "birch_heart": Tones("#E3CC97", "#D7B66A"),
    "beech_heart": Tones("#D3A27A", "#C78854"),
    "pine_heart": Tones("#D8B06A", "#CE9C44"),
    # Planks: the dark tone is the seam, and the core of the log.
    "oak_planks": Tones("#C8974F", "#8E6236", "#D6A862"),
    "birch_planks": Tones("#E2C88E", "#CB9D36", "#EBD9B1"),
    "beech_planks": Tones("#C98F66", "#9D6137", "#D2A381"),
    "pine_planks": Tones("#DDB46E", "#BC872C", "#E5C58E"),
    # Leaves, each tree type its own green.
    "oak_leaves": Tones("#2F8F3C", light="#3FA64B"),
    "birch_leaves": Tones("#7FB347"),
    "beech_leaves": Tones("#4A7F2C"),
    "pine_leaves": Tones("#2B6350", light="#367A63"),
    # Ground.
    "sand": Tones("#E2D09A", light="#F0E3BA"),
    "gravel": Tones("#93877C"),
    "bedrock": Tones("#43474C", "#2F3236", "#5A5F65"),
    "obsidian": Tones("#2C2340", "#1E172E", "#483A68"),
    "snow": Tones("#F1F5F9", "#DBE5EE", "#FFFFFF"),
    "cloud": Tones("#FFFFFF"),
    # What the ores hold.
    "coal": Tones("#2B2F33", "#1F2225", "#5A6066"),
    "copper": Tones("#CC7439"),
    "iron": Tones("#DDB594"),
    "gold": Tones("#F0C037", light="#FFDE70"),
    "diamond": Tones("#4CCBCB", light="#8DE9E4"),
    # Made things.
    "workbench": Tones("#B8853F"),
    "torch_stick": Tones("#9A6B3A"),
    "flame": Tones("#FFB52E", "#E8702A", "#FFF2B0"),
    "cloth": Tones("#E9E6DF", "#CFC9BE", "#FAF9F6"),
    "glass": Tones("#C4E2EC", "#A5CAD8", "#FFFFFF"),
    # Plants.
    "yellow": Tones("#F5CB33", "#DB9A22", "#FFE26B"),
    "red": Tones("#D93A3A"),
    "orange": Tones("#EE8130"),
    "white": Tones("#ECEEEA", "#CBD0C8", "#FFFFFF"),
    "pink": Tones("#EE9ABF"),
    "blue": Tones("#4A6FE0", "#3450B4", "#6D8DF0"),
    "potato_leaves": Tones("#4C8A3A"),
    "carrot_leaves": Tones("#5FAF3C"),
    "wheat_green": Tones("#6E9E3C"),
    "wheat_gold": Tones("#D9B23F", "#B08A30", "#F0D06A"),
}


# ---------------------------------------------------------------- pictures


@dataclass(frozen=True)
class Picture:
    """One 16 by 16 picture: its map and the colour of each letter."""

    rows: tuple[str, ...]
    colours: dict[str, str]
    # Whether it is a face of a natural material, which keeps the rules for marks of ART-STYLE.md:
    # the letter of its base tone, or nothing for built faces and plants.
    natural: str = ""

    def colour(self, x: int, y: int) -> str:
        letter = self.rows[y][x]
        return CLEAR if letter == "." else self.colours[letter]


def tones(**letters: str) -> dict[str, str]:
    """The colours of a map's letters: `material="xyz"` gives x the base, y the dark and z the
    light tone. Fewer letters leave the later tones out; "_" skips one."""
    colours = {}
    for material, names in letters.items():
        named = MATERIALS[material]
        for letter, colour in zip(names, (named.base, named.dark, named.light)):
            if letter != "_":
                colours[letter] = colour
    return colours


def rows(text: str) -> tuple[str, ...]:
    return tuple(text.split())


class Sheet:
    """An empty map that rectangles are painted on, for pictures that grow from look to look."""

    def __init__(self) -> None:
        self.cells = [["."] * SIZE for _ in range(SIZE)]

    def rect(self, x: int, y: int, width: int, height: int, letter: str) -> None:
        for row in range(max(y, 0), min(y + height, SIZE)):
            for column in range(max(x, 0), min(x + width, SIZE)):
                self.cells[row][column] = letter

    def rows(self) -> tuple[str, ...]:
        return tuple("".join(row) for row in self.cells)


PICTURES: dict[str, Picture] = {}


def picture(name: str, text, colours: dict[str, str], natural: str = "") -> None:
    PICTURES[name] = Picture(rows(text) if isinstance(text, str) else text, colours, natural)


# ---- ground

DIRT = """
dddddddddddddddd
ddDDddddddddddee
ddDDdddddddddddd
dddddddddDDddddd
dddddddddDDddddd
ddddeedddddddddd
dddddddddddddDDd
dddddddddddddDDd
dDDdddddeedddddd
dDDddddddddddddd
dddddddddddddddd
dddddDDdddddeedd
dddddDDddddddddd
dddddddddddddddd
deedddddddDDdddd
ddddddddddDDdddd
"""
picture("dirt", DIRT, tones(dirt="dDe"), "d")

picture(
    "grass_block",
    """
gggggggggggggggg
gghhggggggggGGgg
ggggggggggggGGgg
ggggggGGgggggggg
ggggggGGgggggggg
ghhgggggggggghhg
gggggggggggggggg
ggggggggghhggggg
gggGGggggggggggg
gggGGggggggggGGg
gggggggggggggGGg
gggggggggggggggg
gggggghhgggggggg
ghhgggggggGGgggg
ggggggggggGGgggg
gggggggggggggggg
""",
    tones(grass="gGh"),
    "g",
)

# A grass band with a light top row and square drips, over dirt.
picture(
    "grass_block_side",
    """
hhhhhhhhhhhhhhhh
gggggggggggggggg
gggggggggggggggg
dggdddggdddggddg
ddgdddggddddgddd
dddddddddddddddd
ddddeedddddddDDd
dddddddddddddDDd
dddddddddDDddddd
dDDddddddDDddddd
dDDddddddddddddd
ddddddeeddddDDdd
ddddddddddddDDdd
ddddDDdddddddddd
ddddDDddddeedddd
dddddddddddddddd
""",
    tones(grass="g_h", dirt="dDe"),
)

# Furrows across the block: a lit ridge, its body and a dark hollow, with a few clods fallen in.
# The rest of the block is worked dirt. Dry and wet differ only in their tones.
FURROWS = """
eeeeeeeeeeeeeeee
dddddddddddddddd
DDDDDDDDDDDDDDDD
DDDDddDDDDDDDDDD
eeeeeeeeeeeeeeee
dddddddddddddddd
DDDDDDDDDDDDDDDD
DDDDDDDDDDDddDDD
eeeeeeeeeeeeeeee
dddddddddddddddd
DDDDDDDDDDDDDDDD
DddDDDDDDDDDDDDD
eeeeeeeeeeeeeeee
dddddddddddddddd
DDDDDDDDDDDDDDDD
DDDDDDDDddDDDDDD
"""
picture("tilled_dirt", FURROWS, tones(tilled_dry="dDe"))
picture("tilled_dirt_side", DIRT, tones(tilled_dry="dDe"), "d")
picture("tilled_dirt_wet", FURROWS, tones(tilled_wet="dDe"))
picture("tilled_dirt_wet_side", DIRT, tones(tilled_wet="dDe"), "d")

picture(
    "sand",
    """
ssssssssssssssss
sssSSsssssssssss
sssssssssstttsss
ssssssssssssssss
ssssssSSssssssss
stsssssssssssSSs
stssssssssssssss
sssssssssSSsssss
ssssSSssssssssss
sssssssssssssSSs
ssssssssssssssss
sSSssssttsssssss
ssssssssssssssss
sssssssssssSSsss
sssssSSsssssssss
ssssssssssssssss
""",
    tones(sand="sSt"),
    "s",
)

# Pebbles: more marks than stone and closer to square, in a brown grey.
picture(
    "gravel",
    """
sSSsssssssstttss
sSSsssssssstttss
ssssssSSSsssssss
ssssssSSSsssssss
stttsssssssssSSs
stttsssssssssSSs
sssssssttsssssss
ssssssssssssssss
sssSSssssssSSSss
sssSSssssssSSSss
sssssssSSsssssss
sssssssSSsssssss
SSssssssssssttss
SSssssssssssssss
sssssttsssssssss
ssssssssssssssss
""",
    tones(gravel="sSt"),
    "s",
)

# ---- stone

STONE = """
ssssssssssssssss
sttttsssssssssss
sttttssssssSSSss
sssssssssssSSSss
ssssssssssssssss
ssssSSssssssssss
ssssSSsssssssttt
ssssSSsssssssttt
sssssssstttsssss
sssssssstttsssss
sSSSssssssssssss
sSSSssssssssssss
ssssssssssssSSss
ssssssssssssSSss
ssssssttssssssss
ssssssssssssssss
"""
picture("stone", STONE, tones(stone="sSt"), "s")

# Rounded stones, their corners cut, each with a light top row, between dark joints.
picture(
    "cobblestone",
    """
SttSSStttSSSttSS
ssssSsssssSssssS
ssssSsssssSssssS
SssSSSsssSSSssSS
SSSSSSSSSSSSSSSS
tSSStttSSSttSSSt
ssSsssssSssssSss
ssSsssssSssssSss
ssSsssssSssssSss
sSSSsssSSSssSSSs
SSSSSSSSSSSSSSSS
SSttSSSttttSSStS
SssssSssssssSsss
SssssSssssssSsss
SSssSSSssssSSSsS
SSSSSSSSSSSSSSSS
""",
    tones(stone="sSt"),
)

# Lumps of the ore, lit from above, in stone.
ORE = """
ssssssssssssssss
ssOOOsssssssssss
ssooossssssOOOOs
ssxxxssssssoooos
sssssssttssxxxxs
ssssssssssssssss
sSSsssssssssssss
sSSsssOOOsssssss
ssssssooosssttts
ssssssxxxsssssss
ssssssssssssssss
ssOOsssssssOOOss
ssoosssssssoooss
ssssssSSSssxxxss
ssssssSSSsssssss
ssssssssssssssss
"""
for ore in ("coal", "copper", "iron", "gold", "diamond"):
    picture(f"{ore}_ore", ORE, tones(stone="sSt", **{ore: "oxO"}))

# Smooth dark glass: long level glints.
picture(
    "obsidian",
    """
ssssssssssssssss
sSSSSsssssssssss
sSSSSsssstttssss
ssssssssssssssss
ssssssssssssssss
ssssttttsssssSSS
sssssssssssssSSS
ssssssssssssssss
sssSSSssSSSsssss
sssSSSssSSSsssss
tssssssssssssttt
ssssssssssssssss
ssssSSSSssssssss
ssssSSSSsssSSSss
sssssssssssSSSss
ssssssssssssssss
""",
    tones(obsidian="sSt"),
    "s",
)

# Dark rock with the largest marks, so it reads as harder and heavier than stone.
picture(
    "bedrock",
    """
ssssssssssssssss
sSSSSssssstttsss
sSSSSssssstttsss
sSSSSsssssssssss
ssssssssssssssss
sssssssSSSssssss
ssttsssSSSsssSSs
ssttsssssssssSSs
sssssssssssssSSs
ssssssssssssssss
sssssSSSSsssssss
sssssSSSSssSSSss
tttssssssssSSSss
ssssssssssssssss
ssssssssssssssss
ssssssssssssssss
""",
    tones(bedrock="sSt"),
    "s",
)

# ---- snow and cloud

picture(
    "snow",
    """
ssssssssssssssss
ssSSssssssssssss
sssssssssstttsss
ssssssssssssssss
sssssSSSssssssss
ssssssssssssSSss
sttsssssssssssss
ssssssssssssssss
ssssssssSSSsssss
sssSSsssssssssss
sssssssssssssstt
ssssssssssssssss
ssssssSSssssssss
sssssssssssSSSss
sSSsssssssssssss
ssssssssssssssss
""",
    tones(snow="sSt"),
    "s",
)

# Two courses of large blocks, for faces built of cut pieces.
COURSES = """
tttttttttttStttt
sssssssssssSssss
sssssssssssSssss
sssssssssssSssss
sssssssssssSssss
sssssssssssSssss
sssssssssssSssss
SSSSSSSSSSSSSSSS
tttStttttttttttt
sssSssssssssssss
sssSssssssssssss
sssSssssssssssss
sssSssssssssssss
sssSssssssssssss
sssSssssssssssss
SSSSSSSSSSSSSSSS
"""
picture("snow_block", COURSES, tones(snow="sSt"))

picture("cloud", ("c" * SIZE,) * SIZE, tones(cloud="c"))

# ---- wood

LOG_SIDE = """
bbbbBbbbbbbbbBbb
bBbbbbbBbbbbbBbb
bBbbbbbBbbcbbbbb
bBbbbbbBbbcbbbbb
bBbbbbbbbbcbbbbb
bBbbBbbbbbbbbcbb
bbbbBbbcbbbbbcbb
bbbbBbbcbbbbbcbb
bbbbBbbcbbBbbbbb
bcbbBbbbbbBbbbbb
bcbbbbbbbbBbbbbb
bcbbbbbBbbBbbbbb
bbbbbbbBbbBbbbbb
bbbbbbbBbbbbbbbb
bbbbBbbBbbbbbBbb
bbbbBbbbbbbbbBbb
"""
LOG_TOP = """
bbbbbbbbbbbbbbbb
bbbbbbbbbbbbbbbb
bbbwwwwwwwwwwbbb
bbwwwwwwwwwwwwbb
bbwwrrrrrrrrwwbb
bbwwrwwwwwwrwwbb
bbwwrwkkkkwrwwbb
bbwwrwkkkkwrwwbb
bbwwrwkkkkwrwwbb
bbwwrwkkkkwrwwbb
bbwwrwwwwwwrwwbb
bbwwrrrrrrrrwwbb
bbwwwwwwwwwwwwbb
bbbwwwwwwwwwwbbb
bbbbbbbbbbbbbbbb
bbbbbbbbbbbbbbbb
"""
# Four boards, each with a light top row and a dark seam under it; two have a joint.
PLANKS = """
qqqqqqqqqqqqqqqq
pppppppppppppppp
pppppppppppppppp
PPPPPPPPPPPPPPPP
qqqqqqqqqqqPqqqq
pppppppppppPpppp
pppppppppppPpppp
PPPPPPPPPPPPPPPP
qqqqqqqqqqqqqqqq
pppppppppppppppp
pppppppppppppppp
PPPPPPPPPPPPPPPP
qqqqPqqqqqqqqqqq
ppppPppppppppppp
ppppPppppppppppp
PPPPPPPPPPPPPPPP
"""
for tree in TREES:
    bark, heart, planks = f"{tree}_bark", f"{tree}_heart", f"{tree}_planks"
    picture(f"{tree}_log_side", LOG_SIDE, tones(**{bark: "bBc"}), "b")
    picture(f"{tree}_log_top", LOG_TOP, tones(**{bark: "b", heart: "wr", planks: "_k"}))
    picture(f"{tree}_planks", PLANKS, tones(**{planks: "pPq"}))

# ---- leaves: gaps are fully clear, so the game draws them cut out

LEAVES = """
llllllllllllllll
l...llllDDDlllll
l...llllDDDll..l
llllLLllllllll..
llllllllllllllll
DDlllll...lllllD
DDlllll...llLLlD
llll..llllllllll
llll..llllllllll
lLLlllllDDll...l
llllllllDDll...l
llllDDlllllll..l
l..lDDlLLlllllll
l..lllllll..llll
llllllllll..lLLl
lllllDDlllllllll
"""
# The dense crown of the beech: fewer and smaller gaps.
DENSE_LEAVES = """
llllllllllllllll
lDDDllllLLLlllll
lDDDllllllllDDll
llllll..llllDDll
llLLll..llllllll
llllllllllllllll
llllllllDDDllLLl
l..llllllDDlllll
llllDDllllllllll
lllllllLLlll..ll
llllllllllll..ll
llLLllDDllllllll
llllllDDlllLLlll
lllllllllllllllD
D..lllllDDlllllD
llllLLllDDllllll
"""
# Needles: upright strokes and narrow gaps.
NEEDLES = """
lllLllllDll.llll
lDlLlll.DllllLll
lDlLlll.DllllLlD
lDllll..lllLlLlD
llll.llllDlLlllD
lLll.lDllDlLl.ll
lLll.lDllDlll.ll
lLllllDlllll..ll
lll.lllLllDlllll
Dll.lllLllDllLll
Dl..lDlLllDllLlD
DllllDllll.llLlD
lllLlDllLl.lllll
l.lLllllLl.lDlll
l.lLll.lLlllDl.l
l.llll.lllllDl.l
"""
picture("oak_leaves", LEAVES, tones(oak_leaves="lDL"))
picture("birch_leaves", LEAVES, tones(birch_leaves="lDL"))
picture("beech_leaves", DENSE_LEAVES, tones(beech_leaves="lDL"))
picture("pine_leaves", NEEDLES, tones(pine_leaves="lDL"))

# ---- crafted blocks

picture("furnace", COURSES, tones(stone="sSt"))
# The fire opening is a dark hole with cut corners; behind it lie cold bars or the fire.
FRONT = """
ttttttttttttSttt
ssssssssssssSsss
ssssssssssssSsss
SSSSSSSSSSSSSSSS
tttttttttttttttt
ssssssssssssssss
ssssoooooooossss
sssoooooooooosss
sssoo{0}oosss
sssoo{1}oosss
sssoo{2}oosss
sssoo{3}oosss
sssoo{4}oosss
sssoooooooooosss
ssssssssssssssss
SSSSSSSSSSSSSSSS
"""
picture(
    "furnace_front",
    FRONT.format(*["oSooSo"] * 5),
    tones(stone="sSt", coal="o"),
)
picture(
    "furnace_front_lit",
    FRONT.format("ooffoo", "offffo", "offFfo", "ffFFff", "xfFFfx"),
    tones(stone="sSt", coal="o", flame="fxF"),
)
picture(
    "furnace_top",
    """
tttttttttttttttt
ssssssssssssssss
ssssssssssssssss
ssssssssssssssss
sssssoooooosssss
ssssooSooSoossss
ssssooSooSoossss
ssssooSooSoossss
ssssooSooSoossss
ssssooSooSoossss
ssssooSooSoossss
sssssoooooosssss
ssssssssssssssss
ssssssssssssssss
ssssssssssssssss
SSSSSSSSSSSSSSSS
""",
    tones(stone="sSt", coal="o"),
)

# The three by three crafting grid, cut into boards.
picture(
    "workbench_top",
    """
qqqqqBqqqqBqqqqq
pppppBppppBppppp
pppppBppppBppppp
pppppBppppBppppp
pppppBppppBppppp
BBBBBBBBBBBBBBBB
qqqqqBqqqqBqqqqq
pppppBppppBppppp
pppppBppppBppppp
pppppBppppBppppp
BBBBBBBBBBBBBBBB
qqqqqBqqqqBqqqqq
pppppBppppBppppp
pppppBppppBppppp
pppppBppppBppppp
pppppBppppBppppp
""",
    tones(workbench="p_q", oak_bark="B"),
)
# The side of the bench: its thick top, two legs and a brace, a hammer and a saw hanging on it.
picture(
    "workbench_side",
    """
cccccccccccccccc
BBBBBBBBBBBBBBBB
BBBBBBBBBBBBBBBB
qqqqqqqqqqqqqqqq
BBppppppppppppBB
BBmmmmmpppBBBpBB
BBmmmmmpppBpBpBB
BBppBBppppBBBpBB
BBppBBppppmmmpBB
BBppBBppppmmspBB
BBppBBppppmmmpBB
BBppBBppppmmspBB
BBppppppppmmpsBB
BBppppppppppppBB
BBBBBBBBBBBBBBBB
BBppppppppppppBB
""",
    tones(workbench="p_q", oak_bark="B_c", stone="ms"),
)

# A chest is 14 pixels wide and high: the outermost column on each side and the two uppermost rows
# are not seen. A lid over a box of planks between corner posts; the latch hangs over the gap.
CHEST = """
cccccccccccccccc
cccccccccccccccc
cccccccccccccccc
BBBqqqqqqqqqqBBB
BBBppppppppppBBB
BBBpppp{0}ppppBBB
bbbbbbb{1}bbbbbbb
cccqqqq{2}qqqqccc
BBBpppp{3}ppppBBB
BBBppppppppppBBB
BBBPPPPPPPPPPBBB
BBBqqqqqqqqqqBBB
BBBppppppppppBBB
BBBppppppppppBBB
BBBppppppppppBBB
bbbbbbbbbbbbbbbb
"""
CHEST_WOOD = tones(oak_planks="pPq", oak_bark="Bbc")
picture("chest_side", CHEST.format("pp", "bb", "qq", "pp"), CHEST_WOOD)
picture("chest_front", CHEST.format("ii", "ii", "ii", "II"), CHEST_WOOD | tones(stone="iI"))
# The lid from above: three boards between two bands; the outermost pixels are not seen.
CHEST_TOP = """
BBBqqqqqqqqqqBBB
BBBqqqqqqqqqqBBB
BBBppppppppppBBB
BBBppppppppppBBB
BBBppppppppppBBB
BBBPPPPPPPPPPBBB
BBBqqqqqqqqqqBBB
BBBppppppppppBBB
BBBppppppppppBBB
BBBppppppppppBBB
BBBPPPPPPPPPPBBB
BBBqqqqqqqqqqBBB
BBBppppppppppBBB
BBBppppppppppBBB
BBBppppppppppBBB
BBBppppppppppBBB
"""
picture("chest_top", CHEST_TOP, CHEST_WOOD)


# The halves of a large chest: the picture goes on over the edge where they meet, so each has a
# post or band only at its outer end, and each half of the front one column of the latch.
def end_at_left(pixels: str) -> str:
    """The half whose outer end is at the left: the boards run on to the right edge."""
    return "\n".join(row[:13] + row[10:13] for row in pixels.split())


def end_at_right(pixels: str) -> str:
    """The half whose outer end is at the right: the boards run on to the left edge."""
    return "\n".join(row[3:6] + row[3:] for row in pixels.split())


def turned(pixels: str) -> str:
    """The picture with rows and columns swapped."""
    return "\n".join("".join(column) for column in zip(*pixels.split()))


def with_latch(pixels: str, column: int) -> str:
    """The picture with a one pixel wide part of the latch in a column."""
    rows = [list(row) for row in pixels.split()]
    for row, tone in zip(rows[5:9], "iiiI"):
        row[column] = tone
    return "\n".join("".join(row) for row in rows)


CHEST_SIDE = CHEST.format("pp", "bb", "qq", "pp")
LATCHED = CHEST_WOOD | tones(stone="iI")
picture("chest_front_left", with_latch(end_at_left(CHEST_SIDE), 15), LATCHED)
picture("chest_front_right", with_latch(end_at_right(CHEST_SIDE), 0), LATCHED)
picture("chest_back_left", end_at_left(CHEST_SIDE), CHEST_WOOD)
picture("chest_back_right", end_at_right(CHEST_SIDE), CHEST_WOOD)
# The top face shows the east at the picture's left edge and the south at its upper edge.
picture("chest_top_east", end_at_left(CHEST_TOP), CHEST_WOOD)
picture("chest_top_west", end_at_right(CHEST_TOP), CHEST_WOOD)
picture("chest_top_south", turned(end_at_left(CHEST_TOP)), CHEST_WOOD)
picture("chest_top_north", turned(end_at_right(CHEST_TOP)), CHEST_WOOD)

# A post and two rails of oak on a dark ground, so a row of fences reads as one fence.
picture(
    "fence",
    """
BBBBBBppppBBBBBB
BBBBBBppppBBBBBB
qqqqqqppppqqqqqq
pppppppppppppppp
PPPPPPppppPPPPPP
BBBBBBppppBBBBBB
BBBBBBppppBBBBBB
BBBBBBppppBBBBBB
BBBBBBppppBBBBBB
BBBBBBppppBBBBBB
qqqqqqppppqqqqqq
pppppppppppppppp
PPPPPPppppPPPPPP
BBBBBBppppBBBBBB
BBBBBBppppBBBBBB
BBBBBBppppBBBBBB
""",
    tones(oak_planks="pPq", oak_bark="_B"),
)
# Two posts at the sides and, between two rails, an upright bar.
picture(
    "fence_gate",
    """
ppBBBBBBBBBBBBpp
ppBBBBBBBBBBBBpp
ppqqqqqqqqqqqqpp
pppppppppppppppp
ppPPPPPPPPPPPPpp
ppBBBBppppBBBBpp
ppBBBBppppBBBBpp
ppBBBBppppBBBBpp
ppBBBBppppBBBBpp
ppBBBBppppBBBBpp
ppqqqqqqqqqqqqpp
pppppppppppppppp
ppPPPPPPPPPPPPpp
ppBBBBBBBBBBBBpp
ppBBBBBBBBBBBBpp
ppBBBBBBBBBBBBpp
""",
    tones(oak_planks="pPq", oak_bark="_B"),
)
# Sunken panels: a shadow under their top edge, a lit lower edge.
picture(
    "wooden_door_lower",
    """
pppppppppppppppp
ppPPPPPppPPPPPpp
pprrrrrpprrrrrpp
pprrrrrpprrrrrpp
pprrrrrpprrrrrpp
pprrrrrpprrrrrpp
ppqqqqqppqqqqqpp
pppppppppppppppp
ppPPPPPppPPPPPpp
pprrrrrpprrrrrpp
pprrrrrpprrrrrpp
pprrrrrpprrrrrpp
pprrrrrpprrrrrpp
ppqqqqqppqqqqqpp
pppppppppppppppp
PPPPPPPPPPPPPPPP
""",
    tones(oak_planks="pPq", oak_heart="_r"),
)
picture(
    "wooden_door_upper",
    """
qqqqqqqqqqqqqqqq
pppppppppppppppp
ppPPPPPppPPPPPpp
ppaaaaappaaaaapp
ppaAAaappaAAaapp
ppaAAaappaAAaapp
ppaaaaappaaaaapp
ppaaaaappaaaaapp
ppqqqqqppqqqqqpp
pppppppppppppppp
ppPPPPPppPPPPPpp
pprrrrrpprrrrrpp
pprrrrrpprrrrrpp
pprrrrrpprrrrrpp
ppqqqqqppqqqqqpp
pppppppppppppppp
""",
    tones(oak_planks="pPq", oak_heart="_r", glass="a_A"),
)

# A pale blanket with a turned-down edge; its side hangs over an oak frame on legs.
picture(
    "bed_top",
    """
tttttttttttttttt
tttttttttttttttt
tttttttttttttttt
SSSSSSSSSSSSSSSS
ssssssssssssssss
ssssssssssssssss
sssSSSSsssssssss
ssssssssssssssss
ssssssssssSSSsss
ssssssssssssssss
sSSSssssssssssss
ssssssssssssssss
ssssssSSSSssssss
ssssssssssssSSss
ssssssssssssssss
ssssssssssssssss
""",
    tones(cloth="sSt"),
)
picture(
    "bed_side",
    """
tttttttttttttttt
ssssssssssssssss
ssssssssssssssss
sssSSsssssssssss
sssSSssssssSSsss
sssssssssssSSsss
ssssssssssssssss
SSSSSSSSSSSSSSSS
qqqqqqqqqqqqqqqq
pppppppppppppppp
pppppppppppppppp
PPPPPPPPPPPPPPPP
pppBBBBBBBBBBppp
pppBBBBBBBBBBppp
pppBBBBBBBBBBppp
pppBBBBBBBBBBppp
""",
    tones(cloth="sSt", oak_planks="pPq", oak_bark="_B"),
)

# Clear inside with a visible edge (specification/BLOCKS.md, Glass block), so glass has the one
# edge a face may show; the marks are its glint.
picture(
    "glass",
    """
aaaaaaaaaaaaaaaa
a..............a
a..............a
a..AA..A.......a
a..AA..A.......a
a..AA..A.......a
a..AA..........a
a..............a
a..............a
a..............a
a..........AA..a
a..........AA..a
a..........AA..a
a..............a
a..............a
aaaaaaaaaaaaaaaa
""",
    tones(glass="a_A"),
)

# The torch stands on the last row but one: the game draws the picture one row lower.
picture(
    "torch",
    """
................
......ffff......
......fFFf......
......fFFf......
......ffff......
.......xx.......
.......kk.......
.......kk.......
.......kk.......
.......kk.......
.......kk.......
.......kk.......
.......kk.......
.......kk.......
.......kk.......
................
""",
    tones(flame="fxF", torch_stick="k"),
)

# ---- plants: clear where the plant is not

picture(
    "grass",
    """
................
................
................
................
................
................
................
................
....h.....h.....
.h..g.....g..h..
.g..g.hh..g..g..
.gg.g.gg.gg.gg..
.gg.gGgg.ggGgg.h
.ggGgGgg.ggGgg.g
.ggGgGggGggGggGg
.ggGgGggGggGggGg
""",
    tones(grass="gGh"),
)
picture(
    "high_grass",
    """
.....h..........
.....g....h.....
.h...g....g.....
.g...g....g..h..
.g.h.g....g..g..
.g.g.gg.h.g..g..
.gGg.gg.g.gg.g..
.gGg.gg.g.gg.gg.
.gGg.ggGg.gg.gg.
.gGggggGg.ggGgg.
.gGggggGg.ggGgg.
.gGggggGgGggGgg.
ggGggGgGgGggGggg
ggGggGgGgGggGggg
ggGggGgGgGggGggg
ggGggGgGgGggGggg
""",
    tones(grass="gGh"),
)

STEM = """
.......GG.......
.......GG.......
.......GG..gg...
..gg...GG..gg...
..gg...GGgggg...
..gggggGG.......
.......GG.......
.......GG.......
"""
DANDELION = """
................
................
................
......yyyy......
.....yYYyyy.....
.....yyzzyy.....
.....yyzzyy.....
......yyyy......
"""
POPPY = """
................
................
.....YYYYYY.....
....yyyyyyyy....
....yyykkyyy....
....yyykkyyy....
....yyyyyyyy....
.....zzzzzz.....
"""
TULIP = """
................
................
.....YY..YY.....
.....yyYYyy.....
.....yyyyyy.....
.....yyyyyy.....
.....yyyyyy.....
......zzzz......
"""
CORNFLOWER = """
................
................
...YY..YY..YY...
...yyyyyyyyyy...
.....yzzzzy.....
....yyzzzzyy....
...yyyyyyyyyy...
...yy..yy..yy...
"""
STEM_COLOURS = tones(grass="gG")
picture("dandelion", DANDELION + STEM, {**STEM_COLOURS, **tones(yellow="yzY")})
picture("poppy", POPPY + STEM, {**STEM_COLOURS, **tones(red="yzY", coal="k")})
picture("cornflower", CORNFLOWER + STEM, {**STEM_COLOURS, **tones(blue="yzY")})
for colour in ("red", "orange", "white", "pink"):
    picture(f"{colour}_tulip", TULIP + STEM, {**STEM_COLOURS, **tones(**{colour: "yzY"})})
picture(
    "oxeye_daisy",
    """
................
.......ww.......
....ww.ww.ww....
....wwwwwwww....
.....wyyyyw.....
...wwwyzzywww...
...wwwyzzywww...
.....wyyyyw.....
....wwwwwwww....
....ww.ww.ww....
.......GG..gg...
..gg...GG..gg...
..gg...GGgggg...
..gggggGG.......
.......GG.......
.......GG.......
""",
    {**STEM_COLOURS, **tones(white="__w", yellow="yz")},
)
picture(
    "azure_bluet",
    """
................
................
............ww..
...........wyyw.
..ww.......wyyw.
.wyyw.......ww..
.wyyw..ww...GG..
..ww..wyyw..GG..
..GG..wyyw..GG..
..GG...ww...GG..
..GG...GG...GG..
..GGGG.GG.GGGG..
....GG.GG.GG....
gggGGGGGGGGGGggg
ggg....GG....ggg
.......GG.......
""",
    {**STEM_COLOURS, **tones(white="__w", yellow="y")},
)

OAK_SAPLING = """
................
.....LLLLLL.....
.....llllll.....
...LLllDDllLL...
...llllDDllll...
...DDllllllll...
...DDlllllDDl...
.....lllllDD....
.......kk.......
..LLL..kk.......
..lll..kk.LLL...
..lllkkkk.lll...
.......kkklll...
.......kk.......
.......kk.......
.......kk.......
"""
# Each tree in the shape its description gives it (specification/BLOCKS.md, Trees): the birch slim,
# the beech broad and dense, the pine pointed.
BIRCH_SAPLING = """
......LLLL......
......llll......
.....lllDDl.....
.....llllll.....
.....LLllll.....
.....llllDD.....
.....lDDlll.....
......llll......
......llll......
.......kk..LL...
.......kk..ll...
.......kkkkll...
.......kk.......
.......kk.......
.......kk.......
.......kk.......
"""
BEECH_SAPLING = """
................
................
....LLLLLLLL....
..LLllllllllLL..
.LlllllDDDllllL.
.lllllllllllDDl.
.lDDDllllllllll.
.lllllllLLLllll.
.llllDDllllllDD.
...llllllDDll...
.....llkkll.....
.......kk.......
.......kk.......
.......kk.......
.......kk.......
.......kk.......
"""
PINE_SAPLING = """
.......LL.......
.......ll.......
......LllL......
......llll......
.....llDDl......
.......ll.......
.....LllllL.....
....lllllDDl....
.....lllll......
....LllllllL....
...llDDllllll...
...lllllllDDl...
.......kk.......
.......kk.......
.......kk.......
.......kk.......
"""
SAPLINGS = {"birch": BIRCH_SAPLING, "beech": BEECH_SAPLING, "pine": PINE_SAPLING}
for tree in TREES:
    shape = SAPLINGS.get(tree, OAK_SAPLING)
    picture(f"{tree}_sapling", shape, tones(**{f"{tree}_leaves": "lDL", f"{tree}_bark": "k"}))


def wheat(look: int) -> tuple[str, ...]:
    """Thin stalks that grow taller look by look; from the third look each carries an ear."""
    sheet = Sheet()
    height = (4, 7, 11, 14)[look]
    for column, less in ((1, 1), (4, 0), (7, 2), (10, 0), (13, 1)):
        top = SIZE - height + less
        sheet.rect(column, top, 1, SIZE, "s")
        if look >= 2:
            sheet.rect(column, top, 2, 4, "e")
            sheet.rect(column, top, 2, 1, "E")
        sheet.rect(column + 1, SIZE - height // 2, 1, 2, "s")
    return sheet.rows()


def potato(look: int) -> tuple[str, ...]:
    """Broad leafy bushes, lit from above, that grow taller; the grown look has white flowers."""
    sheet = Sheet()
    height = (3, 5, 8, 10)[look]
    for middle, less in ((2, 1), (8, 0), (13, 1)):
        top = SIZE - height + less
        sheet.rect(middle - 1, top, 3, SIZE, "l")
        sheet.rect(middle - 1, top, 3, 1, "L")
        for tier, y in enumerate(range(top + 1, SIZE, 3)):  # leaves that reach out to the sides
            sheet.rect(middle - 2, y, 5, 2, "l")
            sheet.rect(middle - 2 if tier % 2 else middle + 1, y, 2, 1, "L")
            sheet.rect(middle - 1 if tier % 2 else middle, y + 1, 2, 1, "d")
        if look == 3:
            sheet.rect(middle - 1, top, 2, 2, "w")
            sheet.rect(middle + 1, top + 5, 2, 2, "w")
    return sheet.rows()


def carrot(look: int) -> tuple[str, ...]:
    """Feathery fronds: upright stems with short level leaves; the grown look shows the top of
    the root at the ground."""
    sheet = Sheet()
    height = (3, 6, 9, 12)[look]
    for column, less in ((2, 1), (7, 0), (12, 1)):
        top = SIZE - height + less
        sheet.rect(column, top, 2, SIZE, "f")
        sheet.rect(column, top, 2, 1, "F")
        for y in range(top + 2, SIZE - (3 if look == 3 else 1), 3):
            sheet.rect(column - 1, y, 4, 1, "f")
            if look:
                sheet.rect(column - 2, y - 1, 2, 1, "F")
                sheet.rect(column + 2, y - 1, 2, 1, "F")
        if look == 3:
            sheet.rect(column - 1, SIZE - 3, 4, 1, "O")
            sheet.rect(column - 1, SIZE - 2, 4, 2, "o")
    return sheet.rows()


for look in range(4):  # specification/BLOCKS.md, Plants; game-mechanics/CROPS.md: four looks
    grain = "wheat_gold" if look == 3 else "wheat_green"
    picture(f"wheat_crop_{look}", wheat(look), tones(**{grain: "esE"}))
    picture(f"potato_crop_{look}", potato(look), tones(potato_leaves="ldL", white="__w"))
    picture(f"carrot_crop_{look}", carrot(look), tones(carrot_leaves="f_F", orange="o_O"))


# ---------------------------------------------------------------- cracks

CRACK_STAGES = 15  # game-mechanics/BREAKING-TIMES.md, Break progress: Stages
CRACK_COLOURS = {"x": "#1E1A17D0", "e": "#FFFFFF40"}  # the crack, and the lit lip under it
CRACK_START = (7, 8)  # where the crack begins, near the middle of the face
CRACK = rows("""
...x............
...x.......x....
...xx......x....
....x......xxx..
....xx.......x..
.....x...xxxxx..
.....xxx.x......
.......xxx......
.......x........
..xxxxxx........
..x....x........
..x....xxxx.....
xxx....x..x.....
......xx..xxxx..
......x......x..
......x......x..
""")


def crack_pictures() -> dict[str, Picture]:
    """The crack stages, drawn over any block face. One network of level and upright lines grows
    from its start: each stage shows a further fifteenth of it, nearest pixels first, so it holds
    the whole crack of the stage before it."""
    order, seen = [CRACK_START], {CRACK_START}
    for x, y in order:  # grows while it is walked: nearest first
        for near in ((x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)):
            inside = 0 <= near[0] < SIZE and 0 <= near[1] < SIZE
            if inside and near not in seen and CRACK[near[1]][near[0]] == "x":
                seen.add(near)
                order.append(near)
    stages = {}
    for stage in range(1, CRACK_STAGES + 1):
        shown = order[: -(-len(order) * stage // CRACK_STAGES)]
        sheet = Sheet()
        for x, y in shown:
            sheet.rect(x, y + 1, 1, 1, "e")
        for x, y in shown:
            sheet.rect(x, y, 1, 1, "x")
        stages[f"crack_{stage}"] = Picture(sheet.rows(), CRACK_COLOURS)
    return stages
