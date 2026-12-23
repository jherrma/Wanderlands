"""The birds as boxes with pixel pictures on their faces, each sitting and flying.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Drawn from how the real birds look and
from specification/BIRDS.md; nothing is sampled, traced or taken from elsewhere. The boxes, their
pictures and their parts are those of `creature_art.py`, but 32 pixels make a block
(game-mechanics/ART-STYLE.md): a sparrow of a quarter block would else be 4 pixels long.

A sitting bird is as large as game-mechanics/BIRDS.md says, by its largest length or height, and the
flying one has pixels of the same size. Both have the same parts, so that one gait moves either.
"""

from dataclasses import replace

from creature_art import Model, T, Tones, b, joints, moved, of, pair, turned

T.update({
    "chestnut": Tones("#8A4A2B"), "sback": Tones("#A67A4E", "#6B4A30", "#C29A6A"), "ash": Tones("#8F9391"),
    "bib": Tones("#2F2B2B"), "buff": Tones("#CFC4AF"), "white": Tones("#EDEDE6"), "horn": Tones("#4B4543"),
    "leg": Tones("#A8705A"), "twig": Tones("#5C4638"),
    "olive": Tones("#85704F"), "breast": Tones("#DB6F35"), "belly": Tones("#E6DFD0"),
    "black": Tones("#303238", "#24262B", "#454851"), "bill": Tones("#F0A02E"),
    "cap": Tones("#3E78BD"), "line": Tones("#35507F"), "lemon": Tones("#EBCB42"), "leaf": Tones("#83A052"),
    "bwing": Tones("#4C80B4"),
    "tawny": Tones("#82603F", "#5E4229", "#A07C54"), "disc": Tones("#CDB48C"), "chest": Tones("#D6C09A"),
    "talon": Tones("#D9C38F"),
})


def pic(face, rows, **key):
    """A picture on a face, a letter to a pixel; a dot leaves the pixel as it is."""
    return [(face, u, v, 1, 1, key[c]) for v, row in enumerate(rows) for u, c in enumerate(row) if c != "."]


def both(box):
    """A box and its mirror image, turns included."""
    x, f, z = box.at
    turns = [(axis, d if axis == "x" else -d, (-p[0], p[1], p[2])) for axis, d, p in box.turns]
    return [box, replace(box, at=(-x - box.size[0], f, z), turns=turns)]


def wings(x, f, z, inner, outer, mat, under, tip, bar=None, up=14):
    """Two spread wings, each of an inner and an outer box one pixel thick. f is the front edge,
    inner and outer are (length outwards, depth). The hind row has the dark tone, `bar` crosses."""
    out = []
    (li, di), (lo, do) = inner, outer
    for x0, l, d, m, back in ((x, li, di, mat, 0), (x + li, lo, do, tip, .5)):
        over = [("bottom", 0, 0, l, d, under), ("top", 0, d - 1, l, 1, m.rstrip("-") + "-")]
        if bar and not back:
            over.append(("top", 0, 1, l, 1, bar))
        turns = [("f", -up, (x, f, z))]
        if back:
            turns = [("f", -8, (x + li, f, z))] + turns
        out += both(b(x0, f - d - back, z, l, d, 1, m, "none", *over, turns=turns))
    return of("wing_", *out)


def bird(key, size, head, body, sitting, flying, at, at_flying):
    """The two looks of a bird: its head, its body and what it has besides, sitting and flying.
    `at` gives the joints. `size` is its largest length or height as it sits, in blocks."""
    def spans(boxes):
        points = [p for box in boxes for p in box.corners()]
        return [max(p[i] for p in points) - min(p[i] for p in points) for i in range(3)]

    # Nothing is wider than it is long or high.
    sit = of("head", *head) + body + sitting
    fly = body + flying
    pixel = size / max(spans(sit)[1:])
    return [Model(key, sit, pixel * spans(sit)[2], at),
            Model(f"{key}_flying", fly, pixel * spans(fly)[2], at_flying)]


def sparrow():
    k = dict(g="ash", c="chestnut", b="bib", e="eye", w="white", p="buff")
    head = [b(-2, 0, 4, 4, 3, 3, "chestnut", "none", *pic("front", ["gggg", "cbbc", "wbbw"], **k), *pic("sides", ["ggc", "cec", "wwp"], **k),
              ("top", 0, 0, 4, 2, "ash"), ("top", 1, 2, 2, 1, "ash"), ("bottom", 0, 0, 4, 3, "bib")),
            b(-1, 3, 4.5, 2, 1, 1, "horn", "none")]
    streak = [("top", 0, 1, 1, 3, "sback-"), ("top", 2, 0, 1, 2, "sback-"), ("top", 3, 2, 1, 3, "sback-"), ("top", 1, 3, 1, 2, "sback+")]
    body = [b(-2, -2, 1, 4, 5, 3, "buff", "none", ("top", 0, 0, 4, 5, "sback"), ("sides", 0, 0, 5, 1, "sback"), ("back", 0, 0, 4, 1, "sback"),
              *pic("front", [".bb.", ".bb."], **k), *streak)]
    return bird("sparrow", .25, head, body, [
        *of("leg_", *pair(.5, 0, 0, 1, 1, 1, "leg", "none")),
        *of("wing_", *pair(2, -2, 2, 1, 3, 2, "sback", "none", *pic("sides", ["cws", "cdd"], c="chestnut", w="white", s="sback", d="sback-"),
                           ("top", 0, 0, 1, 2, "chestnut"))),
        *of("tail", b(-1, -4, 2.5, 2, 2, 1, "sback-", "none"))], [
        *of("head", *moved(head, 0, 1, -1.5)),
        *of("tail", b(-1.5, -5, 3, 3, 3, 1, "sback-", "none")), *of("leg_", *pair(.5, -3, .5, 1, 2, 1, "leg", "none")),
        *wings(2, 2.5, 3, (3, 4), (3, 3), "sback", "buff", "sback-", "white")],
        joints(body=(None, (0, 0, 2)), head=("body", (0, 1, 4)), tail=("body", (0, -2, 3)), wing_=("body", (2, 1, 4)), leg_=(None, (1, .5, 1))),
        joints(body=(None, (0, 0, 2)), head=("body", (0, 2, 3)), tail=("body", (0, -2, 3.5)), wing_=("body", (2, .5, 3.5)), leg_=("body", (1, -1, 1))))


def blue_tit():
    k = dict(c="cap", w="white", l="line", e="eye", y="lemon", g="leaf")
    head = [b(-2, -1, 4, 4, 4, 3, "white", "none", *pic("sides", ["wccc", "lell", "wwwl"], **k),
              *pic("front", ["wwww", "llll", "wllw"], **k), *pic("back", ["cccc", "llll", "gggg"], **k),
              ("top", 0, 0, 4, 4, "cap"), ("top", 0, 0, 4, 1, "white")),
            b(-.5, 3, 4.5, 1, 1, 1, "horn", "none")]
    body = [b(-2, -2, 1, 4, 4, 3, "lemon", "none", ("top", 0, 0, 4, 4, "leaf"), ("back", 0, 0, 4, 1, "leaf"), ("sides", 0, 0, 4, 1, "leaf"),
              ("bottom", 1, 0, 1, 4, "lemon-"))]
    return bird("blue_tit", .25, head, body, [
        *of("leg_", *pair(.5, 0, 0, 1, 1, 1, "slate", "none")),
        *of("wing_", *pair(2, -2, 2, 1, 3, 2, "bwing", "none", *pic("sides", ["bwb", "bwd"], b="bwing", w="white", d="bwing-"))),
        *of("tail", b(-1, -4, 2.5, 2, 2, 1, "bwing-", "none"))], [
        *of("head", *moved(head, 0, 1, -1.5)),
        *of("tail", b(-1.5, -5, 3, 3, 3, 1, "bwing", "none", ("top", 0, 2, 3, 1, "bwing-"))),
        *of("leg_", *pair(.5, -3, .5, 1, 2, 1, "slate", "none")),
        *wings(2, 1.8, 3, (3, 4), (2, 3), "bwing", "pale", "bwing-", "white")],
        joints(body=(None, (0, 0, 2)), head=("body", (0, .5, 4)), tail=("body", (0, -2, 3)), wing_=("body", (2, 1, 4)), leg_=(None, (1, .5, 1))),
        joints(body=(None, (0, 0, 2)), head=("body", (0, 1.5, 3)), tail=("body", (0, -2, 3.5)), wing_=("body", (2, 0, 3.5)), leg_=("body", (1, -1, 1))))


def robin():
    k = dict(o="breast", b="olive", e="eye", g="ash", w="belly")
    head = [b(-2, -1, 6, 4, 4, 4, "olive", "none", *pic("front", ["bbbb", "oooo", "oooo", "oooo"], **k),
              *pic("sides", ["bbbb", "oebb", "oogb", "oogb"], **k), ("bottom", 0, 0, 4, 2, "breast")),
            b(-.5, 3, 7.5, 1, 1, 1, "horn", "none")]
    body = [b(-2.5, -2, 2, 5, 5, 4, "belly", "none", ("top", 0, 0, 5, 5, "olive"), ("sides", 0, 0, 5, 1, "olive"), ("back", 0, 0, 5, 2, "olive"),
              ("front", 0, 0, 5, 2, "breast"), ("front", 1, 2, 3, 1, "breast"), ("sides", 0, 0, 1, 2, "breast"), ("top", 1, 3, 2, 1, "olive-"))]
    return bird("robin", .3, head, body, [
        *of("leg_", *pair(.5, 0, 0, 1, 1, 2, "twig", "none"), *pair(.5, 1, 0, 1, 1, .5, "twig", "none")),
        *of("wing_", *pair(2.5, -3, 3, 1, 5, 3, "olive", "none", ("sides", 1, 2, 4, 1, "olive-"), ("sides", 1, 1, 2, 1, "olive+"))),
        *of("tail", *turned([b(-1, -5, 4, 2, 3, 1, "olive-", "none")], "x", -12, (0, -2, 4)))], [
        *of("head", *moved(head, 0, 1.5, -2)),
        *of("tail", b(-1.5, -5, 4.5, 3, 3, 1, "olive-", "none")), *of("leg_", *pair(.5, -3.5, 1.5, 1, 2, 1, "twig", "none")),
        *wings(2.5, 2.5, 4.5, (3, 4), (3, 3), "olive", "belly-", "olive-")],
        joints(body=(None, (0, 0, 4)), head=("body", (0, .5, 6)), tail=("body", (0, -2, 4.5)), wing_=("body", (2.5, 1.5, 6)), leg_=(None, (1, .5, 2))),
        joints(body=(None, (0, 0, 4)), head=("body", (0, 2, 5)), tail=("body", (0, -2, 5)), wing_=("body", (2.5, .5, 5)), leg_=("body", (1, -1.5, 2))))


def blackbird():
    head = [b(-2, 1, 6.5, 4, 4, 4, "black", "none", *pic("sides", ["....", ".y..", "....", "...."], y="bill"),
              ("top", 1, 2, 2, 1, "black+")),
            b(-.5, 5, 7.5, 1, 2, 1, "bill", "none")]
    body = [b(-2.5, -3, 3, 5, 7, 4, "black", "none", ("top", 1, 4, 2, 1, "black+"), ("front", 1, 1, 2, 1, "black+"), ("front", 2, 3, 2, 1, "black-"),
              ("sides", 0, 3, 7, 1, "black-"))]
    return bird("blackbird", .4, head, body, [
        *of("leg_", *pair(.5, 0, 0, 1, 1, 3, "twig", "none"), *pair(.5, 1, 0, 1, 1, 1, "twig", "none")),
        *of("wing_", *pair(2.5, -4, 4, 1, 6, 3, "black", "none", ("sides", 1, 0, 3, 1, "black+"), ("sides", 2, 2, 4, 1, "black-"))),
        *of("tail", *turned([b(-1.5, -6.4, 5, 3, 4, 1, "black-", "none")], "x", 10, (0, -3, 5.5)))], [
        *of("head", *moved(head, 0, 1.5, -2)),
        *of("tail", b(-1.5, -8, 5.5, 3, 5, 1, "black", "none", ("top", 0, 4, 3, 1, "black-")), b(-2, -8, 5.6, 4, 2, .8, "black-", "none")),
        *of("leg_", *pair(.5, -5, 2.5, 1, 3, 1, "twig", "none")),
        *wings(2.5, 3, 5.5, (4, 5), (4, 4), "black", "black+", "black-")],
        joints(body=(None, (0, 0, 5)), head=("body", (0, 2.5, 7)), tail=("body", (0, -3, 5.5)), wing_=("body", (2.5, 1, 7)), leg_=(None, (1, .5, 3))),
        joints(body=(None, (0, 0, 5)), head=("body", (0, 4, 6)), tail=("body", (0, -3, 6)), wing_=("body", (2.5, .5, 6)), leg_=("body", (1, -2, 3))))


def owl():
    k = dict(d="disc", r="tawny-", e="eye", b="talon", l="disc+", t="tawny")
    face = ["tddttddt",
            "dddrrddd",
            "deeddeed",
            "deeddeed",
            "dddddddd",
            "rddddddr"]
    head = [b(-4.5, -3, 9, 9, 6, 6, "tawny", "none", ("sides", 1, 1, 2, 1, "tawny-"), ("sides", 3, 3, 2, 1, "tawny+"), ("back", 1, 1, 2, 2, "tawny-"),
              ("back", 5, 3, 3, 1, "tawny-"), ("back", 3, 4, 2, 1, "tawny+"), ("sides", 0, 0, 1, 6, "tawny-")),
            b(-3.5, -2.5, 15, 7, 5, 1, "tawny", "none", ("top", 1, 0, 1, 4, "tawny-"), ("top", 4, 1, 1, 3, "tawny-")),
            b(-4, 3, 9, 8, 1, 6, "tawny", "none", *pic("front", face, **k)),
            b(-.5, 3.6, 10.4, 1, 1, 2, "talon", "none")]
    breast = pic("front", [".......", ".r...r.", ".r.r.r.", "...r...", ".r...r.", ".r.r.r.", "...r...", "......."], r="tawny-")
    sitting = [
        b(-3.5, -3, 1, 7, 6, 8, "chest", "none", *breast, ("back", 0, 0, 7, 8, "tawny"), ("back", 1, 2, 1, 3, "tawny-"), ("back", 4, 3, 1, 3, "tawny-")),
        *of("wing_", *pair(3.5, -4, 2, 1, 6, 7, "tawny", "none", ("sides", 0, 1, 3, 1, "disc"),
                           ("sides", 1, 4, 1, 2, "tawny-"), ("sides", 4, 1, 1, 2, "tawny-"), ("sides", 3, 5, 3, 1, "tawny-"))),
        *of("leg_", *pair(1, 0, 0, 2, 4, 1, "talon", "none", ("top", 0, 0, 2, 4, "chest"), ("top", 0, 0, 2, 1, "talon"))),
        *of("tail", *turned([b(-2, -5, 1.5, 4, 2, 5, "tawny-", "none", ("back", 0, 1, 4, 1, "tawny"), ("back", 0, 3, 4, 1, "tawny"))], "x", 8, (0, -3, 5)))]
    spread = wings(3.5, 3.5, 7, (6, 7), (6, 6), "tawny", "disc", "tawny")
    # bars across the flight feathers, above and below
    spread = [replace(box, over=box.over + [("top", 0, 3, 6, 1, "tawny-"), ("top", 0, 1, 2, 1, "tawny+"), ("bottom", 0, 3, 6, 1, "tawny"),
                                            ("bottom", 0, 5, 6, 1, "tawny")]) for box in spread]
    flying = [
        b(-3.5, -6, 3, 7, 10, 6, "tawny", "none", ("bottom", 0, 0, 7, 10, "chest"), ("sides", 0, 3, 10, 3, "chest"), ("front", 0, 2, 7, 4, "chest"),
          ("top", 1, 3, 1, 3, "tawny-"), ("top", 4, 5, 1, 3, "tawny-"), ("top", 5, 1, 1, 2, "tawny+"),
          *[("bottom", u, v, 1, 2, "tawny-") for u, v in ((1, 1), (3, 3), (5, 1), (1, 5), (5, 5), (3, 7))]),
        *of("tail", b(-3, -10, 6.5, 6, 4, 1, "tawny", "none", ("top", 0, 1, 6, 1, "tawny-"), ("top", 0, 3, 6, 1, "tawny-"), ("bottom", 0, 1, 6, 1, "disc"),
                      ("bottom", 0, 3, 6, 1, "disc"))),
        *of("head", *moved(head, 0, 5, -5.5)), *spread, *of("leg_", *pair(1, -6, 2, 2, 3, 1, "chest", "none"))]
    return bird("owl", .5, head, [], sitting, flying,
                joints(body=(None, (0, 0, 5)), head=("body", (0, 0, 9)), tail=("body", (0, -3, 6)), wing_=("body", (3.5, -1, 9)), leg_=(None, (2, 1, 1))),
                joints(body=(None, (0, 0, 6)), head=("body", (0, 4, 6)), tail=("body", (0, -6, 7)), wing_=("body", (3.5, 0, 7.5)), leg_=("body", (2, -5, 3))))


BIRDS = [*sparrow(), *robin(), *blackbird(), *blue_tit(), *owl()]
