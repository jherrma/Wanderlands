#!/usr/bin/env python3
"""Builds the stone, cobblestone, ore and obsidian face textures with
MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). For each block
it makes a MaterialCraft graph of our own (one pixel processor and one
output, no library nodes or bundled presets), saves it as the editable
source `assets-src/textures/blocks/<block>.mcraft`, and exports the 16 by 16
pixel face texture `assets/textures/blocks/<block>.png`
(game-mechanics/ART-STYLE.md).

Every picture comes from fixed position hashes, so the same script always
draws the same picture:
- stone: four grey shades per pixel;
- cobblestone: rows of rounded stones, each with its own tone, between dark
  joints;
- ores: the stone picture with small clusters of coloured specks;
- obsidian: near-black glass with a violet cast, in large smooth patches,
  with thin pale glints along short diagonal streaks.
Colours were picked by hand. Needs `materialcraft-cli` (TOOLS.md,
MaterialCraft). Run it from the repository root, naming the textures to
build, or none to build them all:

    python3 scripts/make_stone_textures.py [name ...]
"""

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face
SRC = Path("assets-src/textures/blocks")
OUT = Path("assets/textures/blocks")

STONE_DARK, STONE_LIGHT = "#6e6e72", "#9a9a9e"

# ore: (speck dark colour, speck light colour, cluster hash key)
ORES = {
    "coal_ore": ("#1c1c1e", "#38383c", (17.31, 63.77)),
    "copper_ore": ("#9c5a2c", "#d08a4c", (51.13, 9.71)),
    "iron_ore": ("#a88c72", "#d8bea0", (23.57, 41.29)),
    "gold_ore": ("#c8a020", "#f4d850", (7.93, 88.41)),
    "diamond_ore": ("#3cb4b0", "#8ce8e0", (69.03, 27.61)),
}


def linear(hex_colour: str) -> list[float]:
    """An sRGB colour as linear RGBA, which the graph works in."""

    def channel(c: float) -> float:
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    h = hex_colour.lstrip("#")
    return [round(channel(int(h[i : i + 2], 16) / 255), 6) for i in (0, 2, 4)] + [1.0]


class Function:
    """A pixel-processor function, built node by node."""

    def __init__(self) -> None:
        self.nodes: list[dict] = []

    def node(self, op: str, inputs=(), value=None) -> int:
        ident = 1000 + len(self.nodes)
        entry = {"id": ident, "op": op, "inputs": list(inputs), "pos": [140.0 * len(self.nodes), 0.0]}
        if value is not None:
            entry["value"] = value
        self.nodes.append(entry)
        return ident

    def f1(self, v: float) -> int:
        return self.node("const_float1", value={"t": "float", "v": v})

    def f2(self, x: float, y: float) -> int:
        return self.node("const_float2", value={"t": "float2", "v": [x, y]})

    def colour(self, hex_colour: str) -> int:
        return self.node("const_float4", value={"t": "float4", "v": linear(hex_colour)})

    def mul(self, a: int, b: int) -> int:
        return self.node("mul", [a, b])

    def add(self, a: int, b: int) -> int:
        return self.node("add", [a, b])

    def sub(self, a: int, b: int) -> int:
        return self.node("sub", [a, b])

    def floor(self, a: int) -> int:
        return self.node("floor", [a])

    def lerp(self, a: int, b: int, t: int) -> int:
        return self.node("lerp", [a, b, t])

    def fract(self, a: int) -> int:
        return self.sub(a, self.floor(a))

    def hash(self, cell: int, key: tuple[float, float]) -> int:
        """A fixed pseudo-random number in [0, 1) for a float2 cell."""
        wave = self.mul(self.node("sin", [self.node("dot", [cell, self.f2(*key)])]), self.f1(43758.5453))
        return self.fract(wave)

    def hash1(self, v: int, k: float) -> int:
        """A fixed pseudo-random number in [0, 1) for a float1 value."""
        wave = self.mul(self.node("sin", [self.mul(v, self.f1(k))]), self.f1(43758.5453))
        return self.fract(wave)

    def chance(self, h: int, p: float) -> int:
        """1 where the hash `h` falls in the top `p` of [0, 1), else 0."""
        return self.floor(self.add(h, self.f1(p)))

    def steps(self, h: int, n: int) -> int:
        """`h` in [0, 1) as one of `n` evenly spaced steps from 0 to 1."""
        return self.mul(self.floor(self.mul(h, self.f1(float(n)))), self.f1(1 / (n - 1)))

    def is_zero_mod(self, v: int, n: int) -> int:
        """1 where the whole number `v` is a multiple of `n`, else 0."""
        m = self.sub(v, self.mul(self.floor(self.mul(v, self.f1(1 / n))), self.f1(float(n))))
        # m is a whole number in 0..n-1; (n - 1 - m) / (n - 1) is 1 only at 0.
        return self.floor(self.mul(self.sub(self.f1(n - 1.0), m), self.f1(1 / (n - 1))))

    def pixel(self) -> int:
        pos = self.node("get_float2", value={"t": "text", "v": "$pos"})
        size = self.node("get_float2", value={"t": "text", "v": "$size"})
        return self.floor(self.mul(pos, size))

    def stone(self, pixel: int) -> int:
        shade = self.steps(self.hash(pixel, (12.9898, 78.233)), 4)
        return self.lerp(self.colour(STONE_DARK), self.colour(STONE_LIGHT), shade)

    def result(self, output: int) -> dict:
        return {"nodes": self.nodes, "output": output}


def stone_function() -> dict:
    fn = Function()
    return fn.result(fn.stone(fn.pixel()))


def cobblestone_function() -> dict:
    """Rows four pixels high. Each row is shifted by its own amount and split
    every eight pixels into two stones of uneven width, so the stones do not
    line up like bricks. Each stone has its own tone, a light top edge and a
    dark bottom edge. Every period divides 16, so the face tiles."""
    fn = Function()
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    row = fn.floor(fn.mul(y, fn.f1(0.25)))
    shift = fn.floor(fn.mul(fn.hash1(row, 91.1), fn.f1(8.0)))
    sx = fn.add(x, shift)
    m = fn.sub(sx, fn.mul(fn.floor(fn.mul(sx, fn.f1(0.125))), fn.f1(8.0)))  # sx mod 8
    split = fn.add(fn.f1(3.0), fn.floor(fn.mul(fn.hash1(row, 27.7), fn.f1(3.0))))  # 3 to 5
    second = fn.floor(fn.mul(fn.add(m, fn.sub(fn.f1(8.0), split)), fn.f1(0.125)))  # m >= split
    stone_index = fn.add(fn.mul(fn.floor(fn.mul(sx, fn.f1(0.125))), fn.f1(2.0)), second)
    joint_row = fn.is_zero_mod(y, 4)
    # The two joints of a row never meet (the split is 3 to 5), so the sum is 0 or 1.
    joint_col = fn.add(fn.is_zero_mod(sx, 8), fn.is_zero_mod(fn.sub(m, split), 8))
    joint = fn.sub(fn.add(joint_row, joint_col), fn.mul(joint_row, joint_col))
    top = fn.is_zero_mod(fn.sub(y, fn.f1(1.0)), 4)
    bottom = fn.is_zero_mod(fn.add(y, fn.f1(1.0)), 4)
    cell = fn.add(stone_index, fn.mul(row, fn.f1(17.0)))
    tone = fn.steps(fn.hash1(cell, 45.3), 3)
    grain = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 4)
    mixed = fn.add(fn.mul(tone, fn.f1(0.5)), fn.mul(grain, fn.f1(0.3)))
    mixed = fn.add(fn.add(mixed, fn.mul(top, fn.f1(0.2))), fn.mul(bottom, fn.f1(-0.15)))
    rock = fn.lerp(fn.colour("#5c5c60"), fn.colour("#aaaaae"), mixed)
    return fn.result(fn.lerp(rock, fn.colour("#36363a"), joint))


def ore_function(dark: str, light: str, key: tuple[float, float]) -> dict:
    """Stone with specks: a speck shows where its 4 by 4 cell holds a cluster
    and the pixel is picked inside it."""
    fn = Function()
    pixel = fn.pixel()
    stone = fn.stone(pixel)
    cell = fn.floor(fn.mul(pixel, fn.f2(0.25, 0.25)))
    in_cluster = fn.chance(fn.hash(cell, key), 0.5)
    picked = fn.chance(fn.hash(pixel, (key[1], key[0])), 0.45)
    speck = fn.mul(in_cluster, picked)
    shade = fn.steps(fn.hash(pixel, (5.17, 33.3)), 3)
    ore = fn.lerp(fn.colour(dark), fn.colour(light), shade)
    return fn.result(fn.lerp(stone, ore, speck))


def obsidian_function() -> dict:
    """Dark violet-black glass in 4 by 4 patches of three close tones. Short
    diagonal streaks (x + y the same, inside some patches) catch a pale
    glint, so the block reads as glassy, not as rough stone."""
    fn = Function()
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    patch = fn.floor(fn.mul(pixel, fn.f2(0.25, 0.25)))
    tone = fn.steps(fn.hash(patch, (41.97, 13.61)), 3)
    fine = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    shade = fn.add(fn.mul(tone, fn.f1(0.45)), fn.mul(fine, fn.f1(0.55)))
    glass = fn.lerp(fn.colour("#0c0a12"), fn.colour("#2a2038"), shade)
    # A streak runs along one diagonal of the patch it lies in.
    diagonal = fn.add(x, y)
    offset = fn.floor(fn.mul(fn.hash(patch, (3.71, 77.13)), fn.f1(4.0)))
    on_line = fn.is_zero_mod(fn.add(diagonal, offset), 4)
    has_streak = fn.chance(fn.hash(patch, (59.3, 21.7)), 0.3)
    streak = fn.mul(on_line, has_streak)
    glint = fn.chance(fn.hash(pixel, (17.17, 64.41)), 0.35)
    glass = fn.lerp(glass, fn.colour("#46365e"), streak)
    return fn.result(fn.lerp(glass, fn.colour("#8a78a8"), fn.mul(streak, glint)))


def cli(*args: str) -> str:
    return subprocess.run(
        ["materialcraft-cli", *args], check=True, capture_output=True, text=True
    ).stdout


def build(block: str, function: dict, tmp: Path) -> None:
    empty, with_pp, with_fn, with_out = (tmp / f"{block}{i}.sbs" for i in range(4))
    source = SRC / f"{block}.mcraft"
    cli("new", "empty", str(empty), "--size", str(SIZE), "--name", block)
    cli("run", str(empty), "graph.node.add", json.dumps({"def": "pixel_processor"}), "-o", str(with_pp))
    param = {"id": 1, "param": "function", "value": {"t": "function", "v": function}}
    cli("run", str(with_pp), "graph.node.param", json.dumps(param), "-o", str(with_fn))
    cli("run", str(with_fn), "graph.node.add", json.dumps({"def": "output"}), "-o", str(with_out))
    cli("run", str(with_out), "graph.connect", json.dumps({"from": 1, "to": 2}), "-o", str(source))
    export = tmp / f"{block}_export"
    export.mkdir()
    cli("export", str(source), str(export), "--format", "png", "--depth", "8", "--size", str(SIZE))
    shutil.copyfile(export / f"{block}_output.png", OUT / f"{block}.png")
    print(f"wrote {source} and {OUT / f'{block}.png'}")


if __name__ == "__main__":
    SRC.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    functions = {"stone": stone_function(), "cobblestone": cobblestone_function()}
    for name, (dark, light, key) in ORES.items():
        functions[name] = ore_function(dark, light, key)
    functions["obsidian"] = obsidian_function()
    wanted = sys.argv[1:] or list(functions)
    unknown = [name for name in wanted if name not in functions]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            build(name, functions[name], Path(tmp))
