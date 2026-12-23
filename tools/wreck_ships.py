"""Makes derelicts of the finished ships: assets/ships/president-masaryk-wreck.glb
and omd-wreck.glb from president-masaryk.glb and omd.glb, which stay as they are.

It works on the triangles in the files, so it needs neither Blender nor the
source textures. Plating and decks are torn open over bare frames, masts and
funnels broken, rails bent, fittings lost, and every texture is repainted.
Nodes keep their names, places and axes, but some mines and flags are gone.
Places are (x to starboard, y to the bow, z up), waterline at height 0.

Usage (needs numpy and Pillow, from the repository root):
    python tools/wreck_ships.py [masaryk] [omd]
"""

import io
import json
import math
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

SHIPS = Path(__file__).resolve().parent.parent / "assets" / "ships"
F = np.float32


# ---- Noise and colour ----

def noise(p, size, seed=0, octaves=4):
    """Smooth noise about 0, mostly within -1..1, at points (..., 3)."""
    table = np.random.default_rng(seed).uniform(-1, 1, 1 << 16).astype(F)
    total, weight, amount = 0.0, 0.0, 1.0
    for octave in range(octaves):
        q = np.asarray(p, F) / size * 2**octave + 17.3 * octave
        cell = np.floor(q).astype(np.int64)
        t = q - cell
        t = t * t * (3 - 2 * t)
        value = 0.0
        for corner in range(8):
            at = [(corner >> a) & 1 for a in range(3)]
            key = sum((cell[..., a] + at[a]) * k for a, k in enumerate((73856093, 19349663, 83492791)))
            share = np.prod([t[..., a] if at[a] else 1 - t[..., a] for a in range(3)], axis=0)
            value = value + table[(key ^ (key >> 13)) & 0xFFFF] * share
        total = total + value * amount
        weight += amount * amount
        amount *= 0.55
    return (total / math.sqrt(weight) * 1.9).astype(F)


def step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def linear(c):
    c = np.asarray(c, F)
    return np.where(c <= 0.04045, c / 12.92, ((np.maximum(c, 0.04045) + 0.055) / 1.055) ** 2.4).astype(F)


def srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 0.0031308) ** (1 / 2.4) - 0.055).astype(F)


DARK_RUST, RUST, ORANGE = linear((0.19, 0.105, 0.07)), linear((0.345, 0.19, 0.115)), linear((0.5, 0.285, 0.145))
SOOT, SLIME, WEED = linear((0.07, 0.07, 0.06)), linear((0.2, 0.25, 0.13)), linear((0.12, 0.155, 0.085))
PALLOR, LIME, ROT = np.array((0.86, 1.0, 0.84), F), linear((0.72, 0.73, 0.66)), linear((0.13, 0.115, 0.09))
VENOM = linear((0.3, 0.42, 0.1))


class Paint:
    """Colour, roughness, metal and height of one image, row 0 on top."""

    def __init__(self, colour, orm, metres):
        self.colour, self.rough, self.metal = colour.copy(), orm[..., 1].copy(), orm[..., 2].copy()
        self.shape = colour.shape[:2]
        self.height = np.zeros(self.shape, F)
        # Metres to a pixel, across and down.
        self.metres = metres

    def lay(self, mask, colour, rough=None, metal=0.0):
        mask = np.clip(mask, 0, 1)
        self.colour += (np.asarray(colour, F) - self.colour) * mask[..., None]
        if rough is not None:
            self.rough += (rough - self.rough) * mask
            self.metal += (metal - self.metal) * mask

    def rust(self, mask, tone):
        """Rust as far as `mask` says, from dark to orange by `tone` (0..1)."""
        t = np.clip(tone, 0, 1)[..., None]
        look = np.where(t < 0.6, DARK_RUST + (RUST - DARK_RUST) * t / 0.6, RUST + (ORANGE - RUST) * (t - 0.6) / 0.4)
        self.lay(mask, look, 0.95)

    def images(self, normal=None, bump=1.0):
        h = self.height * bump
        dx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / (2 * self.metres[0])
        dy = (np.roll(h, 1, 0) - np.roll(h, -1, 0)) / (2 * self.metres[1])
        n = np.stack([-dx, -dy, np.ones_like(h)], 2)
        if normal is not None:
            old = normal * 2 - 1
            n[..., :2] += old[..., :2] / np.maximum(old[..., 2:], 0.3)
        n /= np.linalg.norm(n, axis=2, keepdims=True)
        orm = np.stack([np.ones_like(h), np.clip(self.rough, 0.1, 1), np.clip(self.metal, 0, 1)], 2)
        return srgb(self.colour), orm, n * 0.5 + 0.5


def grid(shape, metres, size, seed, stretch=1.0, octaves=5, rough=0.55):
    """Seamless noise over an image, lumps `size` metres across."""
    random, out, amount, weight = np.random.default_rng(seed), np.zeros(shape, F), 1.0, 0.0
    for o in range(octaves):
        cells = [max(2, round(n * m / (size * s) * 2**o)) for n, m, s in ((shape[0], metres[1], stretch), (shape[1], metres[0], 1.0))]
        if cells[0] > shape[0] or cells[1] > shape[1]:
            break
        small = np.pad(random.standard_normal(cells).astype(F), 2, mode="wrap")
        sy, sx = shape[0] / cells[0], shape[1] / cells[1]
        big = Image.fromarray(small).resize((shape[1], shape[0]), Image.BICUBIC, box=(2, 2, 2 + cells[1], 2 + cells[0]))
        out += np.asarray(big) * amount
        weight += amount * amount
        amount *= rough
    return out / max(float(out.std()), 1e-6)


# ---- Triangles ----

class Soup:
    """Loose triangles: places, normals and texture places, (n, 3, ...)."""

    def __init__(self, p, n, t):
        self.p, self.n, self.t = (np.asarray(a, F) for a in (p, n, t))

    def __len__(self):
        return len(self.p)

    def pick(self, mask):
        return Soup(self.p[mask], self.n[mask], self.t[mask])

    @staticmethod
    def join(soups):
        soups = [s for s in soups if len(s)]
        return Soup(*(np.concatenate([getattr(s, k) for s in soups]) for k in "pnt")) if soups else Soup(np.zeros((0, 3, 3)), np.zeros((0, 3, 3)), np.zeros((0, 3, 2)))

    def islands(self):
        """What hangs together: a number for each triangle, and each one's box."""
        _, key = np.unique(np.round(self.p.reshape(-1, 3), 3), axis=0, return_inverse=True)
        tri = key.reshape(-1, 3)
        label = np.arange(tri.max() + 1)
        while True:
            low = label[tri].min(1)
            new = label.copy()
            np.minimum.at(new, tri.ravel(), np.repeat(low, 3))
            new = new[new]
            if (new == label).all():
                break
            label = new
        _, own = np.unique(label[tri[:, 0]], return_inverse=True)
        low, high = np.full((own.max() + 1, 3), 1e9), np.full((own.max() + 1, 3), -1e9)
        np.minimum.at(low, own, self.p.min(1))
        np.maximum.at(high, own, self.p.max(1))
        return own, low, high

    def split(self, times=1):
        """Each triangle in four, `times` over."""
        out = self
        for _ in range(times):
            made = []
            for a in (out.p, out.n, out.t):
                m = (a + np.roll(a, -1, 1)) / 2
                made.append(np.concatenate([np.stack(c, 1) for c in ((a[:, 0], m[:, 0], m[:, 2]), (m[:, 0], a[:, 1], m[:, 1]), (m[:, 2], m[:, 1], a[:, 2]), (m[:, 0], m[:, 1], m[:, 2]))]))
            out = Soup(*made)
        return out

    def fine(self, longest):
        """Split until no edge is longer than `longest`."""
        done, rest = [], self
        while len(rest):
            long = np.linalg.norm(rest.p - np.roll(rest.p, -1, 1), axis=2).max(1) > longest
            done.append(rest.pick(~long))
            rest = rest.pick(long)
            if len(rest):
                rest = rest.split()
        return Soup.join(done)

    def clip(self, value):
        """The part where `value`, one for each corner, is above 0."""
        up = value > 0
        count = up.sum(1)
        out = [self.pick(count == 3)]
        for n in (1, 2):
            some = np.where(count == n)[0]
            if not len(some):
                continue
            # The odd corner first.
            odd = up[some] if n == 1 else ~up[some]
            order = (odd.argmax(1)[:, None] + np.arange(3)) % 3
            row = np.arange(len(some))[:, None]
            v = value[some][row, order]
            cut = [(v[:, 0] / (v[:, 0] - v[:, k]))[:, None] for k in (1, 2)]
            parts = []
            for a in (self.p, self.n, self.t):
                a = a[some][row, order]
                b, c = (a[:, 0] + (a[:, k] - a[:, 0]) * cut[k - 1] for k in (1, 2))
                parts.append(([(a[:, 0], b, c)] if n == 1 else [(b, a[:, 1], a[:, 2]), (b, a[:, 2], c)]))
            out += [Soup(*(np.stack(parts[k][i], 1) for k in range(3))) for i in range(len(parts[0]))]
        return Soup.join(out)

    def turn(self, axis, angle, about):
        """Turned `angle` degrees about an axis through a point."""
        x, y, z = np.asarray(axis, float) / np.linalg.norm(axis)
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        cross = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
        m = (np.eye(3) * c + (1 - c) * np.outer((x, y, z), (x, y, z)) + s * cross).T.astype(F)
        return Soup((self.p - np.asarray(about, F)) @ m + np.asarray(about, F), self.n @ m, self.t)

    def moved(self, by):
        return Soup(self.p + np.asarray(by, F), self.n, self.t)


def flat(points, faces, tile=1.0):
    """Triangles from corners, with their texture laid on by facing."""
    p = np.asarray(points, F)[np.asarray(faces)]
    n = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    side = np.abs(n).argmax(1)
    pairs = np.array([(1, 2), (0, 2), (0, 1)])[side]
    row, col = np.arange(len(p))[:, None], np.arange(3)[None]
    t = np.stack([p[row, col, pairs[:, k, None]] for k in (0, 1)], 2) / tile
    return Soup(p, np.repeat(n[:, None], 3, 1), t)


def bar(a, b, wide, deep, up=(0, 0, 1)):
    a, b = np.asarray(a, float), np.asarray(b, float)
    along = (b - a) / max(np.linalg.norm(b - a), 1e-9)
    side = np.cross(along, up)
    if np.linalg.norm(side) < 0.05:
        side = np.cross(along, (0, 1, 0.01))
    side /= np.linalg.norm(side)
    top = np.cross(side, along)
    points = [e + s * side * wide / 2 + t * top * deep / 2 for e in (a, b) for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    quads = [(3, 2, 1, 0), (4, 5, 6, 7)] + [(i, (i + 1) % 4, (i + 1) % 4 + 4, i + 4) for i in range(4)]
    return flat(points, [t for q in quads for t in ((q[0], q[1], q[2]), (q[0], q[2], q[3]))])


def cable(path, radius):
    return Soup.join([bar(a, b, radius * 2, radius * 2) for a, b in zip(path, path[1:])])


def hang(random, at, length, wide=0.05):
    """A strand of weed or rag that hangs from `at`."""
    parts = []
    for turn in (0, 1):
        a = random.uniform(0, math.pi) + turn * math.pi / 2
        across = np.array((math.cos(a), math.sin(a), 0)) * wide / 2
        rows, sway = [], np.zeros(3)
        for i in range(5):
            s = i / 4
            sway = sway + np.array((*random.normal(0, 0.018, 2), 0))
            middle = np.asarray(at) + sway - np.array((0, 0, length * s))
            width = across * (1 - s) ** 0.6 * (1 + random.uniform(-0.4, 0.4))
            rows += [middle - width, middle + width]
        parts.append(flat(rows, [t for i in range(4) for t in ((2 * i, 2 * i + 1, 2 * i + 3), (2 * i, 2 * i + 3, 2 * i + 2))], 0.4))
    return Soup.join(parts)


# ---- The files ----

TYPES = {5126: F, 5123: np.uint16, 5125: np.uint32}
# glTF's axes to a ship's, and back.
def ship(a):
    return np.stack([a[..., 0], -a[..., 2], a[..., 1]], -1)


def gltf(a):
    return np.stack([a[..., 0], a[..., 2], -a[..., 1]], -1)


class Model:
    """A glTF file as `meshes`: for each, a `Soup` by material name."""

    def __init__(self, path):
        data = path.read_bytes()
        size = struct.unpack("<I", data[12:16])[0]
        self.json = json.loads(data[20 : 20 + size])
        self.data = data[20 + size + 8 :]
        self.names = [m["name"].split(".")[0] if not m["name"].startswith("baked") else m["name"] for m in self.json["materials"]]
        self.meshes = []
        for mesh in self.json["meshes"]:
            parts = {}
            for prim in mesh["primitives"]:
                index = self.read(prim["indices"]).ravel().reshape(-1, 3)
                p, n, t = (self.read(prim["attributes"][k])[index] for k in ("POSITION", "NORMAL", "TEXCOORD_0"))
                parts[self.names[prim["material"]]] = Soup(ship(p), ship(n), t)
            self.meshes.append(parts)
        self.nodes = {n["name"]: n for n in self.json["nodes"]}
        self.looks, self.glow = {}, {}

    def read(self, index):
        a = self.json["accessors"][index]
        view = self.json["bufferViews"][a["bufferView"]]
        wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[a["type"]]
        start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        return np.frombuffer(self.data, TYPES[a["componentType"]], a["count"] * wide, start).reshape(-1, wide)

    def picture(self, material, kind):
        """One of a material's images, its values from 0 to 1."""
        m = self.json["materials"][self.names.index(material)]
        ref = m["normalTexture"] if kind == "normal" else m["pbrMetallicRoughness"]["baseColorTexture" if kind == "colour" else "metallicRoughnessTexture"]
        view = self.json["bufferViews"][self.json["images"][self.json["textures"][ref["index"]]["source"]]["bufferView"]]
        raw = self.data[view["byteOffset"] : view["byteOffset"] + view["byteLength"]]
        pixels = np.asarray(Image.open(io.BytesIO(raw)).convert("RGB"), F) / 255
        return linear(pixels) if kind == "colour" else pixels

    def mesh(self, node):
        return self.meshes[self.nodes[node]["mesh"]]

    def tilt(self, node, axis, angle):
        """Turns a node further, about an axis of its own (ship's axes)."""
        half = math.radians(angle) / 2
        x, y, z = gltf(np.asarray(axis, float) / np.linalg.norm(axis)) * math.sin(half)
        w = math.cos(half)
        a, b, c, d = self.nodes[node].get("rotation", (0, 0, 0, 1))
        self.nodes[node]["rotation"] = [float(v) for v in (d * x + a * w + b * z - c * y, d * y - a * z + b * w + c * x, d * z + a * y - b * x + c * w, d * w - a * x - b * y - c * z)]

    def drop(self, node):
        self.nodes[node]["gone"] = True

    def write(self, path):
        blob, out = bytearray(), {"asset": {"version": "2.0", "generator": "tools/wreck_ships.py"}, "scene": 0}
        views, accessors, images = [], [], []

        def store(raw, target=None):
            blob.extend(b"\0" * (-len(blob) % 4))
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw), **({"target": target} if target else {})})
            blob.extend(raw)
            return len(views) - 1

        used_meshes, used_looks, meshes, count = {}, {}, [], 0
        keep = [n for n in self.json["nodes"] if not n.get("gone")]
        place = {id(n): i for i, n in enumerate(keep)}
        nodes = []
        for node in keep:
            new = {k: v for k, v in node.items() if k not in ("children", "mesh")}
            children = [place[id(c)] for c in (self.json["nodes"][i] for i in node.get("children", [])) if id(c) in place]
            if children:
                new["children"] = children
            if "mesh" in node:
                if node["mesh"] not in used_meshes:
                    prims = []
                    for name, soup in self.meshes[node["mesh"]].items():
                        if not len(soup):
                            continue
                        # Slivers may have lost their normals.
                        size = np.linalg.norm(soup.n, axis=2, keepdims=True)
                        way = np.where(size > 1e-3, soup.n / np.maximum(size, 1e-3), np.array((0, 0, 1), F))
                        rows = np.concatenate([gltf(soup.p), gltf(way), soup.t], 2).reshape(-1, 8).astype(F)
                        _, first, index = np.unique(np.round(rows, 4), axis=0, return_index=True, return_inverse=True)
                        rows = rows[first]
                        tri = index.reshape(-1, 3)
                        tri = tri[(tri[:, 0] != tri[:, 1]) & (tri[:, 1] != tri[:, 2]) & (tri[:, 2] != tri[:, 0])]
                        count += len(tri)
                        short = len(rows) < 65535
                        attributes = {}
                        for key, a, kind in (("POSITION", rows[:, :3], "VEC3"), ("NORMAL", rows[:, 3:6] / np.maximum(np.linalg.norm(rows[:, 3:6], axis=1, keepdims=True), 1e-9), "VEC3"), ("TEXCOORD_0", rows[:, 6:], "VEC2")):
                            accessors.append({"bufferView": store(a.astype(F).tobytes(), 34962), "componentType": 5126, "count": len(a), "type": kind})
                            if key == "POSITION":
                                accessors[-1].update(min=[float(v) for v in a.min(0)], max=[float(v) for v in a.max(0)])
                            attributes[key] = len(accessors) - 1
                        accessors.append({"bufferView": store(tri.astype(np.uint16 if short else np.uint32).tobytes(), 34963), "componentType": 5123 if short else 5125, "count": tri.size, "type": "SCALAR"})
                        look = used_looks.setdefault(name, len(used_looks))
                        prims.append({"attributes": attributes, "indices": len(accessors) - 1, "material": look})
                    used_meshes[node["mesh"]] = len(meshes)
                    meshes.append({"name": node["name"], "primitives": prims})
                new["mesh"] = used_meshes[node["mesh"]]
            nodes.append(new)
        materials, shared = [], {}
        for name in used_looks:
            made = []
            for kind, pixels in zip(("color", "orm", "normal"), self.looks[name]):
                held = io.BytesIO()
                Image.fromarray((np.clip(pixels, 0, 1) * 255 + 0.5).astype(np.uint8)).save(held, "JPEG", quality=84, subsampling=0 if kind == "normal" else 2)
                raw = held.getvalue()
                if raw not in shared:
                    shared[raw] = len(images)
                    images.append({"bufferView": store(raw), "mimeType": "image/jpeg", "name": f"{name}-{kind}"})
                made.append({"index": shared[raw]})
            materials.append({"name": name, "doubleSided": True, "normalTexture": made[2], "pbrMetallicRoughness": {"baseColorTexture": made[0], "metallicRoughnessTexture": made[1]}})
            if name in self.glow:
                materials[-1]["emissiveFactor"] = list(self.glow[name])
        blob.extend(b"\0" * (-len(blob) % 4))
        children = {c for n in nodes for c in n.get("children", [])}
        out.update(scenes=[{"nodes": [i for i in range(len(nodes)) if i not in children]}], nodes=nodes, meshes=meshes, materials=materials, textures=[{"sampler": 0, "source": i} for i in range(len(images))], images=images, samplers=[{"magFilter": 9729, "minFilter": 9987}], accessors=accessors, bufferViews=views, buffers=[{"byteLength": len(blob)}])
        text = json.dumps(out, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        path.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
        if "-v" in sys.argv:
            total = {}
            for index in used_meshes:
                for name, soup in self.meshes[index].items():
                    total[name] = total.get(name, 0) + len(soup)
            print(total, {i["name"]: views[i["bufferView"]]["byteLength"] // 1024 for i in images})
        print(f"wrote {path.name}: {len(nodes)} nodes, {count} triangles, {path.stat().st_size // 1024} KiB")


# ---- Breaking things ----

def drop(mesh, names, test):
    """Takes away the loose parts whose box (low, high) passes `test`."""
    for name in names:
        if name in mesh and len(mesh[name]):
            own, low, high = mesh[name].islands()
            gone = np.array([bool(test(a, b)) for a, b in zip(low, high)])
            mesh[name] = mesh[name].pick(~gone[own])


def change(mesh, names, test, how):
    """Changes the loose parts whose box passes `test`."""
    for name in names:
        if name in mesh and len(mesh[name]):
            own, low, high = mesh[name].islands()
            some = np.array([bool(test(a, b)) for a, b in zip(low, high)])[own]
            if some.any():
                mesh[name] = Soup.join([mesh[name].pick(~some), how(mesh[name].pick(some))])


def snap(height, axis, angle, ragged=0.1, shift=(0, 0, 0), seed=5):
    """Breaks an upright thing at `height`; what is over it falls over."""

    def how(soup):
        near = (soup.p[..., 2].min(1) < height + 0.4) & (soup.p[..., 2].max(1) > height - 0.4)
        soup = Soup.join([soup.pick(~near), soup.pick(near).fine(0.16)])
        edge = soup.p[..., 2] - height - noise(soup.p, 0.22, seed, 2) * ragged
        low, high = soup.clip(-edge), soup.clip(edge)
        if not len(high):
            return low
        foot = high.p.reshape(-1, 3)
        middle = foot[foot[:, 2] < height + 0.4].mean(0) if (foot[:, 2] < height + 0.4).any() else foot.mean(0)
        middle[2] = height
        return Soup.join([low, high.turn(axis, angle, middle).moved(shift)])

    return how


def lean(foot, x, y):
    """Leans things over by so much for each metre over `foot`."""

    def how(soup):
        up = np.maximum(soup.p[..., 2] - foot, 0)
        return Soup(soup.p + np.stack([up * x, up * y, -up * (x * x + y * y) / 2], -1), soup.n, soup.t)

    return how


class Tear:
    """A ragged hole round (y, z) on one side of the hull, or (y, x) in a deck."""

    def __init__(self, side, y, across, long, high, seed, boards=0.0):
        self.side, self.y, self.across, self.long, self.high, self.seed, self.boards = side, y, across, long, high, seed, boards

    def away(self, along, over):
        """Under 0 within the hole, about 1 half its size outside it."""
        y = along - self.y
        if self.boards:
            # Each board has broken off at a place of its own.
            row = np.floor(over / self.boards)
            y = y + noise(np.stack([row * 3.7, row * 0, row * 0], -1), 1.0, self.seed, 1) * self.long * 0.45
        q = np.stack([along, over, np.zeros_like(along)], -1)
        off = np.hypot(y / self.long, (over - self.across) / self.high)
        return off - 1 + noise(q, self.high * 1.3, self.seed, 4) * (0.16 if self.boards else 0.3)


def tear(mesh, name, holes, over, curl=0.05):
    """Opens `holes` in a surface; `over` gives its height or its breadth."""
    soup = mesh[name]
    for hole in holes:
        y, o = soup.p[..., 1], over(soup.p)
        reach = 2.0
        near = (y.max(1) > hole.y - hole.long * reach) & (y.min(1) < hole.y + hole.long * reach) & (o.max(1) > hole.across - hole.high * reach) & (o.min(1) < hole.across + hole.high * reach)
        # Not the ends of the hull, which stand across it.
        near &= np.abs(soup.n[..., 1]).min(1) < 0.8
        if hole.side:
            near &= soup.p[..., 0].mean(1) * hole.side > 0
        if not near.any():
            continue
        part, fine = soup.pick(near), []
        while len(part):
            # Small triangles only where the edge may run.
            size = np.linalg.norm(part.p - np.roll(part.p, -1, 1), axis=2).max(1)
            middle = part.p.mean(1, keepdims=True)
            away = hole.away(middle[..., 1], over(middle))[:, 0]
            split = (size > 0.09) & (np.abs(away) < 0.45 + size / hole.high * 0.8)
            fine.append(part.pick(~split))
            part = part.pick(split)
            if len(part):
                part = part.split()
        part = Soup.join(fine)
        part = part.clip(hole.away(part.p[..., 1], over(part.p)))
        away = hole.away(part.p[..., 1], over(part.p))
        # The edges have rusted thin, and curl.
        bend = curl * step(0.35, 0, away) * (0.3 + noise(part.p, 0.25, hole.seed + 1, 2))
        part.p = part.p + part.n * bend[..., None]
        soup = Soup.join([soup.pick(~near), part])
    mesh[name] = soup


def frames(soup, places, inset=0.07, wide=0.05, deep=0.11, stop=99.0):
    """The hull's bare ribs, from cuts across its skin at `places`."""
    out = []
    middle = np.array((0.0, 0.0, 0.4))
    for y in places:
        value = soup.p[..., 1] - y
        for tri, v in zip(soup.p, value):
            up = v > 0
            if up.all() or not up.any():
                continue
            ends = []
            for i in range(3):
                j = (i + 1) % 3
                if up[i] != up[j]:
                    ends.append(tri[i] + (tri[j] - tri[i]) * v[i] / (v[i] - v[j]))
            a, b = (e.astype(float) for e in ends)
            if np.linalg.norm(b - a) < 0.02 or max(a[2], b[2]) > stop:
                continue
            normal = np.cross(b - a, (0, 1, 0))
            normal /= np.linalg.norm(normal)
            if normal @ (middle - (a + b) / 2 * (1, 0, 1)) < 0:
                normal = -normal
            a, b = (e + normal * (inset + deep / 2) for e in (a, b))
            out.append(bar(a, b, wide, deep, normal))
    return Soup.join(out)


def cloth(corner, across, down, seed, holes=0.35):
    """Rotten canvas that hangs from an edge, torn from below."""
    n = 26
    s, t = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, n), indexing="ij")
    corner, across, down = (np.asarray(v, float) for v in (corner, across, down))
    out = np.cross(across, down)
    out /= np.linalg.norm(out)
    p = corner + across * (s * (1 - 0.1 * t))[..., None] + down * (t + 0.07 * np.sin(s * math.pi) * (1 - t))[..., None]
    p = p + out * (0.13 * t * np.sin(s * 15 + seed) + 0.06 * noise(np.stack([s, t, s * 0], -1), 0.3, seed))[..., None]
    at = np.arange(n * n).reshape(n, n)
    a, b, c, d = at[:-1, :-1].ravel(), at[1:, :-1].ravel(), at[1:, 1:].ravel(), at[:-1, 1:].ravel()
    soup = flat(p.reshape(-1, 3), np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]))
    uv = np.stack([s, t], -1).reshape(-1, 2)
    soup.t = uv[np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])].astype(F)
    q = np.concatenate([soup.t * (9, 1.6), np.zeros((*soup.t.shape[:2], 1))], -1)
    keep = 1.05 - soup.t[..., 1] + noise(q, 1.0, seed + 3) * holes - 0.25
    pits = noise(np.concatenate([soup.t, soup.t[..., :1] * 0], -1), 0.16, seed + 7, 2) + 1.05 - 0.4 * soup.t[..., 1]
    return soup.clip(np.where(soup.t[..., 1] < 0.03, 1.0, np.minimum(keep, pits)))


def limp(soup, seed):
    """A flag that hangs from its staff in rags."""
    soup = soup.split(2)
    s = -soup.p[..., 1] / max(float(-soup.p[..., 1].min()), 1e-6)
    p = soup.p.copy()
    p[..., 1] *= 0.42
    p[..., 0] = 0.1 * s * np.sin(s * 9 + soup.p[..., 2] * 2)
    p[..., 2] -= 0.75 * s**1.3
    q = np.stack([s * 1.5, soup.p[..., 2] * 7, s * 0], -1)
    return Soup(p, soup.n, soup.t).clip(np.where(s < 0.04, 1.0, np.minimum(0.8 - s + noise(q, 1.0, seed) * 0.3, noise(soup.p, 0.22, seed + 1, 2) + 1.1)))


# ---- Painting ----

def tiled(model, name, seed, rust=0.75, tint=1.0, metres=2.3):
    """A repeating surface under old rust."""
    colour, orm, normal = (model.picture(name, k) for k in ("colour", "orm", "normal"))
    shape = colour.shape[:2]
    m = (metres / shape[1], metres / shape[0])
    paint = Paint(colour * tint * PALLOR, orm, m)
    big, small, tone = (grid(shape, m, size, seed + i) for i, size in enumerate((0.7, 0.12, 0.3)))
    spread = big + small * 0.35
    mask = step(-0.12, 0.12, spread - np.quantile(spread, 1 - rust))
    paint.rust(mask, 0.42 + tone * 0.2 + small * 0.1)
    paint.lay(step(0.9, 1.8, grid(shape, m, 0.4, seed + 5)) * 0.6, SOOT)
    paint.height = (1 - mask) * 0.002 + small * mask * 0.0007
    return paint.images(normal)


def plain(shape, metres, base, seed, vary=0.35, rough=0.95, bump=0.001):
    m = (metres / shape[1], metres / shape[0])
    big, small = grid(shape, m, metres / 3, seed), grid(shape, m, metres / 12, seed + 1)
    colour = np.asarray(base, F) * np.clip(1 + vary * (big * 0.6 + small * 0.4), 0.15, 3)[..., None]
    paint = Paint(colour, np.dstack([np.ones(shape, F), np.full(shape, rough, F), np.zeros(shape, F)]), m)
    paint.height = small * bump
    return paint


class Sheet:
    """One image for the whole hull or deck: along the ship from `y0` to
    `y1`, over from `low` to `high`. A hull has starboard in the upper half
    and port in the lower; `ends` leaves room for its ends."""

    def __init__(self, y0, y1, low, high, size, halves):
        self.y0, self.y1, self.low, self.high, self.halves = y0, y1, low, high, halves
        self.wide, self.tall = size
        self.metres = ((y1 - y0) / self.wide, (high - low) * halves / self.tall)
        y = y0 + (np.arange(self.wide) + 0.5) * self.metres[0]
        rows = self.tall // halves
        over = high - (np.arange(rows) + 0.5) * self.metres[1]
        self.y = np.broadcast_to(y.astype(F), (self.tall, self.wide))
        self.over = np.broadcast_to(np.tile(over.astype(F), halves)[:, None], (self.tall, self.wide))

    def place(self, soup, breadth=3.2):
        """Lays `soup` on the image."""
        y, over = soup.p[..., 1].copy(), soup.p[..., 2 if self.halves == 2 else 0]
        port = np.zeros(len(soup), bool)
        if self.halves == 2:
            end = np.abs(soup.n[..., 1]).min(1) > 0.8
            y[end] = self.y0 + breadth + soup.p[..., 0][end]
            port = (soup.p[..., 0].mean(1) < 0) & ~end
        v = (self.high - over) / (self.high - self.low) / self.halves + port[:, None] / self.halves
        soup.t = np.stack([(y - self.y0) / (self.y1 - self.y0), v], -1).astype(F)

    def old(self, model, name, long, low, high):
        """The ship's own paint, as it lay there."""
        made = []
        for kind in ("colour", "orm", "normal"):
            image = model.picture(name, kind)
            h, w = image.shape[:2]
            made.append(image[(np.floor((1 - (self.over - low) / high) * h).astype(int)) % h, np.floor(self.y / long * w).astype(int) % w])
        return made

    def noise(self, size, seed, stretch=1.0, octaves=6):
        return grid((self.tall, self.wide), self.metres, size, seed, stretch, octaves)

    def runs(self, spots, seed):
        """What has run down from (side, y, z, breadth, length, strength)."""
        out, random = np.zeros((self.tall, self.wide), F), np.random.default_rng(seed)
        rows = self.tall // self.halves
        for side, y, z, breadth, length, strength in spots:
            half = 1 if side < 0 and self.halves == 2 else 0
            top = int(np.clip((self.high - z) / self.metres[1], 0, rows - 1))
            low = int(np.clip((self.high - z + length * 2.2) / self.metres[1], top + 1, rows))
            c0, c1 = (int(np.clip((y - self.y0 + s * breadth * 3.2) / self.metres[0], 0, self.wide - 1)) for s in (-1, 1))
            down = np.arange(low - top)[:, None] * self.metres[1]
            wander = np.cumsum(random.normal(0, 0.0011, low - top))[:, None]
            x = self.y[0, c0 : c1 + 1][None] - y - wander
            run = strength * np.exp(-down / length) * np.exp(-((x / (breadth * (0.55 + 0.45 * np.exp(-down / length)))) ** 2))
            piece = out[half * rows + top : half * rows + low, c0 : c1 + 1]
            np.maximum(piece, run, out=piece)
        return out


def steel_side(model, sheet, lights, holes, seed, fang=None):
    colour, orm, normal = sheet.old(model, "side", 12.0, -1.2, 3.6)
    y, z = sheet.y, sheet.over
    paint = Paint(colour, orm, sheet.metres)
    grey = paint.colour.mean(2, keepdims=True)
    red = (z < 0.27)[..., None]
    paint.colour = np.where(red, paint.colour * (0.55, 0.75, 0.7), (paint.colour * 0.45 + grey * 0.55) * 0.62 * PALLOR).astype(F)
    huge, big, mid, fine = (sheet.noise(s, seed + i) for i, s in enumerate((4.0, 1.1, 0.28, 0.06)))
    random = np.random.default_rng(seed)
    frame = np.abs((y / 0.6 + 0.5) % 1 - 0.5) * 0.6
    lap = np.minimum(np.abs(z - 0.6), np.abs(z - 1.28))
    # Dirt over everything, darker downwards.
    paint.lay(0.42 * step(-0.6, 1.5, big + (0.9 - z) * 0.5), ROT * 1.3, 0.95)
    # The plating has sunk in between the frames.
    paint.height += 0.013 * np.cos(np.clip(frame / 0.3, 0, 1) * math.pi) * step(-0.6, 0.8, huge) * step(0.05, 0.4, z)
    # Rust: along the waterline, seams and frames, and in fields.
    near = np.full(y.shape, 9.0, F)
    rows = sheet.tall // 2
    for hole in holes:
        half = slice(rows, None) if hole.side < 0 else slice(0, rows)
        c0, c1 = (int(np.clip((hole.y + s * hole.long * 2.6 - sheet.y0) / sheet.metres[0], 0, sheet.wide)) for s in (-1, 1))
        near[half, c0:c1] = np.minimum(near[half, c0:c1], hole.away(y[half, c0:c1], z[half, c0:c1]))
    spread = big * 0.55 + huge * 0.5 + mid * 0.38 + fine * 0.16
    spread += 1.15 * step(1.0, 0.25, z) + 0.75 * step(0.08, 0.0, lap) + 0.4 * step(0.07, 0.0, frame) + 0.55 * step(1.25, 1.5, z) + 1.7 * step(0.9, 0.1, near)
    rust = step(0.62, 0.82, spread)
    stain = step(-0.5, 0.75, spread) * (1 - rust)
    paint.lay(stain * 0.5, RUST * 0.9)
    tone = 0.42 + 0.17 * mid + 0.13 * big + 0.1 * fine - 0.25 * step(0.55, 0.05, near)
    paint.rust(rust, tone)
    paint.height += (1 - rust) * 0.0022 + rust * (fine * 0.0011 + mid * 0.0008)
    # Bright bare edges where the paint lifts.
    lifted = step(0.5, 0.6, spread) * (1 - step(0.66, 0.74, spread))
    paint.lay(lifted * 0.45, linear((0.63, 0.62, 0.53)))
    # Streaks, from the deck's edge, from seams, and black from every light.
    spots = [(s, random.uniform(sheet.y0 + 6, sheet.y1), random.choice((1.4, 1.28, 0.62)), random.uniform(0.008, 0.045), random.uniform(0.25, 0.9), random.uniform(0.35, 0.95)) for s in (-1, 1) for _ in range(520)]
    spots += [(h.side, h.y + random.uniform(-0.9, 0.9) * h.long, h.across - h.high * 0.75, random.uniform(0.015, 0.06), random.uniform(0.3, 0.8), 0.95) for h in holes for _ in range(16)]
    runs = sheet.runs(spots, seed + 20)
    paint.rust(np.clip(runs * (0.85 + 0.25 * mid), 0, 0.92), 0.38 + 0.2 * big)
    weep = [(s, at + random.uniform(-0.09, 0.09), h - 0.05, random.uniform(0.012, 0.04), random.uniform(0.35, 0.75), 1.0) for s, at, h in lights for _ in range(6)]
    paint.lay(np.clip(sheet.runs(weep, seed + 21) * 1.15, 0, 0.93), SOOT * 0.7, 0.5)
    slime(paint, sheet, seed, fine, mid, big)
    if fang is not None:
        # A bruise round the bite, and veins that run out from it.
        side, fy, fz = fang
        half = slice(rows, None) if side < 0 else slice(0, rows)
        dy, dz = y[half] - fy, z[half] - fz
        far = np.hypot(dy, dz)
        angle = np.arctan2(dz, dy)
        q = np.stack([np.cos(angle) * 2.2, np.sin(angle) * 2.2, far * 1.1], -1)
        vein = step(0.13, 0.02, np.abs(noise(q, 0.9, seed + 31, 3))) * step(1.15, 0.12, far)
        whole = np.zeros(y.shape, F)
        whole[half] = np.maximum(vein * 0.5, 0.42 * step(0.34, 0.04, far))
        paint.lay(whole, VENOM * 0.55, 0.6)
        prick = np.zeros(y.shape, F)
        prick[half] = step(0.05, 0.02, far)
        paint.lay(prick, SOOT * 0.4, 0.4)
    return paint.images(normal * (1, 1, 1))


def slime(paint, sheet, seed, fine, mid, big):
    """Weed, scum and barnacles at the waterline."""
    z = sheet.over
    tide = 0.3 + 0.07 * big + 0.05 * mid
    paint.lay(0.88 * step(0.06, -0.08, z - tide), WEED * np.clip(1 + 0.35 * mid + 0.3 * fine, 0.3, 2)[..., None], 0.45)
    paint.lay(0.4 * step(0.03, 0.0, np.abs(z - tide - 0.05)), LIME * 0.6)
    shells = step(1.35, 1.75, sheet.noise(0.05, seed + 40, octaves=2)) * step(0.32, 0.12, z)
    paint.lay(shells * 0.8, LIME * 0.75, 0.9)
    paint.height += shells * 0.006 + 0.002 * mid * step(0.4, 0.2, z)


def steel_deck(model, sheet, holes, seed):
    colour, orm, normal = sheet.old(model, "deck", 12.0, -3.2, 6.4)
    paint = Paint((colour * 0.6 + colour.mean(2, keepdims=True) * 0.4) * 0.62 * PALLOR, orm, sheet.metres)
    huge, big, mid, fine = (sheet.noise(s, seed + i) for i, s in enumerate((3.0, 0.9, 0.25, 0.06)))
    near = np.full(sheet.y.shape, 9.0, F)
    for hole in holes:
        near = np.minimum(near, hole.away(sheet.y, sheet.over))
    spread = huge * 0.5 + big * 0.6 + mid * 0.35 + fine * 0.2 + 0.7 * step(2.2, 3.0, np.abs(sheet.over)) + 1.7 * step(0.9, 0.1, near)
    rust = step(0.0, 0.25, spread)
    paint.lay(step(-1.1, 0.1, spread) * 0.45, RUST * 0.7)
    paint.rust(rust, 0.36 + 0.17 * mid + 0.15 * big)
    pool = step(0.7, 0.95, sheet.noise(1.6, seed + 9) + 0.12 * mid)
    paint.lay(pool * 0.75, ROT * 0.55, 0.16)
    paint.lay(step(1.2, 2.0, sheet.noise(0.9, seed + 10) + 0.3 * mid) * 0.8, SLIME, 0.9)
    droppings(paint, sheet, seed)
    paint.height = (1 - rust) * 0.002 + rust * (fine * 0.001 + mid * 0.0012) * (1 - pool)
    return paint.images(normal)


def droppings(paint, sheet, seed):
    paint.lay(step(2.2, 2.9, sheet.noise(0.09, seed + 50, octaves=4) + 0.5 * sheet.noise(1.6, seed + 51)) * 0.6, LIME, 0.9)


def wood_side(model, sheet, lights, holes, seed):
    colour, orm, normal = sheet.old(model, "planks", 12.0, -1.1, 3.0)
    y, z = sheet.y, sheet.over
    paint = Paint((colour * 0.5 + colour.mean(2, keepdims=True) * 0.5) * 0.75 * PALLOR, orm, sheet.metres)
    huge, big, mid, fine = (sheet.noise(s, seed + i) for i, s in enumerate((3.0, 0.8, 0.2, 0.05)))
    grain = sheet.noise(0.6, seed + 6, 0.02)
    random = np.random.default_rng(seed)
    # Paint gone from silvered wood, which has gone black in places.
    spread = big * 0.6 + huge * 0.4 + mid * 0.3 + grain * 0.35
    bare = step(0.05, 0.2, spread + 0.5 * step(0.9, 0.4, z))
    paint.lay(bare * 0.92, linear((0.4, 0.39, 0.34)) * np.clip(1 + 0.3 * grain + 0.15 * fine, 0.3, 1.8)[..., None], 0.95)
    near = np.full(y.shape, 9.0, F)
    rows = sheet.tall // 2
    for hole in holes:
        half = slice(rows, None) if hole.side < 0 else slice(0, rows)
        near[half] = np.minimum(near[half], hole.away(y[half], z[half]))
    paint.lay(np.clip(0.8 * step(0.35, 1.5, sheet.noise(1.0, seed + 8, 0.35) + 0.25 * grain) + 0.8 * step(0.8, 0.05, near), 0, 0.9), ROT * 0.5, 0.95)
    # Nails bleed rust, lights and scuppers black.
    nails = [(s, round(random.uniform(sheet.y0 + 5, sheet.y1) / 0.6) * 0.6 + random.normal(0, 0.02), random.uniform(0.35, 1.5), random.uniform(0.006, 0.018), random.uniform(0.12, 0.45), random.uniform(0.5, 1)) for s in (-1, 1) for _ in range(420)]
    paint.rust(np.clip(sheet.runs(nails, seed + 20), 0, 0.85), 0.5 + 0.15 * mid)
    weep = [(s, random.uniform(sheet.y0 + 5, sheet.y1), 1.5, random.uniform(0.02, 0.07), random.uniform(0.3, 0.8), random.uniform(0.4, 0.95)) for s in (-1, 1) for _ in range(90)]
    paint.lay(np.clip(sheet.runs(weep, seed + 21), 0, 0.85), SOOT, 0.7)
    paint.lay(0.6 * step(1.0, 1.9, big + 0.3 * mid + 0.4 * step(0.8, 0.3, z)), SLIME, 0.9)
    paint.height = (1 - bare) * 0.0012 + bare * grain * 0.0012
    slime(paint, sheet, seed, fine, mid, big)
    return paint.images(normal)


def wood_deck(model, sheet, holes, seed):
    colour, orm, normal = sheet.old(model, "laid", 12.0, -2.1, 4.2)
    grain, big, mid = sheet.noise(0.7, seed, 0.02), sheet.noise(1.0, seed + 1), sheet.noise(0.2, seed + 2)
    paint = Paint((colour * 0.35 + colour.mean(2, keepdims=True) * 0.65) * 0.6 * PALLOR * np.clip(1 + 0.25 * grain, 0.3, 2)[..., None], orm, sheet.metres)
    near = np.full(sheet.y.shape, 9.0, F)
    for hole in holes:
        near = np.minimum(near, hole.away(sheet.y, sheet.over))
    paint.lay(np.clip(0.8 * step(0.1, 1.4, big + 0.3 * mid) + 0.8 * step(0.9, 0.05, near), 0, 0.92), ROT * 0.5, 0.8)
    paint.lay(step(0.75, 1.5, sheet.noise(0.8, seed + 3) + 0.35 * mid) * 0.85, SLIME, 0.95)
    droppings(paint, sheet, seed)
    paint.height = grain * 0.0012
    return paint.images(normal)


def solids(model, name, soups, seed, heavy=0.0, timber=None):
    """The baked fittings. `soups` are as built, so rust lies by place; what
    is `timber` rots instead."""
    colour, orm, normal = (model.picture(name, k) for k in ("colour", "orm", "normal"))
    size = colour.shape[0]
    where, facing, seen = np.zeros((size, size, 3), F), np.zeros((size, size, 3), F), np.zeros((size, size), bool)
    for index, soup in enumerate(soups):
        t = (soup.t % 1.0 if soup.t.max() > 1.001 else soup.t) * size - 0.5
        p = soup.p + index * 31.0 * np.array((1, 0, 0), F)
        for uv, at, way in zip(t, p, soup.n):
            low, high = np.maximum(np.floor(uv.min(0)).astype(int), 0), np.minimum(np.ceil(uv.max(0)).astype(int), size - 1)
            (ax, ay), (bx, by), (cx, cy) = uv
            area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
            if abs(area) < 1e-6 or (high < low).any():
                continue
            x, y = np.arange(low[0], high[0] + 1)[None], np.arange(low[1], high[1] + 1)[:, None]
            b = ((x - ax) * (cy - ay) - (cx - ax) * (y - ay)) / area
            c = ((bx - ax) * (y - ay) - (x - ax) * (by - ay)) / area
            inside = (b > -0.02) & (c > -0.02) & (b + c < 1.02)
            if not inside.any():
                continue
            w = np.stack([1 - b - c, b, c], -1)[inside]
            box = (slice(low[1], high[1] + 1), slice(low[0], high[0] + 1))
            where[box][inside], facing[box][inside], seen[box][inside] = w @ at, w @ way, True
    for _ in range(6):
        for axis, by in ((0, 1), (0, -1), (1, 1), (1, -1)):
            new = ~seen & np.roll(seen, by, axis)
            where[new], facing[new] = np.roll(where, by, axis)[new], np.roll(facing, by, axis)[new]
            seen = seen | new
    paint = Paint(colour, orm, (1, 1))
    p, n = where[seen], facing[seen]
    old = colour[seen]
    grey = old.mean(1, keepdims=True)
    # Red and white of the lifebuoys stay, but only just.
    look = (old * 0.4 + grey * 0.6) * 0.66 * PALLOR
    big, mid, fine = noise(p, 0.9, seed), noise(p, 0.24, seed + 1), noise(p, 0.06, seed + 2, 3)
    down = noise(p * np.array((1, 1, 0.1), F), 0.1, seed + 3)
    steep = 1 - np.abs(n[:, 2])
    spread = 0.55 * big + 0.45 * mid + 0.3 * fine + 0.45 * down * steep + 0.35 * step(0.5, 0.9, n[:, 2]) + heavy
    spread += 0.7 * step(1.9, 1.45, p[:, 2]) * (p[:, 2] > 1.2)
    rust = step(0.05, 0.2, spread)[:, None]
    tone = np.clip(0.4 + 0.22 * mid + 0.2 * big + 0.15 * fine, 0, 1)[:, None]
    red = np.where(tone < 0.6, DARK_RUST + (RUST - DARK_RUST) * tone / 0.6, RUST + (ORANGE - RUST) * (tone - 0.6) / 0.4)
    if timber is not None:
        wood = timber(p)[:, None]
        weathered = linear((0.36, 0.35, 0.3)) * np.clip(1 + 0.4 * down + 0.25 * fine, 0.3, 2)[:, None]
        rotten = weathered + (ROT - weathered) * 0.8 * step(-0.1, 1.1, big + mid * 0.6 + down * 0.4)[:, None]
        red = np.where(wood, rotten, red)
    look += (red * 0.8 - look) * 0.45 * step(-0.6, 0.05, spread)[:, None]
    look += (red - look) * (rust if timber is None else np.where(wood, 0.75 * step(-0.5, 0.7, spread)[:, None], rust))
    # Rusted through.
    through = step(0.98, 1.06, 0.55 * big + 0.5 * mid + 0.28 * fine)[:, None]
    if timber is not None:
        through = through * ~wood
    look += (SOOT * 0.35 - look) * through
    black = (0.8 * step(0.5, 1.0, down) * steep * step(-0.2, 0.7, big * -1))[:, None]
    look += (SOOT - look) * black
    lime = (0.6 * step(0.95, 1.5, noise(p, 0.12, seed + 4) + 0.45 * mid + 0.3 * big) * step(0.75, 0.95, n[:, 2]))[:, None]
    look += (LIME - look) * lime
    paint.colour[seen] = look
    paint.rough[seen] = np.maximum(paint.rough[seen], 0.6) * (1 - rust[:, 0]) + 0.95 * rust[:, 0]
    paint.metal[seen] *= (1 - rust[:, 0]) * 0.5
    height = np.zeros((size, size), F)
    height[seen] = (1 - rust[:, 0]) * 0.8 + rust[:, 0] * fine * 0.45 - through[:, 0] * 2
    paint.height = height
    made = paint.images(normal, 0.35)
    # Across the seams of the layout there is no slope.
    edge = ~seen | ~np.roll(seen, 1, 0) | ~np.roll(seen, 1, 1) | ~np.roll(seen, -1, 0) | ~np.roll(seen, -1, 1)
    made[2][edge] = normal[edge]
    return made


def common(model, seed):
    """Looks both ships share."""
    for i, (name, rust, tint) in enumerate((("grey", 0.72, 0.6), ("dark", 0.68, 0.7), ("black", 0.6, 0.8), ("gun", 0.62, 0.7), ("boot", 0.6, 0.6), ("white", 0.45, 0.6), ("red", 0.45, 0.55))):
        if name in model.names:
            model.looks[name] = tiled(model, name, seed + i * 11, rust, tint)
    # Brass has gone green, wood grey.
    colour, orm, normal = (model.picture("brass", k) for k in ("colour", "orm", "normal"))
    m = (0.8 / colour.shape[1], 0.8 / colour.shape[0])
    brass = Paint(colour * 0.35, orm, m)
    brass.lay(step(-0.7, 0.6, grid(brass.shape, m, 0.12, seed + 90)) * 0.85, linear((0.25, 0.4, 0.32)), 0.9)
    brass.lay(step(0.4, 1.4, grid(brass.shape, m, 0.2, seed + 91)) * 0.8, SOOT, 0.9)
    model.looks["brass"] = brass.images(normal)
    colour, orm, normal = (model.picture("wood", k) for k in ("colour", "orm", "normal"))
    wood = Paint((colour * 0.3 + colour.mean(2, keepdims=True) * 0.7) * 0.6 * PALLOR, orm, m)
    wood.lay(step(0.2, 1.4, grid(wood.shape, m, 0.3, seed + 92)) * 0.8, ROT * 0.6, 0.95)
    wood.lay(step(0.9, 1.7, grid(wood.shape, m, 0.25, seed + 93)) * 0.7, SLIME, 0.95)
    model.looks["wood"] = wood.images(normal)
    model.looks["rope"] = plain((256, 256), 0.5, WEED * 1.3, seed + 94).images()
    model.looks["weed"] = plain((256, 256), 0.5, WEED * 0.8, seed + 95, 0.6, 0.6).images()
    ribs = plain((512, 512), 1.0, DARK_RUST, seed + 96, 0.5, 0.97, 0.002)
    ribs.lay(step(0.3, 1.4, grid(ribs.shape, ribs.metres, 0.2, seed + 97)) * 0.7, RUST * 0.8)
    model.looks["ribs"] = ribs.images()
    model.looks["pane"] = plain((256, 256), 0.5, SOOT * 0.35, seed + 98, 0.6, 0.35).images()
    model.looks["ghost"] = plain((256, 256), 0.5, linear((0.17, 0.235, 0.17)), seed + 99, 0.8, 0.4).images()
    model.glow["ghost"] = (0.035, 0.085, 0.045)
    rag = plain((512, 512), 1.0, linear((0.42, 0.42, 0.35)), seed + 100, 0.3)
    drip = grid(rag.shape, rag.metres, 0.12, seed + 101, 6.0)
    rag.lay(step(0.0, 1.5, drip) * 0.75, ROT * 0.8)
    rag.lay(step(0.5, 1.8, grid(rag.shape, rag.metres, 0.3, seed + 102)) * 0.55, SLIME)
    model.looks["rag"] = rag.images()
    flag, orm, normal = (model.picture("flag", k) for k in ("colour", "orm", "normal"))
    cloth_ = Paint((flag * 0.4 + flag.mean(2, keepdims=True) * 0.6) * 0.5 * PALLOR, orm, m)
    cloth_.lay(step(-0.4, 1.3, grid(cloth_.shape, m, 0.25, seed + 103)) * 0.75, ROT * 0.7, 0.95)
    model.looks["flag"] = cloth_.images(normal)


def haunt(mesh, random, share):
    """A sick light behind a few of the panes."""
    own, low, high = mesh["pane"].islands()
    lit = random.random(len(low)) < share
    mesh["ghost"], mesh["pane"] = mesh["pane"].pick(lit[own]), mesh["pane"].pick(~lit[own])


def clear(mesh, holes, names):
    """Takes away small fittings that a hole has left nothing to hold."""

    def lost(low, high):
        at = (low + high) / 2
        return any(at[0] * h.side > 0 and high[1] - low[1] < 1.2 and at[2] < 1.45 and h.away(np.array([at[1]]), np.array([at[2]]))[0] < 0.25 for h in holes if h.side)

    drop(mesh, names, lost)


def port_lights(mesh, top):
    own, low, high = mesh["pane"].islands()
    middle = (low + high) / 2
    return [(1 if m[0] > 0 else -1, m[1], m[2]) for m in middle if abs(m[0]) > 0.4 and m[2] < top]


def fang(at, way, up=(0, 0, 1)):
    """A snake's tooth, 17 cm long, curved, its point in the hull."""
    way, up = np.asarray(way, float), np.asarray(up, float)
    rows, sides, count = [], 9, 11
    for i in range(count):
        s = i / (count - 1)
        middle = np.asarray(at) + way * (0.165 * s - 0.03) + up * 0.055 * s * s
        along = way * 0.165 + up * 0.11 * s
        along /= np.linalg.norm(along)
        u = np.cross(along, (0, 1, 0))
        u /= np.linalg.norm(u)
        v = np.cross(along, u)
        r = 0.0225 * s**0.7 * (1 + 0.12 * step(0.85, 1, np.array(s))) + 0.0004
        rows += [middle + r * (u * math.cos(math.tau * k / sides) + v * math.sin(math.tau * k / sides)) for k in range(sides)]
    faces = []
    for i in range(count - 1):
        for k in range(sides):
            a, b = i * sides + k, i * sides + (k + 1) % sides
            faces += [(a, b, b + sides), (a, b + sides, a + sides)]
    faces += [((count - 1) * sides, (count - 1) * sides + k, (count - 1) * sides + k + 1) for k in range(1, sides - 1)]
    soup = flat(rows, faces, 0.2)
    centre = np.asarray(at) + way * 0.05
    # Round, not faceted.
    points = np.asarray(rows)
    ring = points.reshape(count, sides, 3)
    smooth = (ring - ring.mean(1, keepdims=True)).reshape(-1, 3)
    smooth /= np.maximum(np.linalg.norm(smooth, axis=1, keepdims=True), 1e-9)
    soup.n = smooth[np.asarray(faces)].astype(F)
    s = np.repeat(np.linspace(0, 1, count), sides)
    soup.t = np.stack([np.tile(np.arange(sides) / sides, count), 1 - s], -1)[np.asarray(faces)].astype(F)
    return soup


def ivory(seed):
    """Old tooth: yellowed, its point stained by what it held."""
    paint = plain((128, 128), 0.2, linear((0.66, 0.61, 0.46)), seed, 0.12, 0.38, 0.0001)
    s = np.linspace(0, 1, 128, dtype=F)[:, None] * np.ones((1, 128), F)
    paint.lay(0.75 * step(0.55, 0.95, s), VENOM * 0.8, 0.3)
    paint.lay(0.6 * step(0.12, 0.0, s), ROT)
    return paint.images()


# ---- The ships ----

def masaryk():
    model, random = Model(SHIPS / "president-masaryk.glb"), np.random.default_rng(1932)
    seed = 100
    fore, aft = model.mesh("hull-fore"), model.mesh("hull-aft")
    common(model, seed)
    model.looks["baked"] = solids(model, "baked", [fore["baked"]], seed + 200)
    others = [aft["baked.001"]] + [model.mesh(n)["baked.001"] for n in ("turret-fore", "guns-fore", "mg-fore", "mg-aft", "mgs-fore", "searchlight", "mine-1")]
    model.looks["baked.001"] = solids(model, "baked.001", others, seed + 210)
    lights = port_lights(fore, 1.3) + port_lights(aft, 1.3)

    holes = [Tear(*h, seed + 300 + i) for i, h in enumerate((
        (1, 14.6, 0.78, 0.75, 0.3), (1, 6.1, 0.95, 1.25, 0.36), (1, 3.2, 0.55, 0.35, 0.16), (1, -2.6, 0.8, 0.5, 0.24), (1, -8.3, 0.86, 1.05, 0.34), (1, -13.5, 0.55, 0.4, 0.17), (1, -19.2, 0.8, 0.95, 0.34),
        (-1, 16.4, 0.85, 0.6, 0.28), (-1, 8.6, 0.6, 0.45, 0.2), (-1, 2.0, 0.86, 1.5, 0.38), (-1, -6.6, 0.75, 0.65, 0.28), (-1, -12.0, 0.9, 1.0, 0.3), (-1, -21.4, 0.7, 0.55, 0.25)))]
    decks = [Tear(0, *h, seed + 340 + i) for i, h in enumerate(((17.4, 0.9, 0.55, 0.42), (5.4, -2.0, 0.8, 0.45), (-3.4, 1.9, 0.7, 0.5), (-10.9, -1.5, 0.85, 0.55), (-17.7, 0.6, 0.6, 0.4)))]
    # Halfway up the side, starboard, below the bridge.
    bite = (1, 8.3, 1.0)
    side = Sheet(-31.6, 25.1, -1.12, 2.36, (8192, 1024), 2)
    deck = Sheet(-25.1, 25.1, -3.1, 3.1, (4096, 512), 1)
    model.looks["side"] = steel_side(model, side, lights, holes, seed + 400, bite)
    model.looks["deck"] = steel_deck(model, deck, decks, seed + 430)
    for mesh in (fore, aft):
        near = lambda y: any(abs(y - h.y) < h.long * 1.7 + 0.3 for h in holes + decks)  # noqa: E731
        y0, y1 = mesh["side"].p[..., 1].min(), mesh["side"].p[..., 1].max()
        outer = mesh["side"].pick(np.abs(mesh["side"].n[..., 1]).min(1) < 0.8)
        mesh["ribs"] = frames(outer, [y for y in np.arange(-24.3, 24.0, 0.6) if y0 + 0.05 < y < y1 - 0.05 and near(y)], stop=1.36)
        floor = mesh["deck"].pick(mesh["deck"].p[..., 2].max(1) < 2)
        beams = [bar((-w, y, z - 0.12), (w, y, z - 0.12), 0.06, 0.12) for y in np.arange(-24.3, 24.0, 0.6) if y0 < y < y1 and any(abs(y - h.y) < h.long * 1.8 for h in decks) for at in [floor.p[np.abs(floor.p[..., 1] - y) < 0.6]] if len(at) for w, z in [(at[:, 0].max() - 0.12, at[:, 2].min())]]
        mesh["ribs"] = Soup.join([mesh["ribs"], *beams])
        tear(mesh, "side", holes, lambda p: p[..., 2])
        # The bridge's floor stays whole.
        upper = mesh["deck"].pick(mesh["deck"].p[..., 2].min(1) > 2)
        mesh["deck"] = mesh["deck"].pick(mesh["deck"].p[..., 2].min(1) <= 2)
        tear(mesh, "deck", decks, lambda p: p[..., 0], -0.05)
        mesh["deck"] = Soup.join([mesh["deck"], upper])
        clear(mesh, holes, ("brass", "pane"))
        side.place(mesh["side"])
        deck.place(mesh["deck"])
        haunt(mesh, random, 0.18)

    # Rails: whole bays gone, what is left leans.
    for mesh in (fore, aft):
        railing = lambda a, b: max(abs(a[0]), abs(b[0])) > 1.7 and a[2] > 1.3 and b[2] < 2.75 and b[0] - a[0] < 0.75 and (abs(a[0]) > 2.7 or b[1] - a[1] < 0.6 or b[1] > 7 or a[1] < -8)  # noqa: E731

        def sag(soup):
            y, s = soup.p[..., 1], np.sign(soup.p[..., 0])
            up = np.maximum(soup.p[..., 2] - 1.45, 0)
            q = np.stack([y, s * 40, y * 0], -1)
            by = noise(q, 3.2, seed + 60, 2) * 0.55
            keep = noise(np.stack([y.mean(1), s[:, 0] * 40, y[:, 0] * 0 + 3], -1), 2.2, seed + 61, 1) > -0.12
            p = soup.p + np.stack([up * by, up * noise(q, 2.0, seed + 62, 1) * 0.3, -up * np.abs(by) * 0.45], -1)
            return Soup(p, soup.n, soup.t).pick(keep)

        change(mesh, ("grey", "dark"), lambda a, b: railing(a, b) and (b[1] - a[1] > 0.6 or b[2] - a[2] > 0.5 or (a[2] > 2.2 and (b - a).max() < 0.1)), sag)
    # Lifebuoys: most gone.
    kept = iter((True, False, False, False, True, False, False, False, False, False, False, False, False))
    drop(fore, ("baked",), lambda a, b: abs((b - a)[2] - 0.86) < 0.08 and abs(max((b - a)[:2]) - 0.86) < 0.08 and not next(kept, False))

    # The foremast broke over the bridge and hangs to port.
    pole = lambda a, b: a[1] > 5.4 and b[1] < 6.4 and b[2] > 8 and a[2] > 3.5  # noqa: E731
    drop(fore, ("dark", "rope"), lambda a, b: b[2] > 8.5)
    hinge = snap(7.1, (0.25, 1, 0), -128, 0.12)

    def topple(soup):
        return hinge(soup)

    change(fore, ("baked",), pole, topple)
    change(fore, ("grey",), lambda a, b: a[2] > 7.2, lambda s: s.turn((0.25, 1, 0), -128, (0, 5.9, 7.1)))
    # The mainmast leans aft, with what is left of its rigging.
    drop(aft, ("rope",), lambda a, b: b[2] > 6 and random.random() < 0.6)
    drop(aft, ("dark",), lambda a, b: b[2] > 6 and b[0] > 0.5)
    change(aft, ("baked.001", "grey", "dark", "rope"), lambda a, b: b[2] > 5 or (b[2] - a[2] > 1.8 and abs(a[1] + 5.4) < 0.6), lean(1.4, 0.06, -0.13))
    aft["rag"] = cloth((-1.15, -6.35, 8.6), (2.2, 0.0, -0.05), (0, -0.35, -3.0), 21, 0.4)

    # The port funnel broke and slumps outboard; the other leans.
    port_ = lambda a, b: a[1] > 2 and b[1] < 4 and b[0] < 0.05 and a[0] > -1.6 and b[2] > 3 and a[2] > 1.9  # noqa: E731
    slump = snap(3.0, (0.35, 1, 0), -33, 0.2, (-0.22, 0.05, -0.1), 9)
    drop(fore, ("grey",), lambda a, b: a[1] > 3 and b[1] < 3.5 and b[2] - a[2] > 2)
    whole, base = [], {}
    for name in ("baked", "black"):
        if name not in fore:
            continue
        own, low, high = fore[name].islands()
        some = np.array([bool(port_(a, b)) for a, b in zip(low, high)])[own]
        base[name], whole = fore[name].pick(~some), whole + [(name, fore[name].pick(some))]
    pivot = (-0.95, 3.1, 3.0)
    for name, soup in whole:
        soup = Soup.join([soup.pick(soup.p[..., 2].max(1) < 2.2), soup.pick(soup.p[..., 2].max(1) >= 2.2).fine(0.2)])
        edge = soup.p[..., 2] - 3.0 - noise(soup.p, 0.3, 9, 3) * 0.22
        fore[name] = Soup.join([base[name], soup.clip(-edge), soup.clip(edge).turn((0.35, 1, 0), -36, pivot).moved((-0.12, 0.05, -0.12))])
    change(fore, ("baked", "black"), lambda a, b: a[1] > 2 and b[1] < 4 and a[0] > 0 and b[0] < 1.5 and b[2] > 3 and a[2] > 1.9, lean(2.1, 0.03, -0.07))
    # A cowl has gone over, and the galley's flue is bent.
    change(fore, ("baked", "black", "grey"), lambda a, b: a[0] > 0.25 and b[0] < 1.4 and a[1] > -0.2 and b[1] < 1.0 and a[2] > 1.8, lambda s: s.turn((1, 0.4, 0), -24, (0.82, 0.35, 1.95)))
    change(fore, ("baked",), lambda a, b: a[0] < -0.6 and b[0] < -0.6 and b[2] > 6.5, lean(4.4, -0.32, -0.1))
    # A gangplank hangs over the side.
    change(fore, ("wood", "baked"), lambda a, b: a[0] > 2.4 and b[1] - a[1] > 5, lambda s: s.turn((1, 0, 0), 3, (2.6, -0.8, 1.5)).turn((0, 1, 0), 28, (2.6, 0, 1.45)))
    # The bridge's screen, in rags.
    panels = [((-1.63, 8.29, 4.74), (0, 2.16, 0)), ((-1.63, 10.45, 4.74), (0.42, 0.66, 0)), ((-1.2, 11.12, 4.74), (2.4, 0, 0)), ((1.2, 11.12, 4.74), (0.43, -0.66, 0)), ((1.63, 10.45, 4.74), (0, -2.16, 0))]
    fore["canvas"] = Soup.join([])
    fore["rag"] = Soup.join([cloth(c, a, (0, 0, -0.84), 40 + i, 0.75) for i, (c, a) in enumerate(panels) if i != 3])

    # Letters fall off the name.
    lost = np.random.default_rng(7)
    drop(fore, ("black",), lambda a, b: a[1] > 21 and b[2] < 1.72 and lost.random() < 0.22)

    # Every turret keeps its barrels and axes, so the game can train and fire
    # it; until it does, only the forward one looks ready.
    model.tilt("turret-fore", (0, 0, 1), 23)
    model.tilt("turret-aft", (0, 0, 1), -17)
    model.tilt("turret-aft", (0, 1, 0), 3)
    model.tilt("guns-fore", (1, 0, 0), 5)
    model.tilt("guns-aft", (1, 0, 0), 12)
    model.tilt("mg-fore", (0, 0, 1), -48)
    model.tilt("mgs-fore", (1, 0, 0), -18)
    model.tilt("mgs-aft", (1, 0, 0), 26)
    model.tilt("searchlight", (0, 0, 1), 35)
    model.tilt("searchlight", (1, 0, 0), -9)
    model.looks["lens"] = model.looks["ghost"]
    model.glow["lens"] = (0.045, 0.1, 0.055)

    # Mines: three gone, others off their rails.
    for i in (2, 5, 8):
        model.drop(f"mine-{i}")
    for i, axis, angle, by in ((3, (0, 1, 0.2), 84, (0.35, 0.29, 0.1)), (6, (1, 0.3, 0), 13, (0, 0.03, 0)), (9, (0, 1, 0), -19, (0.05, 0.05, 0)), (10, (1, 1, 0), 11, (0, 0.03, 0))):
        model.tilt(f"mine-{i}", axis, angle)
        at = model.nodes[f"mine-{i}"]["translation"]
        model.nodes[f"mine-{i}"]["translation"] = [a + b for a, b in zip(at, by)]
    model.drop("flag-fore")
    model.drop("flag-main")
    rags = model.mesh("flag-stern")
    rags["flag"] = limp(rags["flag"], 70)

    # Its anchor chain runs down into the water; weed hangs everywhere.
    fore["ribs"] = Soup.join([fore["ribs"], cable([(0.02, 25.35, 1.2), (0.03, 25.6, 0.4), (0.05, 26.1, -0.6), (0.05, 26.9, -1.6)], 0.028), cable([(-0.06, 5.86, 7.0), (0.3, 6.1, 6.1), (0.5, 6.0, 4.9)], 0.012), cable([(1.5, 9.0, 3.7), (1.62, 8.95, 3.0), (1.58, 8.9, 2.4)], 0.012)])
    skin = Soup.join([fore["side"], aft["side"]])
    points = skin.p.reshape(-1, 3)
    edge = points[(points[:, 2] > 1.38) & (points[:, 1] < 21.5) & (np.abs(points[:, 0]) > 1.6)]
    strands = [hang(random, edge[i] + (np.sign(edge[i][0]) * 0.03, 0, 0.02), random.uniform(0.25, 0.95), random.uniform(0.03, 0.09)) for i in random.integers(0, len(edge), 75)]
    rim = lambda h: [hang(random, (h.side * (np.interp(h.across, (0, 1.42), (2.93, 3.0)) - 0.1), h.y + t * h.long, h.across + h.high * 0.8), random.uniform(0.2, 0.55), 0.05) for t in random.uniform(-0.6, 0.6, 4)]  # noqa: E731
    strands += [s for h in holes if abs(h.y) < 10 for s in rim(h)]
    fore["weed"] = Soup.join([s for s in strands if s.p[..., 0].min() < 2 or np.abs(s.p[..., 1] - bite[1]).min() > 0.5])

    # And the tooth.
    skin = fore["side"].p.mean(1)
    off = np.hypot(skin[:, 1] - bite[1], skin[:, 2] - bite[2]) + (skin[:, 0] < 0) * 99
    tri = fore["side"].pick(np.array([off.argmin()]))
    n = tri.n[0].mean(0)
    x = float(tri.p[0, 0, 0] - (n[1] * (bite[1] - tri.p[0, 0, 1]) + n[2] * (bite[2] - tri.p[0, 0, 2])) / n[0])
    way = np.array((0.93, 0.3, 0.2))
    fore["fang"] = fang((x, bite[1], bite[2]), way / np.linalg.norm(way))
    model.looks["fang"] = ivory(seed + 500)
    print("the tooth is at", (round(x, 2), *bite[1:]))
    model.write(SHIPS / "president-masaryk-wreck.glb")


def omd():
    model, random = Model(SHIPS / "omd.glb"), np.random.default_rng(1920)
    seed = 700
    hull = model.mesh("hull")
    common(model, seed)
    def timber(p):
        """The cabin, the lookout's stand and the mast, but not the armoured
        wheelhouse between them, nor the guns."""
        x, y, z = p.T
        house = (y < -2.46) & (y > -3.85) & (z < 3.4)
        return (np.abs(x) < 10) & (y < 3.13) & (y > -7.2) & ~house

    model.looks["baked"] = solids(model, "baked", [model.mesh(n)["baked"] for n in ("hull", "gun-fore", "barrel-fore", "mg-fore", "mgs-fore")], seed + 200, -0.12, timber)
    holes = [Tear(*h, seed + 300 + i, 0.14) for i, h in enumerate(((1, 5.0, 0.8, 0.75, 0.3), (1, -1.6, 0.6, 1.0, 0.22), (1, -6.0, 0.72, 0.6, 0.2), (-1, 3.4, 0.66, 1.1, 0.26), (-1, -4.0, 0.7, 0.8, 0.24)))]
    decks = [Tear(0, *h, seed + 340 + i, 0.13) for i, h in enumerate(((5.3, -0.55, 0.6, 0.28), (2.6, 1.6, 0.6, 0.2), (-2.0, -1.62, 0.7, 0.2), (-9.0, -0.4, 0.45, 0.3)))]
    side = Sheet(-15.0, 10.6, -1.05, 1.95, (4096, 1024), 2)
    deck = Sheet(-10.6, 10.6, -2.05, 2.05, (4096, 1024), 1)
    model.looks["planks"] = wood_side(model, side, [], holes, seed + 400)
    model.looks["laid"] = wood_deck(model, deck, decks, seed + 430)
    outer = hull["planks"].pick(np.abs(hull["planks"].n[..., 1]).min(1) < 0.8)
    near = lambda y: any(abs(y - h.y) < h.long * 1.8 + 0.3 for h in holes + decks)  # noqa: E731
    hull["wood"] = Soup.join([hull["wood"], frames(outer, [y for y in np.arange(-10.2, 9.8, 0.42) if near(y)], 0.05, 0.06, 0.08, 1.0)])
    tear(hull, "planks", holes, lambda p: p[..., 2], 0.05)
    tear(hull, "laid", decks, lambda p: p[..., 0], -0.05)
    side.place(hull["planks"], 2.1)
    deck.place(hull["laid"])
    haunt(hull, random, 0.3)

    # The mast snapped over the wheelhouse and lies aft over the side.
    drop(hull, ("dark",), lambda a, b: b[2] > 6)
    fall = ((1, 0.45, 0), 118)
    change(hull, ("baked",), lambda a, b: b[2] > 8, snap(4.5, *fall, 0.12))
    change(hull, ("wood",), lambda a, b: a[2] > 7, lambda s: s.turn(*fall, (0, -2.36, 4.5)))
    # The aerial's staff at the bow is bent; rails, posts and screens are lost.
    change(hull, ("baked",), lambda a, b: a[1] > 9 and b[2] > 4, lean(2.4, 0.42, 0.12))
    screens = iter((False, True, False, True))
    drop(hull, ("baked",), lambda a, b: a[2] > 2.6 and a[2] < 2.65 and 3.7 < b[2] < 3.8 and next(screens, False))
    hull["rag"] = Soup.join([cloth((0.88, -0.95, 3.74), (0, -1.2, 0), (0.17, 0, -1.05), 61, 0.6), cloth((-0.88, -0.95, 3.74), (1.76, 0, 0), (0, 0.13, -1.05), 62, 0.6)])
    change(hull, ("grey",), lambda a, b: a[2] > 2.55 and b[2] < 2.8 and a[0] > 1, lean(2.62, 1.6, 0.2))
    drop(hull, ("grey",), lambda a, b: a[2] > 2.55 and b[2] < 2.8 and b[0] < -1 and random.random() < 0.6)

    def sag(soup):
        up = np.maximum(soup.p[..., 2] - 1.2, 0)
        by = noise(np.stack([soup.p[..., 1], np.sign(soup.p[..., 0]) * 40, up * 0], -1), 2.0, seed + 60, 2) * 0.7
        return Soup(soup.p + np.stack([up * by, up * 0, -up * np.abs(by) * 0.4], -1), soup.n, soup.t)

    change(hull, ("dark", "grey"), lambda a, b: b[1] < -2.4 and a[1] > -7.3 and b[2] < 2.1 and a[2] > 1.0 and max(abs(a[0]), abs(b[0])) > 1.4 and b[0] - a[0] < 0.4, sag)
    drop(hull, ("dark",), lambda a, b: b[1] - a[1] > 1.2 and a[2] > 1.4 and b[2] < 2 and random.random() < 0.45)

    model.tilt("gun-fore", (0, 0, 1), -31)
    # As on the Masaryk, all can be trained and fired.
    model.tilt("barrel-fore", (1, 0, 0), 5)
    model.tilt("gun-aft", (0, 0, 1), 19)
    model.tilt("barrel-aft", (1, 0, 0), 24)
    model.tilt("mg-fore", (0, 1, 0), 22)
    model.tilt("mgs-fore", (1, 0, 0), -34)
    model.tilt("mg-aft", (0, 0, 1), 60)
    model.tilt("mgs-aft", (1, 0, 0), 30)
    rags = model.mesh("flag-stern")
    rags["flag"] = limp(rags["flag"], 71)
    points = hull["planks"].p.reshape(-1, 3)
    edge = points[(points[:, 2] > np.interp(points[:, 1], (-7.5, -7.3, 10), (0.6, 1.05, 1.6))) & (points[:, 1] < 9)]
    strands = [hang(random, edge[i] + (np.sign(edge[i][0]) * 0.06, 0, 0), random.uniform(0.2, 0.7), random.uniform(0.03, 0.08)) for i in random.integers(0, len(edge), 38)]
    hull["weed"] = Soup.join(strands)
    model.write(SHIPS / "omd-wreck.glb")


if __name__ == "__main__":
    wanted = [a for a in sys.argv[1:] if a != "-v"] or ("masaryk", "omd")
    for name in wanted:
        {"masaryk": masaryk, "omd": omd}[name]()
