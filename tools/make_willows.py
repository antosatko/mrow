"""Builds assets/props/tree-10.glb and tree-11.glb: weeping willows.

A short, thick trunk splits into limbs that arch up and out; leafy strands
hang from them nearly to the ground. The bark is that of tree.glb (ambientCG,
CC0); the strands are painted here. Each file has two primitives, bark and
alpha-tested leaves, stands on the origin and is in metres.

Usage (needs numpy and Pillow):
    python tools/make_willows.py

The game takes the willow species from the file names (`Species::of_model` in
crates/mrow-gameplay/src/terrain/vegetation.rs): keep the two in step.
"""

import io
import json
import math
import random
import struct
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

PROPS = Path(__file__).resolve().parent.parent / "assets" / "props"
UP = np.array([0.0, 1.0, 0.0])

# output name: height, seed, main limbs, strands
WILLOWS = {"tree-10": (9.5, 5, 7, 520), "tree-11": (7.6, 19, 6, 400)}

# The strand texture holds this many strands side by side.
STRANDS = 4


def unit(v):
    return v / max(np.linalg.norm(v), 1e-9)


def bark_images():
    """The bark colour and normal maps of tree.glb, as stored."""
    data = (PROPS / "tree.glb").read_bytes()
    length = struct.unpack("<I", data[12:16])[0]
    gltf = json.loads(data[20 : 20 + length])
    body = data[28 + length :]
    images = []
    for image in gltf["images"][:2]:
        view = gltf["bufferViews"][image["bufferView"]]
        start = view.get("byteOffset", 0)
        images.append((body[start : start + view["byteLength"]], image["mimeType"]))
    return images


def strand_image():
    """Hanging twigs with long, narrow leaves, top to bottom."""
    rng = random.Random(3)
    wide, tall, scale = 512, 1024, 2
    # Leaf colour right to the edges, so that mipmaps do not darken them.
    color = Image.new("RGB", (wide * scale, tall * scale), (112, 138, 62))
    mask = Image.new("L", color.size, 0)
    paint, cut = ImageDraw.Draw(color), ImageDraw.Draw(mask)
    lane = wide * scale / STRANDS
    for strand in range(STRANDS):
        phase = rng.random() * 6.3
        end = tall * scale * (0.9 + 0.09 * rng.random())

        def twig(y):
            sway = math.sin(y / (tall * scale) * 5.0 + phase) * lane * 0.07
            return lane * (strand + 0.5) + sway

        line = [(twig(y), y) for y in range(0, int(end), 24)]
        paint.line(line, fill=(104, 104, 52), width=7)
        cut.line(line, fill=255, width=7)
        y, side = 0.0, 1
        while y < end:
            size = lane * (0.29 + 0.15 * rng.random()) * (1.0 - 0.45 * y / end)
            lean = side * (0.42 + 0.35 * rng.random())
            along = np.array([math.sin(lean), math.cos(lean)])
            across = np.array([along[1], -along[0]])
            root = np.array([twig(y), y])
            half = size * 0.105
            leaf = [
                root,
                root + along * size * 0.3 + across * half,
                root + along * size * 0.65 + across * half * 0.8,
                root + along * size,
                root + along * size * 0.65 - across * half * 0.8,
                root + along * size * 0.3 - across * half,
            ]
            leaf = [tuple(p) for p in leaf]
            light = 0.8 + 0.4 * rng.random()
            shade = tuple(int(c * light) for c in (116, 146, 62))
            vein = tuple(min(255, int(c * 1.22)) for c in shade)
            paint.polygon(leaf, fill=shade)
            paint.line([leaf[0], leaf[3]], fill=vein, width=2)
            cut.polygon(leaf, fill=255)
            y += lane * (0.05 + 0.035 * rng.random())
            side = -side
    image = Image.merge("RGBA", (*color.split(), mask))
    # Averaged colour and mask apart: the colour runs on under the mask.
    image = image.resize((wide, tall), Image.LANCZOS)
    out = io.BytesIO()
    image.save(out, "PNG", optimize=True)
    return out.getvalue(), "image/png"


class Shape:
    """Triangles with normals and texture coordinates."""

    def __init__(self):
        self.points, self.normals, self.uvs, self.indices = [], [], [], []

    def tube(self, path, radii, sides):
        """A limb along `path`; the bark repeats about every metre and a half."""
        first, run = len(self.points), 0.0
        side = unit(np.cross(path[1] - path[0], np.array([0.31, 0.2, 0.93])))
        for i, (point, radius) in enumerate(zip(path, radii)):
            ahead = unit(path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)])
            side = unit(side - ahead * np.dot(side, ahead))
            other = np.cross(ahead, side)
            run += np.linalg.norm(point - path[max(i - 1, 0)])
            for step in range(sides + 1):
                angle = 2.0 * math.pi * step / sides
                out = side * math.cos(angle) + other * math.sin(angle)
                self.points.append(point + out * radius)
                self.normals.append(out)
                self.uvs.append((step / sides, run / 1.5))
        ring = sides + 1
        for i in range(len(path) - 1):
            for step in range(sides):
                a = first + i * ring + step
                self.indices += [a, a + 1, a + ring, a + 1, a + ring + 1, a + ring]

    def ribbon(self, path, wide, across, lane):
        """A strand's card along `path`, showing `lane` of the texture."""
        first, last = len(self.points), len(path) - 1
        for i, point in enumerate(path):
            for edge in (0, 1):
                self.points.append(point + across * wide * (edge - 0.5))
                self.normals.append(UP)
                self.uvs.append(((lane + edge) / STRANDS, i / last))
        for i in range(last):
            a = first + i * 2
            self.indices += [a, a + 2, a + 1, a + 1, a + 2, a + 3]


def arch(rng, start, turn, out, rise, steps):
    """A limb from `start` that climbs `rise` and reaches `out`, drooping
    toward its end."""
    heading = np.array([math.cos(turn), 0.0, math.sin(turn)])
    aside = np.array([-heading[2], 0.0, heading[0]])
    bend = (rng.random() - 0.5) * 0.5 * out
    path = []
    for i in range(steps + 1):
        t = i / steps
        up = rise * (math.sin(min(t * 1.22, 1.22) * math.pi / 2.0) if t < 1 else 0.94)
        # The outer ends hang over, so the crown is a dome.
        up -= rise * 0.3 * max(t - 0.55, 0.0) / 0.45 * (out > rise * 0.4)
        path.append(start + heading * out * t**1.25 + aside * bend * t * t + UP * up)
    return path


def willow(height, seed, limbs, strands):
    rng = random.Random(seed)
    bark, leaves = Shape(), Shape()
    fork = height * 0.24
    lean = np.array([rng.random() - 0.5, 0.0, rng.random() - 0.5]) * 0.5
    trunk = [
        np.array([0.0, -0.3, 0.0]),
        np.array([0.0, 0.25, 0.0]) + lean * 0.1,
        np.array([0.0, fork * 0.55, 0.0]) + lean * 0.5,
        np.array([0.0, fork, 0.0]) + lean,
        np.array([0.0, fork * 1.25, 0.0]) + lean * 1.3,
    ]
    girth = height * 0.036
    bark.tube(trunk, [girth * k for k in (1.6, 1.12, 0.92, 0.9, 0.35)], 10)

    # Where strands may hang from, with the way out there.
    perches = []
    for limb in range(limbs):
        turn = 2.0 * math.pi * (limb + 0.6 * rng.random()) / limbs
        inner = limb % 3 == 2
        out = height * (0.2 if inner else 0.36) * (0.85 + 0.3 * rng.random())
        rise = (height * (0.98 if inner else 0.84) - fork) * (0.92 + 0.08 * rng.random())
        main = arch(rng, trunk[3], turn, out, rise, 8)
        thick = girth * (0.42 + 0.14 * rng.random())
        bark.tube(main, [thick * (1.0 - 0.85 * i / 8) for i in range(9)], 7)
        perches += [(point, turn) for point in main[3:]]
        for _ in range(4):
            at = rng.randrange(3, 8)
            aside = turn + (rng.random() - 0.5) * 2.4
            twig = arch(
                rng, main[at], aside, height * (0.1 + 0.12 * rng.random()),
                height * (0.03 + 0.07 * rng.random()), 5,
            )
            bark.tube(twig, [thick * 0.34 * (1.0 - 0.8 * i / 5) for i in range(6)], 5)
            perches += [(point, aside) for point in twig[1:]]

    for strand in range(strands):
        perch, turn = perches[rng.randrange(len(perches))]
        a, b = rng.random() - 0.5, rng.random() - 0.5
        # Every third is short, spread wider and higher, to fill the crown.
        short = strand % 3 == 0
        spread = 0.12 if short else 0.08
        start = perch + np.array([a, 0.25 * rng.random(), b]) * height * spread
        # Outward from the trunk, over a little, then straight down.
        away = start * np.array([1.0, 0.0, 1.0])
        away = unit(away + np.array([math.cos(turn), 0.0, math.sin(turn)]) * 0.5)
        spin = (rng.random() - 0.5) * 1.4
        away = np.array(
            [
                away[0] * math.cos(spin) - away[2] * math.sin(spin),
                0.0,
                away[0] * math.sin(spin) + away[2] * math.cos(spin),
            ]
        )
        lowest = height * (0.07 + 0.34 * rng.random() ** 1.4)
        length = (start[1] - lowest) * (0.25 + 0.35 * rng.random() if short else 1.0)
        length = min(max(length, 1.2), height * 0.75)
        reach = 0.35 + 0.55 * rng.random()
        path = []
        for i in range(6):
            t = i / 5
            over = reach * (1.0 - math.exp(-4.0 * t))
            lift = 0.28 * math.sin(min(t * 5.0, 1.0) * math.pi)
            path.append(start + away * over + UP * (lift - length * t))
        facing = np.array([-away[2], 0.0, away[0]])
        turned = unit(facing + away * (rng.random() - 0.5) * 2.2)
        wide = 0.5 + 0.25 * rng.random()
        leaves.ribbon(path, wide, turned, rng.randrange(STRANDS))
        # A second card across the first gives the strand body from its edge.
        if strand % 2:
            crossed = np.array([-turned[2], 0.0, turned[0]])
            leaves.ribbon(path, wide, crossed, rng.randrange(STRANDS))
    return bark, leaves


def write(path, parts, images):
    body, views, accessors = bytearray(), [], []

    def view(data, target=None):
        while len(body) % 4:
            body.append(0)
        views.append({"buffer": 0, "byteOffset": len(body), "byteLength": len(data)})
        if target:
            views[-1]["target"] = target
        body.extend(data)
        return len(views) - 1

    def accessor(values, kind, dtype, component, target):
        array = np.array(values, dtype=dtype)
        entry = {
            "bufferView": view(array.tobytes(), target),
            "componentType": component,
            "count": len(array),
            "type": kind,
        }
        if kind == "VEC3":
            entry["min"] = [float(v) for v in array.min(axis=0)]
            entry["max"] = [float(v) for v in array.max(axis=0)]
        accessors.append(entry)
        return len(accessors) - 1

    pictures = [{"bufferView": view(data), "mimeType": kind} for data, kind in images]
    primitives = []
    for material, shape in enumerate(parts):
        primitives.append(
            {
                "attributes": {
                    "POSITION": accessor(shape.points, "VEC3", "<f4", 5126, 34962),
                    "NORMAL": accessor(shape.normals, "VEC3", "<f4", 5126, 34962),
                    "TEXCOORD_0": accessor(shape.uvs, "VEC2", "<f4", 5126, 34962),
                },
                "indices": accessor(shape.indices, "SCALAR", "<u4", 5125, 34963),
                "material": material,
            }
        )
    while len(body) % 4:
        body.append(0)
    gltf = {
        "asset": {"version": "2.0", "generator": "tools/make_willows.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "tree", "mesh": 0}],
        "meshes": [{"name": "tree", "primitives": primitives}],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(body)}],
        "images": pictures,
        "samplers": [{"magFilter": 9729, "minFilter": 9987}],
        "textures": [{"source": i, "sampler": 0} for i in range(len(pictures))],
        "materials": [
            {
                "name": "bark",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [0.62, 0.55, 0.42, 1],
                    "baseColorTexture": {"index": 0},
                    "metallicFactor": 0,
                    "roughnessFactor": 0.95,
                },
                "normalTexture": {"index": 1},
            },
            {
                "name": "leaves",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [0.36, 0.38, 0.33, 1],
                    "baseColorTexture": {"index": 2},
                    "metallicFactor": 0,
                    "roughnessFactor": 0.7,
                },
                "alphaMode": "MASK",
                "alphaCutoff": 0.4,
                "doubleSided": True,
            },
        ],
    }
    text = json.dumps(gltf, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    total = 12 + 8 + len(text) + 8 + len(body)
    path.write_bytes(
        struct.pack("<III", 0x46546C67, 2, total)
        + struct.pack("<II", len(text), 0x4E4F534A)
        + text
        + struct.pack("<II", len(body), 0x004E4942)
        + bytes(body)
    )


def main():
    images = [*bark_images(), strand_image()]
    for name, shape in WILLOWS.items():
        parts = willow(*shape)
        write(PROPS / f"{name}.glb", parts, images)
        triangles = sum(len(part.indices) // 3 for part in parts)
        print(f"wrote {name}.glb: {triangles} triangles")


if __name__ == "__main__":
    main()
