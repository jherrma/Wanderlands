#!/usr/bin/env python3
"""Mockups: the hotbar as the lowest row of every screen with slots, and the two chest screens.

Reuses the helpers of build_mockups.py and item_list.py (the scaled drawing and the item list's
panel) and writes hotbar_in_menu.json, a command script for `figcraft-cli run`.
"""
import json

exec(open("item_list.py").read().split("\nHUD_H = ")[0])

HOT_GAP = 12                        # between the backpack's last row and the hotbar row (slots are 6 apart)
BAG_H = 24 + 3 * (SLOT + SGAP) - SGAP               # 192: the "Backpack" label and its three rows
FOOT = 20 + BAG_H + HOT_GAP + SLOT + 24             # 320: what every screen with slots ends with
STD_H = 60 + 24 + ROW_H + FOOT                      # inventory, workbench, furnace
GROUP_W = PANEL_W + LIST_GAP + LIST_W               # 864: the inventory with the item list beside it
EDGE_X, EDGE_Y = 16, 8              # kept free at the window's side edges, and above and below a panel
PANEL_H = STD_H                     # slots_panel() of build_mockups.py draws the panel this high


def chest_h(rows):
    return 60 + rows * (SLOT + SGAP) - SGAP + FOOT


def std_scale(ww, wh):
    """The scale every screen with slots shares in a window: the standard panel, with the item list
    beside it, fits."""
    return min(1.0, ww / (GROUP_W + 2 * EDGE_X), (wh - 2 * EDGE_Y) / STD_H)


def place(ww, wh, ph, room_h=None):
    """Scale and top edge (in window pixels) of a panel ph high. Every screen with slots ends at one
    bottom edge, that of the large chest, which stands centred, so the backpack and the hotbar row
    stay where they are; a panel too high for the window is drawn smaller."""
    room = room_h or wh
    fits = lambda high: min(std_scale(ww, room), (room - 2 * EDGE_Y) / high)
    bottom = room / 2 + fits(chest_h(6)) * chest_h(6) / 2
    return fits(ph), bottom - fits(ph) * ph


def foot(f, c, bx, by, hover=None, items=None, selected=3):
    """The backpack and, under it, the hotbar row: the same on every screen with slots."""
    backpack(f, c, bx, by, hover=hover, items=items)
    hotbar(f, c, bx, by + BAG_H + HOT_GAP, selected=selected, panel=False)


# ---------------------------------------------------------------- the panels
def p_inventory(f, c, px, py, tip=True):
    cx, ry, cw, bx, by = slots_panel(f, c, px, py, "Inventory", "Quick crafting", "quick crafting card")
    g2 = 2 * (SLOT + SGAP) - SGAP
    gx = cx + (cw - (g2 + 16 + 34 + 16 + 64)) / 2
    mid = ry + ROW_H / 2
    grid(f, c, gx, mid - g2 / 2, 2, 2, {(0, 0): ("log", 1)})
    arrow(f, c, gx + g2 + 16, mid - 14)
    slot(f, c, gx + g2 + 16 + 34 + 16, mid - 32, "planks", 4, "output", size=64)
    foot(f, c, bx, by, hover=(2, 1) if tip else None)
    if tip:
        tooltip(f, c, bx + 2 * (SLOT + SGAP) + 40, by + 24 + SLOT + SGAP + 12, "Stone")


def p_workbench(f, c, px, py):
    cx, ry, cw, bx, by = slots_panel(f, c, px, py, "Workbench", "Crafting", "crafting card")
    g3 = 3 * (SLOT + SGAP) - SGAP
    gx = cx + (cw - 306) / 2
    gy = ry + (ROW_H - g3) / 2
    grid(f, c, gx, gy, 3, 3, {(0, 0): ("planks", 1), (1, 0): ("planks", 1), (2, 0): ("planks", 1),
                              (1, 1): ("stick", 1), (1, 2): ("stick", 1)})
    arrow(f, c, gx + g3 + 16, gy + g3 / 2 - 14)
    ox = gx + g3 + 16 + 34 + 16
    slot(f, c, ox, gy + g3 / 2 - 36, "pick", None, "output", size=72)
    label(f, c, ox - 14, gy + g3 / 2 - 62, "Result", 12, w=100, align="center")
    foot(f, c, bx, by)


def p_furnace(f, c, px, py):
    cx, ry, cw, bx, by = slots_panel(f, c, px, py, "Furnace", "Smelting", "furnace card")
    mid = ry + ROW_H / 2
    ax = cx + (cw - 306) / 2 + 168 + 16
    ox = ax + 34 + 16
    sx = ax - 16 - 84 - SLOT / 2
    slot(f, c, sx, mid - 32 - SLOT, "log")
    label(f, c, sx - 8 - 60, mid - 32 - SLOT + 18, "Input", 12, w=60, align="right")
    slot(f, c, sx, mid + 32, "planks", 12)
    label(f, c, sx - 8 - 60, mid + 32 + 18, "Fuel", 12, w=60, align="right")
    f.path(sx + 12, mid - 14, "M14 0 L22 11 L25 19 L20 28 L8 28 L3 19 L6 10 L10 14 Z", c["hunger"], name="fire")
    f.path(sx + 12, mid - 14, "M14 12 L19 20 L17 28 L11 28 L9 20 Z", "#FFD36B", name="fire core")
    arrow(f, c, ax, mid - 14)
    f.path(ax, mid - 14, "M0 9 L18 9 L18 0 L22 3.5 L22 24.5 L18 28 L18 19 L0 19 Z", c["accent_ring"],
           name="arrow progress")
    slot(f, c, ox, mid - 36, "coal", 3, "output", size=72)
    label(f, c, ox - 14, mid - 62, "Result", 12, w=100, align="center")
    foot(f, c, bx, by)


CHEST = {(0, 0): ("stone", 64), (1, 0): ("stone", 64), (2, 0): ("stone", 41), (3, 0): ("coal", 22),
         (5, 0): ("torch", 16), (0, 1): ("planks", 64), (1, 1): ("log", 30), (2, 1): ("stick", 12),
         (7, 1): ("bread", 6), (8, 1): ("apple", 9), (0, 2): ("seed", 48), (4, 2): ("bucket", 1)}
LARGE = dict(CHEST)
LARGE.update({(0, 3): ("grass", 64), (1, 3): ("grass", 64), (2, 3): ("grass", 7), (6, 3): ("axe", 1),
              (0, 4): ("planks", 64), (1, 4): ("planks", 64), (2, 4): ("planks", 20), (8, 4): ("blade", 1),
              (0, 5): ("log", 64), (3, 5): ("workbench", 2), (5, 5): ("coal", 64), (6, 5): ("coal", 5)})


def p_chest(rows, name, items):
    def draw(f, c, px, py):
        glass(f, c, px, py, PANEL_W, chest_h(rows))
        title(f, c, px + 24, py + 20, name)
        bx = px + 24
        _, gh = grid(f, c, bx, py + 60, 9, rows, items)
        foot(f, c, bx, py + 60 + gh + 20)
    return draw


# ---------------------------------------------------------------- the frames
def bars(f, c, y):
    """The health and hunger bars, as wide together as the hotbar of play."""
    wd = 9 * (SLOT + SGAP) - SGAP
    hx = (W - wd) / 2
    half = (wd + 20 - 10) / 2
    meter(f, c, hx - 10, y, half, "health", ic_health, c["health"], 7.5)
    meter(f, c, hx - 10 + half + 10, y, half, "hunger", ic_hunger, c["hunger"], 6)


def scr(name, x, y, scheme, draw=None, ph=STD_H, win=(1280, 720), items=False, with_bars=False):
    """One window. draw=None: play, with the hotbar and its bars at the bottom of the screen."""
    global W, H
    c, night = SCHEMES[scheme], scheme == "dark"
    ww, wh = win
    W, H = ww, wh
    f = F(name, x, y, "#000000", ww, wh)
    world(f, night)
    if draw is None:
        crosshair(f)
        hud(f, c, with_air=False)
        W, H = 1280, 720
        SCALES[name] = 1.0
        return f.id
    f.rect(0, 0, W, H, c["scrim"], name="scrim")
    room = wh
    if with_bars:                   # for comparison only: the bars stay, at the bottom of the screen
        bars(f, c, wh - 16 - 28)
        room = wh - 16 - 28 - 10
    k, top = place(ww, wh, ph, room)
    SCALE[0] = k
    W, H = ww / k, wh / k
    gw = GROUP_W if items else PANEL_W
    px = (W - gw) / 2
    draw(f, c, px, top / k)
    if items:
        item_list_panel(f, c, px + PANEL_W + LIST_GAP, top / k, ph, None, 5)
    SCALE[0] = 1.0
    W, H = 1280, 720
    SCALES[name] = round(k, 4)
    TOPS[name] = round(top, 1)
    return f.id


SCALES, TOPS = {}, {}
_base_add("page.setBackground", {"color": "#1B211E"})
next_id[0] -= 1                     # no layer is created by the page background
frames = {}
SMALL = (854, 600)
SHOTS = [
    ("play", {}),
    ("inventory", dict(draw=p_inventory)),
    ("inventory-item-list", dict(draw=lambda f, c, px, py: p_inventory(f, c, px, py, tip=False), items=True)),
    ("workbench", dict(draw=p_workbench)),
    ("furnace", dict(draw=p_furnace)),
    ("chest", dict(draw=p_chest(3, "Chest", CHEST), ph=chest_h(3))),
    ("large-chest", dict(draw=p_chest(6, "Large chest", LARGE), ph=chest_h(6))),
    ("large-chest-854x600", dict(draw=p_chest(6, "Large chest", LARGE), ph=chest_h(6), win=SMALL)),
    ("chest-854x600", dict(draw=p_chest(3, "Chest", CHEST), ph=chest_h(3), win=SMALL)),
    ("inventory-item-list-854x600",
     dict(draw=lambda f, c, px, py: p_inventory(f, c, px, py, tip=False), items=True, win=SMALL)),
    ("inventory-bars-shown", dict(draw=p_inventory, with_bars=True)),
]
for row, (nm, kw) in enumerate(SHOTS):
    for col, scheme in enumerate(["light", "dark"]):
        full = f"{nm}-{scheme}"
        frames[full] = scr(full, 80 + col * 1400, 80 + row * 840, scheme, **kw)
json.dump(cmds, open("hotbar_in_menu.json", "w"))
json.dump(dict(frames=frames, scales=SCALES, tops=TOPS, standard_panel=[PANEL_W, STD_H],
               chest_panel=[PANEL_W, chest_h(3)], large_chest_panel=[PANEL_W, chest_h(6)], count=len(cmds)),
          open("hotbar_in_menu_frames.json", "w"), indent=1)
print(len(cmds), "commands;", SCALES, TOPS, STD_H, chest_h(3), chest_h(6))
