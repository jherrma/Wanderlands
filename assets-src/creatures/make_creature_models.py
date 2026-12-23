#!/usr/bin/env python3
"""Writes the 3D model of every creature from `creature_art.py` and `bird_art.py`.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Uses only the Python standard library.
Run it from anywhere:

    python3 assets-src/creatures/make_creature_models.py

It writes `assets/models/creatures/<look>.glb`: binary glTF 2.0, one file per look. One unit is one
block, y is up and the creature faces -z. The origin is on the ground in the middle of the drawn
length and of the width of the body. The top node has the name of the look; below it, each part is
a node that turns about its joint, and no node is turned or scaled at rest. The texture is in the
file; hostile creatures also have a picture of the pixels that shine in the dark.
"""

import json
import struct
import zlib
from pathlib import Path

from bird_art import BIRDS
from creature_art import FACES, GLOWS, MODELS

OUT = Path(__file__).resolve().parents[2] / "assets/models/creatures"

# For each face: its corners as (x, f, z) bits, from the top left of its picture, clockwise as the
# picture is seen from outside. The first row of the top is the edge nearest the nose.
QUADS = {
    "front": [(0, 1, 1), (1, 1, 1), (1, 1, 0), (0, 1, 0)],
    "back": [(1, 0, 1), (0, 0, 1), (0, 0, 0), (1, 0, 0)],
    "right": [(1, 1, 1), (1, 0, 1), (1, 0, 0), (1, 1, 0)],
    "left": [(0, 0, 1), (0, 1, 1), (0, 1, 0), (0, 0, 0)],
    "top": [(0, 1, 1), (1, 1, 1), (1, 0, 1), (0, 0, 1)],
    "bottom": [(0, 1, 0), (1, 1, 0), (1, 0, 0), (0, 0, 0)],
}
UV = [(0, 0), (1, 0), (1, 1), (0, 1)]
# Each box is this much larger, in pixels, than the one before it in the list, so that faces in one
# plane do not flicker.
GROW = .004


def png(rows):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    raw = b"".join(b"\0" + bytes(c for pixel in row for c in pixel) for row in rows)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def pack(pictures):
    """Puts the pictures on one sheet in shelves, tallest first, each with a rim of one pixel that
    repeats its edge. Returns the sheet and the place of each picture."""
    order = sorted(range(len(pictures)), key=lambda i: (-len(pictures[i]), -len(pictures[i][0]), i))
    best = None
    for width in range(32, 257, 16):
        if max(len(p[0]) for p in pictures) + 2 > width:
            continue
        places, x, y, shelf = {}, 0, 0, 0
        for i in order:
            h, w = len(pictures[i]) + 2, len(pictures[i][0]) + 2
            if x + w > width:
                x, y, shelf = 0, y + shelf, 0
            places[i] = (x + 1, y + 1)
            x, shelf = x + w, max(shelf, h)
        height = (y + shelf + 15) // 16 * 16
        size = (width * height, max(width, height))
        if best is None or size < best[0]:
            best = (size, width, height, places)
    _, width, height, places = best
    sheet = [[(0, 0, 0)] * width for _ in range(height)]
    for i, (px, py) in places.items():
        rows = pictures[i]
        h, w = len(rows), len(rows[0])
        for y in range(-1, h + 1):
            for x in range(-1, w + 1):
                sheet[py + y][px + x] = rows[min(max(y, 0), h - 1)][min(max(x, 0), w - 1)]
    return sheet, places


def extent(model):
    points = [p for box in model.boxes for p in box.corners()]
    return [min(p[i] for p in points) for i in range(3)], [max(p[i] for p in points) for i in range(3)]


def normal(p):
    a, b = ([p[i][k] - p[0][k] for k in range(3)] for i in (1, 2))
    n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    size = sum(c * c for c in n) ** .5
    return [c / size for c in n]


def build(model, middles):
    lo, hi = extent(model)
    scale = model.high / (hi[2] - lo[2])   # blocks per pixel, for the height of the game spec
    middle = middles[model.centre or model.key]

    def place(p):
        """Pixels (x, f, z) to blocks (x, y, z) of the model."""
        return [-p[0] * scale, (p[2] - lo[2]) * scale, -(p[1] - middle) * scale]

    kind = model.key.split("_")[0]
    pictures = [box.paint(face, f"{kind}{n}") for n, box in enumerate(model.boxes) for face in FACES]
    sheet, places = pack(pictures)
    width, height = len(sheet[0]), len(sheet)

    meshes = {part: ([], [], [], []) for part in model.joints}   # points, normals, uvs, triangles
    for n, box in enumerate(model.boxes):
        corners = [place(p) for p in box.corners(GROW * n)]
        origin = place(model.joints[box.part][1])
        points, normals, uvs, triangles = meshes[box.part]
        for k, face in enumerate(FACES):
            u, v = places[n * 6 + k]
            h, w = len(pictures[n * 6 + k]), len(pictures[n * 6 + k][0])
            quad = [corners[x | f << 1 | z << 2] for x, f, z in QUADS[face]]
            across = normal(quad)
            middle_of_box = [sum(c[i] for c in corners) / 8 for i in range(3)]
            outward = sum(across[i] * (quad[0][i] - middle_of_box[i]) for i in range(3)) > 0
            first = len(points)
            points += [[c[i] - origin[i] for i in range(3)] for c in quad]
            normals += [across if outward else [-c for c in across]] * 4
            uvs += [((u + s * w) / width, (v + t * h) / height) for s, t in UV]
            order = (0, 1, 2, 0, 2, 3) if outward else (0, 2, 1, 0, 3, 2)
            triangles += [first + i for i in order]

    blob, views, accessors = bytearray(), [], []

    def view(data, target=None):
        blob.extend(b"\0" * (-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)} | ({"target": target} if target else {}))
        blob.extend(data)
        return len(views) - 1

    def floats(rows, kind, limits=False):
        rows = [[round(c, 6) + 0.0 for c in row] for row in rows]
        packed = [struct.pack(f"<{len(row)}f", *row) for row in rows]
        accessor = {"bufferView": view(b"".join(packed), 34962), "componentType": 5126, "count": len(rows), "type": kind}
        if limits:
            stored = [struct.unpack("<3f", p) for p in packed]
            accessor |= {"min": [min(c) for c in zip(*stored)], "max": [max(c) for c in zip(*stored)]}
        accessors.append(accessor)
        return len(accessors) - 1

    nodes, gltf_meshes, index = [{"name": model.key, "children": []}], [], {None: 0}
    for part, (parent, joint) in model.joints.items():
        points, normals, uvs, triangles = meshes[part]
        if not points:
            raise SystemExit(f"{model.key}: the part {part} has no box")
        accessors_of = {"POSITION": floats(points, "VEC3", True), "NORMAL": floats(normals, "VEC3"),
                        "TEXCOORD_0": floats(uvs, "VEC2")}
        accessors.append({"bufferView": view(struct.pack(f"<{len(triangles)}H", *triangles), 34963),
                          "componentType": 5123, "count": len(triangles), "type": "SCALAR"})
        gltf_meshes.append({"name": part, "primitives": [
            {"attributes": accessors_of, "indices": len(accessors) - 1, "material": 0}]})
        # the top node is at the origin, so a part that hangs on it is placed from there
        base = place(model.joints[parent][1]) if parent else [0, 0, 0]
        index[part] = len(nodes)
        nodes.append({"name": part, "mesh": len(gltf_meshes) - 1,
                      "translation": [round(a - b, 6) + 0.0 for a, b in zip(place(joint), base)]})
        nodes[index[parent]].setdefault("children", []).append(index[part])

    images = [{"name": model.key, "mimeType": "image/png", "bufferView": view(png(sheet))}]
    material = {"name": model.key, "pbrMetallicRoughness": {
        "baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}}
    if any(pixel in GLOWS for row in sheet for pixel in row):
        glow = [[pixel if pixel in GLOWS else (0, 0, 0) for pixel in row] for row in sheet]
        images.append({"name": f"{model.key}_glow", "mimeType": "image/png", "bufferView": view(png(glow))})
        material |= {"emissiveTexture": {"index": 1}, "emissiveFactor": [.9, .9, .9]}
    blob.extend(b"\0" * (-len(blob) % 4))
    gltf = {
        "asset": {"version": "2.0", "generator": "Wanderlands make_creature_models.py",
                  "copyright": "Wanderlands contributors, GPL-3.0"},
        "scene": 0, "scenes": [{"name": model.key, "nodes": [0]}],
        "nodes": nodes, "meshes": gltf_meshes, "materials": [material],
        "textures": [{"sampler": 0, "source": i} for i in range(len(images))], "images": images,
        "samplers": [{"magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071}],
        "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}],
    }
    text = json.dumps(gltf, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    return (struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text
            + struct.pack("<I4s", len(blob), b"BIN\0") + blob)


def main():
    middles = {}
    for model in MODELS + BIRDS:
        lo, hi = extent(model)
        middles[model.key] = (lo[1] + hi[1]) / 2
    OUT.mkdir(parents=True, exist_ok=True)
    for model in MODELS + BIRDS:
        (OUT / f"{model.key}.glb").write_bytes(build(model, middles))


if __name__ == "__main__":
    main()
