"""The icons of the interface, as data: item, status, equipment, warning and button icons, and two
larger pictures: the player's figure and the arrow to a crafting result.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Nothing here is sampled or traced.
The look is that of specification/INTERFACE.md, Icons, and of the approved interface mockups
: plain flat shapes, few marks, slightly rounded corners, no outlines.
Where the mockups draw an icon, it is drawn here from the same shapes.

The tones come from `block_art.py`, and an item that is a block shows the pixels of its block's
picture from there, so the block and its icon stay alike. `make_icons.py` writes the PNG files.

An icon is a list of shapes, painted one over the other, in a box 32 units wide (items and
equipment), 16 units wide (status, warning and row buttons) or 18 units wide (keys and buttons).
"""

import math
from dataclasses import dataclass

from block_art import MATERIALS, PICTURES, TREES

Point = tuple[float, float]


# ---------------------------------------------------------------- shapes


@dataclass(frozen=True)
class Rect:
    x: float
    y: float
    w: float
    h: float
    fill: str
    r: float = 0
    ring: float = 0  # the width of the ring, inwards; 0 is a filled rectangle
    left_r: float | None = None  # the rounding of the two upper corners, where it is another than `r`
    right_r: float | None = None

    def distance(self, px: float, py: float) -> float:
        """How far (px, py) lies outside the shape; below zero inside it."""
        left, top = px < self.x + self.w / 2, py < self.y + self.h / 2
        upper = self.left_r if left else self.right_r
        r = upper if top and upper is not None else self.r
        dx = abs(px - self.x - self.w / 2) - self.w / 2 + r
        dy = abs(py - self.y - self.h / 2) - self.h / 2 + r
        outside = math.hypot(max(dx, 0), max(dy, 0)) + min(max(dx, dy), 0) - r
        return max(outside, -outside - self.ring) if self.ring else outside


@dataclass(frozen=True)
class Ellipse:
    x: float
    y: float
    w: float
    h: float
    fill: str
    turn: float = 0  # degrees, clockwise
    ring: float = 0  # the width of the ring, inwards; 0 is a filled ellipse

    def distance(self, px: float, py: float) -> float:
        a, b = self.w / 2, self.h / 2
        dx, dy = px - self.x - a, py - self.y - b
        c, s = math.cos(math.radians(self.turn)), math.sin(math.radians(self.turn))
        u, v = dx * c + dy * s, dy * c - dx * s
        k = math.hypot(u / a, v / b)
        slope = math.hypot(u / a**2, v / b**2)
        outside = k * (k - 1) / slope if slope else -min(a, b)
        return max(outside, -outside - self.ring) if self.ring else outside


def near_line(px: float, py: float, a: Point, b: Point) -> float:
    ex, ey = b[0] - a[0], b[1] - a[1]
    t = ((px - a[0]) * ex + (py - a[1]) * ey) / (ex * ex + ey * ey)
    t = min(max(t, 0), 1)
    return math.hypot(px - a[0] - t * ex, py - a[1] - t * ey)


@dataclass(frozen=True)
class Shape:
    """A shape with straight edges; `r` widens it with round corners."""

    points: tuple[Point, ...]
    fill: str
    r: float = 0
    ring: float = 0  # the width of the ring, inwards; 0 is a filled shape

    def distance(self, px: float, py: float) -> float:
        inside, near = False, math.inf
        for a, b in zip(self.points, self.points[1:] + self.points[:1]):
            near = min(near, near_line(px, py, a, b))
            if (a[1] > py) != (b[1] > py):
                if px < (b[0] - a[0]) * (py - a[1]) / (b[1] - a[1]) + a[0]:
                    inside = not inside
        outside = (-near if inside else near) - self.r
        return max(outside, -outside - self.ring) if self.ring else outside


@dataclass(frozen=True)
class Line:
    """A line through the points, `width` wide, with round ends."""

    points: tuple[Point, ...]
    width: float
    fill: str

    def distance(self, px: float, py: float) -> float:
        parts = zip(self.points, self.points[1:])
        return min(near_line(px, py, a, b) for a, b in parts) - self.width / 2


@dataclass(frozen=True)
class Pixels:
    """Part of a block's picture, each of its pixels 2 units wide: `size` pixels from the pixel
    (`left`, `top`) on, at (x, y), with the outer corners rounded by `r`."""

    picture: str
    left: int
    top: int
    size: int
    x: float
    y: float
    r: float = 3

    @property
    def fill(self) -> str:
        return ""

    def distance(self, px: float, py: float) -> float:
        return Rect(self.x, self.y, 2 * self.size, 2 * self.size, "", self.r).distance(px, py)

    def colour(self, px: float, py: float) -> str:
        last = self.size - 1
        column = self.left + min(max(int((px - self.x) // 2), 0), last)
        row = self.top + min(max(int((py - self.y) // 2), 0), last)
        return PICTURES[self.picture].colour(column, row)


Icon = list[Rect | Ellipse | Shape | Line | Pixels]


def points(text: str) -> tuple[Point, ...]:
    """Points written as in a path: "x y x y ..."."""
    numbers = [float(part) for part in text.split()]
    return tuple(zip(numbers[::2], numbers[1::2]))


def shape(text: str, fill: str, r: float = 0) -> Shape:
    return Shape(points(text), fill, r)


def line(text: str, width: float, fill: str) -> Line:
    return Line(points(text), width, fill)


# ---------------------------------------------------------------- items

M = MATERIALS
HANDLE = M["torch_stick"].base
GRIP = M["oak_bark"].dark
STEEL, STEEL_LIGHT = "#B8C0C8", "#C9D2DA"  # as the mockups' tool heads and blade

ITEMS: dict[str, Icon] = {}

# ---- blocks: 13 by 13 pixels of the block's own picture, 26 units wide as the mockups' blocks

FACES = {
    "dirt": ("dirt", 1, 1),
    "tilled_dirt": ("tilled_dirt", 1, 0),
    "sand": ("sand", 2, 1),
    "gravel": ("gravel", 1, 1),
    "cobblestone": ("cobblestone", 0, 0),
    "obsidian": ("obsidian", 0, 1),
    "bedrock": ("bedrock", 1, 1),
    "snow_block": ("snow_block", 1, 0),
    **{f"{ore}_ore": (f"{ore}_ore", 2, 1) for ore in ("coal", "copper", "iron", "gold", "diamond")},
    **{f"{tree}_leaves": (f"{tree}_leaves", 0, 1) for tree in TREES},
}
for name, (face, left, top) in FACES.items():
    ITEMS[name] = [Pixels(face, left, top, 13, 3, 3)]
for tree in TREES:  # the gaps show the leaves behind, not the slot
    ITEMS[f"{tree}_leaves"].insert(0, Rect(3, 3, 26, 26, M[f"{tree}_leaves"].dark, 3))

# The plants show their whole picture.
for name in (
    *("grass", "high_grass", "dandelion", "poppy", "azure_bluet", "oxeye_daisy", "cornflower"),
    *(f"{colour}_tulip" for colour in ("red", "orange", "white", "pink")),
    *(f"{tree}_sapling" for tree in TREES),
):
    ITEMS[name] = [Pixels(name, 0, 0, 16, 0, 0, 0)]


def block(fill: str) -> Rect:
    return Rect(3, 3, 26, 26, fill, 3)


# As the mockups draw them, in the tones of the block.
ITEMS["stone"] = [
    block(M["stone"].base),
    Rect(7, 8, 8, 5, M["stone"].light),
    Rect(18, 16, 7, 6, M["stone"].dark),
    Rect(8, 20, 5, 4, M["stone"].dark),
]
ITEMS["grass_block"] = [
    block(M["dirt"].base),
    Rect(3, 3, 26, 9, M["grass"].base, 3),
    Rect(3, 8, 26, 4, M["grass"].base),
    Rect(8, 12, 4, 4, M["grass"].base),
    Rect(19, 12, 5, 6, M["grass"].base),
]
# A bench with a hammer on it: legs and a brace, a thick top seen a little from above.
ITEMS["workbench"] = [
    Rect(5, 18, 5, 12, M["oak_bark"].base, 1),
    Rect(22, 18, 5, 12, M["oak_bark"].base, 1),
    Rect(10, 23, 12, 3, M["oak_bark"].dark),
    shape("7 11 25 11 30 17 2 17", M["workbench"].base, 0.5),
    Rect(2, 17, 28, 4, M["oak_bark"].base, 1),
    line("9 14 18 6", 3, M["oak_bark"].dark),
    shape("13 3 17 0.5 24 8 20.5 11", M["stone"].dark, 0.5),
]
for tree in TREES:
    bark, heart, planks = M[f"{tree}_bark"], M[f"{tree}_heart"], M[f"{tree}_planks"]
    ITEMS[f"{tree}_log"] = [
        block(bark.base),
        Rect(8, 8, 16, 16, heart.base, 2),
        Rect(13, 13, 6, 6, planks.dark),
    ]
    ITEMS[f"{tree}_planks"] = [
        block(planks.base),
        Rect(3, 11, 26, 2, planks.dark),
        Rect(3, 20, 26, 2, planks.dark),
        Rect(14, 4, 2, 7, planks.dark),
        Rect(20, 13, 2, 7, planks.dark),
    ]


def stairs(base: str, top: str, seam: str, marks: Icon) -> Icon:
    """Three steps seen from the side, each with a lit top."""
    steps = [(3, 21, 26, 8), (12, 12, 17, 9), (21, 3, 8, 9)]
    drawn: Icon = [Rect(x, y, w, h, base, 1) for x, y, w, h in steps]
    drawn += [Rect(x, y, 9 if x < 21 else 8, 2, top, 1) for x, y, _, _ in steps]
    drawn += [Rect(12, 20, 17, 2, seam), Rect(21, 11, 8, 2, seam)]
    return drawn + marks


for tree in TREES:
    planks = M[f"{tree}_planks"]
    marks: Icon = [Rect(17, 22, 2, 7, planks.dark), Rect(24, 13, 2, 7, planks.dark)]
    ITEMS[f"{tree}_wooden_stairs"] = stairs(planks.base, planks.light, planks.dark, marks)
grey = M["stone"]
ITEMS["stone_stairs"] = stairs(
    grey.base,
    grey.light,
    grey.dark,
    [Rect(10, 22, 2, 7, grey.dark), Rect(20, 22, 2, 7, grey.dark), Rect(16, 13, 2, 7, grey.dark)],
)

# The furnace shows its cold front.
ITEMS["furnace"] = [
    block(grey.base),
    Rect(4, 3, 24, 2, grey.light, 1),
    Rect(3, 10, 26, 2, grey.dark),
    Rect(19, 5, 2, 5, grey.dark),
    Rect(8, 15, 16, 11, M["coal"].base, 2),
    Rect(12, 18, 2, 8, grey.dark),
    Rect(18, 18, 2, 8, grey.dark),
]
oak, bark = M["oak_planks"], M["oak_bark"]
# The chest from its front: the lid, the box of planks between two posts, and the latch.
ITEMS["chest"] = [
    Rect(3, 5, 26, 23, oak.base, 2),
    Rect(3, 5, 26, 3, bark.light, 2),
    Rect(3, 12, 26, 2, bark.dark),
    Rect(7, 20, 18, 2, oak.dark),
    Rect(3, 7, 4, 21, bark.base, 1),
    Rect(25, 7, 4, 21, bark.base, 1),
    Rect(13, 10, 6, 8, M["stone"].base, 1),
    Rect(15, 14, 2, 2, M["stone"].dark),
]
ITEMS["fence"] = [
    Rect(3, 10, 26, 4, oak.light),
    Rect(3, 14, 26, 1, oak.dark),
    Rect(3, 19, 26, 4, oak.light),
    Rect(3, 23, 26, 1, oak.dark),
    Rect(6, 4, 6, 25, oak.base, 1),
    Rect(20, 4, 6, 25, oak.base, 1),
]
ITEMS["fence_gate"] = [
    Rect(6, 9, 20, 4, oak.light),
    Rect(6, 13, 20, 1, oak.dark),
    Rect(6, 21, 20, 4, oak.light),
    Rect(6, 25, 20, 1, oak.dark),
    Rect(12, 9, 3, 16, oak.light),
    Rect(17, 9, 3, 16, oak.light),
    Rect(2, 5, 5, 24, bark.base, 1),
    Rect(25, 5, 5, 24, bark.base, 1),
]
pane, clear_pane = M["glass"].dark, M["glass"].base + "80"
ITEMS["wooden_door"] = [
    Rect(8, 2, 16, 28, oak.base, 2),
    Rect(11, 5, 4, 7, M["glass"].base),
    Rect(17, 5, 4, 7, M["glass"].base),
    Rect(11, 15, 4, 11, oak.dark),
    Rect(17, 15, 4, 11, oak.dark),
]
ITEMS["bed"] = [
    Rect(2, 9, 4, 19, oak.dark, 1),
    Rect(26, 14, 4, 14, oak.dark, 1),
    Rect(4, 20, 24, 5, oak.base),
    Rect(6, 14, 20, 7, M["cloth"].dark, 1),
    Rect(6, 12, 7, 5, M["cloth"].light, 1),
]
ITEMS["glass"] = [
    Rect(3, 3, 26, 26, pane, 3),
    Rect(6, 6, 20, 20, M["glass"].base, 1),
    Rect(9, 9, 4, 8, M["glass"].light),
    Rect(15, 9, 2, 5, M["glass"].light),
    Rect(20, 19, 3, 4, M["glass"].light),
]
ITEMS["glass_pane"] = [
    Rect(10, 2, 12, 28, pane, 2),
    Rect(12, 4, 8, 24, M["glass"].base, 1),
    Rect(14, 7, 2, 8, M["glass"].light),
    Rect(17, 20, 2, 4, M["glass"].light),
]
ITEMS["torch"] = [
    Rect(14, 12, 5, 17, HANDLE),
    Rect(12, 4, 9, 9, M["flame"].base, 2),
    Rect(15, 7, 3, 3, M["flame"].light),
]
snow = M["snow"]
ITEMS["snow"] = [  # one layer; mostly in the dark tone, as a slot can be nearly as pale as snow
    Rect(3, 17, 26, 11, snow.dark, 2),
    Rect(3, 17, 26, 3, snow.light, 1),
    Rect(8, 22, 5, 2, snow.light),
    Rect(19, 23, 4, 2, snow.light),
]
ITEMS["cloud"] = [
    Rect(2, 14, 28, 9, M["cloud"].base, 1),
    Rect(8, 8, 13, 8, M["cloud"].base, 1),
    Rect(2, 21, 28, 2, snow.dark, 1),
]
cloth = M["cloth"]
ITEMS["wool"] = [
    Rect(4, 4, 24, 24, cloth.dark, 7),
    Rect(9, 9, 6, 2, cloth.light),
    Rect(17, 12, 6, 2, cloth.light),
    Rect(8, 16, 6, 2, cloth.light),
    Rect(17, 20, 6, 2, cloth.light),
    Rect(10, 23, 4, 2, cloth.light),
]

# ---- tools: the mockups' pickaxe, axe and sword; the head in the colour of its material

TOOL_HEADS = {  # head, blade of the sword, mark on the head
    "wood": (M["oak_planks"].light, M["oak_planks"].light, M["oak_planks"].dark),
    "stone": ("#7C838A", "#7C838A", "#5F666C"),
    "copper": (M["copper"].base, M["copper"].base, M["copper"].light),
    "iron": (STEEL, STEEL_LIGHT, STEEL_LIGHT),
    "gold": (M["gold"].base, M["gold"].base, M["gold"].light),
    "diamond": (M["diamond"].base, M["diamond"].base, M["diamond"].light),
}
for material, (head, blade, mark) in TOOL_HEADS.items():
    marked = material != "iron"  # the mockups' heads are plain
    ITEMS[f"{material}_pickaxe"] = [
        shape("7 26 19 12 22 15 10 29", HANDLE),
        shape("8 7 18 4 28 8 29 18 25 24 24 13 18 9", head),
        *([shape("18 4 23 6 23 9 18 7", mark)] if marked else []),
    ]
    ITEMS[f"{material}_axe"] = [
        shape("7 26 20 11 23 14 10 29", HANDLE),
        shape("15 5 26 4 28 16 22 18 16 12", head),
        *([shape("22 4.4 26 4 28 16 25 17", mark)] if marked else []),
    ]
    ITEMS[f"{material}_sword"] = [
        shape("24 4 28 4 28 8 14 22 10 18", blade),
        *([shape("24 4 28 4 12 20 10 18", mark)] if marked else []),
        shape("7 17 15 25 13 27 5 19", GRIP),
        shape("6 23 9 26 5 29 3 27", HANDLE),
    ]
    ITEMS[f"{material}_shovel"] = [
        shape("4 25 16 13 19 16 7 28", HANDLE),
        shape("14 12 17 9 24 4 28 4 28 8 23 15 20 18", head),
        *([shape("17 13 24 6 26 8 19 15", mark)] if marked else []),
    ]
    ITEMS[f"{material}_hoe"] = [
        shape("6 26 22 7 25 10 9 29", HANDLE),
        shape("9 5 26 4 28 7 26 11 22 9 14 10 12 14 8 13", head),
        *([shape("8 9 13.5 10 12 14 8 13", mark)] if marked else []),
    ]
ITEMS["scissors"] = [
    Ellipse(4, 19, 10, 10, M["red"].dark, ring=3),
    Ellipse(18, 19, 10, 10, M["red"].dark, ring=3),
    shape("22 3 24 7 14 22 10 20", STEEL),
    shape("10 3 8 7 18 22 22 20", STEEL_LIGHT),
    Rect(14.5, 13.5, 3, 3, grey.dark, 1.5),
]
ITEMS["fishing_rod"] = [
    shape("3 27 23 3 26 5 6 30", HANDLE),
    line("24 5 24 20", 1.5, cloth.dark),
    Rect(21.5, 18, 5, 4, M["red"].base, 1),
    Rect(21.5, 22, 5, 3, cloth.light, 1),
    Rect(8, 19, 4, 4, grey.dark, 1),
]
ITEMS["lighter"] = [  # a bent piece of steel, a flint and the spark between them
    line("9 6 5 10 5 21 9 25", 4, STEEL),
    line("9 6 17 6", 4, STEEL),
    line("9 25 17 25", 4, STEEL),
    line("8 6 16 6", 1.5, STEEL_LIGHT),
    shape("17 12 24 10 29 15 27 22 20 23 15 18", "#3E434B"),
    shape("19 13 23 12 25 15 20 17", "#6B727D"),
    shape("12 12 14 15 12 18 10 15", "#F2B01D"),
]
ITEMS["arrow"] = [
    line("8 24 23 9", 2.5, HANDLE),
    shape("28 4 26 13 19 6", STEEL),
    shape("4 22 9 17 12 20 7 25", cloth.dark),
    shape("7 25 12 20 15 23 10 28", M["red"].base),
]
ITEMS["stick"] = [shape("6 24 22 6 26 9 10 27", HANDLE)]


def bucket(side: str, rim: str, inside: str, bands: Icon) -> Icon:
    return [
        shape("6 9 26 9 23 28 9 28", side),
        *bands,
        shape("8 9 24 9 23.3 14 8.7 14", inside),
        Rect(5, 7, 22, 3, rim, 1),
    ]


WATER, LAVA = "#3F8FE0", "#F2701D"
wood_bands: Icon = [Rect(7.5, 19, 17, 2.5, grey.dark), Rect(15, 14, 2, 14, oak.dark)]
for contents, inside in (("", None), ("_water", WATER), ("_lava", LAVA)):
    ITEMS[f"iron{contents}_bucket"] = bucket("#AEB7BF", grey.base, inside or "#6F767C", [])
    if contents != "_lava":  # specification/BLOCKS.md, Lava: only iron holds it
        ITEMS[f"wood{contents}_bucket"] = bucket(
            oak.base, bark.base, inside or bark.dark, wood_bands
        )

# ---- materials

for metal in ("iron", "copper", "gold"):
    lump = M[metal]
    bar = (STEEL, STEEL_LIGHT, grey.base) if metal == "iron" else (lump.base, lump.light, lump.dark)
    ITEMS[f"{metal}_ingot"] = [
        shape("4 19 28 19 30 25 2 25", bar[2], 1),
        shape("8 11 24 11 28 19 4 19", bar[0], 1),
        shape("9 12 23 12 24 15 8 15", bar[1]),
    ]
    ITEMS[f"raw_{metal}"] = [
        shape("5 17 10 8 19 5 27 12 26 22 18 28 8 25", lump.base),
        shape("11 10 18 8 20 12 13 14", lump.light),
        Rect(19, 16, 5, 5, grey.dark),
        Rect(9, 18, 4, 4, grey.dark),
        Rect(15, 23, 4, 2.5, lump.dark),
    ]
gem = M["diamond"]
ITEMS["diamond"] = [
    shape("9 6 23 6 29 13 16 28 3 13", gem.base),
    shape("9 6 23 6 29 13 3 13", gem.light),
    shape("11 13 21 13 16 28", gem.dark),
]
ITEMS["coal"] = [
    shape("6 14 14 6 24 8 27 18 20 27 9 25", M["coal"].base),
    shape("12 12 17 10 16 15", M["coal"].light),
]
ITEMS["flint"] = [  # a dark stone chipped to a sharp edge
    shape("7 22 10 11 18 4 25 9 26 19 19 28 11 27", "#3E434B"),
    shape("10 12 18 5 19 14 12 20", "#6B727D"),
    shape("19 14 25 10 25 18 20 21", "#565D67"),
    shape("12 20 19 14 20 21 16 26", "#2B2F35"),
]
ITEMS["charcoal"] = [  # a burnt piece of wood, its end lit
    shape("5 20 18 5 27 13 14 28", "#44362D"),
    shape("5 20 14 28 11 30 3 23", "#6E5A4B"),
    shape("13 14 15 12 21 18 19 20", "#2C231D"),
    shape("18 8 20 6 25 11 23 13", "#2C231D"),
]
ITEMS["bone"] = [
    line("10 22 22 10", 5, "#E6DFC9"),
    Ellipse(4, 18, 8, 8, "#E6DFC9"),
    Ellipse(7, 21, 8, 8, "#E6DFC9"),
    Ellipse(17, 3, 8, 8, "#E6DFC9"),
    Ellipse(20, 6, 8, 8, "#E6DFC9"),
    line("13 21 21 13", 1.5, "#C9BF9F"),
]
ITEMS["bonemeal"] = [
    shape("4 25 11 14 16 11 21 14 28 25", "#E6DFC9", 1.5),
    Rect(13, 15, 4, 3, "#C9BF9F"),
    Rect(8, 21, 4, 3, "#C9BF9F"),
    Rect(19, 20, 4, 3, "#C9BF9F"),
    Rect(22, 8, 3, 3, "#E6DFC9"),
    Rect(8, 8, 3, 3, "#E6DFC9"),
]
ITEMS["string"] = [
    line("6 8 24 8 26 12 23 16 9 16 6 20 9 24 26 24", 3, "#B9BFC2"),
]
ITEMS["snowball"] = [
    Ellipse(5, 5, 22, 22, snow.dark),
    Rect(9, 9, 7, 4, snow.light),
    Rect(9, 13, 3, 3, snow.light),
    Rect(18, 18, 4, 3, snow.light),
]
SEEDS = ("#C9B458", "#B39C3E", "#D8C66E")
ITEMS["wheat_seeds"] = [
    Ellipse(7, 14, 8, 11, SEEDS[0]),
    Ellipse(17, 9, 8, 11, SEEDS[1]),
    Ellipse(16, 20, 7, 9, SEEDS[2]),
]
ears = M["wheat_gold"]
ITEMS["wheat"] = [
    *[Rect(x + 1.5, y + 10, 2, 28 - y - 10, ears.dark) for x, y in ((5, 6), (13, 3), (21, 6))],
    *[Rect(x, y, 5, 13, ears.base, 1.5) for x, y in ((5, 6), (13, 3), (21, 6))],
    *[Rect(x, y + 4 * k, 5, 1.5, ears.light) for x, y in ((5, 6), (13, 3), (21, 6)) for k in (1, 2)],
    Rect(5, 21, 21, 3, HANDLE, 1),
]

# ---- food

CRUST, CUT = "#C98A3C", "#F0C987"
ITEMS["bread"] = [Rect(3, 10, 26, 14, CRUST, 7), *[Rect(x, 12, 2, 6, CUT) for x in (9, 15, 21)]]
ITEMS["dough"] = [
    Rect(4, 11, 24, 15, "#EBD6AE", 7),
    Rect(9, 7, 13, 12, "#EBD6AE", 6),
    Rect(10, 13, 5, 2, "#D4B985"),
    Rect(18, 18, 5, 2, "#D4B985"),
]
ITEMS["egg"] = [
    Ellipse(8, 9, 16, 18, "#E8CFA8"),
    Ellipse(9, 4, 14, 20, "#E8CFA8"),
    Rect(12, 9, 3, 4, "#F6E7CC"),
]
ITEMS["boiled_egg"] = [  # cut open
    Ellipse(6, 9, 20, 19, cloth.dark),
    Ellipse(7, 4, 18, 22, cloth.light),
    Ellipse(10, 11, 12, 12, M["yellow"].base),
    Rect(13, 14, 3, 3, M["yellow"].light),
]


def potato(skin: str, marks: Icon) -> Icon:
    return [Ellipse(4, 7, 24, 18, skin, turn=-20), *marks]


eyes = "#A67C3C"
ITEMS["potato"] = potato(
    "#C99C54", [Rect(10, 14, 3, 2, eyes), Rect(18, 10, 3, 2, eyes), Rect(17, 18, 3, 2, eyes)]
)
ITEMS["baked_potato"] = potato(
    "#9A6433", [shape("8 18 13 13 21 11 25 13 20 17 13 20", CUT), Rect(14, 14, 5, 3, "#F5CB33")]
)
ITEMS["carrot"] = [
    shape("20 11 26 5", M["carrot_leaves"].dark, 1.5),
    shape("18 9 19 3", M["carrot_leaves"].base, 1.5),
    shape("22 13 28 12", M["carrot_leaves"].base, 1.5),
    shape("15 9 23 17 6 27 5 26", M["orange"].base, 1),
    shape("15 13 18 16 17 17 14 14", M["orange"].dark),
    shape("11 18 14 21 13 22 10 19", M["orange"].dark),
]


def meats(kind: str, meat: str, mark: str, fat: str) -> Icon:
    bone = "#EFE8D6"
    if kind == "beef":  # a broad steak with a rim of fat
        return [
            shape("7 10 18 6 26 10 26 19 17 25 7 22", fat, 2.5),
            shape("8 11 18 8 24 11 24 18 17 23 8 20.5", meat, 1.5),
            Rect(12, 12, 6, 2.5, mark),
            Rect(16, 17, 5, 2.5, mark),
        ]
    if kind == "pork":  # a slice of ham with its round bone
        return [
            Ellipse(2, 6, 28, 20, fat, turn=-15),
            Ellipse(4, 8, 24, 16, meat, turn=-15),
            Ellipse(9, 13, 7, 7, bone),
            Rect(11.5, 15.5, 2, 2, mark),
            Rect(18, 11, 5, 2, mark),
            Rect(19, 17, 4, 2, mark),
        ]
    if kind == "chicken":  # a drumstick
        return [
            line("8 24 15 17", 4, bone),
            Ellipse(3, 21, 6, 6, bone),
            Ellipse(6, 24, 6, 6, bone),
            Ellipse(12, 3, 16, 19, meat, turn=35),
            shape("17 8 21 6 22 9 18 11", mark),
        ]
    return [  # mutton: a chop on a long bone
        line("4 27 15 16", 4, bone),
        shape("14 8 21 5 26 9 26 16 20 20 14 18", fat, 2.5),
        shape("15 9 21 7 24 10 24 15 20 18 15 16", meat, 1.5),
        Rect(17, 10, 5, 2.5, mark),
    ]


MEATS = {  # raw, cooked: the meat, its mark, its fat
    "beef": (("#C73E3E", "#E27C74", "#F0D9CC"), ("#7A4528", "#5C321C", "#B98452")),
    "pork": (("#EE9A9A", "#F7BDB8", "#F9DDD3"), ("#C98A4B", "#A66C34", "#E2B77C")),
    "chicken": (("#F2BFA0", "#F9DCC8", ""), ("#C67A2E", "#E0A052", "")),
    "mutton": (("#B8433F", "#D9756C", "#EBCFC0"), ("#8A5230", "#6B3D22", "#C08A58")),
}
for kind, (raw, cooked) in MEATS.items():
    ITEMS[f"raw_{kind}"] = meats(kind, *raw)
    ITEMS[f"cooked_{kind}"] = meats(kind, *cooked)


def fish(body: str, fin: str, belly: str, marks: Icon) -> Icon:
    return [
        shape("22 16 29 9 29 23", fin),
        shape("11 9 18 6 20 10", fin),
        Ellipse(3, 8, 22, 16, body),
        Rect(9, 18, 9, 3, belly, 1.5),
        Rect(7, 13, 3, 3, M["coal"].base),
        *marks,
    ]


ITEMS["fish"] = fish("#6FA3C4", "#4F82A3", "#B9D5E4", [])
ITEMS["cooked_fish"] = fish(
    "#C48A4A",
    "#99632F",
    "#E2B77C",
    [Rect(x, 11, 2, 6, "#99632F") for x in (13, 17, 21)],
)

# ---------------------------------------------------------------- status and equipment icons

WHITE = "#FFFFFF"  # drawn white: the interface paints them in the colour of the scheme


def health(fill: str) -> Icon:
    return [Rect(6, 1, 4, 14, fill, 1), Rect(1, 6, 14, 4, fill, 1)]


def bowl(fill: str) -> Icon:
    return [shape("1 7 15 7 13 13 3 13", fill), Rect(4, 2, 2, 4, fill), Rect(9, 1, 2, 5, fill)]


def air(fill: str) -> Icon:
    return [Ellipse(1, 5, 10, 10, fill, ring=2), Ellipse(10, 1, 5, 5, fill, ring=1.5)]


STATUS: dict[str, Icon] = {"health": health(WHITE), "hunger": bowl(WHITE), "air": air(WHITE)}
STATUS["air_burst"] = [
    Rect(7, 1, 2, 3, WHITE),
    Rect(7, 12, 2, 3, WHITE),
    Rect(1, 7, 3, 2, WHITE),
    Rect(12, 7, 3, 2, WHITE),
    *[Rect(x, y, 2, 2, WHITE) for x in (3, 11) for y in (3, 11)],
]
for scheme, colour in (("light", "#C77A1A"), ("dark", "#E59A3A")):
    STATUS[f"warning_{scheme}"] = [
        shape("8 1 15.5 14.5 0.5 14.5", colour),
        Rect(7, 6, 2, 4.5, WHITE),
        Rect(7, 11.5, 2, 2, WHITE),
    ]

# The pictures of the round buttons of a world list row, as the mockups draw them.
ROW_BUTTONS: dict[str, Icon] = {
    "play": [shape("4 2 14 8 4 14", WHITE)],
    "pencil": [shape("11 1.5 14.5 5 6.5 13 3 9.5", WHITE), shape("2 10.5 5.5 14 1 15", WHITE)],
    "trash_can": [
        Rect(6, 1, 4, 2, WHITE),
        Rect(2, 3, 12, 2, WHITE, 1),
        shape("3.5 6.5 12.5 6.5 11.5 15 4.5 15", WHITE),
    ],
}

# The pictures of the keys, the mouse and the buttons of a controller, by their place on it, in a box
# 18 units wide, as the mockups of the screen for changing them draw them (key_bindings.py).
FAINT = "#FFFFFF99"  # the parts beside the one that is meant


def mouse(*part: Rect) -> Icon:
    return [Rect(3, 0.5, 12, 17, WHITE, 6, ring=1.5), *part]


def face_button(place: str) -> Icon:
    places = {"top": (6, 0), "left": (0, 6), "right": (12, 6), "bottom": (6, 12)}
    return [
        Ellipse(x, y, 6, 6, WHITE)
        if name == place
        else Ellipse(x + 0.5, y + 0.5, 5, 5, FAINT, ring=1.2)
        for name, (x, y) in places.items()
    ]


def d_pad(x: float, y: float) -> Icon:
    cross = points("6 1 12 1 12 6 17 6 17 12 12 12 12 17 6 17 6 12 1 12 1 6 6 6")
    return [Shape(cross, FAINT, ring=1.2), Rect(x, y, 6, 6, WHITE, 1)]


def shoulders(side: str, y: float, h: float, outer: float) -> Icon:
    """Both shoulders of a controller; the one meant is filled."""
    return [
        Rect(
            *(x, y, 8, h, WHITE if name == side else FAINT, 2),
            ring=0 if name == side else 1.2,
            left_r=outer if name == "left" else 2,
            right_r=outer if name == "right" else 2,
        )
        for name, x in (("left", 0), ("right", 10))
    ]


def middle_button(side: str) -> Icon:
    """The two small buttons in the middle of a controller; the one meant is filled."""
    return [
        Rect(0, 3, 18, 12, FAINT, 6, ring=1.2),
        *[
            Ellipse(x - 0.5, 6.5, 5, 5, WHITE)
            if name == side
            else Ellipse(x + 0.5, 7.5, 3, 3, FAINT, ring=1)
            for name, x in (("left", 4), ("right", 10))
        ],
    ]


STICK_RIM = Ellipse(1, 1, 16, 16, WHITE, ring=1.5)
CONTROLS: dict[str, Icon] = {
    "key": [Rect(1, 2, 16, 14, WHITE, 4, ring=1.5), Rect(5, 11, 8, 1.5, WHITE)],
    "mouse": mouse(Rect(8.25, 4, 1.5, 4, WHITE)),
    "mouse_left": mouse(Rect(3.5, 1, 5, 7, WHITE, 0, left_r=5)),
    "mouse_right": mouse(Rect(9.5, 1, 5, 7, WHITE, 0, right_r=5)),
    "mouse_wheel": mouse(Rect(7.5, 3.5, 3, 6, WHITE, 1.5)),
    **{f"face_{place}": face_button(place) for place in ("top", "left", "right", "bottom")},
    "d_pad_up": d_pad(6, 1),
    "d_pad_down": d_pad(6, 11),
    "d_pad_left": d_pad(1, 6),
    "d_pad_right": d_pad(11, 6),
    **{f"trigger_{side}": shoulders(side, 1, 16, 7) for side in ("left", "right")},
    **{f"bumper_{side}": shoulders(side, 6, 7, 5) for side in ("left", "right")},
    "stick": [STICK_RIM, Ellipse(5, 5, 8, 8, WHITE)],
    "stick_pressed": [
        STICK_RIM,
        shape("7.75 4 10.25 4 10.25 8.5 13 8.5 9 13.5 5 8.5 7.75 8.5", WHITE),
    ],
    "view": middle_button("left"),
    "menu": middle_button("right"),
    # Drawn 18 across as the others, for a place 12 across.
    "lock": [Rect(4.5, 0.75, 9, 12, WHITE, 4.5, ring=1.95), Rect(1.5, 7.5, 15, 10.5, WHITE, 3)],
}

EQUIPMENT: dict[str, Icon] = {
    "equipment_head": [shape("6 22 6 12 16 6 26 12 26 22 21 22 21 15 11 15 11 22", WHITE)],
    "equipment_body": [shape("4 8 11 5 16 9 21 5 28 8 25 15 22 14 22 27 10 27 10 14 7 15", WHITE)],
    "equipment_legs": [shape("8 5 24 5 25 27 18 27 16 12 14 27 7 27", WHITE)],
    "equipment_feet": [
        shape("5 10 12 10 12 20 15 24 15 27 5 27", WHITE),
        shape("18 10 25 10 25 27 15 27 15 24 18 20", WHITE),
    ],
}

# ---------------------------------------------------------------- larger pictures


def figure() -> Icon:
    """The player's figure, seen from the front, as the mockups draw it."""
    shirt, sleeve, skin, hair = "#0D8540", "#0A6A33", "#D9A679", "#E0B64A"
    eye, belt = "#2B2F33", "#6B4428"
    return [
        Rect(20, 110, 17, 60, "#7A6648"),
        Rect(39, 110, 17, 60, "#6B5A40"),
        Rect(18, 46, 40, 64, shirt),
        Rect(18, 96, 40, 6, belt),
        *[Rect(x, 46, 17, 58, sleeve) for x in (0, 59)],
        *[Rect(x, 92, 17, 12, skin) for x in (0, 59)],
        Rect(18, 4, 40, 40, skin),
        Rect(14, 0, 48, 12, sleeve),
        *[Rect(x, 12, 6, 14, hair) for x in (18, 52)],
        *[Rect(x, 24, 6, 6, eye) for x in (26, 44)],
    ]


# Each with its width and height in units.
PICTURES_OF_SCREENS: dict[str, tuple[Icon, int, int]] = {
    "figure": (figure(), 76, 170),
    "arrow_right": ([shape("0 9 18 9 18 0 34 14 18 28 18 19 0 19", WHITE)], 34, 28),
    # The flame of the furnace screen: its body takes a colour of the scheme, its core keeps its own.
    "flame": ([shape("14 0 22 11 25 19 20 28 8 28 3 19 6 10 10 14", WHITE)], 28, 28),
    "flame_core": ([shape("14 12 19 20 17 28 11 28 9 20", "#FFD36B")], 28, 28),
}
