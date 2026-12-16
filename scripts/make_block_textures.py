#!/usr/bin/env python3
"""Builds the dirt, grass block, sand, gravel, bedrock and cloud face textures with
MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). For each block
it makes a MaterialCraft graph of our own (one pixel processor and one
output, no library nodes), saves it as the editable source
`assets-src/textures/blocks/<block>.mcraft`, and exports the 16 by 16 pixel
face texture `assets/textures/blocks/<block>.png` (game-mechanics/ART-STYLE.md).

The pixel processor gives every texture pixel one of four shades between a
dark and a light colour, picked by a fixed hash of the pixel's position, so
the same script always draws the same picture. The faces:
- dirt: every face of dirt, and the bottom of the grass block;
- grass_block: the top of the grass block, all grass;
- grass_block_side: the sides of the grass block, the dirt picture with a
  ragged fringe of the grass picture along the top edge, two to four pixels
  deep, the depth picked for each column by a fixed hash of the column;
- sand: pale fine grains in four shades with a few darker and lighter
  specks;
- gravel: rounded pebbles of mixed grey and brown tones, each 4 by 4 pixels
  in rows shifted by their own amounts, with dark gaps between them;
- bedrock: dark rock in coarse 2 by 2 blotches of strongly different tones,
  with black seams, so it reads as harder and darker than stone;
- cloud: plain white, every pixel the same, for the cloud block of the
  sky's clouds.
Needs `materialcraft-cli` (TOOLS.md, MaterialCraft). Run it from the
repository root, naming the textures to build, or none to build them all:

    python3 scripts/make_block_textures.py [name ...]
"""

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from make_stone_textures import Function  # noqa: E402

SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face
SRC = Path("assets-src/textures/blocks")
OUT = Path("assets/textures/blocks")

# block: (dark colour, light colour, hash vector). Colours picked by hand.
BLOCKS = {
    "dirt": ("#5a3b24", "#8a6141", (12.9898, 78.233)),
    "grass_block": ("#3d6b28", "#6ea044", (39.3468, 11.1353)),
    # Plain white: both colours are the same, so every shade is white.
    "cloud": ("#ffffff", "#ffffff", (17.137, 52.661)),
}


def linear(hex_colour: str) -> list[float]:
    """An sRGB colour as linear RGBA, which the graph works in."""
    def channel(c: float) -> float:
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    h = hex_colour.lstrip("#")
    return [round(channel(int(h[i : i + 2], 16) / 255), 6) for i in (0, 2, 4)] + [1.0]


def pixel_function(dark: str, light: str, key: tuple[float, float]) -> dict:
    """The pixel processor's function: four shades from a position hash."""
    nodes: list[dict] = []

    def node(op: str, inputs=(), value=None) -> int:
        ident = 1000 + len(nodes)
        entry = {"id": ident, "op": op, "inputs": list(inputs), "pos": [140.0 * len(nodes), 0.0]}
        if value is not None:
            entry["value"] = value
        nodes.append(entry)
        return ident

    def const(v: float) -> int:
        return node("const_float1", value={"t": "float", "v": v})

    pos = node("get_float2", value={"t": "text", "v": "$pos"})
    size = node("get_float2", value={"t": "text", "v": "$size"})
    pixel = node("floor", [node("mul", [pos, size])])
    k = node("const_float2", value={"t": "float2", "v": list(key)})
    wave = node("mul", [node("sin", [node("dot", [pixel, k])]), const(43758.5453)])
    hashed = node("sub", [wave, node("floor", [wave])])
    shade = node("mul", [node("floor", [node("mul", [hashed, const(4.0)])]), const(1 / 3)])
    a = node("const_float4", value={"t": "float4", "v": linear(dark)})
    b = node("const_float4", value={"t": "float4", "v": linear(light)})
    return {"nodes": nodes, "output": node("lerp", [a, b, shade])}


# The rows of grass at the top of a side face: at least this many in every
# column, and up to this many more in some.
FRINGE_ROWS, FRINGE_EXTRA = 2, 2
FRINGE_KEY = 27.519  # hash key of the depth of each column


def shades(fn: Function, pixel: int, block: str) -> int:
    """The picture of `block` from `BLOCKS`: the same four shades as
    `pixel_function`, so the side face matches dirt and the grass top."""
    dark, light, key = BLOCKS[block]
    return fn.lerp(fn.colour(dark), fn.colour(light), fn.steps(fn.hash(pixel, key), 4))


def side_function() -> dict:
    """The grass block's side: dirt, with grass hanging down from the top
    edge by a depth of its own in each column. Row 0 is the top row."""
    fn = Function()
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    extra = fn.floor(fn.mul(fn.hash1(fn.add(x, fn.f1(1.0)), FRINGE_KEY), fn.f1(FRINGE_EXTRA + 1.0)))
    depth = fn.add(fn.f1(float(FRINGE_ROWS)), extra)
    # 1 where y < depth (both whole, y in 0..15, depth in 1..16), else 0.
    grass = fn.floor(fn.mul(fn.add(fn.sub(depth, y), fn.f1(SIZE - 1.0)), fn.f1(1 / SIZE)))
    return fn.result(fn.lerp(shades(fn, pixel, "dirt"), shades(fn, pixel, "grass_block"), grass))


def sand_function() -> dict:
    """Fine pale grains: four shades per pixel, and about one pixel in
    twelve a darker or a lighter speck."""
    fn = Function()
    pixel = fn.pixel()
    grain = fn.steps(fn.hash(pixel, (63.71, 17.93)), 4)
    sand = fn.lerp(fn.colour("#cfb57c"), fn.colour("#e8d7a4"), grain)
    speck = fn.hash(pixel, (8.17, 91.37))
    dark = fn.chance(speck, 0.05)
    light = fn.chance(fn.sub(fn.f1(0.999), speck), 0.04)
    sand = fn.lerp(sand, fn.colour("#a88d58"), dark)
    return fn.result(fn.lerp(sand, fn.colour("#f6ead0"), light))


def gravel_function() -> dict:
    """A jumble of small stones: cells of 2 by 2 pixels, every other row of
    cells shifted by one pixel, each cell a stone of its own tone, grey or
    brown. About one cell in four is a dark gap between stones, and some
    pixels of each stone are lit or shaded. Every period divides 16, so the
    face tiles."""
    fn = Function()
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    row = fn.floor(fn.mul(y, fn.f1(0.5)))
    odd = fn.sub(fn.f1(1.0), fn.is_zero_mod(row, 2))
    sx = fn.add(x, odd)
    col = fn.floor(fn.mul(sx, fn.f1(0.5)))
    col = fn.sub(col, fn.mul(fn.floor(fn.mul(col, fn.f1(0.125))), fn.f1(8.0)))  # wraps at 16
    cell = fn.add(col, fn.mul(row, fn.f1(8.0)))
    tone = fn.steps(fn.hash1(fn.add(cell, fn.f1(1.0)), 33.9), 4)
    hue = fn.chance(fn.hash1(fn.add(cell, fn.f1(1.0)), 71.1), 0.45)
    grey = fn.lerp(fn.colour("#64605c"), fn.colour("#b0aaa2"), tone)
    brown = fn.lerp(fn.colour("#66523f"), fn.colour("#ac9074"), tone)
    stone = fn.lerp(grey, brown, hue)
    grain = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    stone = fn.lerp(stone, fn.colour("#d6d0c8"), fn.mul(grain, fn.f1(0.18)))
    gap = fn.chance(fn.hash1(fn.add(cell, fn.f1(1.0)), 19.7), 0.22)
    nick = fn.chance(fn.hash(pixel, (29.87, 51.13)), 0.12)
    dark = fn.sub(fn.add(gap, nick), fn.mul(gap, nick))
    return fn.result(fn.lerp(stone, fn.colour("#34302c"), dark))


def bedrock_function() -> dict:
    """Coarse blotches of 2 by 2 pixels, each one of four tones from near
    black to mid grey, broken up by single dark pixels and seams."""
    fn = Function()
    pixel = fn.pixel()
    blotch = fn.floor(fn.mul(pixel, fn.f2(0.5, 0.5)))
    tone = fn.steps(fn.hash(blotch, (27.13, 61.87)), 4)
    fine = fn.steps(fn.hash(pixel, (12.9898, 78.233)), 3)
    shade = fn.add(fn.mul(tone, fn.f1(0.75)), fn.mul(fine, fn.f1(0.25)))
    rock = fn.lerp(fn.colour("#18181a"), fn.colour("#5a5856"), shade)
    seam = fn.chance(fn.hash(pixel, (37.719, 83.113)), 0.1)
    return fn.result(fn.lerp(rock, fn.colour("#0c0c0e"), seam))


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
    functions = {name: pixel_function(*args) for name, args in BLOCKS.items()}
    functions["grass_block_side"] = side_function()
    functions["sand"] = sand_function()
    functions["gravel"] = gravel_function()
    functions["bedrock"] = bedrock_function()
    wanted = sys.argv[1:] or list(functions)
    unknown = [name for name in wanted if name not in functions]
    if unknown:
        sys.exit(f"unknown texture: {', '.join(unknown)}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            build(name, functions[name], Path(tmp))
