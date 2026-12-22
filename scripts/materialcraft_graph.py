"""Helpers that build a MaterialCraft graph and export its picture.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). A graph is one pixel processor and
one output, with no library nodes or bundled presets; `Function` writes the pixel processor's
function node by node. Used by `make_item_textures.py`. Needs `materialcraft-cli` (TOOLS.md,
MaterialCraft).
"""

import json
import shutil
import subprocess
from pathlib import Path

SIZE = 16  # game-mechanics/ART-STYLE.md: 16 by 16 pixels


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

    def result(self, output: int) -> dict:
        return {"nodes": self.nodes, "output": output}


def at_least(fn: Function, v: int, a: int) -> int:
    """1 where the whole number `v` (0 to 15) is at least `a`, else 0."""
    return fn.floor(fn.mul(fn.add(fn.sub(v, a), fn.f1(32.0)), fn.f1(1 / 32)))


def between(fn: Function, v: int, lo: float, hi: float) -> int:
    """1 where the whole number `v` lies in lo..=hi, else 0."""
    return fn.mul(at_least(fn, v, fn.f1(lo)), at_least(fn, fn.f1(hi), v))


def coords(fn: Function) -> tuple[int, int, int]:
    pixel = fn.pixel()
    x = fn.node("dot", [pixel, fn.f2(1.0, 0.0)])
    y = fn.node("dot", [pixel, fn.f2(0.0, 1.0)])
    return pixel, x, y


def cli(*args: str) -> str:
    return subprocess.run(
        ["materialcraft-cli", *args], check=True, capture_output=True, text=True
    ).stdout


def build(name: str, function: dict, tmp: Path, sources: Path, out: Path) -> None:
    empty, with_pp, with_fn, with_out = (tmp / f"{name}{i}.sbs" for i in range(4))
    source = sources / f"{name}.mcraft"
    cli("new", "empty", str(empty), "--size", str(SIZE), "--name", name)
    cli("run", str(empty), "graph.node.add", json.dumps({"def": "pixel_processor"}), "-o", str(with_pp))
    param = {"id": 1, "param": "function", "value": {"t": "function", "v": function}}
    cli("run", str(with_pp), "graph.node.param", json.dumps(param), "-o", str(with_fn))
    cli("run", str(with_fn), "graph.node.add", json.dumps({"def": "output"}), "-o", str(with_out))
    cli("run", str(with_out), "graph.connect", json.dumps({"from": 1, "to": 2}), "-o", str(source))
    export = tmp / f"{name}_export"
    export.mkdir()
    cli("export", str(source), str(export), "--format", "png", "--depth", "8", "--size", str(SIZE))
    shutil.copyfile(export / f"{name}_output.png", out / f"{name}.png")
    print(f"wrote {source} and {out / f'{name}.png'}")
