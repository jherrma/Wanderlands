#!/usr/bin/env python3
"""Draws the two pictures behind the main menu, by day and by night.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Uses the Python standard library
and FigCraft (`figcraft-cli` on the PATH, see TOOLS.md, Main menu scenes). Each scene is a blocky
landscape of plain rectangles, 1280 by 720 units, written at twice that size. Run it from anywhere:

    python3 assets-src/scenes/make_scenes.py [output folder]

Without a folder it writes `assets/ui/scenes/day.png` and `night.png`.
"""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

SCENES = Path(__file__).resolve().parents[2] / "assets/ui/scenes"
W, H = 1280, 720
SCALE = 2


class Scene:
    """The FigCraft commands that draw one scene; positions are the scene's own."""

    def __init__(self, name):
        self.name = name
        # FigCraft numbers the layers of a new document from 2, so the frame is layer 2.
        self.frame = 2
        self.commands = [{"command": "frame.create", "params": {
            "x": 0, "y": 0, "width": W, "height": H, "name": name, "select": False,
            "props": {"fill": "#000000", "clip": True}}}]

    def rect(self, x, y, w, h, fill, name):
        """A rectangle in one colour, or in a (top, bottom) pair as a gradient."""
        if isinstance(fill, tuple):
            props = {"fills": [{"type": "linearGradient", "stops": list(fill)}]}
        else:
            props = {"fill": fill}
        self.commands.append({"command": "shape.rectangle", "params": {
            "x": x, "y": y, "width": w, "height": h, "parent": self.frame, "name": name,
            "select": False, "props": props}})

    def write(self, folder):
        with tempfile.TemporaryDirectory() as work:
            script, document = Path(work, "scene.json"), Path(work, "scene.figcraft")
            script.write_text(json.dumps(self.commands))
            for command in (["run", script, "--out", document],
                            ["export", document, "--node", self.name, "--scale", str(SCALE),
                             "--out", folder / f"{self.name}.png"]):
                subprocess.run(["figcraft-cli", *command], check=True, stdout=subprocess.DEVNULL)


def draw(name, night):
    f = Scene(name)
    if night:
        f.rect(0, 0, W, H, ("#0B1030", "#3A2A5C"), "sky")
        for x, y in [(90, 60), (210, 130), (340, 40), (505, 95), (640, 30), (770, 150),
                     (905, 70), (1010, 35), (1150, 120), (1230, 50), (420, 180), (60, 200)]:
            f.rect(x, y, 4, 4, "#FFFFFFCC", "star")
        f.rect(980, 70, 72, 72, "#E8ECF5", "moon")
        f.rect(1004, 94, 16, 16, "#C9D0E0", "moon mark")
        far_hill, near_hill = "#1D2A4A", "#172238"
        grass, grass2, dirt, dirt2 = "#1F4D33", "#173D29", "#3A2A22", "#2E211B"
        leaf, leaf2, trunk = "#1B4A2E", "#245C39", "#3B2A1E"
        water = "#1C3F73"
    else:
        f.rect(0, 0, W, H, ("#5FB2F2", "#CDEBFA"), "sky")
        f.rect(990, 60, 80, 80, "#FFE680", "sun")
        for x, y, w in [(120, 90, 180), (520, 60, 240), (820, 170, 160)]:
            f.rect(x, y, w, 30, "#FFFFFFE6", "cloud")
            f.rect(x + 30, y - 24, w - 80, 24, "#FFFFFFE6", "cloud")
        far_hill, near_hill = "#8DBFA0", "#6FAE86"
        grass, grass2, dirt, dirt2 = "#5FBF4A", "#4FA83E", "#8A5A3A", "#754A2E"
        leaf, leaf2, trunk = "#2F8F3C", "#3FA64B", "#6B4428"
        water = "#3F8FE0"

    # Hills: stepped columns, their heights counted in steps.
    step = 40
    far = [8, 9, 9, 10, 11, 11, 10, 9, 8, 8, 9, 10, 12, 13, 13, 12,
           11, 10, 9, 9, 10, 11, 11, 10, 9, 8, 8, 9, 10, 10, 9, 8]
    near = [6, 6, 7, 8, 8, 7, 6, 5, 5, 6, 7, 7, 8, 9, 9, 8,
            7, 6, 6, 5, 5, 6, 7, 8, 8, 7, 6, 6, 5, 5, 6, 7]
    for heights, colour, name in [(far, far_hill, "far hill"), (near, near_hill, "near hill")]:
        for i, height in enumerate(heights):
            f.rect(i * step, H - height * step, step, height * step, colour, name)

    # Ground: columns of grass over dirt, with a pond where it is lowest.
    block = 64
    for i, height in enumerate([4, 4, 5, 5, 4, 3, 3, 2, 2, 2, 3, 3, 4, 4, 5, 5, 5, 4, 4, 3]):
        x, top = i * block, H - height * block
        if height == 2:
            f.rect(x, top - block + 14, block, block - 14, water, "water")
        f.rect(x, top, block, height * block, dirt if i % 2 else dirt2, "dirt")
        f.rect(x, top, block, 18, grass if i % 2 else grass2, "grass")
        f.rect(x + 12, top + 18, 12, 8, grass2, "grass drip")
        f.rect(x + 40, top + 18, 10, 14, grass, "grass drip")
        f.rect(x + 20, top + 70, 10, 10, dirt2 if i % 2 else dirt, "pebble")

    # Trees: the column each stands on and the height of its ground.
    for column, height in [(2, 5), (14, 5), (17, 4)]:
        x, top = column * block, H - height * block
        f.rect(x + 16, top - 2 * block, 32, 2 * block, trunk, "trunk")
        f.rect(x - block, top - 3 * block, 3 * block, block, leaf, "leaves")
        f.rect(x - 32, top - 4 * block, 2 * block, block, leaf2, "leaves")
        f.rect(x - block + 10, top - 3 * block + 12, 20, 20, leaf2, "leaf light")
        f.rect(x + block + 20, top - 3 * block + 30, 16, 16, leaf2, "leaf light")
    return f


def main():
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else SCENES
    folder.mkdir(parents=True, exist_ok=True)
    for name, night in [("day", False), ("night", True)]:
        draw(name, night).write(folder)
        print(folder / f"{name}.png")


if __name__ == "__main__":
    main()
