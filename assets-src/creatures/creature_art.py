"""Every creature and the player as boxes with pixel pictures on their faces.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Drawn only from specification/MOBS.md
and game-mechanics/ (CREATURES.md, ART-STYLE.md). `make_creature_models.py` turns it into the models.

Units are texture pixels, 16 to a block. x runs to the viewer's right when the creature is seen
from the front, which is the creature's own left; f runs forward (towards its nose), z up. A box is
given by its lowest corner and its size (w along x, l along f, h up). Each face is a picture of
whole pixels: one flat base tone with a few small rectangular marks in the dark and the light tone,
as the blocks are drawn. The marks are placed by a generator seeded with the creature, the place of
the box in the creature's list, and the box, so moving a box in a list moves its marks.

Each box belongs to a part. A part is a node of the model, which turns about its joint; `JOINTS`
gives the part it hangs on and where the joint is.
"""

import math
import random
import sys
import zlib
from dataclasses import dataclass, field, replace
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "textures"))
from block_art import MATERIALS as BLOCKS, Tones  # noqa: E402

T = {
    # tones of the blocks, used again
    "slate": BLOCKS["bedrock"], "stone": BLOCKS["stone"], "wood": BLOCKS["oak_planks"],
    "bark": BLOCKS["oak_bark"], "wool": BLOCKS["cloth"], "iron": BLOCKS["bedrock"],
    "gold": BLOCKS["wheat_gold"], "copper": BLOCKS["copper"], "red": BLOCKS["red"],
    "beak": BLOCKS["orange"],
    # new tones, by the same rule (dark 15 % darker, light 12 % lighter)
    "eye": Tones("#2B2F33"),
    "russet": Tones("#9A4E2E"), "cream": Tones("#E4D3B0"), "muzzle": Tones("#D9AC8C"),
    "hoof": Tones("#40352F", "#332A25", "#52453D"),
    "rose": Tones("#DDA08F"), "roseblot": Tones("#5A4A4C"), "snout": Tones("#C98273"),
    "taupe": Tones("#6E5F58"), "shorn": Tones("#DCC0A8"),
    "hen": Tones("#A9532C"), "hackle": Tones("#DB9A3C"),
    "henTail": Tones("#2B4A48", "#223C3A", "#3B625F"), "shank": Tones("#D9A441"),
    "dun": Tones("#BD8C50"), "mane": Tones("#3B302B", "#2E2521", "#4E413A"),
    "grey": Tones("#7C848B"), "back": Tones("#555C64"), "pale": Tones("#BFC3C4"),
    "sea": Tones("#3E7296"), "silver": Tones("#C3D0D6"),
    "gloom": Tones("#526072"), "mantle": Tones("#323A47", "#272E39", "#434D5D"),
    "plum": Tones("#5A3E68"), "plumDark": Tones("#3E2B4A", "#31213B", "#523A61"),
    "claw": Tones("#D8CDB4"),
    "moss": Tones("#59664C"), "mossDark": Tones("#3E4837", "#31392B", "#505C47"),
    "shade": Tones("#1E2123", "#17191B", "#2B2F33"),
    "string": Tones("#DDD5C2"), "wrap": Tones("#7A6A56"), "shirt": Tones("#0D8540", "#0A6A33", "#119A4B"),
    "mustard": Tones("#CFA046"), "rag": Tones("#86434A"),
    "glare": Tones("#E2551C", "#C04415", "#F5702F"), "tuft": Tones("#4B2F52", "#3C2542", "#61406A"),
    "mouth": Tones("#3A1B22", "#2D141A", "#5A2A33"), "tongue": Tones("#C4545A"),
    "leather": Tones("#7E4A2A"),
    # the player, as in the picture of the figure (assets-src/textures/icon_art.py)
    "skin": Tones("#D9A679"), "hair": Tones("#E0B64A"), "belt": Tones("#6B4428"),
    "trousers": Tones("#7A6648", "#6B5A40", "#8A7555"),
}


def tone(name):
    """`russet`, or with a suffix `russet-` (dark) and `russet+` (light), as (r, g, b)."""
    t = T[name.rstrip("+-")]
    code = t.dark if name[-1] == "-" else t.light if name[-1] == "+" else t.base
    return tuple(int(code[i:i + 2], 16) for i in (1, 3, 5))


GLOWS = {tone("glare")}  # the tones that shine in the dark: the eyes of hostile creatures

# The shapes of marks of each kind of surface: (width, height)
MARKS = {
    "hide": [(2, 2), (3, 2), (2, 1), (2, 1)],   # squarish, no direction
    "fur": [(1, 3), (1, 4), (1, 3), (2, 2)],    # upright
    "wool": [(3, 2), (2, 2), (4, 2)],           # large and soft
    "plume": [(2, 1), (3, 1), (2, 1)],          # level
    "none": [],
}
FACES = ("front", "back", "left", "right", "top", "bottom")
GROUPS = {"sides": ("left", "right"), "all": FACES, "around": ("front", "back", "left", "right")}


@dataclass
class Box:
    at: tuple
    size: tuple
    mat: str
    marks: str = "hide"
    over: list = field(default_factory=list)   # (faces, u, v, w, h, tone); see `paint`
    lit_top: bool = False                      # raised part: its top row has the light tone
    turns: list = field(default_factory=list)  # (axis, degrees, pivot), applied in order
    part: str = "body"

    def paint(self, face, seed):
        """The picture of a face as rows of tones, from the top. u of an overlay counts from the
        viewer's left on front, back, top and bottom, and from the nose on left and right. The
        first row of the top is the one nearest the nose."""
        width, length, height = self.size
        w, h = {"front": (width, height), "back": (width, height), "left": (length, height),
                "right": (length, height)}.get(face, (width, length))
        w, h = max(1, round(w)), max(1, round(h))
        rows = [[tone(self.mat)] * w for _ in range(h)]

        def fill(x, y, a, b, name):
            for row in rows[y:y + b]:
                for i in range(x, min(x + a, w)):
                    row[i] = tone(name)

        rnd = random.Random(zlib.crc32(f"{seed}{face}{self.at}{self.size}".encode()))
        shapes = MARKS[self.marks]
        if shapes and w * h >= 12:
            taken = []
            goal = max(1, round(w * h / 24))
            for _ in range(200):
                if len(taken) >= goal:
                    break
                a, b = rnd.choice(shapes)
                if a > w - 1 or b > h - 1:
                    continue
                x, y = rnd.randint(0, w - a), rnd.randint(0, h - b)
                # marks keep two pixels apart
                if any(x < tx + ta + 2 and tx < x + a + 2 and y < ty + tb + 2 and ty < y + b + 2
                       for tx, ty, ta, tb in taken):
                    continue
                fill(x, y, a, b, self.mat + ("+" if len(taken) % 3 == 2 else "-"))
                taken.append((x, y, a, b))
        if self.lit_top and face not in ("top", "bottom"):
            fill(0, 0, w, 1, self.mat + "+")
        for faces, u, v, a, b, name in self.over:
            if face in GROUPS.get(faces, (faces,)):
                fill(u if u >= 0 else w + u, v if v >= 0 else h + v, a, b, name)
        # "left" is the side on the viewer's left from the front: seen from there the nose is right.
        return [row[::-1] for row in rows] if face == "left" else rows

    def corners(self, grow=0.0):
        """The 8 corners after the turns, as (x, f, z); bit 0 of the index is x, bit 1 f, bit 2 z."""
        out = []
        for c in range(8):
            p = [self.at[i] + (self.size[i] + grow if c >> i & 1 else -grow) for i in range(3)]
            for axis, degrees, pivot in self.turns:
                co, si = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
                x, f, z = (p[i] - pivot[i] for i in range(3))
                x, f, z = {"x": (x, co * f + si * z, co * z - si * f),
                           "z": (co * x - si * f, si * x + co * f, z),
                           "f": (co * x + si * z, f, co * z - si * x)}[axis]
                p = [x + pivot[0], f + pivot[1], z + pivot[2]]
            out.append(tuple(p))
        return out


def b(x, f, z, w, l, h, mat, marks="hide", *over, **more):
    return Box((x, f, z), (w, l, h), mat, marks, list(over), **more)


def pair(x, f, z, w, l, h, mat, marks="hide", *over, **more):
    """A box at x and its mirror image."""
    one = b(x, f, z, w, l, h, mat, marks, *over, **more)
    return [one, replace(one, at=(-x - w, f, z))]


def turned(boxes, axis, degrees, pivot):
    """`x`: positive tips forward and down; `z`: turns; `f`: tilts sideways."""
    return [replace(k, turns=k.turns + [(axis, degrees, pivot)]) for k in boxes]


def moved(boxes, dx, df, dz):
    return [replace(k, at=(k.at[0] + dx, k.at[1] + df, k.at[2] + dz)) for k in boxes]


def of(part, *boxes):
    """Puts boxes in a part. A name that ends in `_` gets `left` or `right`, the creature's own."""
    return [replace(k, part=part + ("left" if k.at[0] + k.size[0] / 2 > 0 else "right")
                    if part[-1] == "_" else part) for k in boxes]


def eyes(gap, v, w=2, h=2, name="eye"):
    """Two eyes on a front face `gap` pixels from each edge."""
    return ("front", gap, v, w, h, name), ("front", -gap - w, v, w, h, name)


@dataclass
class Model:
    key: str           # the name of the file
    boxes: list
    high: float        # blocks, game-mechanics/CREATURES.md, Creatures: sizes
    joints: dict       # part: (the part it hangs on or None, the joint); parents first
    centre: str = ""   # the look whose middle this one shares, so that a change of look does not shift it


def joints(**parts):
    """A part whose name ends in `_` is a mirrored pair; its joint is given for the left one."""
    out = {}
    for name, (parent, (x, f, z)) in parts.items():
        for side, sign in (("left", 1), ("right", -1)) if name[-1] == "_" else (("", 1),):
            out[name + side] = (parent, (x * sign, f, z))
    return out


# ------------------------------------------------------------------ friendly


def cow():
    belt = [("sides", 5, 0, 6, 11, "cream"), ("top", 0, 5, 12, 6, "cream"), ("bottom", 0, 5, 12, 6, "cream")]
    return Model("cow", [
        *of("leg_front_", *pair(2, 4, 0, 4, 4, 8, "russet", "fur", ("around", 0, -2, 4, 2, "hoof"))),
        *of("leg_back_", *pair(2, -8, 0, 4, 4, 8, "russet", "fur", ("around", 0, -2, 4, 2, "hoof"))),
        b(-6, -8, 7, 12, 16, 11, "russet", "hide", *belt),
        b(-4, 3, 18, 8, 5, 1, "russet", "none", lit_top=True),
        b(-2, 7, 6, 4, 3, 7, "russet", "fur"),
        b(-3, -6, 6, 6, 5, 1, "muzzle", "none"),
        *of("head",
            b(-4, 8, 12, 8, 6, 8, "russet", "hide", *eyes(0, 3), ("sides", 0, 3, 1, 2, "eye")),
            b(-3, 14, 11, 6, 2, 4, "muzzle", "none", ("front", 1, 1, 1, 1, "muzzle-"),
              ("front", 4, 1, 1, 1, "muzzle-"), ("front", 1, 3, 4, 1, "muzzle-")),
            b(-3, 13, 18, 6, 2, 3, "russet+", "none", ("front", 1, 1, 1, 2, "russet"),
              ("front", 4, 0, 1, 2, "russet")),
            *pair(4, 10, 18, 3, 2, 2, "cream", "none"),
            *pair(5, 10, 20, 2, 2, 2, "cream+", "none", ("all", 0, 0, 2, 1, "hoof")),
            *pair(4, 9, 15, 3, 1, 2, "russet-", "none")),
        *of("tail",
            b(-1, -9, 9, 2, 1, 8, "russet-", "none"),
            b(-1.5, -10, 6, 3, 2, 4, "mane", "fur")),
    ], 1.4, joints(body=(None, (0, 0, 12)), head=("body", (0, 8, 15)), tail=("body", (0, -8, 17)),
                   leg_front_=(None, (4, 6, 8)), leg_back_=(None, (4, -6, 8))))


def pig():
    return Model("pig", [
        *of("leg_front_", *pair(2, 3, 0, 3, 3, 4, "rose", "none", ("around", 0, -1, 3, 1, "roseblot"))),
        *of("leg_back_", *pair(2, -7, 0, 3, 3, 4, "rose", "none", ("around", 0, -1, 3, 1, "roseblot"))),
        b(-6, -7, 3, 12, 14, 10, "rose", "none", ("right", 2, 1, 4, 3, "roseblot"), ("right", 9, 3, 4, 4, "roseblot"),
          ("left", 4, 2, 5, 4, "roseblot"), ("left", 11, 6, 2, 2, "roseblot"), ("top", 1, 2, 4, 4, "roseblot"),
          ("top", 7, 8, 4, 5, "roseblot"), ("back", 2, 2, 3, 3, "roseblot"), ("sides", 1, 9, 5, 1, "rose-")),
        b(-4, -5, 13, 8, 9, 1, "rose", "none", ("top", 2, 2, 3, 3, "roseblot"), lit_top=True),
        *of("head",
            b(-4.5, 6, 3, 9, 5, 9, "rose", "none", *eyes(1, 4), ("right", 0, 2, 3, 3, "roseblot")),
            b(-2.5, 11, 4, 5, 3, 3, "snout", "none", ("front", 1, 1, 1, 1, "roseblot"),
              ("front", 3, 1, 1, 1, "roseblot"), ("top", 0, 0, 5, 1, "snout+")),
            # ears that flop forward over the brow
            *pair(1, 8, 12, 4, 4, 1, "rose-", "none"),
            *pair(1, 11, 9, 4, 1, 3, "rose-", "none")),
        *of("tail",
            b(-1, -8, 9, 2, 1, 2, "snout", "none"),
            b(0, -9, 10, 1, 1, 2, "snout", "none")),
    ], .9, joints(body=(None, (0, 0, 8)), head=("body", (0, 6, 8)), tail=("body", (0, -7, 10)),
                  leg_front_=(None, (3.5, 4.5, 4)), leg_back_=(None, (3.5, -5.5, 4))))


def sheep(shorn=False):
    legs = [
        *of("leg_front_", *pair(1, 3, 0, 3, 3, 8, "taupe", "none", ("around", 0, -1, 3, 1, "hoof"))),
        *of("leg_back_", *pair(1, -7, 0, 3, 3, 8, "taupe", "none", ("around", 0, -1, 3, 1, "hoof"))),
    ]
    head = of(
        "head",
        b(-3, 7, 12, 6, 6, 7, "taupe", "none", *eyes(0, 2)),
        b(-2, 13, 12, 4, 2, 4, "taupe+", "none", ("front", 0, 0, 1, 1, "hoof"), ("front", 3, 0, 1, 1, "hoof"),
          ("front", 1, 2, 2, 1, "hoof")),
        *pair(3, 9, 15, 3, 2, 1, "taupe-", "none"))
    if shorn:   # thin and bare until the wool is back
        body = [
            b(-4, -7, 7, 8, 14, 7, "shorn", "hide"),
            b(-2.5, 5, 10, 5, 4, 6, "shorn", "none"),
            *of("tail", b(-1, -9, 9, 2, 2, 4, "shorn", "none")),
            *of("head", b(-2, 8, 19, 4, 3, 2, "wool", "none")),
        ]
    else:
        body = [
            b(-6, -8, 6, 12, 15, 9, "wool", "wool", lit_top=True),
            b(-7, -6, 8, 14, 11, 5, "wool", "wool", lit_top=True),
            b(-5, -6, 15, 10, 11, 2, "wool", "wool", lit_top=True),
            b(-4, -9, 8, 8, 1, 6, "wool", "wool"),
            b(-4.5, 7, 8, 9, 2, 8, "wool", "wool", lit_top=True),
            *of("tail", b(-1.5, -11, 9, 3, 2, 4, "wool", "none")),
            *of("head",
                b(-4, 7, 18, 8, 5, 3, "wool", "wool", lit_top=True),
                b(-3, 12, 18, 6, 1, 2, "wool", "none")),
        ]
    return Model("sheep_shorn" if shorn else "sheep", legs + body + head, 1.3, joints(
        body=(None, (0, 0, 11)), head=("body", (0, 8, 14)), tail=("body", (0, -7 if shorn else -9, 12)),
        leg_front_=(None, (2.5, 4.5, 8)), leg_back_=(None, (2.5, -5.5, 8))), centre="sheep")


def chicken():
    return Model("chicken", [
        *of("leg_",
            *pair(.5, 0, 0, 1, 1, 3, "shank", "none"),
            *pair(.5, 1, 0, 1, 1, 1, "shank", "none")),
        b(-2, -3, 3, 4, 6, 4, "hen", "plume"),
        *of("wing_", *pair(2, -3, 4, 1, 5, 3, "hen-", "plume", ("sides", 3, 1, 2, 1, "hen+"))),
        b(-1, 3, 3, 2, 1, 3, "hackle", "none"),
        *of("head",
            b(-2, 0, 6, 4, 4, 2, "hackle", "none", ("around", 0, 1, 1, 1, "hackle-"), ("around", 2, 1, 1, 1, "hackle-")),
            b(-1.5, 1, 8, 3, 3, 2, "hackle", "none", ("sides", 1, 1, 1, 1, "eye")),
            b(-.5, 4, 8, 1, 1, 1, "beak", "none"),
            b(-.5, 4, 7, 1, 1, 1, "red", "none"),
            b(-.5, 1, 10, 1, 3, 1, "red", "none")),
        *of("tail",
            b(-1.5, -5, 6, 3, 2, 3, "henTail", "none", ("sides", 1, 0, 1, 1, "henTail+")),
            b(-.5, -6, 8, 1, 2, 3, "henTail", "none")),
    ], .7, joints(body=(None, (0, 0, 5)), head=("body", (0, 2, 6)), tail=("body", (0, -3, 6)),
                  wing_=("body", (2, -.5, 7)), leg_=(None, (1, .5, 3))))


def horse(tamed=False, saddled=False):
    stocking = ("around", 0, -7, 3, 7, "mane")
    legs = []
    for part, f in (("leg_front_", 5), ("leg_back_", -9)):
        legs += of(part, *pair(1.5, f, 1, 3, 3, 12, "dun", "none", stocking),
                   *pair(1, f - .5, 0, 4, 4, 2, "hoof", "none", ("top", 0, 0, 4, 4, "mane")))
    body = [
        b(-5, -9, 12, 10, 18, 9, "dun", "hide", ("top", 4, 0, 2, 18, "mane")),
        b(-4, -9, 21, 8, 5, 1, "dun", "none", ("top", 3, 0, 2, 5, "mane"), lit_top=True),
        b(-4, 9, 14, 8, 1, 6, "dun", "none", lit_top=True),
        *of("tail", *turned([b(-1.5, -10.5, 7, 3, 2, 14, "mane", "fur")], "x", 14, (0, -9, 21))),
    ]
    neck = of("neck", *turned([
        b(-2.5, 4, 14, 5, 7, 13, "dun", "hide"),
        b(-1, 2.5, 17, 2, 2, 12, "mane", "fur"),
    ], "x", 35, (0, 7, 17)))
    halter = [("around", 0, 4, 6, 1, "shirt"), ("top", 0, 4, 6, 1, "shirt")] if tamed else []
    noseband = [("sides", 3, 0, 1, 4, "shirt"), ("top", 0, 3, 4, 1, "shirt"), ("bottom", 0, 3, 4, 1, "shirt")] if tamed else []
    head = of("head", *turned([
        b(-3, 10, 21, 6, 6, 6, "dun", "none", ("front", 2, 0, 2, 6, "cream"), ("front", 0, 1, 1, 2, "eye"),
          ("front", 5, 1, 1, 2, "eye"), ("sides", 0, 1, 2, 2, "eye"), *halter),
        b(-2, 16, 21, 4, 5, 4, "dun", "none", ("top", 1, 0, 2, 5, "cream"), ("front", 0, 0, 4, 4, "mane"),
          ("sides", 0, 0, 2, 4, "mane"), ("top", 0, 0, 4, 1, "mane"), ("front", 0, 1, 1, 1, "mane+"),
          ("front", 3, 1, 1, 1, "mane+"), *noseband),
        *pair(1, 10.5, 27, 2, 1, 2, "dun-", "none"),
        b(-1, 11, 27, 2, 5, 1, "mane", "none"),
        b(-1, 15.5, 25, 2, 1, 2.5, "mane", "none"),
    ], "x", 28, (0, 13, 24)))
    boxes = legs + body + neck + head
    parts = dict(body=(None, (0, 0, 16)), neck=("body", (0, 7, 17)), head=("neck", (0, 13, 24)),
                 tail=("body", (0, -9, 21)), leg_front_=(None, (3, 6.5, 13)), leg_back_=(None, (3, -7.5, 13)))
    if tamed:   # a green blanket and halter: green means "yours", as on the wolf
        parts["blanket"] = ("body", (0, 0, 21))
        boxes += of("blanket", b(-5.5, -4, 14, 11, 8, 7.5, "shirt", "none", ("sides", 0, 7, 8, 1, "shirt+"),
                                 ("top", 0, 0, 11, 1, "shirt+"), ("top", 0, 7, 11, 1, "shirt+")))
    if saddled:
        parts["saddle"] = ("body", (0, 0, 22))
        boxes += of(
            "saddle",
            b(-6, -2, 11.5, 12, 2, 10, "leather-", "none"),
            b(-4, -4, 22, 8, 8, 1, "leather", "hide", lit_top=True),
            b(-3, -5, 22, 6, 2, 3, "leather", "none", lit_top=True),
            b(-1, 3, 22, 2, 2, 3, "leather-", "none"),
            *pair(6, -3, 15, 1, 5, 6, "leather", "none", lit_top=True),
            *pair(6, -1, 10, 1, 2, 5, "iron+", "none"))
    key = "horse" + ("_saddled" if saddled else "_tamed" if tamed else "")
    return Model(key, boxes, 1.9, joints(**parts), centre="horse")


def fish():
    return Model("fish", [
        b(-1.5, -2, 0, 3, 4, 4, "sea", "none", ("sides", 0, 2, 4, 2, "silver"), ("bottom", 0, 0, 3, 5, "silver"),
          ("sides", 1, 1, 2, 1, "sea+")),
        *of("head", b(-1, 2, .5, 2, 2, 3, "sea", "none", ("around", 0, 2, 2, 1, "silver"),
                      ("bottom", 0, 0, 2, 2, "silver"), ("sides", 1, 0, 1, 1, "eye"))),
        *of("tail",
            b(-.5, -3, 1, 1, 1, 2, "sea-", "none"),
            b(-.5, -4, 0, 1, 1, 4, "copper", "none", ("all", 0, 0, 1, 1, "copper+"))),
        b(-.5, -2, 4, 1, 3, 1, "copper", "none"),
        *of("fin_", *pair(1.5, -1, 1, 1, 2, 1, "copper", "none")),
    ], .3, joints(body=(None, (0, 0, 2)), head=("body", (0, 2, 2)), tail=("body", (0, -2, 2)),
                  fin_=("body", (1.5, 1, 1.5))))


# ------------------------------------------------------------------ neutral


def wolf(tamed=False):
    eye = "eye" if tamed else "gold+"
    chest = [
        *of("rump", b(-3, 0, 5, 6, 6, 7, "grey", "fur", ("top", 1, 0, 4, 6, "back"), ("sides", 0, 0, 6, 1, "back"),
                      ("bottom", 0, 0, 6, 6, "pale"), ("front", 1, 2, 4, 5, "pale"))),
        b(-4, 4, 5, 8, 4, 7, "grey", "fur", ("front", 1, 2, 6, 4, "pale"), ("top", 1, 0, 6, 4, "back")),
    ]
    if tamed:   # a green neckerchief
        chest += [b(-4.5, 5.5, 4.5, 9, 2, 8, "shirt", "none", ("sides", 0, 0, 1, 8, "shirt+")),
                  b(-2.5, 7.5, 5, 5, 1, 4, "shirt", "none", ("front", 0, 3, 1, 1, "pale"), ("front", 4, 3, 1, 1, "pale"))]
    return Model("wolf_tamed" if tamed else "wolf", [
        *of("leg_front_", *pair(1, 4, 0, 2, 2, 7, "grey", "none", ("around", 0, -2, 2, 2, "pale"))),
        *of("leg_back_",
            *pair(.5, -7, 0, 2, 2, 7, "grey", "none", ("around", 0, -2, 2, 2, "pale")),
            *pair(.5, -8, 5, 2.5, 4, 4, "grey", "none")),
        *of("rump", b(-2, -8, 7, 4, 8, 4, "grey", "fur", ("top", 1, 0, 2, 8, "back"), ("sides", 0, 0, 8, 1, "back"),
                      ("bottom", 0, 0, 5, 8, "pale"))),
        *chest,
        *of("tail", *turned([b(-1, -15, 8, 2, 8, 2, "grey", "none", ("top", 0, 0, 2, 8, "back"),
                               ("sides", -2, 0, 2, 2, "back"), ("back", 0, 0, 2, 2, "back"))], "x", -38, (0, -8, 10))),
        *of("head",
            b(-3, 7, 7, 6, 5, 5, "grey", "none", *eyes(0, 1, 2, 1, eye), ("sides", 0, 1, 1, 1, eye),
              ("front", 1, 3, 4, 2, "pale"), ("top", 1, 0, 4, 5, "back"), ("sides", 0, 3, 3, 2, "pale")),
            b(-1.5, 12, 8, 3, 4, 1, "pale", "none", ("top", 0, 0, 3, 4, "grey"), ("top", 1, 0, 1, 1, "eye"),
              ("front", 1, 0, 1, 1, "eye"), ("bottom", 0, 0, 3, 4, "mouth"))),
        *of("jaw", b(-1.5, 12, 7, 3, 4, 1, "pale", "none", ("sides", 0, 0, 3, 1, "pale-"), ("top", 0, 0, 3, 4, "mouth"),
                     ("top", 1, 1, 1, 3, "tongue"))),
        *of("head", *pair(1, 8, 12, 2, 1, 2, "back", "none")),
    ], .85, joints(body=(None, (0, 4, 8)), rump=("body", (0, 4, 8)), tail=("rump", (0, -8, 10)),
                   head=("body", (0, 7, 9.5)), jaw=("head", (0, 12, 8)),
                   leg_front_=(None, (2, 5, 7)), leg_back_=(None, (1.75, -6, 7.5))), centre="wolf")


# ------------------------------------------------------------------ hostile


def gloomer():
    return Model("gloomer", [
        *of("leg_",
            *pair(.5, -4, 0, 4, 4, 9, "gloom", "hide", ("around", 0, 0, 4, 2, "mantle")),
            *pair(.5, -3, 0, 4, 6, 2, "gloom-", "none", ("front", 0, 1, 1, 1, "claw-"), ("front", 2, 1, 1, 1, "claw-"))),
        b(-4.5, -5, 8, 9, 7, 9, "gloom", "hide"),
        *turned([
            b(-5, -5, 16, 10, 9, 9, "gloom", "hide"),
            b(-5.5, -6.5, 15, 11, 7, 11, "mantle", "fur", lit_top=True),
        ], "x", 20, (0, -2, 16)),
        b(-4, -5, 22, 8, 7, 6, "mantle", "fur", lit_top=True),
        b(-3, -4, 28, 6, 3, 1, "mantle+", "none"),
        # the ragged lower edge of the mantle
        b(-5, -7, 11, 3, 2, 8, "mantle", "fur"), b(-1, -7, 9, 3, 2, 8, "mantle", "fur"),
        b(3, -7, 12, 2, 2, 7, "mantle", "fur"),
        *of("head", b(-3.5, 5, 15, 7, 6, 6, "gloom", "none", ("front", 0, 0, 7, 1, "mantle"),
                      ("front", 1, 2, 2, 1, "glare"), ("front", 4, 2, 2, 1, "glare"), ("top", 0, 2, 7, 4, "mantle"),
                      ("sides", 3, 0, 3, 2, "mantle"))),
        *of("jaw",
            b(-4, 6, 13, 8, 6, 3, "gloom-", "none", ("front", 1, 0, 6, 1, "shade")),
            *pair(2, 11.5, 15, 1, 1, 2, "claw", "none")),
        *of("arm_",
            *pair(4, 2, 7, 3, 4, 14, "gloom", "hide", ("around", 0, 0, 4, 4, "mantle")),
            *pair(3.5, 1.5, 2, 4, 5, 6, "stone", "none", ("front", 1, 4, 1, 2, "stone-"),
                  ("around", 0, 0, 5, 1, "stone+"), ("front", 3, 4, 1, 2, "stone-"))),
    ], 1.8, joints(body=(None, (0, -2, 9)), head=("body", (0, 5, 18)), jaw=("head", (0, 6, 15.5)),
                   arm_=("body", (5, 4, 20)), leg_=(None, (2.5, -2, 9))))


def murkling():
    def plate(x, f, z, w, l, h):
        return b(x, f, z, w, l, h, "plum", "none", ("top", 1, 0, w - 2, l, "plumDark"), ("sides", 0, 0, l, 1, "plum+"),
                 ("sides", 0, h - 2, l, 2, "plumDark"), ("bottom", 0, 0, w, l, "plumDark"),
                 ("sides", l - 1, 1, 1, h - 3, "plum-"))
    boxes = [
        # wide flat head with a toothed mouth
        *of("head", b(
            -4, 7, 3, 8, 6, 5, "plum", "none", ("front", 0, 1, 1, 1, "glare"), ("front", 0, 2, 3, 1, "glare"),
            ("front", 7, 1, 1, 1, "glare"), ("front", 5, 2, 3, 1, "glare"), ("sides", 0, 1, 2, 1, "glare"),
            ("sides", 0, 2, 1, 1, "glare"), ("top", 1, 1, 6, 5, "plumDark"), ("front", 0, 3, 8, 2, "shade"),
            *[("front", u, 4, 1, 1, "claw") for u in (1, 3, 4, 6)], ("sides", 0, 3, 4, 2, "shade"),
            ("sides", 1, 4, 1, 1, "claw"), ("sides", 3, 4, 1, 1, "claw"), ("bottom", 1, 1, 6, 5, "mouth"))),
        *of("jaw", b(-3.5, 7, 2, 7, 5, 1, "plumDark", "none", ("top", 0, 0, 7, 5, "mouth"), ("top", 2, 1, 3, 4, "tongue-"))),
        *of("head",
            *pair(3, 13, 3, 1, 2, 1, "claw", "none"),
            *turned(pair(2.5, 3, 8, 1, 5, 5, "plumDark", "none", ("sides", 1, 1, 3, 2, "tongue-")), "x", -28, (0, 6, 8))),
        plate(-4, 1, 3, 8, 6, 7),
        *of("body_middle", plate(-3.5, -5, 3, 7, 6, 6)),
        *of("body_back", plate(-3, -9, 3, 6, 4, 5)),
        *of("tail",
            b(-2, -12, 3, 4, 3, 3, "plum", "none", ("top", 1, 0, 2, 3, "plumDark")),
            b(-1, -14, 3, 2, 2, 2, "claw", "none")),
        b(-.5, 3, 10, 1, 2, 2, "claw", "none"),
        *of("body_middle", b(-.5, -3, 9, 1, 2, 2, "claw", "none")),
        *of("body_back", b(-.5, -8, 8, 1, 2, 1, "claw", "none")),
    ]
    for part, f in (("leg_front_", 4), ("leg_middle_", -1), ("leg_back_", -7)):   # six bent legs
        boxes += of(part, *pair(3, f, 4, 3, 2, 2, "plumDark", "none"), *pair(5, f, 1, 1.5, 2, 5, "plumDark", "none"),
                    *pair(5, f, 0, 1.5, 3, 1, "claw", "none"))
    return Model("murkling", boxes, .8, joints(
        body=(None, (0, 4, 6)), head=("body", (0, 7, 6)), jaw=("head", (0, 7, 3)),
        body_middle=("body", (0, 1, 6)), body_back=("body_middle", (0, -5, 5.5)), tail=("body_back", (0, -9, 4.5)),
        leg_front_=("body", (3.5, 5, 5)), leg_middle_=("body_middle", (3.5, 0, 5)), leg_back_=("body_back", (3, -6, 5))))


def bow():
    """A bow in the plane of f and z, its grip at the origin. Each half of its string is a part."""
    parts = of("bow", b(-.5, -.5, -3, 1, 1, 6, "bark", "none", ("around", 0, 2, 1, 2, "string")))
    for half, up in (("bow_string_upper", True), ("bow_string_lower", False)):
        def z(a, h):
            return a if up else -a - h
        parts += of("bow", b(-.5, -1.5, z(3, 4), 1, 1, 4, "bark+", "none"), b(-.5, -2.5, z(7, 3), 1, 1, 3, "bark", "none"),
                    b(-.5, -3.5, z(9, 1), 1, 1, 1, "bark-", "none"))
        parts += of(half, b(-.25, -3.25, z(0, 9.5), .5, .5, 9.5, "string", "none"))
    return parts


def archer():
    sleeve = [("around", 0, 0, 3, 4, "moss"), ("around", 0, 6, 3, 1, "string"), ("around", 0, 8, 3, 1, "string")]
    return Model("archer", [
        *of("leg_", *pair(.5, -1.5, 0, 3, 3, 13, "mossDark", "none", ("around", 0, -5, 3, 1, "string"),
                          ("around", 0, -8, 3, 1, "string"), ("around", 0, -2, 3, 2, "hoof"))),
        b(-3.5, -2, 12, 7, 4, 10, "wrap", "fur", ("around", 0, 7, 7, 1, "leather-"),
          ("front", 0, 0, 2, 2, "string"), ("front", 2, 2, 2, 2, "string"), ("front", 4, 4, 2, 2, "string")),
        # cloak with a torn edge
        b(-4.5, -3, 12, 9, 1, 11, "moss", "fur"), b(-4.5, -3, 8, 3, 1, 4, "moss", "none"),
        b(-.5, -3, 6, 2, 1, 6, "moss-", "none"), b(2.5, -3, 9, 2, 1, 3, "moss", "none"),
        b(-4.5, -3, 19, 9, 6, 3, "moss", "none", lit_top=True),
        # quiver
        *turned([b(-1.5, -6, 11, 3, 3, 9, "leather", "none", ("around", 0, 0, 3, 1, "leather+")),
                 b(-1.5, -5.5, 20, 1, 1, 4, "string", "none", ("all", 0, 0, 1, 2, "red")),
                 b(.5, -4.5, 20, 1, 1, 3, "string", "none", ("all", 0, 0, 1, 2, "red"))], "f", -20, (0, -4, 15)),
        *of("head",
            b(-3, -3, 22, 6, 6, 6, "shade", "none", ("front", 1, 2, 1, 2, "glare"), ("front", 4, 2, 1, 2, "glare")),
            b(-4, -4, 21, 8, 5, 8, "moss", "hide"),
            b(-4, 1, 27, 8, 3, 2, "moss", "none", lit_top=True),
            *pair(3, 1, 21, 1, 2.5, 6, "moss", "none"),
            b(-2, -6, 24, 4, 2, 4, "moss-", "none"), b(-1, -8, 23, 2, 2, 2, "moss-", "none")),
        *of("arm_right", b(-6.5, -1.5, 11, 3, 3, 11, "wrap", "none", *sleeve)),
        *of("arm_left", *turned([b(3.5, -1.5, 11, 3, 3, 11, "wrap", "none", *sleeve)], "x", -35, (5, 0, 20.5))),
        *moved(bow(), 5, 6.5, 13),
    ], 1.8, joints(body=(None, (0, 0, 12.5)), head=("body", (0, -.5, 21.5)), arm_=("body", (5, 0, 20.5)),
                   bow=("arm_left", (5, 6.5, 13)), bow_string_upper=("bow", (5, 3.5, 22.5)),
                   bow_string_lower=("bow", (5, 3.5, 3.5)), leg_=(None, (2, 0, 13))))


def cackler():
    hoop = [("around", 0, 1, 7, 1, "iron"), ("around", 0, 6, 7, 1, "iron")]
    staves = [("around", u, 0, 1, 8, "wood-") for u in (2, 5)]
    return Model("cackler", [
        *of("leg_",
            *pair(1, -1.5, 0, 2, 3, 9, "rag", "none", ("around", 0, -4, 3, 4, "mustard"), ("around", 0, 4, 1, 1, "mustard")),
            *pair(1, -1.5, 0, 3, 5, 2, "mustard-", "none")),
        b(-3.5, -2.5, 8, 7, 5, 11, "rag", "fur", ("around", 0, 7, 7, 1, "rag-"), ("front", 0, 0, 7, 2, "mustard")),
        *of("keg",
            b(-3.5, 2, 9, 7, 6, 8, "wood", "none", *staves, *hoop),
            b(-2.5, 3, 17, 5, 4, 1, "wood+", "none")),
        *of("fuse", b(-4, 5, 17.5, 3, 1, 1, "string", "none"), b(-5, 5, 15.5, 1, 1, 3, "string", "none")),
        *of("arm_",
            *pair(3.5, -1, 11, 2.5, 3, 8, "rag", "none", ("around", 0, 0, 3, 1, "rag+")),
            *pair(3.5, 1, 11, 2.5, 6, 2.5, "mustard", "none"),
            *pair(1, 7, 11, 4, 2, 3, "mustard+", "none", ("front", 1, 0, 1, 2, "mustard-"), ("front", 3, 0, 1, 2, "mustard-"))),
        # the head opens at the grin: the skull tips back from the jaw, and the throat shows between
        *of("skull", b(
            -4.5, -3, 21, 9, 7, 6, "mustard", "none", ("front", 1, 1, 3, 3, "mouth"), ("front", 5, 1, 3, 3, "mouth"),
            ("front", 1, 1, 2, 2, "glare"), ("front", 6, 2, 2, 2, "glare"), ("front", 1, 0, 3, 1, "tuft"),
            ("front", 5, 0, 3, 1, "tuft"), ("front", 1, 5, 7, 1, "wool"), ("front", 0, 4, 1, 2, "mouth"),
            ("front", 8, 4, 1, 2, "mouth"), ("front", 3, 5, 1, 1, "mouth"), ("front", 6, 5, 1, 1, "mouth"),
            ("sides", 0, 4, 2, 1, "mouth"), ("top", 0, 3, 9, 4, "tuft"), ("back", 0, 0, 9, 4, "tuft"),
            ("sides", 4, 0, 3, 3, "tuft"), ("bottom", 0, 0, 9, 7, "mouth"))),
        *of("jaw", b(-4.5, -3, 18, 9, 7, 3, "mustard", "none", ("front", 1, 0, 7, 3, "mouth"), ("front", 2, 2, 5, 1, "wool"),
                     ("top", 0, 0, 9, 7, "mouth"), ("top", 3, 1, 3, 4, "tongue"))),
        *of("skull",
            b(-4, -2, 27, 2, 3, 2, "tuft", "none"), b(-1, -3, 27, 2, 3, 3, "tuft", "none"), b(2, -1, 27, 2, 2, 1, "tuft", "none"),
            *pair(4.5, -1, 21, 2, 1, 3, "mustard-", "none")),
        *of("head", b(-4, -2.5, 19, 8, 4, 3, "mouth", "none")),
    ], 1.8, joints(body=(None, (0, 0, 9)), head=("body", (0, 0, 18.5)), skull=("head", (0, -3, 21)),
                   jaw=("head", (0, -3, 21)), keg=("body", (0, 2, 13)), fuse=("keg", (-1.5, 5.5, 18)),
                   arm_=("body", (4.75, .5, 18)), leg_=(None, (2, 0, 9))))


# ------------------------------------------------------------------ young


def cow_young():
    return Model("cow_young", [
        *of("leg_front_", *pair(1, 1, 0, 2, 2, 4, "russet", "none", ("around", 0, 3, 2, 1, "hoof"))),
        *of("leg_back_", *pair(1, -4, 0, 2, 2, 4, "russet", "none", ("around", 0, 3, 2, 1, "hoof"))),
        b(-3, -4, 3, 6, 7, 4, "russet", "none", ("sides", 2, 0, 3, 4, "cream"), ("top", 0, 2, 6, 3, "cream")),
        *of("head",
            b(-3, 2, 5, 6, 5, 5, "russet", "none", *eyes(0, 2, 1, 1), ("sides", 0, 2, 1, 1, "eye")),
            b(-2, 7, 5, 4, 1, 2, "muzzle", "none", ("front", 0, 0, 1, 1, "muzzle-"), ("front", 3, 0, 1, 1, "muzzle-")),
            b(-2, 6, 9, 4, 2, 2, "russet+", "none", ("front", 1, 1, 1, 1, "russet")),
            *pair(2, 3, 7, 2, 1, 1, "russet-", "none")),
        *of("tail", b(-.5, -5, 4, 1, 1, 3, "mane", "none")),
    ], .7, joints(body=(None, (0, -.5, 5)), head=("body", (0, 2.5, 6.5)), tail=("body", (0, -4, 7)),
                  leg_front_=(None, (2, 2, 4)), leg_back_=(None, (2, -3, 4))))


def pig_young():
    return Model("pig_young", [
        *of("leg_front_", *pair(.5, 0, 0, 2, 2, 2, "rose", "none")),
        *of("leg_back_", *pair(.5, -4, 0, 2, 2, 2, "rose", "none")),
        b(-2.5, -4, 1, 5, 6, 4, "rose", "none", ("right", 3, 0, 2, 2, "roseblot"), ("left", 2, 1, 2, 2, "roseblot"),
          ("top", 1, 3, 2, 2, "roseblot")),
        *of("head",
            b(-3, 1, 1, 6, 4, 5, "rose", "none", *eyes(0, 2, 1, 1), ("sides", 0, 2, 1, 1, "eye")),
            b(-1.5, 5, 1, 3, 1, 2, "snout", "none", ("front", 0, 0, 1, 1, "roseblot"), ("front", 2, 0, 1, 1, "roseblot")),
            *pair(1, 3, 6, 2, 3, 1, "rose-", "none")),
        *of("tail", b(-.5, -5, 3, 1, 1, 1, "snout", "none")),
    ], .45, joints(body=(None, (0, -1, 3)), head=("body", (0, 1.5, 3.5)), tail=("body", (0, -4, 3.5)),
                   leg_front_=(None, (1.5, 1, 2)), leg_back_=(None, (1.5, -3, 2))))


def sheep_young():
    return Model("sheep_young", [
        *of("leg_front_", *pair(.5, 0, 0, 2, 2, 4, "taupe", "none")),
        *of("leg_back_", *pair(.5, -4, 0, 2, 2, 4, "taupe", "none")),
        b(-3, -4, 3, 6, 6, 4, "wool", "wool", lit_top=True), b(-2, -3, 7, 4, 4, 1, "wool", "none"),
        *of("head",
            b(-2.5, 1, 4, 5, 4, 5, "taupe", "none", *eyes(0, 2, 1, 1), ("sides", 0, 2, 1, 1, "eye")),
            b(-1.5, 5, 4, 3, 1, 2, "taupe+", "none", ("front", 1, 1, 1, 1, "hoof")),
            b(-3, 0, 8, 6, 4, 2, "wool", "none", lit_top=True), *pair(2, 2, 6, 2, 1, 1, "taupe-", "none")),
        *of("tail", b(-.5, -5, 4, 1, 1, 2, "wool", "none")),
    ], .65, joints(body=(None, (0, -1, 5)), head=("body", (0, 1.5, 6)), tail=("body", (0, -4, 6)),
                   leg_front_=(None, (1.5, 1, 4)), leg_back_=(None, (1.5, -3, 4))))


def chicken_young():
    return Model("chicken_young", [
        *of("leg_", *pair(.5, 0, 0, 1, 1, 1, "shank", "none")),
        b(-1.5, -2, 1, 3, 4, 2, "hackle", "none"),
        *of("wing_", *pair(1.5, -1, 1, 1, 2, 1, "hackle-", "none")),
        *of("head",
            b(-2, 0, 3, 4, 3, 3, "hackle+", "none", *eyes(0, 1, 1, 1), ("sides", 0, 1, 1, 1, "eye")),
            b(-.5, 3, 3, 1, 1, 1, "shank-", "none")),
        *of("tail", b(-.5, -3, 2, 1, 1, 1, "hackle-", "none")),
    ], .4, joints(body=(None, (0, 0, 2)), head=("body", (0, .5, 3)), tail=("body", (0, -2, 2.5)),
                  wing_=("body", (1.5, 0, 2)), leg_=(None, (1, .5, 1))))


def horse_young():
    legs = []
    for part, f in (("leg_front_", 1), ("leg_back_", -5)):
        legs += of(part, *pair(.5, f, 0, 2, 2, 8, "dun", "none", ("around", 0, 4, 2, 4, "mane")))
    return Model("horse_young", legs + [
        b(-2.5, -5, 7, 5, 8, 4, "dun", "none", ("top", 2, 0, 1, 8, "mane")),
        *of("neck", b(-1.5, 2, 9, 3, 3, 4, "dun", "none"), b(-.5, 2, 11, 1, 1, 5, "mane", "none")),
        *of("head",
            b(-2.5, 3, 10, 5, 5, 5, "dun", "none", *eyes(0, 2, 1, 1), ("sides", 0, 2, 1, 1, "eye"),
              ("front", 2, 0, 1, 3, "cream")),
            b(-1.5, 8, 10, 3, 2, 3, "dun", "none", ("front", 0, 0, 3, 3, "mane"), ("top", 1, 1, 1, 1, "cream")),
            *pair(1, 3, 15, 1, 1, 1, "dun-", "none"), b(-.5, 3, 15, 1, 4, 1, "mane", "none")),
        *of("tail", b(-.5, -6, 5, 1, 1, 6, "mane", "none")),
    ], 1.0, joints(body=(None, (0, -1, 9)), neck=("body", (0, 2.5, 9.5)), head=("neck", (0, 3.5, 12)),
                   tail=("body", (0, -5, 11)), leg_front_=(None, (1.5, 2, 8)), leg_back_=(None, (1.5, -4, 8))))


def fish_young():
    return Model("fish_young", [
        b(-1, -1, 0, 2, 3, 2, "sea", "none", ("sides", 0, 1, 3, 1, "silver"), ("sides", 0, 0, 1, 1, "eye")),
        *of("tail", b(-.5, -2, 0, 1, 1, 2, "copper", "none")),
    ], .14, joints(body=(None, (0, 0, 1)), tail=("body", (0, -1, 1))))


# ------------------------------------------------------------------ player


def player():
    """The player's figure, by the shapes and tones of its picture."""
    return Model("player", [
        *of("leg_", *pair(0, -1.5, 0, 3, 3, 10, "trousers", "none")),
        b(-3.5, -2, 10, 7, 4, 11, "shirt", "none", ("around", 0, 8, 7, 1, "belt")),
        *of("arm_", *pair(3.5, -1.5, 11, 3, 3, 10, "shirt-", "none", ("around", 0, -2, 3, 2, "skin"), ("bottom", 0, 0, 3, 3, "skin"))),
        *of("head",
            b(-3.5, -3.5, 21, 7, 7, 7, "skin", "none", *eyes(1, 3, 1, 1), ("front", 0, 0, 1, 3, "hair"), ("front", -1, 0, 1, 3, "hair"),
              ("sides", 1, 0, 6, 3, "hair"), ("back", 0, 0, 7, 5, "hair")),
            b(-4, -4, 27, 8, 8, 2, "shirt-", "none")),
    ], 1.8, joints(body=(None, (0, 0, 10)), head=("body", (0, 0, 21)), arm_=("body", (5, 0, 20)), leg_=(None, (1.5, 0, 10))))


MODELS = [
    cow(), pig(), sheep(), chicken(), horse(), fish(), wolf(), gloomer(), murkling(), archer(), cackler(),
    cow_young(), pig_young(), sheep_young(), chicken_young(), horse_young(), fish_young(),
    sheep(shorn=True), wolf(tamed=True), horse(tamed=True), horse(tamed=True, saddled=True), player(),
]
