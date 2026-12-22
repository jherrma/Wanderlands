#!/usr/bin/env python3
"""Mockups of the screen where the player changes the keys, mouse buttons and controller buttons.

Reuses the helpers of build_mockups.py, item_list.py (its scaled drawing) and more_screens.py,
and writes key_bindings.json, a command script for `figcraft-cli run`.
"""
import json

exec(open("item_list.py").read().split("\nBAR_W")[0])                 # helpers, and `add` at an interface scale
exec(open("more_screens.py").read().split("\ndef mk_settings(")[0])   # submenus, sliders, settings rows

PW, PH = 800, 600                   # the settings panel
ROW, GROUP = 52, 40                 # an action's row; the line with a group's name
BOX_W, BOX_H, BOX_GAP = 190, 36, 12  # a binding; the ring of the selected one fits in the gap
HEAD = 24                           # the line with the names of the two columns
LIST_W = PW - 48 - BAR              # 738
LIST_H = 512 - TOP - HEAD           # ends where the settings page ends
KEY_X = LIST_W - 2 * BOX_W - BOX_GAP - 4   # the ring of a box in the right column stays inside the list
PAD_X = KEY_X + BOX_W + BOX_GAP


# ---------------------------------------------------------------- pictures, 18 across, named by place
def ic_key(f, x, y, col):
    f.rect(x + 1, y + 2, 16, 14, name="key icon", cornerRadius=4, stroke=col, strokeWeight=1.5)
    f.rect(x + 5, y + 11, 8, 1.5, col, name="key icon line")


def ic_mouse(part):
    def draw(f, x, y, col):
        f.rect(x + 3, y + 0.5, 12, 17, name="mouse icon", cornerRadius=6, stroke=col, strokeWeight=1.5)
        if part == "wheel":
            f.rect(x + 7.5, y + 3.5, 3, 6, col, name="mouse icon wheel", cornerRadius=1.5)
        elif part == "move":
            f.rect(x + 8.25, y + 4, 1.5, 4, col, name="mouse icon line")
        else:
            left = part == "left"
            f.path(x, y, "M8.5 1 L8.5 8 L3.5 8 L3.5 6 C3.5 3 6 1 8.5 1 Z" if left
                   else "M9.5 1 L9.5 8 L14.5 8 L14.5 6 C14.5 3 12 1 9.5 1 Z", col, name="mouse icon button")
    return draw


def ic_face(place):
    def draw(f, x, y, col):
        for nm, dx, dy in [("top", 6, 0), ("left", 0, 6), ("right", 12, 6), ("bottom", 6, 12)]:
            if nm == place:
                f.ell(x + dx - 0.5, y + dy - 0.5, 7, 7, col, name="face button")
            else:
                f.ell(x + dx + 0.5, y + dy + 0.5, 5, 5, name="face button", stroke=col, strokeWeight=1.2, opacity=0.6)
    return draw


def ic_dpad(place):
    def draw(f, x, y, col):
        f.path(x, y, "M6 1 L12 1 L12 6 L17 6 L17 12 L12 12 L12 17 L6 17 L6 12 L1 12 L1 6 L6 6 Z", name="d-pad",
               stroke=col, strokeWeight=1.2, strokeJoin="round", opacity=0.7)
        dx, dy, w, h = {"up": (6, 1, 6, 6), "down": (6, 11, 6, 6), "left": (1, 6, 6, 6), "right": (11, 6, 6, 6)}[place]
        f.rect(x + dx, y + dy, w, h, col, name="d-pad arm", cornerRadius=1)
    return draw


def ic_stick(pressed):
    def draw(f, x, y, col):
        f.ell(x + 1, y + 1, 16, 16, name="stick rim", stroke=col, strokeWeight=1.5)
        if pressed:
            f.path(x, y, "M7.75 4 L10.25 4 L10.25 8.5 L13 8.5 L9 13.5 L5 8.5 L7.75 8.5 Z", col, name="stick pressed in")
        else:
            f.ell(x + 5, y + 5, 8, 8, col, name="stick")
    return draw


def ic_shoulder(side, trigger):
    """Both shoulders of a controller seen from the front; the one meant is filled."""
    def draw(f, x, y, col):
        for nm, dx in [("left", 0), ("right", 10)]:
            outer = [7, 2, 2, 2] if nm == "left" else [2, 7, 2, 2]
            top, h = (1, 16) if trigger else (6, 7)
            on = nm == side
            f.rect(x + dx, y + top, 8, h, col if on else None, name="shoulder button",
                   cornerRadius=outer if trigger else [5, 2, 2, 2] if nm == "left" else [2, 5, 2, 2],
                   **({} if on else dict(stroke=col, strokeWeight=1.2, opacity=0.6)))
    return draw


def ic_middle(side):
    """The two small buttons in the middle of a controller; the one meant is filled."""
    def draw(f, x, y, col):
        f.rect(x, y + 3, 18, 12, name="controller", cornerRadius=6, stroke=col, strokeWeight=1.2, opacity=0.6)
        for nm, dx in [("left", 4), ("right", 10)]:
            if nm == side:
                f.ell(x + dx - 0.5, y + 6.5, 5, 5, col, name="middle button")
            else:
                f.ell(x + dx + 0.5, y + 7.5, 3, 3, name="middle button", stroke=col, strokeWeight=1, opacity=0.6)
    return draw


def ic_lock(f, x, y, col):
    f.rect(x + 3, y + 0.5, 6, 8, name="lock bow", cornerRadius=3, stroke=col, strokeWeight=1.3)
    f.rect(x + 1, y + 5, 10, 7, col, name="lock", cornerRadius=2)


# ---------------------------------------------------------------- bindings
K = lambda s: (ic_key, s)
LMB, RMB = (ic_mouse("left"), "Left mouse button"), (ic_mouse("right"), "Right mouse button")
FACE = {p: (ic_face(p), p.capitalize() + " face button") for p in ("top", "left", "right", "bottom")}
DPAD = {p: (ic_dpad(p), "D-pad " + p) for p in ("up", "down", "left", "right")}
TRIG = {p: (ic_shoulder(p, True), p.capitalize() + " trigger") for p in ("left", "right")}
BUMP = {p: (ic_shoulder(p, False), p.capitalize() + " bumper") for p in ("left", "right")}
STICK = {p: (ic_stick(False), p.capitalize() + " stick") for p in ("left", "right")}
PRESS = {p: (ic_stick(True), "Press " + p + " stick in") for p in ("left", "right")}
MENU_B, VIEW_B = (ic_middle("right"), "Menu button"), (ic_middle("left"), "View button")
fixed = lambda b: (*b, "fixed")     # shown without a box: it cannot be changed

GROUPS = [
    ("Moving", [
        ("Move forwards", K("W"), fixed(STICK["left"])),
        ("Move left", K("A"), fixed(STICK["left"])),
        ("Move backwards", K("S"), fixed(STICK["left"])),
        ("Move right", K("D"), fixed(STICK["left"])),
        ("Look around", fixed((ic_mouse("move"), "Mouse")), fixed(STICK["right"])),
        ("Jump; while flying, rise", K("Space"), FACE["bottom"]),
        ("Duck; while flying, sink", K("Control"), FACE["right"]),
        ("Run", fixed(K("W twice")), PRESS["left"]),
        ("Keep from walking off an edge", K("Shift"), DPAD["left"]),
        ("Start or stop flying", fixed(K("Space twice")), fixed((ic_face("bottom"), "Bottom face twice"))),
    ]),
    ("Blocks and items", [
        ("Break a block; hit a creature", LMB, TRIG["right"]),
        ("Place a block; use", RMB, TRIG["left"]),
        ("Drop one item", K("Q"), DPAD["down"]),
        ("Drop the whole stack", fixed(K("Control and Q")), None),
    ]),
    ("Hotbar", [
        ("Previous slot", (ic_mouse("wheel"), "Wheel up"), BUMP["left"]),
        ("Next slot", (ic_mouse("wheel"), "Wheel down"), BUMP["right"]),
    ] + [(f"Slot {i}", K(str(i)), None) for i in range(1, 10)]),
    ("Screens", [
        ("Open or close the inventory", K("E"), FACE["top"]),
        ("Open the pause menu", K("Escape"), MENU_B),
        ("Open the message area", K("Enter"), VIEW_B),
        ("Show or hide the debug overlay", K("F3"), None),
    ]),
    ("In menus", [
        ("Confirm", fixed(K("Enter")), FACE["bottom"]),
        ("Go back", fixed(K("Escape")), FACE["right"]),
        ("Show or hide the on-screen keyboard", None, FACE["left"]),
    ]),
    ("On screens with slots", [
        ("Take or put a stack", fixed(LMB), FACE["bottom"]),
        ("Take half a stack or put one item", fixed(RMB), FACE["left"]),
        ("Take or craft as many as possible", fixed(K("Shift and click")), PRESS["right"]),
        ("Move between backpack and hotbar", None, FACE["top"]),
        ("Drop the taken stack", fixed((ic_mouse("right"), "Click outside")), VIEW_B),
    ]),
]
FULL_H = sum(GROUP + ROW * len(rows) for _, rows in GROUPS)


def binding(s, c, x, y, b, state="normal"):
    """One binding. state: normal | selected | waiting key | waiting button | twice | selected twice"""
    if b is None:                   # the action has none on this side
        s.rect(x + 13, y + BOX_H / 2 - 1, 10, 2, c["text2"], name="no binding", cornerRadius=1, opacity=0.7)
        return
    ic, lab = b[:2]
    if len(b) == 3:
        ic(s, x + 12, y + 9, c["text2"])
        s.text(x + 40, y + 9, lab, 13, c["text2"], "Medium", name="fixed binding", lineHeight=18)
        ic_lock(s, x + BOX_W - 20, y + 11.5, c["text2"])
        return
    if state != "normal" and state != "twice":
        s.rect(x - 4, y - 4, BOX_W + 8, BOX_H + 8, name="focus ring", cornerRadius=R_CTL + 4,
               stroke=c["accent_ring"], strokeWeight=2)
    if state.startswith("waiting"):
        s.rect(x, y, BOX_W, BOX_H, c["slot"], name="binding waiting", cornerRadius=R_CTL, stroke=c["accent_ring"],
               strokeWeight=1.5,
               effects=[{"type": "innerShadow", "color": c["slot_inner"], "offset": [0, 2], "radius": 4}])
        s.text(x + 14, y + 8, "Press a " + state[8:], 13, c["text"], "Semi Bold", name="waiting", lineHeight=18)
        s.text(x + BOX_W - 44, y + 8, "4 s", 13, c["text2"], "Medium", w=30, align="right", name="time left", lineHeight=18)
        s.rect(x + 14, y + 29, BOX_W - 28, 2, c["track"], name="time track", cornerRadius=1)
        s.rect(x + 14, y + 29, (BOX_W - 28) * 0.8, 2, c["accent_ring"], name="time left", cornerRadius=1)
        return
    if state.startswith("selected"):
        fill, edge, col = c["accent"], ["#FFFFFF66", "#FFFFFF00"], c["on_accent"]
        eff = [{"type": "dropShadow", "color": c["accent"] + "66", "offset": [0, 4], "radius": 12}]
    else:
        fill, edge, col, eff = c["ctl"], [c["ctl_stroke"], c["panel_stroke"][1]], c["text"], []
    s.rect(x, y, BOX_W, BOX_H, name="binding " + state, cornerRadius=R_CTL, fills=[fill], effects=eff,
           strokes=[{"type": "linearGradient", "stops": edge}], strokeWeight=1)
    if state == "twice":
        s.rect(x, y, BOX_W, BOX_H, c["warn"] + "26", name="binding used twice", cornerRadius=R_CTL, stroke=c["warn"],
               strokeWeight=1.5)
    if state.endswith("twice"):
        ic_warn(s, x + BOX_W - 28, y + 9.5, c["warn"] if state == "twice" else "#F0B866")
    ic(s, x + 12, y + 9, col)
    s.text(x + 40, y + 9, lab, 13, col, "Semi Bold", name="binding label", lineHeight=18)


def action_list(s, c, scroll, states, changed, hints):
    """The list, `scroll` below its top. The keys of `states` are (action, column 0 or 1)."""
    y = -scroll
    for g, rows in GROUPS:
        s.text(0, y + 14, g, 13, c["accent_text"], "Semi Bold", name="group", lineHeight=18)
        s.rect(0, y + GROUP - 1, LIST_W, 1, c["slot_stroke"], name="divider")
        y += GROUP
        for nm, *pair in rows:
            hint = hints.get(nm)
            s.text(0, y + (7 if hint else 16), nm, 15, c["text"], "Medium", name="action", lineHeight=20)
            if hint:
                s.text(0, y + 28, hint, 12, c["warn_text"], "Medium", name="also used by", lineHeight=16)
            for col, x in enumerate((KEY_X, PAD_X)):
                binding(s, c, x, y + (ROW - BOX_H) / 2, changed.get((nm, col), pair[col]),
                        states.get((nm, col), "normal"))
            s.rect(0, y + ROW - 1, LIST_W, 1, c["slot_stroke"], name="divider")
            y += ROW


def bindings(f, c, scroll=0, states={}, changed={}, hints={}, note=None, ph=PH):
    px, py = panel(f, c, PW, ph, "Keys and buttons")
    lx, ly = px + 24, py + TOP + HEAD
    lh = LIST_H + ph - PH
    label(f, c, lx + KEY_X, py + TOP - 2, "Keyboard and mouse", lineHeight=18)
    label(f, c, lx + PAD_X, py + TOP - 2, "Controller", lineHeight=18)
    f.rect(lx, ly - 1, LIST_W, 1, c["slot_stroke"], name="divider")
    action_list(Sub(f, "actions", lx, ly, LIST_W, lh), c, scroll, states, changed, hints)
    if lh < FULL_H:
        scrollbar(f, c, px + PW - 24 - 6, ly, lh, scroll / FULL_H * lh, lh / FULL_H * lh)
    by = py + ph - 24 - 44
    button(f, c, px + 24, by, "Back", w=140)
    button(f, c, px + PW - 24 - 180, by, "Reset to defaults", w=180)
    if note:
        ic_warn(f, px + 188, by + 14, c["warn"])
        f.text(px + 212, by + 13, note, 13, c["text"], "Medium", name="note", lineHeight=18)


def settings_input(f, c):
    """The Input section with the row that leads to the screen."""
    px, py = panel(f, c, PW, PH, "Settings")
    seg(f, c, px + 24, py + TOP, 440, TABS, 0, h=40)
    aw = PW - 48
    s = Sub(f, "settings page", px + 24, py + 120, aw, 392)
    for i, (lab, sub, val, txt) in enumerate([
            ("Mouse sensitivity", "How far the view turns for one movement of the mouse.", 0.5, "100 %"),
            ("Controller turn speed", "How fast the right stick turns the view when pushed all the way.", 0.4, "180°/s")]):
        set_row(s, c, i * 66, aw, lab, sub)
        slider(s, c, aw - 60 - 240, i * 66 + 23, 240, val)
        s.text(aw - 52, i * 66 + 24, txt, 13, c["text"], "Semi Bold", w=52, align="right", lineHeight=18)
    set_row(s, c, 132, aw, "Keys and buttons", "What every key, mouse button and controller button does.")
    # the selected button: green inside its focus ring
    button(s, c, aw - 4 - 140, 132 + 11, "Change", "primary", "focused", w=140)
    button(f, c, px + 24, py + PH - 24 - 44, "Back", w=140)


def reset_dialog(f, c):
    f.rect(0, 0, W, H, c["dim"], name="dim")
    dw, dh = 420, 196
    dx, dy = (W - dw) / 2, (H - dh) / 2
    glass(f, c, dx, dy, dw, dh)
    title(f, c, dx + 24, dy + 20, "Reset keys and buttons?")
    label(f, c, dx + 24, dy + 58, "Every key, mouse button and controller button goes back to the one it started with.",
          13, w=dw - 48, lineHeight=18)
    button(f, c, dx + 24, dy + dh - 24 - 44, "Keep mine", "primary", "focused", w=180)
    button(f, c, dx + dw - 24 - 180, dy + dh - 24 - 44, "Reset", w=180)


def top_of(name):
    """How far down the list the row of an action stands."""
    y = 0
    for _, rows in GROUPS:
        y += GROUP
        for nm, *_ in rows:
            if nm == name:
                return y
            y += ROW
    raise KeyError(name)


EDGE_ROW, DROP_ROW = "Keep from walking off an edge", "Drop one item"
MID = top_of("Duck; while flying, sink")
SHOTS = {
    "settings-input": lambda f, c: settings_input(f, c),
    "bindings": lambda f, c: bindings(f, c, states={("Jump; while flying, rise", 0): "selected"}),
    "waiting-key": lambda f, c: bindings(f, c, MID, {(DROP_ROW, 0): "waiting key"}),
    "waiting-button": lambda f, c: bindings(f, c, MID, {(DROP_ROW, 1): "waiting button"}),
    "used-twice": lambda f, c: bindings(
        f, c, MID, {(DROP_ROW, 1): "selected twice", (EDGE_ROW, 1): "twice"}, {(DROP_ROW, 1): DPAD["left"]},
        {DROP_ROW: "D-pad left also: " + EDGE_ROW.lower(), EDGE_ROW: "D-pad left also: " + DROP_ROW.lower()},
        "D-pad left is used for two actions."),
    "reset": lambda f, c: (bindings(f, c), reset_dialog(f, c)),
}


def scr(name, x, y, scheme, draw, win=(1280, 720)):
    global W, H
    W, H = win
    f = F(name, x, y, "#000000", W, H)
    world(f, scheme == "dark")
    f.rect(0, 0, W, H, name="backdrop veil", fills=[SCHEMES[scheme]["veil"]],
           effects=[{"type": "backgroundBlur", "radius": 32}])
    # as in the game: a panel that does not fit with 16 free at each edge is drawn smaller
    SCALE[0] = k = min(1, W / (PW + 2 * MARGIN), H / (PH + 2 * MARGIN))
    W, H = W / k, H / k
    draw(f, SCHEMES[scheme])
    SCALE[0] = 1.0
    W, H = 1280, 720
    return f.id


add("page.setBackground", {"color": "#1B211E"})
next_id[0] -= 1                     # no layer is created by the page background
frames = {}
for col, scheme in enumerate(["light", "dark"]):
    for row, (nm, draw) in enumerate(SHOTS.items()):
        full = f"keys-{nm}-{scheme}"
        frames[full] = scr(full, 80 + col * 1400, 80 + row * 840, scheme, draw)
frames["keys-used-twice-light-854x600"] = scr("keys-used-twice-light-854x600", 80, 5120, "light",
                                              SHOTS["used-twice"], (854, 600))
tall = PH - LIST_H + FULL_H         # not a screen of the game: the whole list at once, to check every row
frames["keys-whole-list-light"] = scr("keys-whole-list-light", 2880, 80, "light",
                                      lambda f, c: bindings(f, c, ph=tall), (880, tall + 80))
json.dump(cmds, open("key_bindings.json", "w"))
json.dump(dict(frames=frames, count=len(cmds)), open("key_bindings_frames.json", "w"), indent=1)
print(len(cmds), "commands;", frames)
