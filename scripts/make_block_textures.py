#!/usr/bin/env python3
"""Builds the dirt and grass block face textures with MaterialCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). For each block
it makes a MaterialCraft graph of our own (one pixel processor and one
output, no library nodes), saves it as the editable source
`assets-src/textures/blocks/<block>.mcraft`, and exports the 16 by 16 pixel
face texture `assets/textures/blocks/<block>.png` (game-mechanics/ART-STYLE.md).

The pixel processor gives every texture pixel one of four shades between a
dark and a light colour, picked by a fixed hash of the pixel's position, so
the same script always draws the same picture. Needs `materialcraft-cli`
(TOOLS.md, MaterialCraft). Run it from the repository root:

    python3 scripts/make_block_textures.py
"""

import json
import shutil
import subprocess
import tempfile
from pathlib import Path

SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face
SRC = Path("assets-src/textures/blocks")
OUT = Path("assets/textures/blocks")

# block: (dark colour, light colour, hash vector). Colours picked by hand.
BLOCKS = {
    "dirt": ("#5a3b24", "#8a6141", (12.9898, 78.233)),
    "grass_block": ("#3d6b28", "#6ea044", (39.3468, 11.1353)),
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


def cli(*args: str) -> str:
    return subprocess.run(
        ["materialcraft-cli", *args], check=True, capture_output=True, text=True
    ).stdout


def build(block: str, dark: str, light: str, key: tuple[float, float], tmp: Path) -> None:
    empty, with_pp, with_fn, with_out = (tmp / f"{block}{i}.sbs" for i in range(4))
    source = SRC / f"{block}.mcraft"
    cli("new", "empty", str(empty), "--size", str(SIZE), "--name", block)
    cli("run", str(empty), "graph.node.add", json.dumps({"def": "pixel_processor"}), "-o", str(with_pp))
    param = {"id": 1, "param": "function", "value": {"t": "function", "v": pixel_function(dark, light, key)}}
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
    with tempfile.TemporaryDirectory() as tmp:
        for name, (dark, light, key) in BLOCKS.items():
            build(name, dark, light, key, Path(tmp))
