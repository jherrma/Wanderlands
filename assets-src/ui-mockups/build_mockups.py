#!/usr/bin/env python3
"""Writes mockups.json: a command script for `figcraft-cli run`.

Layer ids are handed out by the tool in order, starting at 2, one per
created layer; this script counts along and check_ids.py verifies it.
"""
import json

W, H = 1280, 720
GAP = 120
cmds = []
next_id = [2]

SCHEMES = {
    "light": dict(
        accent="#0B7A3B", accent_hover="#0E8F46", accent_press="#075C2C",
        accent_ring="#0B7A3B", on_accent="#FFFFFF",
        panel="#FFFFFFC7", panel_stroke=["#FFFFFFE6", "#FFFFFF4D"],
        shadow="#0B2A1A38",
        card="#FFFFFF59",
        slot="#FFFFFF73", slot_stroke="#0B2A1A24", slot_inner="#0B2A1A1F",
        ctl="#FFFFFF73", ctl_hover="#FFFFFFA6", ctl_press="#DDE7E1A6",
        ctl_stroke="#FFFFFFCC", track="#0B2A1A2E",
        text="#10201A", text2="#45534C", text_dis="#10201A66",
        count="#10201A", count_bg="#FFFFFFB3",
        scrim="#FFFFFF1F",
        health="#D2343F", hunger="#C77A1A", air="#2B8FD6",
        seg_off="#0B2A1A26",
    ),
    "dark": dict(
        accent="#0D8540", accent_hover="#11994A", accent_press="#0A6A33",
        accent_ring="#3DDC84", on_accent="#FFFFFF",
        panel="#0E1512CC", panel_stroke=["#FFFFFF33", "#FFFFFF0F"],
        shadow="#00000073",
        card="#FFFFFF0F",
        slot="#00000061", slot_stroke="#FFFFFF1F", slot_inner="#00000059",
        ctl="#FFFFFF1A", ctl_hover="#FFFFFF2E", ctl_press="#0000004D",
        ctl_stroke="#FFFFFF33", track="#FFFFFF26",
        text="#F2F7F4", text2="#A9B8B0", text_dis="#F2F7F466",
        count="#F2F7F4", count_bg="#0E1512B3",
        scrim="#00000040",
        health="#F0525C", hunger="#E59A3A", air="#4FB0F0",
        seg_off="#FFFFFF24",
    ),
}
BLUR = 24
R_PANEL, R_CARD, R_CTL, R_SLOT = 20, 14, 12, 10
SLOT, SGAP = 52, 6
FONT = "Inter"


def add(command, params):
    cmds.append({"command": command, "params": params})
    i = next_id[0]
    next_id[0] += 1
    return i


class F:
    """One frame; children use frame coordinates."""

    def __init__(self, name, x, y, fill, w=W, h=H):
        self.id = add("frame.create", dict(x=x, y=y, width=w, height=h, name=name,
                                           select=False, props=dict(fill=fill, clip=True)))

    def rect(self, x, y, w, h, fill=None, name="rect", **props):
        p = dict(props)
        if "fills" not in p:
            p["fill"] = fill if fill else "none"
        return add("shape.rectangle", dict(x=x, y=y, width=w, height=h, parent=self.id,
                                           name=name, select=False, props=p))

    def ell(self, x, y, w, h, fill=None, name="ellipse", **props):
        p = dict(props)
        if "fills" not in p:
            p["fill"] = fill if fill else "none"
        return add("shape.ellipse", dict(x=x, y=y, width=w, height=h, parent=self.id,
                                         name=name, select=False, props=p))

    def path(self, x, y, d, fill=None, name="shape", **props):
        p = dict(props)
        p["fill"] = fill if fill else "none"
        return add("node.create", dict(type="vector", x=x, y=y, path=d, parent=self.id,
                                       name=name, select=False, props=p))

    def text(self, x, y, s, size=14, fill="#000000", style="Regular", w=None,
             align="left", name=None, **props):
        p = dict(fontSize=size, fontFamily=FONT, fontStyle=style, fill=fill)
        p.update(props)
        q = dict(text=s, x=x, y=y, parent=self.id, select=False, props=p)
        if w:
            q["width"] = w
            p["textAlign"] = align
        if name:
            q["name"] = name
        return add("text.create", q)


def vgrad(a, b):
    return [{"type": "linearGradient", "stops": [a, b]}]


# ---------------------------------------------------------------- world
def world(f, night):
    """An original blocky landscape from plain rectangles."""
    if night:
        f.rect(0, 0, W, H, name="sky", fills=vgrad("#0B1030", "#3A2A5C"))
        for i, (sx, sy) in enumerate([(90, 60), (210, 130), (340, 40), (505, 95), (640, 30), (770, 150),
                                      (905, 70), (1010, 35), (1150, 120), (1230, 50), (420, 180), (60, 200)]):
            f.rect(sx, sy, 4, 4, "#FFFFFFCC", name="star")
        f.rect(980, 70, 72, 72, "#E8ECF5", name="moon")
        f.rect(1004, 94, 16, 16, "#C9D0E0", name="moon mark")
        hills = ["#1D2A4A", "#172238"]
        grass, grass2, dirt, dirt2 = "#1F4D33", "#173D29", "#3A2A22", "#2E211B"
        leaf, leaf2, trunk = "#1B4A2E", "#245C39", "#3B2A1E"
        water = "#1C3F73"
    else:
        f.rect(0, 0, W, H, name="sky", fills=vgrad("#5FB2F2", "#CDEBFA"))
        f.rect(990, 60, 80, 80, "#FFE680", name="sun")
        for cx, cy, cw in [(120, 90, 180), (520, 60, 240), (820, 170, 160)]:
            f.rect(cx, cy, cw, 30, "#FFFFFFE6", name="cloud")
            f.rect(cx + 30, cy - 24, cw - 80, 24, "#FFFFFFE6", name="cloud")
        hills = ["#8DBFA0", "#6FAE86"]
        grass, grass2, dirt, dirt2 = "#5FBF4A", "#4FA83E", "#8A5A3A", "#754A2E"
        leaf, leaf2, trunk = "#2F8F3C", "#3FA64B", "#6B4428"
        water = "#3F8FE0"
    # far hills: stepped columns
    B = 40
    far = [8, 9, 9, 10, 11, 11, 10, 9, 8, 8, 9, 10, 12, 13, 13, 12, 11, 10, 9, 9, 10, 11, 11, 10, 9, 8, 8, 9, 10, 10, 9, 8]
    for i, hgt in enumerate(far):
        f.rect(i * B, H - hgt * B, B, hgt * B, hills[0], name="far hill")
    mid = [6, 6, 7, 8, 8, 7, 6, 5, 5, 6, 7, 7, 8, 9, 9, 8, 7, 6, 6, 5, 5, 6, 7, 8, 8, 7, 6, 6, 5, 5, 6, 7]
    for i, hgt in enumerate(mid):
        f.rect(i * B, H - hgt * B, B, hgt * B, hills[1], name="near hill")
    # ground: columns of grass over dirt, with a pond
    S = 64
    ground = [4, 4, 5, 5, 4, 3, 3, 2, 2, 2, 3, 3, 4, 4, 5, 5, 5, 4, 4, 3]
    for i, hgt in enumerate(ground):
        x = i * S
        top = H - hgt * S
        if hgt == 2:
            f.rect(x, top - S + 14, S, S - 14, water, name="water")
        f.rect(x, top, S, hgt * S, dirt if i % 2 else dirt2, name="dirt")
        f.rect(x, top, S, 18, grass if i % 2 else grass2, name="grass")
        f.rect(x + 12, top + 18, 12, 8, grass2, name="grass drip")
        f.rect(x + 40, top + 18, 10, 14, grass, name="grass drip")
        f.rect(x + 20, top + 70, 10, 10, dirt2 if i % 2 else dirt, name="pebble")
    # trees
    for tx, base in [(2, 5), (14, 5), (17, 4)]:
        x = tx * S
        top = H - base * S
        f.rect(x + 16, top - 2 * S, 32, 2 * S, trunk, name="trunk")
        f.rect(x - S, top - 3 * S, 3 * S, S, leaf, name="leaves")
        f.rect(x - 32, top - 4 * S, 2 * S, S, leaf2, name="leaves")
        f.rect(x - S + 10, top - 3 * S + 12, 20, 20, leaf2, name="leaf light")
        f.rect(x + S + 20, top - 3 * S + 30, 16, 16, leaf2, name="leaf light")


# ---------------------------------------------------------------- parts
def glass(f, c, x, y, w, h, r=R_PANEL, name="glass panel", fill=None, blur=BLUR, shadow=True):
    eff = [{"type": "backgroundBlur", "radius": blur}]
    if shadow:
        eff.append({"type": "dropShadow", "color": c["shadow"], "offset": [0, 12], "radius": 32})
    return f.rect(x, y, w, h, name=name, cornerRadius=r,
                  fills=[fill or c["panel"]],
                  strokes=[{"type": "linearGradient", "stops": c["panel_stroke"]}],
                  strokeWeight=1, effects=eff)


def card(f, c, x, y, w, h, name="card"):
    return f.rect(x, y, w, h, c["card"], name=name, cornerRadius=R_CARD,
                  stroke=c["slot_stroke"], strokeWeight=1)


# item icons: every one is original and built from plain shapes in a 32 px box
def icon(f, kind, x, y):
    if kind == "log":
        f.rect(x + 3, y + 3, 26, 26, "#7A5230", name="log", cornerRadius=3)
        f.rect(x + 8, y + 8, 16, 16, "#C99A5B", name="log rings", cornerRadius=2)
        f.rect(x + 13, y + 13, 6, 6, "#8E6236", name="log core")
    elif kind == "planks":
        f.rect(x + 3, y + 3, 26, 26, "#C8974F", name="planks", cornerRadius=3)
        f.rect(x + 3, y + 11, 26, 2, "#8E6236", name="plank line")
        f.rect(x + 3, y + 20, 26, 2, "#8E6236", name="plank line")
        f.rect(x + 14, y + 3, 2, 8, "#8E6236", name="plank line")
        f.rect(x + 20, y + 13, 2, 7, "#8E6236", name="plank line")
    elif kind == "stone":
        f.rect(x + 3, y + 3, 26, 26, "#8D949A", name="stone", cornerRadius=3)
        f.rect(x + 7, y + 8, 8, 5, "#A9B0B6", name="stone light")
        f.rect(x + 18, y + 16, 7, 6, "#6F767C", name="stone dark")
        f.rect(x + 8, y + 20, 5, 4, "#6F767C", name="stone dark")
    elif kind == "grass":
        f.rect(x + 3, y + 3, 26, 26, "#8A5A3A", name="dirt", cornerRadius=3)
        f.rect(x + 3, y + 3, 26, 9, "#4FA83E", name="grass top", cornerRadius=[3, 3, 0, 0])
        f.rect(x + 8, y + 12, 4, 4, "#4FA83E", name="grass drip")
        f.rect(x + 19, y + 12, 5, 6, "#4FA83E", name="grass drip")
    elif kind == "stick":
        f.path(x, y, "M6 24 L22 6 L26 9 L10 27 Z", "#9A6B3A", name="stick")
    elif kind == "pick":
        f.path(x, y, "M7 26 L19 12 L22 15 L10 29 Z", "#9A6B3A", name="pick handle")
        f.path(x, y, "M8 7 L18 4 L28 8 L29 18 L25 24 L24 13 L18 9 Z", "#B8C0C8", name="pick head")
    elif kind == "axe":
        f.path(x, y, "M7 26 L20 11 L23 14 L10 29 Z", "#9A6B3A", name="axe handle")
        f.path(x, y, "M15 5 L26 4 L28 16 L22 18 L16 12 Z", "#B8C0C8", name="axe head")
    elif kind == "blade":
        f.path(x, y, "M24 4 L28 4 L28 8 L14 22 L10 18 Z", "#C9D2DA", name="blade")
        f.path(x, y, "M7 17 L15 25 L13 27 L5 19 Z", "#6B4428", name="blade guard")
        f.path(x, y, "M6 23 L9 26 L5 29 L3 27 Z", "#9A6B3A", name="blade grip")
    elif kind == "apple":
        f.ell(x + 5, y + 8, 22, 21, "#D93A3A", name="apple")
        f.ell(x + 9, y + 12, 6, 6, "#F08A80", name="apple shine")
        f.rect(x + 15, y + 3, 3, 7, "#6B4428", name="apple stem")
        f.ell(x + 18, y + 3, 9, 5, "#3FA64B", name="apple leaf")
    elif kind == "bread":
        f.rect(x + 3, y + 10, 26, 14, "#C98A3C", name="bread", cornerRadius=7)
        f.rect(x + 9, y + 12, 2, 6, "#F0C987", name="bread cut")
        f.rect(x + 15, y + 12, 2, 6, "#F0C987", name="bread cut")
        f.rect(x + 21, y + 12, 2, 6, "#F0C987", name="bread cut")
    elif kind == "torch":
        f.rect(x + 14, y + 12, 5, 17, "#9A6B3A", name="torch stick")
        f.rect(x + 12, y + 4, 9, 9, "#FFB52E", name="torch flame", cornerRadius=2)
        f.rect(x + 15, y + 7, 3, 3, "#FFF2B0", name="torch core")
    elif kind == "coal":
        f.path(x, y, "M6 14 L14 6 L24 8 L27 18 L20 27 L9 25 Z", "#2B2F33", name="coal")
        f.path(x, y, "M12 12 L17 10 L16 15 Z", "#5A6066", name="coal shine")
    elif kind == "bucket":
        f.path(x, y, "M6 9 L26 9 L23 28 L9 28 Z", "#AEB7BF", name="bucket")
        f.rect(x + 8, y + 9, 16, 5, "#3F8FE0", name="bucket water")
        f.rect(x + 5, y + 7, 22, 3, "#8D949A", name="bucket rim", cornerRadius=1)
    elif kind == "workbench":
        f.rect(x + 3, y + 3, 26, 26, "#B8853F", name="workbench", cornerRadius=3)
        f.rect(x + 3, y + 3, 26, 7, "#7A5230", name="workbench top", cornerRadius=[3, 3, 0, 0])
        f.rect(x + 8, y + 14, 6, 6, "#7A5230", name="workbench mark")
        f.rect(x + 18, y + 14, 6, 6, "#7A5230", name="workbench mark")
        f.rect(x + 8, y + 22, 16, 3, "#7A5230", name="workbench mark")
    elif kind == "seed":
        f.ell(x + 7, y + 14, 8, 11, "#C9B458", name="seed")
        f.ell(x + 17, y + 9, 8, 11, "#B39C3E", name="seed")
        f.ell(x + 16, y + 20, 7, 9, "#D8C66E", name="seed")


def slot(f, c, x, y, item=None, count=None, state="normal", size=SLOT, hint=None):
    """state: normal | hover | selected | output | output hover"""
    fill = c["slot"]
    stroke, sw = c["slot_stroke"], 1
    eff = [{"type": "innerShadow", "color": c["slot_inner"], "offset": [0, 2], "radius": 4}]
    if state == "hover":
        fill = c["ctl_hover"]
    if state == "output hover":
        fill = c["ctl_hover"]
    if state in ("selected", "output", "output hover"):
        stroke, sw = c["accent_ring"], 3 if state == "selected" else 2
    if state == "selected":
        fill = c["ctl_hover"]
        eff.append({"type": "dropShadow", "color": c["accent_ring"] + "80", "offset": [0, 0], "radius": 12})
    f.rect(x, y, size, size, name="slot " + state, cornerRadius=R_SLOT, fills=[fill],
           stroke=stroke, strokeWeight=sw, effects=eff)
    if hint:
        hint(x + (size - 32) // 2, y + (size - 32) // 2)
    if item:
        icon(f, item, x + (size - 32) // 2, y + (size - 32) // 2)
    if count:
        s = str(count)
        bw = 10 + 8 * len(s)
        f.rect(x + size - bw - 3, y + size - 19, bw, 16, c["count_bg"], name="count plate", cornerRadius=8)
        f.text(x + size - bw - 3, y + size - 19, s, 12, c["count"], "Bold", w=bw, align="center",
               name="count", lineHeight=16)


def grid(f, c, x, y, cols, rows, items=None, states=None):
    items = items or {}
    states = states or {}
    for r in range(rows):
        for q in range(cols):
            it = items.get((q, r))
            cnt = it[1] if it and it[1] != 1 else None
            slot(f, c, x + q * (SLOT + SGAP), y + r * (SLOT + SGAP),
                 it[0] if it else None, cnt, states.get((q, r), "normal"))
    return cols * (SLOT + SGAP) - SGAP, rows * (SLOT + SGAP) - SGAP


def button(f, c, x, y, label, kind="secondary", state="normal", w=200, h=44, over_world=False):
    op = 1.0
    eff = []
    dy = 0
    if kind == "primary":
        fill = {"normal": c["accent"], "hover": c["accent_hover"], "pressed": c["accent_press"],
                "focused": c["accent"], "disabled": c["accent"]}[state]
        fills = [fill]
        stroke = ["#FFFFFF66", "#FFFFFF00"]
        tcol = c["on_accent"]
        if state in ("normal", "focused"):
            eff = [{"type": "dropShadow", "color": c["accent"] + "66", "offset": [0, 4], "radius": 12}]
        if state == "hover":
            eff = [{"type": "dropShadow", "color": c["accent"] + "8C", "offset": [0, 6], "radius": 18}]
    else:
        fill = {"normal": c["ctl"], "hover": c["ctl_hover"], "pressed": c["ctl_press"],
                "focused": c["ctl"], "disabled": c["ctl"]}[state]
        fills = [fill]
        stroke = [c["ctl_stroke"], c["panel_stroke"][1]]
        tcol = c["text"]
        eff = [{"type": "backgroundBlur", "radius": 16 if over_world else 8}]
        if state in ("normal", "hover", "focused"):
            eff.append({"type": "dropShadow", "color": c["shadow"], "offset": [0, 4],
                        "radius": 16 if state == "hover" else 10})
    if state == "pressed":
        dy = 1
        eff = [e for e in eff if e["type"] != "dropShadow"]
        eff.append({"type": "innerShadow", "color": "#00000040", "offset": [0, 2], "radius": 4})
    if state == "disabled":
        op = 0.45
        eff = [e for e in eff if e["type"] != "dropShadow"]
    if state == "focused":
        f.rect(x - 4, y - 4, w + 8, h + 8, name="focus ring", cornerRadius=R_CTL + 4,
               stroke=c["accent_ring"], strokeWeight=2)
    f.rect(x, y + dy, w, h, name=f"button {kind} {state}", cornerRadius=R_CTL, fills=fills,
           strokes=[{"type": "linearGradient", "stops": stroke}], strokeWeight=1, effects=eff, opacity=op)
    f.text(x, y + dy + (h - 20) // 2, label, 15, tcol, "Semi Bold", w=w, align="center",
           name="label", lineHeight=20, opacity=op)


def label(f, c, x, y, s, size=13, col=None, style="Medium", **kw):
    return f.text(x, y, s, size, col or c["text2"], style, **kw)


def title(f, c, x, y, s):
    return f.text(x, y, s, 20, c["text"], "Semi Bold", lineHeight=24)


def arrow(f, c, x, y, down=False):
    if down:
        f.path(x, y, "M9 0 L19 0 L19 14 L28 14 L14 30 L0 14 L9 14 Z", c["text2"], name="arrow", opacity=0.7)
    else:
        f.path(x, y, "M0 9 L18 9 L18 0 L34 14 L18 28 L18 19 L0 19 Z", c["text2"], name="arrow", opacity=0.7)


# status icons (original, plain shapes, 16 px box)
def ic_health(f, x, y, col):
    f.rect(x + 6, y + 1, 4, 14, col, name="health icon", cornerRadius=1)
    f.rect(x + 1, y + 6, 14, 4, col, name="health icon", cornerRadius=1)


def ic_hunger(f, x, y, col):
    f.path(x, y, "M1 7 L15 7 L13 13 L3 13 Z", col, name="hunger icon bowl")
    f.rect(x + 4, y + 2, 2, 4, col, name="hunger icon steam")
    f.rect(x + 9, y + 1, 2, 5, col, name="hunger icon steam")


def ic_air(f, x, y, col):
    f.ell(x + 1, y + 5, 10, 10, name="air icon", stroke=col, strokeWeight=2)
    f.ell(x + 10, y + 1, 5, 5, name="air icon", stroke=col, strokeWeight=1.5)


def meter(f, c, x, y, w, name, ic, col, filled, total=10):
    """A glass capsule with an icon and ten segments."""
    glass(f, c, x, y, w, 28, r=14, name=name + " meter", blur=16, shadow=False)
    ic(f, x + 9, y + 6, col)
    sx = x + 32
    sw = (w - 32 - 10 - (total - 1) * 3) / total
    for i in range(total):
        full = i + 1 <= filled
        half = (not full) and i < filled
        f.rect(sx + i * (sw + 3), y + 10, sw, 8, col if full else c["seg_off"], name=name + " segment",
               cornerRadius=3)
        if half:
            f.rect(sx + i * (sw + 3), y + 10, sw / 2, 8, col, name=name + " half segment",
                   cornerRadius=[3, 0, 0, 3])


def tooltip(f, c, px_, py_, name, detail=None):
    """The pointer at (px_, py_) and a glass tooltip 14 right of and 18 below its tip."""
    w = max(len(name) * 7.8, len(detail or "") * 6.0) + 24
    h = 48 if detail else 32
    tx, ty = px_ + 14, py_ + 18
    f.rect(tx, ty, w, h, name="tooltip", cornerRadius=10, fills=[c["panel"]],
           strokes=[{"type": "linearGradient", "stops": c["panel_stroke"]}], strokeWeight=1,
           effects=[{"type": "backgroundBlur", "radius": 16},
                    {"type": "dropShadow", "color": c["shadow"], "offset": [0, 6], "radius": 16}])
    f.text(tx + 12, ty + 8, name, 13, c["text"], "Semi Bold", name="tooltip name", lineHeight=16)
    if detail:
        f.text(tx + 12, ty + 26, detail, 11, c["text2"], "Regular", name="tooltip detail", lineHeight=14)
    f.path(px_, py_, "M0 0 L0 15 L4 11.5 L7 18 L9.5 17 L6.5 10.5 L11.5 10.5 Z", "#FFFFFF", name="pointer",
           stroke="#10201A", strokeWeight=1, strokeJoin="round",
           effects=[{"type": "dropShadow", "color": "#00000059", "offset": [0, 1], "radius": 3}])


HOTBAR = [("pick", None), ("axe", None), ("blade", None), ("planks", 64), ("stone", 37),
          ("torch", 12), ("apple", 5), ("bucket", None), None]


def hotbar(f, c, x, y, selected=3, panel=True):
    wd = 9 * (SLOT + SGAP) - SGAP
    if panel:
        glass(f, c, x - 10, y - 10, wd + 20, SLOT + 20, r=R_PANEL, name="hotbar panel")
    for i, it in enumerate(HOTBAR):
        sx = x + i * (SLOT + SGAP)
        slot(f, c, sx, y, it[0] if it else None, it[1] if it else None,
             "selected" if i == selected else "normal")
    return wd


BAG = {(0, 0): ("log", 23), (1, 0): ("grass", 64), (2, 0): ("grass", 18), (3, 0): ("stick", 9),
       (4, 0): ("coal", 14), (0, 1): ("bread", 3), (1, 1): ("seed", 31), (2, 1): ("stone", 64),
       (5, 1): ("workbench", 1), (8, 0): ("torch", 40), (0, 2): ("apple", 2), (7, 2): ("planks", 12)}


def backpack(f, c, x, y, hover=None, items=None):
    label(f, c, x, y, "Backpack")
    st = {hover: "hover"} if hover else {}
    w, h = grid(f, c, x, y + 24, 9, 3, items or BAG, st)
    return w, 24 + h


def crosshair(f):
    """Four short arms around a free centre, white with a soft dark halo."""
    sh = [{"type": "dropShadow", "color": "#000000A6", "offset": [0, 0], "radius": 3}]
    cx, cy = W / 2, H / 2
    for (x0, y0, w0, h0) in [(cx - 1, cy - 11, 2, 7), (cx - 1, cy + 4, 2, 7), (cx - 11, cy - 1, 7, 2), (cx + 4, cy - 1, 7, 2)]:
        f.rect(x0, y0, w0, h0, "#FFFFFFF2", name="crosshair arm", cornerRadius=1, effects=sh)


# ---------------------------------------------------------------- screens
def scr_buttons(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    px, py, pw, ph = 48, 40, 860, 640
    glass(f, c, px, py, pw, ph)
    title(f, c, px + 28, py + 24, "Buttons and controls")
    states = ["normal", "hover", "pressed", "focused", "disabled"]
    names = ["Normal", "Hover", "Pressed", "Focused", "Disabled"]
    bw, bx0, col = 132, px + 120, 142
    for i, n in enumerate(names):
        label(f, c, bx0 + i * col, py + 70, n, w=bw, align="center")
    label(f, c, px + 28, py + 108, "Primary")
    label(f, c, px + 28, py + 170, "Secondary")
    for i, s in enumerate(states):
        button(f, c, bx0 + i * col, py + 96, "Play", "primary", s, w=bw)
        button(f, c, bx0 + i * col, py + 158, "Options", "secondary", s, w=bw)
    f.rect(px + 28, py + 228, pw - 56, 1, c["slot_stroke"], name="divider")

    # slider
    y0 = py + 252
    label(f, c, px + 28, y0, "Slider")
    for i, (val, st, cap) in enumerate([(0.6, "normal", "Normal"), (0.35, "focused", "Focused, dragged"),
                                        (0.8, "disabled", "Disabled")]):
        sx, sy, sw = bx0 + i * 250, y0 + 4, 200
        op = 0.45 if st == "disabled" else 1
        f.rect(sx, sy + 7, sw, 6, c["track"], name="slider track", cornerRadius=3, opacity=op)
        f.rect(sx, sy + 7, sw * val, 6, c["accent"], name="slider fill", cornerRadius=3, opacity=op)
        kx = sx + sw * val - 10
        if st == "focused":
            f.ell(kx - 5, sy - 5, 30, 30, name="slider focus ring", stroke=c["accent_ring"], strokeWeight=2)
        f.ell(kx, sy, 20, 20, "#FFFFFF", name="slider knob", stroke=c["accent"], strokeWeight=2, opacity=op,
              effects=[{"type": "dropShadow", "color": "#00000040", "offset": [0, 2], "radius": 6}])
        label(f, c, sx, sy + 28, f"{cap}  ·  {int(val * 100)} %", 12)

    # toggle and checkbox
    y1 = py + 338
    label(f, c, px + 28, y1 + 4, "Toggle")
    for i, (on, st, cap) in enumerate([(False, "normal", "Off"), (True, "normal", "On"),
                                       (True, "focused", "On, focused"), (False, "disabled", "Disabled")]):
        tx = bx0 + i * 180
        op = 0.45 if st == "disabled" else 1
        if st == "focused":
            f.rect(tx - 4, y1 - 4, 56, 34, name="toggle focus ring", cornerRadius=17,
                   stroke=c["accent_ring"], strokeWeight=2)
        f.rect(tx, y1, 48, 26, c["accent"] if on else c["track"], name="toggle track", cornerRadius=13,
               stroke=c["ctl_stroke"], strokeWeight=1, opacity=op)
        f.ell(tx + (25 if on else 3), y1 + 3, 20, 20, "#FFFFFF", name="toggle knob", opacity=op,
              effects=[{"type": "dropShadow", "color": "#00000040", "offset": [0, 1], "radius": 4}])
        label(f, c, tx + 58, y1 + 5, cap, 13, c["text"] if st != "disabled" else c["text_dis"])
    y2 = py + 396
    label(f, c, px + 28, y2 + 3, "Checkbox")
    for i, (on, st, cap) in enumerate([(False, "normal", "Off"), (True, "normal", "On"),
                                       (True, "focused", "On, focused"), (True, "disabled", "Disabled")]):
        tx = bx0 + i * 180
        op = 0.45 if st == "disabled" else 1
        if st == "focused":
            f.rect(tx - 4, y2 - 4, 30, 30, name="checkbox focus ring", cornerRadius=10,
                   stroke=c["accent_ring"], strokeWeight=2)
        f.rect(tx, y2, 22, 22, c["accent"] if on else c["ctl"], name="checkbox", cornerRadius=6,
               stroke=c["accent"] if on else c["text2"], strokeWeight=1.5, opacity=op)
        if on:
            f.path(tx, y2, "M5 11 L9.5 15.5 L17 7", name="check mark", stroke="#FFFFFF", strokeWeight=2.5,
                   strokeCap="round", strokeJoin="round", opacity=op)
        label(f, c, tx + 32, y2 + 3, cap, 13, c["text"] if st != "disabled" else c["text_dis"])
    f.rect(px + 28, py + 446, pw - 56, 1, c["slot_stroke"], name="divider")

    # text field
    y3 = py + 470
    label(f, c, px + 28, y3 + 12, "Text field")
    for i, (st, txt, cap) in enumerate([("normal", "World name", "Empty, with a hint"),
                                        ("focused", "Green Valley", "Focused, with a caret"),
                                        ("disabled", "Locked", "Disabled")]):
        tx, tw = bx0 + i * 240, 220
        op = 0.45 if st == "disabled" else 1
        if st == "focused":
            f.rect(tx - 4, y3 - 4, tw + 8, 52, name="field focus ring", cornerRadius=R_CTL + 4,
                   stroke=c["accent_ring"], strokeWeight=2)
        f.rect(tx, y3, tw, 44, c["slot"], name="text field " + st, cornerRadius=R_CTL,
               stroke=c["accent"] if st == "focused" else c["slot_stroke"], strokeWeight=1.5 if st == "focused" else 1,
               opacity=op, effects=[{"type": "innerShadow", "color": c["slot_inner"], "offset": [0, 2], "radius": 4}])
        f.text(tx + 14, y3 + 12, txt, 15, c["text2"] if st == "normal" else c["text"], "Regular",
               name="field text", lineHeight=20, opacity=op * (0.8 if st == "normal" else 1))
        if st == "focused":
            f.rect(tx + 14 + 94, y3 + 11, 2, 22, c["accent_ring"], name="caret")
        label(f, c, tx, y3 + 54, cap, 12)
    label(f, c, px + 28, py + ph - 44,
          "Sizes: button 44 high, corner 12  ·  slot 52, corner 10  ·  panel corner 20  ·  typeface Inter", 12)

    # buttons straight over the world, as in a pause menu
    mx = 960
    f.text(mx, 150, "Paused", 28, "#FFFFFF", "Bold", w=240, align="center", name="menu title",
           effects=[{"type": "dropShadow", "color": "#00000080", "offset": [0, 2], "radius": 8}])
    button(f, c, mx, 210, "Back to game", "primary", "normal", w=240, over_world=True)
    button(f, c, mx, 266, "Options", "secondary", "hover", w=240, over_world=True)
    button(f, c, mx, 322, "Save and quit", "secondary", "normal", w=240, over_world=True)
    return f


def hud(f, c, with_air=True):
    wd = 9 * (SLOT + SGAP) - SGAP
    hx = (W - wd) / 2
    hy = H - SLOT - 28
    half = (wd + 20 - 10) / 2
    my = hy - 10 - 10 - 28
    meter(f, c, hx - 10, my, half, "health", ic_health, c["health"], 7.5)
    meter(f, c, hx - 10 + half + 10, my, half, "hunger", ic_hunger, c["hunger"], 6)
    if with_air:
        meter(f, c, hx - 10 + half + 10, my - 36, half, "air", ic_air, c["air"], 4)
    hotbar(f, c, hx, hy)
    return hx, hy


def above_hud(ph):
    """Top edge of a panel ph high, centred in the room above the hotbar, its bars and the air bar's place."""
    air_top = H - SLOT - 28 - 10 - 10 - 28 - 36
    return (air_top - ph) / 2


def scr_hotbar(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    crosshair(f)
    hx, hy = hud(f, c)
    # enlarged detail
    glass(f, c, 40, 40, 372, 214)
    title(f, c, 64, 60, "Slot states")
    for i, (st, it, cnt, cap) in enumerate([("normal", None, None, "Empty"), ("normal", "stone", 37, "Filled"),
                                            ("hover", "apple", 5, "Hover"), ("selected", "planks", 64, "Selected"),
                                            ("output", "stick", 4, "Result")]):
        sx = 64 + i * 66
        slot(f, c, sx, 104, it, cnt, st)
        label(f, c, sx - 6, 164, cap, 12, w=64, align="center")
    label(f, c, 64, 196, "The air bar shows only while the air is not full.", 12)
    label(f, c, 64, 216, "Bars: ten segments, half steps.", 12)
    return f


def equip_hint(f, c, kind):
    col = c["text2"]

    def h(x, y):
        o = 0.45
        if kind == "head":
            f.path(x, y, "M6 22 L6 12 L16 6 L26 12 L26 22 L21 22 L21 15 L11 15 L11 22 Z", col, name="hint head", opacity=o)
        elif kind == "body":
            f.path(x, y, "M4 8 L11 5 L16 9 L21 5 L28 8 L25 15 L22 14 L22 27 L10 27 L10 14 L7 15 Z", col, name="hint body", opacity=o)
        elif kind == "legs":
            f.path(x, y, "M8 5 L24 5 L25 27 L18 27 L16 12 L14 27 L7 27 Z", col, name="hint legs", opacity=o)
        elif kind == "feet":
            f.path(x, y, "M5 10 L12 10 L12 20 L15 24 L15 27 L5 27 Z", col, name="hint feet", opacity=o)
            f.path(x, y, "M18 10 L25 10 L25 27 L15 27 L15 24 L18 20 Z", col, name="hint feet", opacity=o)
    return h


def character(f, c, x, y, w, h, centre=False):
    """A plain blocky figure made of rectangles, standing in a soft light."""
    f.rect(x, y, w, h, name="preview well", cornerRadius=R_CARD,
           fills=[{"type": "linearGradient", "stops": [c["slot"], c["card"]]}],
           stroke=c["slot_stroke"], strokeWeight=1,
           effects=[{"type": "innerShadow", "color": c["slot_inner"], "offset": [0, 2], "radius": 6}])
    cx = x + w / 2
    by = y + h - 22
    if centre:
        by = y + (h + 170) / 2 + 6
    f.ell(cx - 46, by - 8, 92, 18, "#00000033", name="figure shadow",
          effects=[{"type": "layerBlur", "radius": 6}])
    f.rect(cx - 18, by - 60, 17, 60, "#7A6648", name="figure leg")
    f.rect(cx + 1, by - 60, 17, 60, "#6B5A40", name="figure leg")
    f.rect(cx - 20, by - 124, 40, 64, "#0D8540", name="figure body")
    f.rect(cx - 20, by - 74, 40, 6, "#6B4428", name="figure belt")
    f.rect(cx - 38, by - 124, 17, 58, "#0A6A33", name="figure arm")
    f.rect(cx + 21, by - 124, 17, 58, "#0A6A33", name="figure arm")
    f.rect(cx - 38, by - 78, 17, 12, "#D9A679", name="figure hand")
    f.rect(cx + 21, by - 78, 17, 12, "#D9A679", name="figure hand")
    f.rect(cx - 20, by - 166, 40, 40, "#D9A679", name="figure head")
    f.rect(cx - 24, by - 170, 48, 12, "#0A6A33", name="figure cap")
    f.rect(cx - 20, by - 158, 6, 14, "#E0B64A", name="figure hair")
    f.rect(cx + 14, by - 158, 6, 14, "#E0B64A", name="figure hair")
    f.rect(cx - 12, by - 146, 6, 6, "#2B2F33", name="figure eye")
    f.rect(cx + 6, by - 146, 6, 6, "#2B2F33", name="figure eye")


GRID_W = 9 * (SLOT + SGAP) - SGAP  # 516: the inner width of a screen with slots, set by the backpack
ROW_H = 4 * (SLOT + SGAP) - SGAP  # 226: the top row, as high as the four equipment slots
PANEL_W, PANEL_H = GRID_W + 48, 60 + 24 + ROW_H + 20 + 192 + 24  # 564 by 546: inventory and workbench alike
PREVIEW_W, PART_GAP = 118, 10  # the character preview, and the gap between the parts of the top row


def slots_panel(f, c, px, py, name, card_label, card_name):
    """What the inventory and the workbench share: the panel, its title, and the top row with the
    character preview, the equipment column and an empty card. Returns the card's place and the
    top left corner of the backpack."""
    glass(f, c, px, py, PANEL_W, PANEL_H)
    title(f, c, px + 24, py + 20, name)
    top = py + 60
    lx = px + 24
    label(f, c, lx, top, "Character")
    ry = top + 24
    character(f, c, lx, ry, PREVIEW_W, ROW_H, centre=True)
    ex = lx + PREVIEW_W + PART_GAP
    for i, k in enumerate(["head", "body", "legs", "feet"]):
        slot(f, c, ex, ry + i * (SLOT + SGAP), hint=equip_hint(f, c, k))
    cx = ex + SLOT + PART_GAP
    cw = GRID_W - (cx - lx)  # 326
    label(f, c, cx, top, card_label)
    card(f, c, cx, ry, cw, ROW_H, name=card_name)
    return cx, ry, cw, lx, ry + ROW_H + 20


def inventory_panel(f, c, px, py, items=None, hover=None):
    """The inventory panel: the top row of the workbench with quick crafting in the card, the
    backpack below. Returns the top left corner of the backpack's first slot."""
    cx, ry, cw, bx, by = slots_panel(f, c, px, py, "Inventory", "Quick crafting", "quick crafting card")
    g2 = 2 * (SLOT + SGAP) - SGAP  # 110
    gx = cx + (cw - (g2 + 16 + 34 + 16 + 64)) / 2
    mid = ry + ROW_H / 2
    grid(f, c, gx, mid - g2 / 2, 2, 2, {(0, 0): ("log", 1)})
    arrow(f, c, gx + g2 + 16, mid - 14)
    slot(f, c, gx + g2 + 16 + 34 + 16, mid - 32, "planks", 4, "output", size=64)
    backpack(f, c, bx, by, hover=hover, items=items)
    return bx, by + 24


def scr_inventory(name, x, y, c, night, carry=False):
    f = F(name, x, y, "#000000")
    world(f, night)
    f.rect(0, 0, W, H, c["scrim"], name="scrim")
    px, py = (W - PANEL_W) / 2, above_hud(PANEL_H)
    hud(f, c, with_air=False)  # the hotbar of play stays; the screen has no hotbar row of its own
    # a held stack following the pointer, or a tooltip
    if carry:
        bag = {k: v for k, v in BAG.items() if k != (7, 2)}
        gx, gy = inventory_panel(f, c, px, py, items=bag)
        hx_, hy_ = gx + 5 * (SLOT + SGAP) - 3, gy + 2 * (SLOT + SGAP) - 3
        f.ell(hx_ - 18, hy_ + 8, 36, 14, "#00000040", name="carried stack shadow",
              effects=[{"type": "layerBlur", "radius": 5}])
        icon(f, "planks", hx_ - 16, hy_ - 16)
        f.rect(hx_ + 16 - 26 + 3, hy_ + 16 - 13, 26, 16, c["count_bg"], name="count plate", cornerRadius=8)
        f.text(hx_ + 16 - 26 + 3, hy_ + 16 - 13, "12", 12, c["count"], "Bold", w=26, align="center", name="count",
               lineHeight=16)
        f.path(hx_, hy_, "M0 0 L0 15 L4 11.5 L7 18 L9.5 17 L6.5 10.5 L11.5 10.5 Z", "#FFFFFF", name="pointer",
               stroke="#10201A", strokeWeight=1, strokeJoin="round")
    else:
        gx, gy = inventory_panel(f, c, px, py, hover=(2, 1))
        tooltip(f, c, gx + 2 * (SLOT + SGAP) + 40, gy + SLOT + SGAP + 12, "Stone")
    return f


def scr_crafting(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    f.rect(0, 0, W, H, c["scrim"], name="scrim")
    px, py = (W - PANEL_W) / 2, above_hud(PANEL_H)
    hud(f, c, with_air=False)  # the hotbar of play stays; the screen has no hotbar row of its own
    cx, ry, cw, bx, by = slots_panel(f, c, px, py, "Workbench", "Crafting", "crafting card")
    g3 = 3 * (SLOT + SGAP) - SGAP  # 168
    gx = cx + (cw - 306) / 2
    gy = ry + (ROW_H - g3) / 2
    pk = {(0, 0): ("planks", 1), (1, 0): ("planks", 1), (2, 0): ("planks", 1),
          (1, 1): ("stick", 1), (1, 2): ("stick", 1)}
    grid(f, c, gx, gy, 3, 3, pk)
    arrow(f, c, gx + g3 + 16, gy + g3 / 2 - 14)
    ox = gx + g3 + 16 + 34 + 16
    slot(f, c, ox, gy + g3 / 2 - 36, "pick", None, "output hover", size=72)
    label(f, c, ox - 14, gy + g3 / 2 - 62, "Result", 12, w=100, align="center")
    # below: backpack across the whole inner width
    backpack(f, c, bx, by)
    tooltip(f, c, ox + 50, gy + g3 / 2 - 36 + 22, "Wood pickaxe")
    return f


def scr_furnace(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    f.rect(0, 0, W, H, c["scrim"], name="scrim")
    px, py = (W - PANEL_W) / 2, above_hud(PANEL_H)
    hud(f, c, with_air=False)  # the hotbar of play stays; the screen has no hotbar row of its own
    cx, ry, cw, bx, by = slots_panel(f, c, px, py, "Furnace", "Smelting", "furnace card")
    mid = ry + ROW_H / 2
    # the arrow and the result slot stand where the workbench has them
    ax = cx + (cw - 306) / 2 + 168 + 16
    ox = ax + 34 + 16
    sx = ax - 16 - 84 - SLOT / 2  # the input and fuel column, centred where the workbench grid is
    slot(f, c, sx, mid - 32 - SLOT, "log")
    label(f, c, sx - 8 - 60, mid - 32 - SLOT + 18, "Input", 12, w=60, align="right")
    slot(f, c, sx, mid + 32, "planks", 12)
    label(f, c, sx - 8 - 60, mid + 32 + 18, "Fuel", 12, w=60, align="right")
    # the fire between them, lit while fuel burns
    f.path(sx + 12, mid - 14, "M14 0 L22 11 L25 19 L20 28 L8 28 L3 19 L6 10 L10 14 Z", c["hunger"], name="fire")
    f.path(sx + 12, mid - 14, "M14 12 L19 20 L17 28 L11 28 L9 20 Z", "#FFD36B", name="fire core")
    # progress: the arrow fills from the left
    arrow(f, c, ax, mid - 14)
    f.path(ax, mid - 14, "M0 9 L18 9 L18 0 L22 3.5 L22 24.5 L18 28 L18 19 L0 19 Z", c["accent_ring"],
           name="arrow progress")
    slot(f, c, ox, mid - 36, "coal", 3, "output", size=72)
    label(f, c, ox - 14, mid - 62, "Result", 12, w=100, align="center")
    backpack(f, c, bx, by)
    return f


SCREENS = [("buttons", scr_buttons), ("hotbar", scr_hotbar), ("inventory", scr_inventory),
           ("crafting", scr_crafting)]

frames = {}
add("page.setBackground", {"color": "#1B211E"})
next_id[0] -= 1  # no layer is created by the page background
add_text_y = 40
for col, scheme in enumerate(["light", "dark"]):
    for row, (nm, fn) in enumerate(SCREENS):
        x = 80 + col * (W + GAP)
        y = 200 + row * (H + GAP)
        full = f"{nm}-{scheme}"
        fr = fn(full, x, y, SCHEMES[scheme], scheme == "dark")
        frames[full] = fr.id

# board labels, straight on the page
def page_text(x, y, s, size, fill, style="Semi Bold"):
    return add("text.create", dict(text=s, x=x, y=y, select=False,
                                   props=dict(fontSize=size, fontFamily=FONT, fontStyle=style, fill=fill)))

page_text(80, 60, "Wanderlands interface mockups: frosted glass", 44, "#F2F7F4", "Bold")
page_text(80, 124, "Left column: light scheme over a day scene.  Right column: dark scheme over a night scene.  Accent: saturated dark green.",
          20, "#A9B8B0", "Regular")
for col, scheme in enumerate(["light", "dark"]):
    for row, (nm, _) in enumerate(SCREENS):
        page_text(80 + col * (W + GAP), 200 + row * (H + GAP) - 34, f"{nm}-{scheme}", 20, "#A9B8B0", "Medium")
# swatches
sw_y = 200 + 4 * (H + GAP) - 40
for col, scheme in enumerate(["light", "dark"]):
    c = SCHEMES[scheme]
    x0 = 80 + col * (W + GAP)
    for i, (k, nm) in enumerate([("accent", "accent"), ("accent_hover", "hover"), ("accent_press", "pressed"),
                                 ("accent_ring", "ring"), ("text", "text"), ("text2", "text 2"),
                                 ("health", "health"), ("hunger", "hunger"), ("air", "air")]):
        add("shape.rectangle", dict(x=x0 + i * 140, y=sw_y, width=120, height=64, name=f"swatch {scheme} {nm}",
                                    select=False, props=dict(fill=c[k], cornerRadius=12, stroke="#FFFFFF33",
                                                             strokeWeight=1)))
        page_text(x0 + i * 140, sw_y + 72, f"{nm}  {c[k]}", 14, "#A9B8B0", "Medium")

exec(open("more_screens.py").read())

json.dump(cmds, open("mockups.json", "w"))
json.dump(dict(frames=frames, count=len(cmds)), open("frames.json", "w"), indent=1)
print(len(cmds), "commands;", frames)
