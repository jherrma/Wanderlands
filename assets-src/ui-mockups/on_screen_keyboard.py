#!/usr/bin/env python3
"""Mockups of the on-screen keyboard for typing with a controller.

Reuses the helpers of build_mockups.py, item_list.py (its scaled drawing) and more_screens.py,
and writes on_screen_keyboard.json, a command script for `figcraft-cli run`.
"""
import json

exec(open("item_list.py").read().split("\nBAR_W")[0])       # helpers, and `add` at an interface scale
exec(open("more_screens.py").read().split("\nTABS = [")[0])  # panels, fields, switches, the world list

KEY_W, KEY_H, KEY_GAP = 68, 40, 8   # a key; the ring of the highlighted key fits in the gap
PAD = 16                            # keyboard padding
EDGE = 10                           # free below the keyboard, and above a panel that moved up
ROOM = 12                           # free between a panel that moved up and the keyboard
WIDE = 1.5 * KEY_W + KEY_GAP / 2    # 106: the four keys at the ends of the two lower rows
KB_W = 2 * PAD + 10 * (KEY_W + KEY_GAP) - KEY_GAP   # 784
KB_H = 2 * PAD + 4 * (KEY_H + KEY_GAP) - KEY_GAP    # 216

# the first three rows; the fourth is the same on every page but for its first key
PAGES = {
    "lower": (["qwertyuiop", "asdfghjkl", "zxcvbnm"], "ABC", "123"),
    "upper": (["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"], "abc", "123"),
    "digits": (["1234567890", "-_'\"()&+!?", ":;/@#%*"], "ABC", "abc"),
}
CARET = {"Mossy Ridg": 83, "Green ": 47, "Green Valley ": 94, "Mossy Ridge": 91}  # widths of Inter at 15


def key(f, c, x, y, w, lab, hot=False):
    """A key: a glass button; the highlighted one is the selected button, green inside its focus ring."""
    if hot:
        f.rect(x - 4, y - 4, w + 8, KEY_H + 8, name="focus ring", cornerRadius=R_CTL + 4,
               stroke=c["accent_ring"], strokeWeight=2)
        fill, edge = c["accent"], ["#FFFFFF66", "#FFFFFF00"]
        eff = [{"type": "dropShadow", "color": c["accent"] + "66", "offset": [0, 4], "radius": 12}]
    else:
        fill, edge, eff = c["ctl"], [c["ctl_stroke"], c["panel_stroke"][1]], []
    f.rect(x, y, w, KEY_H, name="key " + lab, cornerRadius=R_CTL, fills=[fill],
           strokes=[{"type": "linearGradient", "stops": edge}], strokeWeight=1, effects=eff)
    size = 17 if len(lab) == 1 else 15
    f.text(x, y + (KEY_H - 22) / 2, lab, size, c["on_accent"] if hot else c["text"],
           "Medium" if len(lab) == 1 else "Semi Bold", w=w, align="center", name="key label", lineHeight=22)


def keyboard(f, c, page, hot, top):
    x0, y0 = (W - KB_W) / 2 + PAD, top + PAD
    glass(f, c, x0 - PAD, top, KB_W, KB_H, name="on-screen keyboard")
    rows, case_key, page_key = PAGES[page]
    step, right = KEY_W + KEY_GAP, x0 + KB_W - 2 * PAD - WIDE
    keys = []
    for r, chars in enumerate(rows):
        indent = (10 - len(chars)) / 2 * step       # shorter rows stand centred
        keys += [(x0 + indent + i * step, r, KEY_W, ch) for i, ch in enumerate(chars)]
    keys += [(x0, 2, WIDE, case_key), (right, 2, WIDE, "Delete"), (x0, 3, WIDE, page_key),
             (x0 + WIDE + KEY_GAP, 3, KEY_W, ","),
             (x0 + WIDE + KEY_GAP + step, 3, 5 * step - KEY_GAP, "Space"),
             (x0 + WIDE + KEY_GAP + 6 * step, 3, KEY_W, "."), (right, 3, WIDE, "Done")]
    for x, r, w, lab in sorted(keys, key=lambda k: k[3] == hot):   # the highlighted key lies on top
        key(f, c, x, y0 + r * (KEY_H + KEY_GAP), w, lab, lab == hot)


def typing_field(f, c, x, y, w, txt, ring=False):
    """The field being typed in: green edge and caret; the focus ring has gone to the highlighted key."""
    if ring:
        f.rect(x - 4, y - 4, w + 8, 52, name="field focus ring", cornerRadius=R_CTL + 4,
               stroke=c["accent_ring"], strokeWeight=2)
    f.rect(x, y, w, 44, c["slot"], name="text field typed in", cornerRadius=R_CTL, stroke=c["accent_ring"],
           strokeWeight=1.5,
           effects=[{"type": "innerShadow", "color": c["slot_inner"], "offset": [0, 2], "radius": 4}])
    f.text(x + 14, y + 12, txt, 15, c["text"], "Regular", name="field text", lineHeight=20)
    f.rect(x + 14 + CARET[txt] + 2, y + 11, 2, 22, c["accent_ring"], name="caret")


def new_world(f, c, py, txt, ring=False):
    """The new world panel of more_screens.py, its top edge at `py`."""
    pw, ph = PANEL_W, NEW_WORLD_H
    px = (W - pw) / 2
    glass(f, c, px, py, pw, ph)
    title(f, c, px + 24, py + 20, "New world")
    lx, lw, y0 = px + 24, pw - 48, py + TOP
    label(f, c, lx, y0, "Name")
    typing_field(f, c, lx, y0 + 22, lw, txt, ring)
    label(f, c, lx, y0 + 84, "Seed")
    field(f, c, lx, y0 + 106, lw, "Empty for a random seed", hint=True)
    label(f, c, lx, y0 + 168, "Game mode")
    seg(f, c, lx, y0 + 190, lw, ["Survival", "Creative"], 0, h=44)
    label(f, c, lx, y0 + 252, "Difficulty")
    seg(f, c, lx, y0 + 274, lw, ["Peaceful", "Easy", "Medium", "Hard"], 2, h=44)
    by = py + ph - 24 - 44
    button(f, c, lx, by, "Back", w=140)
    button(f, c, px + pw - 24 - 180, by, "Start", w=180)


def rename_dialog(f, c, dy, txt):
    dw, dh = 420, RENAME_H
    dx = (W - dw) / 2
    glass(f, c, dx, dy, dw, dh)
    title(f, c, dx + 24, dy + 20, "Rename world")
    label(f, c, dx + 24, dy + TOP, "Name")
    typing_field(f, c, dx + 24, dy + TOP + 22, dw - 48, txt)
    button(f, c, dx + 24, dy + dh - 24 - 44, "Cancel", w=180)
    button(f, c, dx + dw - 24 - 180, dy + dh - 24 - 44, "Save", w=180)


NEW_WORLD_H, RENAME_H = 472, 60 + 22 + 44 + 24 + 44 + 24    # 472, 218


def moved_up(ph):
    """The top edge of a panel `ph` high: centred, or higher so that it clears the keyboard, but in the window."""
    return max(EDGE, min((H - ph) / 2, H - EDGE - KB_H - ROOM - ph))


def scr(name, x, y, scheme, case, page, hot, txt, win=(1280, 720)):
    global W, H
    c = SCHEMES[scheme]
    W, H = win
    f = F(name, x, y, "#000000", W, H)
    world(f, scheme == "dark")
    f.rect(0, 0, W, H, name="backdrop veil", fills=[c["veil"]], effects=[{"type": "backgroundBlur", "radius": 12}])
    if case == "new world":
        new_world(f, c, moved_up(NEW_WORLD_H), txt)
    else:
        world_list(f, c)
        f.rect(0, 0, W, H, c["dim"], name="dim")
        rename_dialog(f, c, moved_up(RENAME_H), txt)
    keyboard(f, c, page, hot, H - EDGE - KB_H)
    W, H = 1280, 720
    return f


STEPS = [0, 30, 60, 120]            # milliseconds of the show animation
SHOWN = 120
THUMB = 0.5


def scr_motion(name, x, y, scheme):
    """Four moments of the keyboard sliding up, the new world panel moving with it."""
    c = SCHEMES[scheme]
    tw, th, gap = W * THUMB, H * THUMB, 24
    f = F(name, x, y, "#1B211E", len(STEPS) * (tw + gap) + gap, th + 2 * gap + 34)
    for i, ms in enumerate(STEPS):
        p = 1 - (1 - ms / SHOWN) ** 3               # fast at the start, settling at the end
        tx = gap + i * (tw + gap)
        f.text(tx, gap, f"{ms} ms", 18, "#F2F7F4", "Semi Bold", name="time", lineHeight=22)
        s = Sub(f, f"{ms} ms", tx, gap + 34, tw, th)
        SCALE[0] = THUMB
        world(s, scheme == "dark")
        s.rect(0, 0, W, H, name="backdrop veil", fills=[c["veil"]],
               effects=[{"type": "backgroundBlur", "radius": 12}])
        start, end = (H - NEW_WORLD_H) / 2, moved_up(NEW_WORLD_H)
        new_world(s, c, start + (end - start) * p, "Mossy Ridge", ring=ms == 0)
        if ms:
            keyboard(s, c, "lower", "g", H - (EDGE + KB_H) * p)
        SCALE[0] = 1.0
    return f


_base_add("page.setBackground", {"color": "#1B211E"})
next_id[0] -= 1                     # no layer is created by the page background
frames = {}
SHOTS = [("lower-new-world", "new world", "lower", "e", "Mossy Ridg"),
         ("upper-rename", "rename", "upper", "V", "Green "),
         ("digits-rename", "rename", "digits", "2", "Green Valley ")]
for col, scheme in enumerate(["light", "dark"]):
    for row, (nm, *rest) in enumerate(SHOTS):
        full = f"osk-{nm}-{scheme}"
        frames[full] = scr(full, 80 + col * 1400, 80 + row * 840, scheme, *rest).id
frames["osk-lower-new-world-light-854x600"] = scr("osk-lower-new-world-light-854x600", 80, 2600, "light",
                                                  *SHOTS[0][1:], win=(854, 600)).id
frames["osk-show-animation-light"] = scr_motion("osk-show-animation-light", 80, 3320, "light").id
json.dump(cmds, open("on_screen_keyboard.json", "w"))
json.dump(dict(frames=frames, keyboard=[KB_W, KB_H], count=len(cmds)),
          open("on_screen_keyboard_frames.json", "w"), indent=1)
print(len(cmds), "commands;", frames, KB_W, KB_H)
