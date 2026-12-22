# Second part of the generator: the screens beyond the first eight.
# Executed inside build_mockups.py (shares its helpers and counters).
import math

SCHEMES["light"].update(veil="#FFFFFF33", dim="#0B2A1A4D", warn="#C77A1A", warn_text="#8A4F0A", accent_text="#0B7A3B")
SCHEMES["dark"].update(veil="#00000059", dim="#00000080", warn="#E59A3A", warn_text="#F0B866", accent_text="#3DDC84")


TOP = 60                            # from a panel's top edge to its first row, on every titled panel
BAR = 6 + 8                         # a scrollbar and its distance from what it scrolls


class Sub(F):
    """A clipping frame inside a frame; children use its own coordinates."""

    def __init__(self, parent, name, x, y, w, h):
        self.id = add("frame.create", dict(x=x, y=y, width=w, height=h, parent=parent.id, name=name,
                                           select=False, props=dict(fill="none", clip=True)))


def submenu(name, x, y, c, night):
    """A submenu page: the scene, softened all over, so only colour remains of it."""
    f = F(name, x, y, "#000000")
    world(f, night)
    f.rect(0, 0, W, H, name="backdrop veil", fills=[c["veil"]], effects=[{"type": "backgroundBlur", "radius": 12}])
    return f


def panel(f, c, pw, ph, ttl, hint=None):
    px, py = (W - pw) / 2, (H - ph) / 2
    glass(f, c, px, py, pw, ph)
    title(f, c, px + 24, py + 20, ttl)
    if hint:
        label(f, c, px + pw - 24 - 200, py + 25, hint, 12, w=200, align="right")
    return px, py


def seg(f, c, x, y, w, options, selected, h=36, hover=None, focus=False, dim=False):
    op = 0.45 if dim else 1
    if focus:
        f.rect(x - 4, y - 4, w + 8, h + 8, name="focus ring", cornerRadius=R_SLOT + 4,
               stroke=c["accent_ring"], strokeWeight=2)
    f.rect(x, y, w, h, c["slot"], name="switch track", cornerRadius=R_SLOT, stroke=c["slot_stroke"], strokeWeight=1,
           opacity=op, effects=[{"type": "innerShadow", "color": c["slot_inner"], "offset": [0, 2], "radius": 4}])
    sw = (w - 6) / len(options)
    for i, o in enumerate(options):
        sx = x + 3 + i * sw
        if i == selected:
            f.rect(sx, y + 3, sw, h - 6, c["accent"], name="switch thumb", cornerRadius=R_SLOT - 2, opacity=op,
                   strokes=[{"type": "linearGradient", "stops": ["#FFFFFF66", "#FFFFFF00"]}], strokeWeight=1,
                   effects=[{"type": "dropShadow", "color": c["accent"] + "66", "offset": [0, 2], "radius": 6}])
        elif i == hover:
            f.rect(sx, y + 3, sw, h - 6, c["ctl_hover"], name="switch hover", cornerRadius=R_SLOT - 2)
        f.text(sx, y + (h - 18) / 2, o, 13, c["on_accent"] if i == selected else c["text"], "Semi Bold",
               w=sw, align="center", name="switch label", lineHeight=18, opacity=op)


def slider(f, c, x, y, w, val, focus=False, stops=0):
    """Track with the knob centre on line y + 10."""
    f.rect(x, y + 7, w, 6, c["track"], name="slider track", cornerRadius=3)
    f.rect(x, y + 7, w * val, 6, c["accent"], name="slider fill", cornerRadius=3)
    for i in range(stops):
        tx = x + w * i / (stops - 1)
        f.rect(tx - 1, y + 16, 2, 5, c["text2"], name="slider stop", opacity=0.6)
    kx = x + w * val - 10
    if focus:
        f.ell(kx - 5, y - 5, 30, 30, name="slider focus ring", stroke=c["accent_ring"], strokeWeight=2)
    f.ell(kx, y, 20, 20, "#FFFFFF", name="slider knob", stroke=c["accent"], strokeWeight=2,
          effects=[{"type": "dropShadow", "color": "#00000040", "offset": [0, 2], "radius": 6}])


def toggle(f, c, x, y, on):
    f.rect(x, y, 48, 26, c["accent"] if on else c["track"], name="toggle track", cornerRadius=13,
           stroke=c["ctl_stroke"], strokeWeight=1)
    f.ell(x + (25 if on else 3), y + 3, 20, 20, "#FFFFFF", name="toggle knob",
          effects=[{"type": "dropShadow", "color": "#00000040", "offset": [0, 1], "radius": 4}])


def field(f, c, x, y, w, txt, state="normal", hint=False):
    if state == "focused":
        f.rect(x - 4, y - 4, w + 8, 52, name="field focus ring", cornerRadius=R_CTL + 4,
               stroke=c["accent_ring"], strokeWeight=2)
    f.rect(x, y, w, 44, c["slot"], name="text field " + state, cornerRadius=R_CTL,
           stroke=c["accent"] if state == "focused" else c["slot_stroke"], strokeWeight=1.5 if state == "focused" else 1,
           effects=[{"type": "innerShadow", "color": c["slot_inner"], "offset": [0, 2], "radius": 4}])
    f.text(x + 14, y + 12, txt, 15, c["text2"] if hint else c["text"], "Regular", name="field text",
           lineHeight=20, opacity=0.8 if hint else 1)
    if state == "focused":
        f.rect(x + 14 + len(txt) * 8.2 + 3, y + 11, 2, 22, c["accent_ring"], name="caret")


def scrollbar(f, c, x, y, h, t0, th):
    f.rect(x, y, 6, h, c["track"], name="scrollbar track", cornerRadius=3)
    f.rect(x, y + t0, 6, th, c["text2"], name="scrollbar thumb", cornerRadius=3, opacity=0.75)


def danger_button(f, c, x, y, lab, w=150, h=44):
    f.rect(x, y, w, h, c["health"], name="button danger", cornerRadius=R_CTL,
           strokes=[{"type": "linearGradient", "stops": ["#FFFFFF66", "#FFFFFF00"]}], strokeWeight=1,
           effects=[{"type": "dropShadow", "color": c["health"] + "66", "offset": [0, 4], "radius": 12}])
    f.text(x, y + (h - 20) // 2, lab, 15, "#FFFFFF", "Semi Bold", w=w, align="center", name="label", lineHeight=20)


def ic_warn(f, x, y, col):
    f.path(x, y, "M8 1 L15.5 14.5 L0.5 14.5 Z", col, name="warning icon", strokeJoin="round")
    f.rect(x + 7, y + 6, 2, 4.5, "#FFFFFF", name="warning icon mark")
    f.rect(x + 7, y + 11.5, 2, 2, "#FFFFFF", name="warning icon mark")


# ---------------------------------------------------------------- main menu
def scr_main_menu(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    cx, cw = 56, 380
    ch = 484                        # as tall as its content, 32 below the last button
    cy = (H - ch) / 2
    glass(f, c, cx, cy, cw, ch)
    bx, bw = cx + 32, cw - 64
    f.text(bx, cy + 36, "Wanderlands", 40, c["text"], "Bold", lineHeight=48, name="game name")
    label(f, c, bx, cy + 90, "A blocky world to wander, dig and build.", 14)
    button(f, c, bx, cy + 158, "Continue", "primary", "focused", w=bw, h=48)
    f.text(bx, cy + 218, "Green Valley", 13, c["text"], "Semi Bold", lineHeight=16, name="world name")
    label(f, c, bx, cy + 236, "Last played: 2026-12-22 14:05", 12)
    button(f, c, bx, cy + 284, "Saved worlds", "secondary", "normal", w=bw, h=48)
    button(f, c, bx, cy + 344, "Settings", "secondary", "hover", w=bw, h=48)
    button(f, c, bx, cy + 404, "Quit", "secondary", "normal", w=bw, h=48)
    f.text(W - 24 - 200, H - 36, "Version 0.1.0", 12, "#FFFFFF", "Medium", w=200, align="right", name="version",
           effects=[{"type": "dropShadow", "color": "#00000099", "offset": [0, 1], "radius": 3}])
    # variant: no world yet
    vx, vw = W - 56 - 300, 300
    glass(f, c, vx, 56, vw, 148)
    f.text(vx + 24, 74, "Before the first world", 14, c["text"], "Semi Bold", lineHeight=18)
    label(f, c, vx + 24, 96, "New world takes the place of Continue.", 12)
    button(f, c, vx + 24, 130, "New world", "primary", "normal", w=vw - 48, h=48)
    return f


# ---------------------------------------------------------------- world list
WORLDS = [("Green Valley", "8841207356", "2026-12-22 14:05"), ("Mossy Ridge", "-204117", "2026-12-19 21:40"),
          ("Stone Harbour", "77", "2026-11-30 08:12"), ("Test world 3", "5550123", "2026-10-02 17:55"),
          ("Old Mine", "912384756", "unknown")]


ROUND = 36                          # a round button of a world list row; its picture is 16


def ic_play(f, x, y, col):
    f.path(x, y, "M4 2 L14 8 L4 14 Z", col, name="play icon")


def ic_pencil(f, x, y, col):
    f.path(x, y, "M11 1.5 L14.5 5 L6.5 13 L3 9.5 Z", col, name="pencil icon shaft")
    f.path(x, y, "M2 10.5 L5.5 14 L1 15 Z", col, name="pencil icon tip")


def ic_trash(f, x, y, col):
    f.rect(x + 6, y + 1, 4, 2, col, name="trash icon handle")
    f.rect(x + 2, y + 3, 12, 2, col, name="trash icon lid", cornerRadius=1)
    f.path(x, y, "M3.5 6.5 L12.5 6.5 L11.5 15 L4.5 15 Z", col, name="trash icon can")


def round_button(f, c, x, y, ic, col, what, primary=False):
    """A round button without a label: a secondary or primary button's glass, a 16 wide picture in its centre."""
    if primary:
        f.ell(x, y, ROUND, ROUND, name="round button primary " + what, fills=[c["accent"]],
              strokes=[{"type": "linearGradient", "stops": ["#FFFFFF66", "#FFFFFF00"]}], strokeWeight=1,
              effects=[{"type": "dropShadow", "color": c["accent"] + "66", "offset": [0, 4], "radius": 12}])
    else:
        f.ell(x, y, ROUND, ROUND, name="round button secondary " + what, fills=[c["ctl"]],
              strokes=[{"type": "linearGradient", "stops": [c["ctl_stroke"], c["panel_stroke"][1]]}], strokeWeight=1)
    ic(f, x + (ROUND - 16) / 2, y + (ROUND - 16) / 2, col)


def world_list(f, c, selected=0):
    pw, ph = 800, 600
    px, py = panel(f, c, pw, ph, "Saved worlds")
    lx, ly, lw = px + 24, py + TOP, pw - 48 - BAR
    for i, (nm, seed, saved) in enumerate(WORLDS):
        ry = ly + i * 92
        sel = i == selected
        f.rect(lx, ry, lw, 84, name="world row", cornerRadius=R_CARD, fills=[c["ctl_hover"] if sel else c["card"]],
               stroke=c["accent_ring"] if sel else c["slot_stroke"], strokeWeight=2 if sel else 1)
        f.text(lx + 18, ry + 12, nm, 16, c["text"], "Semi Bold", lineHeight=20, name="world name")
        label(f, c, lx + 18, ry + 36, f"Seed {seed}   ·   Version 0.1.0", 12)
        label(f, c, lx + 18, ry + 56, f"Last saved: {saved}", 12)
        bx = lx + lw - 16 - ROUND
        round_button(f, c, bx, ry + 24, ic_trash, c["health"], "delete")
        round_button(f, c, bx - 8 - ROUND, ry + 24, ic_pencil, c["text"], "rename")
        if sel:
            round_button(f, c, bx - 2 * (8 + ROUND), ry + 24, ic_play, c["on_accent"], "play", primary=True)
    scrollbar(f, c, px + pw - 24 - 6, ly, 5 * 92 - 8, 0, 260)
    by = ly + 5 * 92 - 8 + 20
    button(f, c, px + 24, by, "Back", "secondary", "normal", w=140)
    button(f, c, px + pw - 24 - 180, by, "New world", "primary", "normal", w=180)


def scr_world_list(name, x, y, c, night):
    f = submenu(name, x, y, c, night)
    world_list(f, c)
    return f


def scr_world_delete(name, x, y, c, night):
    f = submenu(name, x, y, c, night)
    world_list(f, c, selected=4)
    f.rect(0, 0, W, H, c["dim"], name="dim")
    dw, dh = 420, 196
    dx, dy = (W - dw) / 2, (H - dh) / 2
    glass(f, c, dx, dy, dw, dh)
    title(f, c, dx + 24, dy + 20, "Delete Old Mine?")
    label(f, c, dx + 24, dy + 58, "The world and everything built in it will be gone for good.", 13, w=dw - 48, lineHeight=18)
    button(f, c, dx + 24, dy + dh - 24 - 44, "Keep it", "secondary", "focused", w=180)
    danger_button(f, c, dx + dw - 24 - 180, dy + dh - 24 - 44, "Delete", w=180)
    return f


# ---------------------------------------------------------------- new world
def scr_new_world(name, x, y, c, night):
    f = submenu(name, x, y, c, night)
    pw, ph = PANEL_W, 472  # as wide as the screens with slots
    px, py = panel(f, c, pw, ph, "New world")
    lx, lw = px + 24, pw - 48
    y0 = py + TOP
    label(f, c, lx, y0, "Name")
    field(f, c, lx, y0 + 22, lw, "Mossy Ridge", "focused")
    label(f, c, lx, y0 + 84, "Seed")
    field(f, c, lx, y0 + 106, lw, "Empty for a random seed", hint=True)
    label(f, c, lx, y0 + 168, "Game mode")
    seg(f, c, lx, y0 + 190, lw, ["Survival", "Creative"], 0, h=44)
    label(f, c, lx, y0 + 252, "Difficulty")
    seg(f, c, lx, y0 + 274, lw, ["Peaceful", "Easy", "Medium", "Hard"], 2, h=44, hover=3)
    by = py + ph - 24 - 44
    button(f, c, lx, by, "Back", "secondary", "normal", w=140)
    button(f, c, px + pw - 24 - 180, by, "Start", "primary", "normal", w=180)
    return f


# ---------------------------------------------------------------- settings
TABS = ["Input", "Sound", "Graphics", "Mods"]


def set_row(s, c, y, w, lab, sub=None, h=66):
    s.text(0, y + (12 if sub else 22), lab, 15, c["text"], "Medium", lineHeight=20, name="setting name")
    if sub:
        s.text(0, y + 36, sub, 12, c["text2"], "Regular", lineHeight=16, name="setting hint")
    s.rect(0, y + h - 1, w, 1, c["slot_stroke"], name="divider")


def settings(name, x, y, c, night, tab):
    f = submenu(name, x, y, c, night)
    pw, ph = 800, 600
    px, py = panel(f, c, pw, ph, "Settings")
    seg(f, c, px + 24, py + TOP, 440, TABS, tab, h=40, hover=(tab + 1) % 4 if tab == 0 else None)
    ax, ay, aw, ah = px + 24, py + 120, pw - 48 - BAR, 392
    s = Sub(f, "settings page", ax, ay, aw, ah)
    rx = aw  # right edge of the controls
    if tab == 0:
        set_row(s, c, 0, aw, "Mouse sensitivity", "How far the view turns for one movement of the mouse.")
        slider(s, c, rx - 60 - 240, 23, 240, 0.5, focus=True)
        s.text(rx - 52, 24, "100 %", 13, c["text"], "Semi Bold", w=52, align="right", lineHeight=18)
    elif tab == 1:
        set_row(s, c, 0, aw, "Loudness", "All sounds, from silent to full.")
        slider(s, c, rx - 60 - 240, 23, 240, 0.8)
        s.text(rx - 52, 24, "80 %", 13, c["text"], "Semi Bold", w=52, align="right", lineHeight=18)
    elif tab == 2:
        rows = [("Colour scheme", "Light or dark interface."), ("Vertical sync", None), ("View distance", None),
                ("Field of view", None), ("Anti-aliasing", "Low"), ("Shadows", "Off"), ("Corner shading", None)]
        for i, (lab, sub) in enumerate(rows):
            set_row(s, c, i * 66, aw, lab, sub)
        seg(s, c, rx - 220, 15, 220, ["Light", "Dark"], 1 if night else 0)
        toggle(s, c, rx - 48, 66 + 20, True)
        slider(s, c, rx - 100 - 240, 132 + 23, 240, 0.45)
        s.text(rx - 92, 132 + 24, "12 chunks", 13, c["text"], "Semi Bold", w=92, align="right", lineHeight=18)
        slider(s, c, rx - 100 - 240, 198 + 23, 240, 0.4)
        s.text(rx - 92, 198 + 24, "70°", 13, c["text"], "Semi Bold", w=92, align="right", lineHeight=18)
        seg(s, c, rx - 48 - 14 - 240, 264 + 15, 240, ["Low", "Medium", "High"], 0)
        toggle(s, c, rx - 48, 264 + 20, True)
        seg(s, c, rx - 48 - 14 - 240, 330 + 15, 240, ["Low", "Medium", "High"], 0, dim=True)
        toggle(s, c, rx - 48, 330 + 20, False)
        toggle(s, c, rx - 48, 396 + 20, True)
        scrollbar(f, c, px + pw - 24 - 6, ay, ah, 0, 330)
    else:
        set_row(s, c, 0, aw, "Script memory", "How much memory all scripts may use together.", h=236)
        s.text(rx - 120, 20, "32 MiB", 15, c["text"], "Semi Bold", w=120, align="right", lineHeight=20)
        sizes = ["16", "32", "64", "128", "256", "512", "1024", "2048", "4096"]
        sx, sw = 14, aw - 28
        slider(s, c, sx, 70, sw, 1 / 8, stops=9)
        for i, z in enumerate(sizes):
            tx = sx + sw * i / 8
            s.text(tx - 30, 96, z, 11, c["accent_text"] if i == 2 else c["text2"], "Semi Bold" if i == 2 else "Regular",
                   w=60, align="center", lineHeight=14)
        s.text(0, 122, "Choices in MiB.   Recommended minimum: 64 MiB.", 12, c["text2"], "Regular", lineHeight=16)
        s.rect(0, 152, aw, 52, name="warning box", cornerRadius=R_SLOT, fills=[c["warn"] + "26"],
               stroke=c["warn"], strokeWeight=1)
        ic_warn(s, 16, 170, c["warn"])
        s.text(44, 160, "Below the recommended minimum.", 13, c["text"], "Semi Bold", lineHeight=18)
        s.text(44, 178, "Scripts may be stopped when they need more memory than this.", 12, c["text2"], "Regular", lineHeight=16)
    button(f, c, px + 24, py + ph - 24 - 44, "Back", "secondary", "normal", w=140)
    return f


def mk_settings(tab):
    return lambda name, x, y, c, night: settings(name, x, y, c, night, tab)


# ---------------------------------------------------------------- pause, difficulty, death
def pause(name, x, y, c, night, error):
    f = F(name, x, y, "#000000")
    world(f, night)
    f.rect(0, 0, W, H, c["scrim"], name="scrim")
    pw = 420  # as wide as the difficulty and death panels
    ph = 24 + 28 + 20 + 5 * 44 + 4 * 10 + 24 + (52 if error else 0)
    px, py = (W - pw) / 2, (H - ph) / 2
    glass(f, c, px, py, pw, ph)
    f.text(px, py + 22, "Paused", 24, c["text"], "Bold", w=pw, align="center", lineHeight=28)
    bx, bw, by = px + 24, pw - 48, py + 72
    button(f, c, bx, by, "Resume", "primary", "focused", w=bw)
    button(f, c, bx, by + 54, "Save", "secondary", "normal", w=bw)
    button(f, c, bx, by + 108, "Difficulty: Medium", "secondary", "hover", w=bw)
    button(f, c, bx, by + 162, "Settings", "secondary", "normal", w=bw)
    button(f, c, bx, by + 216, "Save and quit", "secondary", "normal", w=bw)
    if error:
        f.text(bx, by + 216 + 44 + 16, "The data folder cannot be written.\nThis world cannot be saved.", 13,
               c["health"], "Semi Bold", w=bw, align="center", lineHeight=18, name="error text")
    return f


def scr_difficulty(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    f.rect(0, 0, W, H, c["scrim"], name="scrim")
    pw = 420
    ph = 64 + 22 + 16 + 4 * 52 + 3 * 8 + 20 + 44 + 24
    px, py = panel(f, c, pw, ph, "Difficulty", hint=None)
    label(f, c, px + 24, py + TOP, "Applies at once and is saved with this world.", 12)
    oy = py + 64 + 22 + 16
    for i, nm in enumerate(["Peaceful", "Easy", "Medium", "Hard"]):
        ry = oy + i * 60
        cur, hov = i == 2, i == 1
        f.rect(px + 24, ry, pw - 48, 52, name="difficulty option", cornerRadius=R_CTL,
               fills=[c["ctl_hover"] if (cur or hov) else c["card"]],
               stroke=c["accent_ring"] if cur else c["slot_stroke"], strokeWeight=2 if cur else 1)
        f.ell(px + 40, ry + 16, 20, 20, c["accent"] if cur else "none", name="choice mark",
              stroke=c["accent"] if cur else c["text2"], strokeWeight=1.5)
        if cur:
            f.ell(px + 46, ry + 22, 8, 8, "#FFFFFF", name="choice dot")
        f.text(px + 72, ry + 16, nm, 15, c["text"], "Semi Bold", lineHeight=20)
    button(f, c, px + 24, py + ph - 24 - 44, "Back", "secondary", "normal", w=140)
    return f


def scr_death(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    f.rect(0, 0, W, H, "#7A12124D", name="red wash")
    pw, ph = 420, 196
    px, py = (W - pw) / 2, (H - ph) / 2
    glass(f, c, px, py, pw, ph)
    f.text(px, py + 36, "You died", 32, c["text"], "Bold", w=pw, align="center", lineHeight=40)
    button(f, c, px + (pw - 280) / 2, py + ph - 32 - 48, "Return to the world", "primary", "focused", w=280, h=48)
    return f


# ---------------------------------------------------------------- messages, debug, pointer
LONG = ("Script stopped: the mod Example ran out of script memory. The rest of the game keeps running. "
        "You can raise the limit in Settings, Mods.")


def msg_height(s, per=47):
    return math.ceil(len(s) / per) * 16 + 14


def scr_messages(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    crosshair(f)
    hud(f, c, with_air=False)
    mx, mw = 20, 336
    msgs = [("World saved.", 0.4), ("Difficulty set to hard.", 1), (LONG, 1)]
    yb = H - 24
    for s, op in reversed(msgs):
        h = msg_height(s)
        yb -= h
        f.rect(mx, yb, mw, h, name="message", cornerRadius=R_SLOT, fills=[c["panel"]], opacity=op,
               strokes=[{"type": "linearGradient", "stops": c["panel_stroke"]}], strokeWeight=1,
               effects=[{"type": "backgroundBlur", "radius": 16}])
        f.text(mx + 12, yb + 7, s, 12, c["text"], "Medium", w=mw - 24, align="left", lineHeight=16, opacity=op,
               name="message text")
        yb -= 6
    return f


def scr_messages_open(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    hud(f, c, with_air=False)
    mx, mw, mh = 20, 336, 470
    my = H - 24 - mh
    glass(f, c, mx, my, mw, mh, r=R_CARD)
    f.text(mx + 16, my + 14, "Messages", 14, c["text"], "Semi Bold", lineHeight=18)
    old = [("14:05", LONG), ("14:03", "Difficulty set to hard."), ("14:02", "World saved."),
           ("13:57", "World saved."), ("13:52", "Script stopped: the base game ran out of time. The rest of the game keeps running."),
           ("13:47", "World saved."), ("13:41", "Difficulty set to medium."), ("13:37", "World saved."),
           ("13:32", "World saved."), ("13:27", "World saved."), ("13:22", "World saved."), ("13:17", "World saved.")]
    yb = my + mh - 14
    for t, s in old:
        h = math.ceil(len(s) / 44) * 16
        yb -= h
        f.text(mx + 16, yb, t, 11, c["text2"], "Regular", lineHeight=16, name="message time")
        f.text(mx + 58, yb, s, 12, c["text"], "Medium", w=mw - 58 - 30, align="left", lineHeight=16, name="message text")
        yb -= 9
        f.rect(mx + 16, yb + 4, mw - 46, 1, c["slot_stroke"], name="divider")
    scrollbar(f, c, mx + mw - 14, my + 44, mh - 58, mh - 58 - 150, 150)
    return f


def scr_debug(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    crosshair(f)
    hud(f, c, with_air=False)
    left = ["Wanderlands 0.1.0", "60 frames per second", "Position   124.5 / 71.0 / -308.2", "Block      124 / 71 / -309",
            "Chunk      7 / -20", "Facing     north", "Biome      forest", "Light      15"]
    right = ["Seed            8841207356", "View distance   12 chunks", "Chunks drawn    412", "Game tick       20 per second",
             "Script memory   21 of 64 MiB"]
    for lines, px_ in [(left, 16), (right, W - 16 - 250)]:
        w = 250
        h = len(lines) * 16 + 20
        glass(f, c, px_, 16, w, h, r=R_SLOT, blur=16, shadow=False, name="debug panel")
        f.text(px_ + 12, 26, "\n".join(lines), 11, c["text"], "Regular", lineHeight=16, name="debug text",
               fontFamily="Liberation Mono")
    return f


def scr_world_pointer(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    st, st2, st3 = ("#4E555C", "#5E666D", "#3E444A") if night else ("#8D949A", "#A9B0B6", "#6F767C")
    for i in range(5):
        by = 328 + i * 64
        f.rect(608, by, 64, 64, st, name="stone block")
        f.rect(608 + 10, by + 12, 18, 10, st2, name="stone light")
        f.rect(608 + 38, by + 34, 14, 12, st3, name="stone dark")
        f.rect(608, by + 62, 64, 2, st3, name="stone edge")
    # block highlight: a light outline with a thin dark line outside it
    f.rect(607, 327, 66, 66, name="block highlight outer", stroke="#00000073", strokeWeight=1)
    f.rect(608, 328, 64, 64, name="block highlight", stroke="#FFFFFFE6", strokeWeight=2, fills=["#FFFFFF14"])
    crosshair(f)
    hud(f, c, with_air=False)
    glass(f, c, 40, 40, 372, 122)
    title(f, c, 64, 58, "Crosshair and block highlight")
    label(f, c, 64, 92, "Crosshair: four short white arms, free centre.", 12)
    label(f, c, 64, 112, "Highlight: light outline on the pointed-at block.", 12)
    return f


def scr_inventory_carry(name, x, y, c, night):
    return scr_inventory(name, x, y, c, night, carry=True)


def scr_icons(name, x, y, c, night):
    f = submenu(name, x, y, c, night)
    pw, ph = 800, 452
    px, py = panel(f, c, pw, ph, "Icons", hint="Plain shapes, 32 and 16 wide")
    kinds = [("log", "Log"), ("planks", "Planks"), ("stone", "Stone"), ("grass", "Grass block"), ("stick", "Stick"),
             ("pick", "Pickaxe"), ("axe", "Axe"), ("blade", "Sword"), ("apple", "Apple"), ("bread", "Bread"),
             ("torch", "Torch"), ("coal", "Coal"), ("bucket", "Bucket"), ("workbench", "Workbench"), ("seed", "Seeds")]
    for i, (k, nm) in enumerate(kinds):
        sx = px + 40 + (i % 8) * 92
        sy = py + 72 + (i // 8) * 104
        slot(f, c, sx, sy, k)
        label(f, c, sx - 20, sy + 58, nm, 12, w=92, align="center")
    y2 = py + 72 + 208 + 12
    label(f, c, px + 40, y2, "Status, equipment and interface marks")
    y3 = y2 + 30
    small = [("Health", lambda a, b: ic_health(f, a + 8, b + 8, c["health"])),
             ("Hunger", lambda a, b: ic_hunger(f, a + 8, b + 8, c["hunger"])),
             ("Air", lambda a, b: ic_air(f, a + 8, b + 8, c["air"])),
             ("Warning", lambda a, b: ic_warn(f, a + 8, b + 8, c["warn"])),
             ("Head", equip_hint(f, c, "head")), ("Body", equip_hint(f, c, "body")),
             ("Legs", equip_hint(f, c, "legs")), ("Feet", equip_hint(f, c, "feet"))]
    for i, (nm, fn) in enumerate(small):
        sx = px + 40 + i * 92
        slot(f, c, sx, y3, hint=fn)
        label(f, c, sx - 20, y3 + 58, nm, 12, w=92, align="center")
    return f


def scr_scene(name, x, y, c, night):
    f = F(name, x, y, "#000000")
    world(f, night)
    return f


MORE = [("main-menu", scr_main_menu), ("world-list", scr_world_list), ("world-delete", scr_world_delete),
        ("new-world", scr_new_world), ("settings-input", mk_settings(0)), ("settings-sound", mk_settings(1)),
        ("settings-graphics", mk_settings(2)), ("settings-mods", mk_settings(3)),
        ("pause-menu", lambda *a: pause(*a, error=False)), ("pause-menu-error", lambda *a: pause(*a, error=True)),
        ("difficulty", scr_difficulty), ("death", scr_death), ("messages", scr_messages),
        ("messages-open", scr_messages_open), ("debug-overlay", scr_debug), ("world-pointer", scr_world_pointer),
        ("inventory-carry", scr_inventory_carry), ("icons", scr_icons), ("furnace", scr_furnace)]

add("page.add", {"name": "More screens"})
add("page.setBackground", {"color": "#1B211E"})
next_id[0] -= 1
page_text(80, 60, "Wanderlands interface mockups: the other screens", 44, "#F2F7F4", "Bold")
page_text(80, 124, "Each pair: light scheme over the day scene, dark scheme over the night scene.", 20, "#A9B8B0", "Regular")
for i, (nm, fn) in enumerate(MORE):
    for k, scheme in enumerate(["light", "dark"]):
        col = (i % 2) * 2 + k
        x = 80 + col * (W + GAP) + (i % 2) * 80
        y = 200 + (i // 2) * (H + GAP)
        full = f"{nm}-{scheme}"
        page_text(x, y - 34, full, 20, "#A9B8B0", "Medium")
        frames[full] = fn(full, x, y, SCHEMES[scheme], scheme == "dark").id
yy = 200 + ((len(MORE) + 1) // 2) * (H + GAP)
for k, (nm, night) in enumerate([("scene-day", False), ("scene-night", True)]):
    x = 80 + k * (W + GAP)
    page_text(x, yy - 34, nm, 20, "#A9B8B0", "Medium")
    frames[nm] = scr_scene(nm, x, yy, SCHEMES["dark" if night else "light"], night).id

# third page: every icon alone on a clear ground, for single exports
add("page.add", {"name": "Icons"})
for i, k in enumerate(["log", "planks", "stone", "grass", "stick", "pick", "axe", "blade", "apple", "bread", "torch",
                       "coal", "bucket", "workbench", "seed"]):
    fr = F("item-" + k, i * 48, 0, "none", w=32, h=32)
    icon(fr, k, 0, 0)
for k, scheme in enumerate(["light", "dark"]):
    c = SCHEMES[scheme]
    for i, (nm, fn, col) in enumerate([("health", ic_health, c["health"]), ("hunger", ic_hunger, c["hunger"]),
                                       ("air", ic_air, c["air"]), ("warning", ic_warn, c["warn"])]):
        fr = F(f"status-{nm}-{scheme}", i * 48, 64 + k * 32, "none", w=16, h=16)
        fn(fr, 0, 0, col)
