#!/usr/bin/env python3
"""Mockup for issue #874: the item list beside the inventory.

Reuses the helpers of build_mockups.py (everything above its SCREENS table) and writes
item_list.json, a command script for `figcraft-cli run`.
"""
import json

src = open("build_mockups.py").read().split("\nSCREENS = [")[0]
exec(src)

import re

MARGIN = 16                         # interface units kept free at each window edge when scaled to fit
SCALE = [1.0]                       # applied to every layer made while it is not 1
_base_add = add
_NUM = re.compile(r"-?\d+(?:\.\d+)?")


def _sc(v):
    k = SCALE[0]
    if isinstance(v, list):
        return [_sc(e) for e in v]
    return v * k if isinstance(v, (int, float)) and not isinstance(v, bool) else v


def add(command, params):
    """As the original, but draws the layer at the current interface scale."""
    if SCALE[0] != 1 and not params.pop("unscaled", False):
        p = dict(params)
        for key in ("x", "y", "width", "height"):
            if key in p:
                p[key] = _sc(p[key])
        if "path" in p:
            p["path"] = _NUM.sub(lambda m: "%.3f" % (float(m.group()) * SCALE[0]), p["path"])
        pr = dict(p.get("props", {}))
        for key in ("fontSize", "lineHeight", "cornerRadius", "strokeWeight"):
            if key in pr:
                pr[key] = _sc(pr[key])
        if "effects" in pr:
            pr["effects"] = [dict(e, radius=_sc(e["radius"]), **({"offset": _sc(e["offset"])} if "offset" in e else {}))
                             for e in pr["effects"]]
        p["props"] = pr
        params = p
    else:
        params.pop("unscaled", None)
    return _base_add(command, params)


BAR_W, BAR_GAP = 6, 8               # scrollbar and its distance from the rows
COLS = 4                            # slots in one row of the item list
LIST_GAP = 12                       # gap to the inventory panel
LIST_W = 24 + COLS * (SLOT + SGAP) - SGAP + BAR_GAP + BAR_W + 24  # 288

TREES = {  # bark, wood, line: colours chosen for this mockup
    "oak": ("#7A5230", "#C99A5B", "#8E6236"),
    "birch": ("#D8D1BD", "#E8D5A6", "#B79F6A"),
    "beech": ("#8F877A", "#D9B585", "#A17E4F"),
    "pine": ("#4C3526", "#B07A3E", "#77501F"),
}


def icon_log(f, tree, x, y):
    bark, wood, line = TREES[tree]
    f.rect(x + 3, y + 3, 26, 26, bark, name=tree + " wood", cornerRadius=3)
    f.rect(x + 8, y + 8, 16, 16, wood, name="rings", cornerRadius=2)
    f.rect(x + 13, y + 13, 6, 6, line, name="core")
    if tree == "birch":
        f.rect(x + 4, y + 9, 3, 2, "#4A4A44", name="bark mark")
        f.rect(x + 25, y + 19, 3, 2, "#4A4A44", name="bark mark")


def icon_planks(f, tree, x, y):
    _, wood, line = TREES[tree]
    f.rect(x + 3, y + 3, 26, 26, wood, name=tree + " planks", cornerRadius=3)
    f.rect(x + 3, y + 11, 26, 2, line, name="plank line")
    f.rect(x + 3, y + 20, 26, 2, line, name="plank line")
    f.rect(x + 14, y + 3, 2, 8, line, name="plank line")
    f.rect(x + 20, y + 13, 2, 7, line, name="plank line")


LEAVES = {"oak": ("#2F8F3C", "#3FA64B"), "birch": ("#6FB04A", "#8CC864"),
          "beech": ("#3E7D33", "#559A45"), "pine": ("#1F5C3A", "#2E7550")}


def icon_leaves(f, tree, x, y):
    a, b = LEAVES[tree]
    f.rect(x + 3, y + 3, 26, 26, a, name=tree + " leaves", cornerRadius=3)
    for dx, dy in [(7, 7), (19, 9), (12, 16), (21, 20), (6, 21)]:
        f.rect(x + dx, y + dy, 5, 5, b, name="leaf light")


def icon_block(f, x, y, base, light, dark, name):
    f.rect(x + 3, y + 3, 26, 26, base, name=name, cornerRadius=3)
    f.rect(x + 7, y + 8, 6, 5, light, name=name + " light")
    f.rect(x + 18, y + 7, 7, 6, dark, name=name + " dark")
    f.rect(x + 9, y + 18, 7, 6, dark, name=name + " dark")
    f.rect(x + 20, y + 19, 5, 5, light, name=name + " light")


ALL_ENTRIES = [
    ("Grass block", lambda f, x, y: icon(f, "grass", x, y)),
    ("Dirt", lambda f, x, y: icon_block(f, x, y, "#8A5A3A", "#9C6B48", "#754A2E", "dirt")),
    ("Stone", lambda f, x, y: icon(f, "stone", x, y)),
    ("Cobblestone", lambda f, x, y: icon_block(f, x, y, "#7C8388", "#A9B0B6", "#5E656B", "cobblestone")),
    ("Sand", lambda f, x, y: icon_block(f, x, y, "#E2D49A", "#EFE4B8", "#CDBD7E", "sand")),
    ("Gravel", lambda f, x, y: icon_block(f, x, y, "#9A938C", "#B8B1A9", "#77716B", "gravel")),
    ("Oak wood", lambda f, x, y: icon_log(f, "oak", x, y)),
    ("Birch wood", lambda f, x, y: icon_log(f, "birch", x, y)),
    ("Beech wood", lambda f, x, y: icon_log(f, "beech", x, y)),
    ("Pine wood", lambda f, x, y: icon_log(f, "pine", x, y)),
    ("Oak leaves", lambda f, x, y: icon_leaves(f, "oak", x, y)),
    ("Birch leaves", lambda f, x, y: icon_leaves(f, "birch", x, y)),
    ("Beech leaves", lambda f, x, y: icon_leaves(f, "beech", x, y)),
    ("Pine needles", lambda f, x, y: icon_leaves(f, "pine", x, y)),
    ("Oak planks", lambda f, x, y: icon_planks(f, "oak", x, y)),
    ("Birch planks", lambda f, x, y: icon_planks(f, "birch", x, y)),
    ("Beech planks", lambda f, x, y: icon_planks(f, "beech", x, y)),
    ("Pine planks", lambda f, x, y: icon_planks(f, "pine", x, y)),
    ("Workbench", lambda f, x, y: icon(f, "workbench", x, y)),
    ("Torch", lambda f, x, y: icon(f, "torch", x, y)),
    ("Coal", lambda f, x, y: icon(f, "coal", x, y)),
    ("Stick", lambda f, x, y: icon(f, "stick", x, y)),
    ("Wheat seeds", lambda f, x, y: icon(f, "seed", x, y)),
    ("Bread", lambda f, x, y: icon(f, "bread", x, y)),
    ("Wood pickaxe", lambda f, x, y: icon(f, "pick", x, y)),
    ("Wood axe", lambda f, x, y: icon(f, "axe", x, y)),
    ("Wood sword", lambda f, x, y: icon(f, "blade", x, y)),
    ("Bucket", lambda f, x, y: icon(f, "bucket", x, y)),
    ("Apple", lambda f, x, y: icon(f, "apple", x, y)),
]


class Sub(F):
    """A clipping frame inside a frame; children use its own coordinates."""

    def __init__(self, parent, name, x, y, w, h):
        self.id = add("frame.create", dict(x=x, y=y, width=w, height=h, parent=parent.id, name=name,
                                           select=False, props=dict(fill="none", clip=True)))


FIELD_H, FIELD_GAP = 44, 8          # search field (the approved text field) and its gap to the rows
POINTER = "M0 0 L0 15 L4 11.5 L7 18 L9.5 17 L6.5 10.5 L11.5 10.5 Z"


def item_list_panel(f, c, px, py, ph, typed=None, hover=3):
    glass(f, c, px, py, LIST_W, ph, name="item list panel")
    title(f, c, px + 24, py + 20, "Items")
    fx, fy, fw = px + 24, py + 60, LIST_W - 48
    if typed:
        f.rect(fx - 4, fy - 4, fw + 8, FIELD_H + 8, name="field focus ring", cornerRadius=R_CTL + 4,
               stroke=c["accent_ring"], strokeWeight=2)
    f.rect(fx, fy, fw, FIELD_H, c["slot"], name="search field", cornerRadius=R_CTL,
           stroke=c["accent"] if typed else c["slot_stroke"], strokeWeight=1.5 if typed else 1,
           effects=[{"type": "innerShadow", "color": c["slot_inner"], "offset": [0, 2], "radius": 4}])
    f.text(fx + 14, fy + 12, typed or "Search", 15, c["text"] if typed else c["text2"], "Regular",
           name="field text", lineHeight=20, opacity=1 if typed else 0.8)
    if typed:
        f.rect(fx + 14 + len(typed) * 8.2 + 2, fy + 11, 2, 22, c["accent_ring"], name="caret")
    entries = [e for e in ALL_ENTRIES if typed.lower() in e[0].lower()] if typed else ALL_ENTRIES
    ax, ay = px + 24, fy + FIELD_H + FIELD_GAP     # scrolling area
    aw, ah = LIST_W - 48, ph - 60 - FIELD_H - FIELD_GAP - 24
    step = SLOT + SGAP
    rows = -(-len(entries) // COLS)
    scrolls = rows * step - SGAP > ah
    # the clip is 1 wider on each side so the slot edges are not cut
    area = Sub(f, "item list scrolling area", ax - 1, ay - 1, COLS * step - SGAP + 2, ah + 1)
    for i, (nm, draw) in enumerate(entries):
        sx, sy = 1 + (i % COLS) * step, 1 + (i // COLS) * step
        slot(area, c, sx, sy, state="hover" if i == hover else "normal")
        draw(area, sx + (SLOT - 32) // 2, sy + (SLOT - 32) // 2)
    if scrolls:
        bx = ax + aw - BAR_W
        f.rect(bx, ay, BAR_W, ah, c["track"], name="scrollbar track", cornerRadius=3)
        f.rect(bx, ay, BAR_W, ah * ah / (rows * step - SGAP), c["text2"], name="scrollbar thumb",
               cornerRadius=3, opacity=0.75)
    if hover is not None and hover < len(entries):
        tooltip(f, c, ax + (hover % COLS) * step + 34, ay + (hover // COLS) * step + 26, entries[hover][0])


HUD_H = SLOT + 28 + 10 + 10 + 28 + 36  # 164: the hotbar, its bars and the air bar's place, never scaled
ROOM_PAD = 5                        # free above and below the panels in the room over the hotbar, as on the workbench


def scr_item_list(name, x, y, c, night, typed=None, win=(1280, 720)):
    """One window of the given size: the world and the hotbar at their own size, the panels scaled to fit."""
    global W, H
    ww, wh = win
    pw, ph = PANEL_W, PANEL_H
    group = pw + LIST_GAP + LIST_W
    room = wh - HUD_H                   # the room above the hotbar, its bars and the air bar's place
    k = min(1.0, ww / (group + 2 * MARGIN), room / (ph + 2 * ROOM_PAD))
    f = F.__new__(F)
    f.id = _base_add("frame.create", dict(x=x, y=y, width=ww, height=wh, name=name, select=False,
                                          props=dict(fill="#000000", clip=True)))
    # the world is not part of the interface: drawn at 1 unit = 1 pixel, larger only to fill a larger window
    wk = max(1.0, ww / 1280)
    SCALE[0] = wk
    W, H = ww / wk, wh / wk
    world(f, night)
    # the hotbar and its bars keep their size whatever the panels do
    SCALE[0] = 1.0
    W, H = ww, wh
    f.rect(0, 0, W, H, c["scrim"], name="scrim")
    hud(f, c, with_air=False)  # the hotbar of play stays; the screen has no hotbar row of its own
    SCALE[0] = k
    W, H = ww / k, wh / k               # the window, in the panels' units
    px = (W - group) / 2
    py = (room / k - ph) / 2            # centred in the room above the hotbar
    inventory_panel(f, c, px, py)
    item_list_panel(f, c, px + pw + LIST_GAP, py, ph, typed, 0 if typed else 5)
    SCALE[0] = 1.0
    W, H = 1280, 720
    SCALES[name] = round(k, 4)
    return f


SCALES = {}
_base_add("page.setBackground", {"color": "#1B211E"})
next_id[0] -= 1
frames = {}
SHOTS = [("item-list-light-1280x720", "light", None, (1280, 720)),
         ("item-list-dark-1280x720", "dark", None, (1280, 720)),
         ("item-list-light-854x480", "light", None, (854, 480)),
         ("item-list-dark-854x480", "dark", None, (854, 480)),
         ("item-list-search-light-1280x720", "light", "pla", (1280, 720)),
         ("item-list-light-1920x1080", "light", None, (1920, 1080))]
for i, (nm, scheme, typed, win) in enumerate(SHOTS):
    frames[nm] = scr_item_list(nm, 80 + (i % 2) * 2040, 200 + (i // 2) * 1200, SCHEMES[scheme], scheme == "dark",
                               typed, win).id
json.dump(cmds, open("item_list.json", "w"))
json.dump(dict(frames=frames, scales=SCALES, list_width=LIST_W, count=len(cmds)), open("item_list_frames.json", "w"), indent=1)
print(len(cmds), "commands;", frames, SCALES, LIST_W)
