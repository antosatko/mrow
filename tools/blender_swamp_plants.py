"""Builds the small plants of swamps in assets/props/ from scratch: patches of
lily pads, sedge tussocks, marsh plants, plants that glow at night, and mossy
logs. Numbered files are variants. Each stands on the origin at real size,
the lily pads with the water line at height 0.

Mesh 0 is the plant. In `glow-plants*` and `mossy-log-1` mesh 1, named `glow`,
is whatever shines, with an emissive material of its own. Both use one baked
colour texture that has occlusion, veins, moss and mottling in it, so there is
no normal or roughness map; the glow is that texture as `emissiveTexture`.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_swamp_plants.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_baked, reset  # noqa: E402
from blender_surfaces import Surface, _Graph  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
UP = Vector((0, 0, 1))
GOLDEN = 2.39996

PALETTE = {
    "blade": Surface("canvas", (0.32, 0.37, 0.19), 0.3, contrast=0.8, grime=0.1),
    "dry": Surface("canvas", (0.52, 0.44, 0.27), 0.3, contrast=0.8, grime=0.2),
    "leaf": Surface("leather", (0.24, 0.34, 0.18), 0.35, contrast=1.1, grime=0.1),
    "pad": Surface("leather", (0.27, 0.35, 0.18), 0.4, contrast=1.3, grime=0.15),
    "moss": Surface("grain", (0.3, 0.33, 0.17), 0.5, contrast=1.3, grime=0.2),
    "bark": Surface("bark", (0.37, 0.31, 0.24), 0.9, contrast=1.7, grime=0.4),
    "heart": Surface("timber", (0.46, 0.35, 0.23), 0.5, contrast=1.6, grime=0.5),
    "fungus": Surface("whitewash", (0.72, 0.58, 0.4), 0.4, contrast=1.2, grime=0.2),
    # Coloured by the points of the mesh alone.
    "plain": Surface("whitewash", (0.97, 0.97, 0.97), 0.5, contrast=0.7, grime=0.0),
}
# Linear colours of what glows.
TEAL, BLUE, VIOLET = (0.02, 0.5, 0.38), (0.06, 0.24, 0.72), (0.3, 0.16, 0.7)


def mix(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def grey(level):
    return (level, level, level)


def scaled(colour, by):
    return tuple(c * by for c in colour)


class Solid:
    """Points and faces for `Part._batch`, with what `paint` needs at each
    point. `hue` multiplies the surface's colour; `rib` is a leaf's (across
    from -1 to 1, along in veins, strength); `disc` a pad's (x, y, strength)
    about its middle; `moss` is how likely moss grows there."""

    LAYERS = (("hue", "FLOAT_COLOR"), ("rib", "FLOAT_VECTOR"), ("disc", "FLOAT_VECTOR"), ("moss", "FLOAT"))

    def __init__(self):
        self.points, self.faces, self.uvs = [], [], []
        self.hue, self.rib, self.disc, self.moss = [], [], [], []

    def point(self, at, hue=(1, 1, 1), rib=(1, 0, 0), disc=(1, 0, 0), moss=0.0):
        self.points.append(Vector(at))
        self.hue.append(tuple(hue))
        self.rib.append(rib)
        self.disc.append(disc)
        self.moss.append(moss)
        return len(self.points) - 1

    def face(self, corners, uvs):
        self.faces.append(tuple(corners))
        self.uvs += uvs

    def moved(self, matrix):
        self.points = [matrix @ p for p in self.points]
        return self


def add(part, surface, solids, crease=False):
    """Adds `solids` as one piece; `crease` keeps edges over 40 degrees sharp."""
    if not solids:
        return
    part._batch(surface, [(s.points, s.faces, s.uvs) for s in solids], True)
    mesh = part.pieces[-1].data
    if not crease and "sharp_edge" in mesh.attributes:
        mesh.attributes.remove(mesh.attributes["sharp_edge"])
    for name, kind in Solid.LAYERS:
        layer = mesh.attributes.new(name, kind, "POINT")
        values = [v for s in solids for v in getattr(s, name)]
        if name == "hue":
            layer.data.foreach_set("color", [c for v in values for c in (*v, 1.0)])
        elif name == "moss":
            layer.data.foreach_set("value", values)
        else:
            layer.data.foreach_set("vector", [c for v in values for c in v])


def ribbon(path, half, side, low, high, veins=0.0, strength=0.5, fold=None):
    """A leaf or blade: a sheet along `path`, `half` as wide at each point (0
    closes it to a tip), across `side`, coloured from `low` to `high`. With
    `fold` it has a midrib, that much of its width below its edges."""
    solid = Solid()
    rows, run = [], 0.0
    path = [Vector(p) for p in path]
    side = Vector(side).normalized()
    for i, (at, wide) in enumerate(zip(path, half)):
        t = i / (len(path) - 1)
        run += (at - path[i - 1]).length if i else 0.0
        hue = mix(low, high, t)
        along = path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]
        over = side.cross(along).normalized()
        over = over if over.z >= 0 else -over
        across = (0,) if wide <= 0 else (-1, 1) if fold is None else (-1, 0, 1)
        row = []
        for u in across:
            sink = over * wide * fold * -(1 - abs(u)) if fold else Vector()
            row.append((solid.point(at + side * wide * u + sink, hue, (u, t * veins - abs(u) * 0.9, strength)), (wide * u, run)))
        rows.append(row)
    for a, b in zip(rows, rows[1:]):
        for k in range(max(len(a), len(b)) - 1):
            corners = [a[min(k, len(a) - 1)], a[min(k + 1, len(a) - 1)], b[min(k + 1, len(b) - 1)], b[min(k, len(b) - 1)]]
            corners = list(dict.fromkeys(corners))
            p = [solid.points[c[0]] for c in corners]
            if (p[1] - p[0]).cross(p[2] - p[0]).z < 0:
                corners.reverse()
            solid.face([c[0] for c in corners], [c[1] for c in corners])
    return solid


def limb(path, radius, sides, low, high, closed=False, moss=None):
    """A bent round stem; `radius(t, angle)`, with angle 0 upwards if it lies.
    `closed` ends it in a point."""
    solid = Solid()
    path = [Vector(p) for p in path]
    rows, run, side = [], 0.0, None
    last = len(path) - 1
    girth = math.tau * radius(0, 0)
    for i, at in enumerate(path):
        along = (path[min(i + 1, last)] - path[max(i - 1, 0)]).normalized()
        if side is None:
            side = UP - along * along.z if abs(along.z) < 0.9 else along.orthogonal()
        side = (side - along * side.dot(along)).normalized()
        up = along.cross(side)
        run += (at - path[i - 1]).length if i else 0.0
        t = i / last
        hue = mix(low, high, t)
        row = []
        for k in range(1 if closed and i == last else sides):
            a = math.tau * k / sides
            out = side * math.cos(a) + up * math.sin(a)
            spot = at if closed and i == last else at + out * radius(t, a)
            row.append(solid.point(spot, hue, moss=moss(t, out) if moss else 0.0))
        rows.append((row, run))
    for (a, u), (b, v) in zip(rows, rows[1:]):
        for k in range(sides):
            n = (k + 1) % sides
            x0, x1 = girth * k / sides, girth * (k + 1) / sides
            if len(b) == 1:
                solid.face((a[k], a[n], b[0]), [(x0, u), (x1, u), ((x0 + x1) / 2, v)])
            else:
                solid.face((a[k], a[n], b[n], b[k]), [(x0, u), (x1, u), (x1, v), (x0, v)])
    return solid


def turned(profile, sides, matrix=None, wobble=None, moss=0.0):
    """Turned about Z: `profile` lists (radius, height, hue) from the bottom
    up or, for a bell, from its crown; a radius of 0 closes it."""
    solid = Solid()
    rows, run = [], 0.0
    for i, (r, z, hue) in enumerate(profile):
        run += math.hypot(r - profile[i - 1][0], z - profile[i - 1][1]) if i else 0.0
        row = []
        for k in range(sides if r > 0 else 1):
            a = math.tau * (k + 0.5 * (i % 2)) / sides
            w = wobble(i, a) if wobble else 1.0
            row.append(solid.point((r * w * math.cos(a), r * w * math.sin(a), z), hue, moss=moss))
        rows.append((row, run))
    girth = math.tau * max(r for r, *_ in profile)
    # Rows are turned by half a step from each other, which rounds them.
    for i, ((a, u), (b, v)) in enumerate(zip(rows, rows[1:])):
        for k in range(sides):
            n = (k + 1) % sides
            x0, x1 = girth * k / sides, girth * (k + 1) / sides
            half = girth * 0.5 / sides
            if len(b) == 1:
                solid.face((a[k], a[n], b[0]), [(x0, u), (x1, u), (x0 + half, v)])
            elif len(a) == 1:
                solid.face((a[0], b[n], b[k]), [(x0 + half, u), (x1, v), (x0, v)])
            elif i % 2 == 0:
                solid.face((a[k], a[n], b[k]), [(x0, u), (x1, u), (x0 + half, v)])
                solid.face((a[n], b[n], b[k]), [(x1, u), (x1 + half, v), (x0 + half, v)])
            else:
                solid.face((a[k], b[n], b[k]), [(x0 + half, u), (x1, v), (x0, v)])
                solid.face((a[k], a[n], b[n]), [(x0 + half, u), (x1 + half, u), (x1, v)])
    if profile[-1][1] < profile[0][1]:
        # Made from the top down, so inside out.
        solid.faces = [face[::-1] for face in solid.faces]
        solid.uvs = [uv for i in range(0, len(solid.uvs), 3) for uv in solid.uvs[i : i + 3][::-1]]
    return solid.moved(matrix) if matrix else solid


def hummock(rnd, radius, height, sides=12, moss=0.75):
    """A low mossy mound reaching a little into the ground."""
    lobes = [(n, rnd.uniform(0, math.tau), rnd.uniform(0.04, 0.09)) for n in (2, 3, 5)]
    wobble = lambda i, a: 1 + sum(d * math.sin(n * a + s + i * 0.4) for n, s, d in lobes)
    profile = [(radius * 1.25, -0.05, grey(0.4)), (radius * 0.85, height * 0.5, grey(0.75)), (radius * 0.45, height * 0.92, grey(0.95)), (0, height, grey(0.85))]
    return turned(profile, sides, wobble=wobble, moss=moss)


def compass(a):
    return Vector((math.cos(a), math.sin(a), 0))


def tone(rnd, spread=0.2):
    """A plant's own shade: lighter or darker, and yellower or bluer."""
    level, warm = 1 + rnd.uniform(-spread, spread), rnd.uniform(-0.5, 1) * spread
    return (level * (1 + warm), level, level * (1 - warm))


# Lily pads


def pad(rnd, at, radius, z, sides, curl=0.0):
    """A floating leaf with its notch. `curl` lifts part of the rim, in
    metres."""
    solid = Solid()
    notch, turn = rnd.uniform(0.13, 0.24), rnd.uniform(0, math.tau)
    own = tone(rnd, 0.22)
    if rnd.random() < 0.2:
        own = scaled((1.5, 1.0, 0.65), rnd.uniform(0.75, 0.95))  # an old leaf
    raised, phase = rnd.uniform(1.2, 5.0), rnd.uniform(0, math.tau)
    rings = (0.62, 1.0) if sides > 10 else (1.0,)
    stalk = solid.point((0, 0, z + 0.001), scaled(own, 0.8), disc=(0.0001, 0, 1))
    rows = []
    for share in rings:
        row = []
        for k in range(sides):
            a = notch + (math.tau - 2 * notch) * k / (sides - 1)
            r = radius * share * (1 + 0.03 * math.sin(3 * a + phase) + (0.05 if k in (0, sides - 1) else 0.0))
            lift = max(0.0, 1 - abs(a - raised) / 0.6) * curl if share == 1.0 else 0.0
            r -= lift * 1.6
            ripple = (0.0022 * math.sin(5 * a + phase) + 0.0022) * share if sides > 10 else 0.0
            hue = own if share < 1 else tuple(c * m for c, m in zip(own, (1.12, 0.86, 0.72)))
            x, y = r * math.cos(a), r * math.sin(a)
            row.append(solid.point((x, y, z + ripple + lift), hue, disc=(x / radius, y / radius, 1)))
        rows.append(row)
    uv = lambda i: (solid.points[i].x, solid.points[i].y)
    for k in range(sides - 1):
        corners = (stalk, rows[0][k], rows[0][k + 1])
        solid.face(corners, [uv(i) for i in corners])
        for a, b in zip(rows, rows[1:]):
            corners = (a[k], b[k], b[k + 1], a[k + 1])
            solid.face(corners, [uv(i) for i in corners])
    return solid.moved(Matrix.Translation((at[0], at[1], 0)) @ Matrix.Rotation(turn, 4, "Z"))


def lily(rnd, at, size):
    """An open water lily: whorls of petals round yellow stamens."""
    petals = []
    at = Vector(at)
    for count, long, rise, shade in ((8, 1.0, 0.3, 0.72), (7, 0.86, 0.75, 0.88), (5, 0.6, 1.25, 0.95)):
        for k in range(count):
            a = math.tau * (k + rnd.uniform(-0.12, 0.12) + long * 2.3) / count
            out, r = compass(a), size * long
            way = out * math.cos(rise) + UP * math.sin(rise)
            path = [at + UP * 0.008 + out * 0.006, at + UP * 0.008 + way * r * 0.55, at + UP * 0.008 + way * r * 0.98 + UP * r * 0.14]
            side = Vector((-out.y, out.x, 0))
            petals.append(ribbon(path, (size * 0.1, size * 0.22, 0), side, scaled((0.72, 0.62, 0.5), shade), scaled((0.86, 0.8, 0.74), shade), strength=0.12))
    stamens = turned([(size * 0.2, 0.012, (0.5, 0.24, 0.02)), (size * 0.17, 0.012 + size * 0.36, (0.85, 0.5, 0.05)), (0, 0.012 + size * 0.27, (0.6, 0.3, 0.03))], 6, Matrix.Translation(at))
    return petals + [stamens]


def bud(rnd, at, size, tall):
    """A closed bud on a stalk out of the water, with sepals round it."""
    lean = compass(rnd.uniform(0, math.tau)) * tall * 0.35
    foot, top = Vector(at) - UP * 0.05, Vector(at) + lean + UP * tall
    stalk = limb([foot, Vector(at) + lean * 0.4 + UP * tall * 0.4, top], lambda t, a: 0.006, 3, grey(0.5), (1.0, 0.8, 0.6))
    tilt = (lean + UP * tall).to_track_quat("Z", "Y").to_matrix().to_4x4()
    green, pale = (0.09, 0.12, 0.035), (0.62, 0.52, 0.42)
    head = turned([(size * 0.25, 0, green), (size * 0.52, size * 0.6, mix(green, pale, 0.12)), (size * 0.4, size * 1.25, mix(green, pale, 0.65)), (0, size * 1.9, pale)], 6, Matrix.Translation(top - UP * 0.002) @ tilt)
    return stalk, head


def lily_pads(name, seed, width, big, small, flowers=0, buds=0):
    def build():
        part = Part(name, PALETTE)
        part.random.seed(seed)
        rnd = part.random
        placed, pads = [], []
        stretch = rnd.uniform(0.7, 0.85)
        for i in range(big + small):
            radius = rnd.uniform(0.13, 0.2) if i < big else rnd.uniform(0.05, 0.1)
            for attempt in range(400):
                at = compass(rnd.uniform(0, math.tau)) * (width / 2 - radius) * math.sqrt(rnd.random())
                at.y *= stretch
                # Large ones may lap over each other a little.
                closest = min(((at - p).length / (radius + r) for p, r in placed), default=2)
                if closest > (0.88 if i < big else 0.97) and (closest < 1.35 or not placed or attempt > 200):
                    break
            else:
                continue
            placed.append((at, radius))
            curl = rnd.uniform(0.012, 0.015) if i < big and i % 3 == 1 else 0.0
            pads.append(pad(rnd, at, radius, 0.004 + 0.0035 * (i % 4), 14 if i < big else 9, curl))
        add(part, "pad", pads)

        def gaps(count):
            """Free water beside the pads, near the middle."""
            spots = []
            for _ in range(3000):
                at = compass(rnd.uniform(0, math.tau)) * width * 0.4 * rnd.random()
                near = min((at - p).length - r for p, r in placed)
                spots.append((abs(near - 0.02), at))
            spots.sort(key=lambda s: s[0])
            chosen = []
            for _, at in spots:
                if len(chosen) < count and all((at - c).length > 0.28 for c in chosen):
                    chosen.append(at)
            return chosen

        spots = gaps(flowers + buds)
        for i, at in enumerate(spots):
            if i < flowers:
                add(part, "plain", lily(rnd, at, 0.095 if i == 0 else 0.075), crease=True)
            else:
                stalk, head = bud(rnd, at, rnd.uniform(0.026, 0.034), rnd.uniform(0.05, 0.11))
                add(part, "leaf", [stalk])
                add(part, "plain", [head])
        return [part]

    return build


# Sedge and marsh plants


def grass(rnd, foot, out, tall, lean, wide, own, steps=4):
    """A blade that rises, arches over and hangs at the tip."""
    path, half = [], []
    for s in range(steps + 1):
        t = (s / steps) ** 0.85  # closer together where it bends
        path.append(foot + UP * (tall * (1.3 * t - 0.25 * t**2.4 - 0.68 * lean * t**2.3) - 0.03 * (1 - t)) + out * tall * lean * 1.15 * t**1.7)
        half.append(wide * (0.75 + 0.8 * t - 1.55 * t * t) if s < steps else 0)
    side = Vector((-out.y, out.x, 0)).lerp(out, rnd.uniform(-0.45, 0.45))
    return ribbon(path, half, side, scaled(own, 0.42), scaled(own, 1.25), strength=0.35)


def sedge(name, seed, blades, tall, spread, dry, heads=0):
    def build():
        part = Part(name, PALETTE)
        part.random.seed(seed)
        rnd = part.random
        add(part, "moss", [hummock(rnd, 0.24 * spread, 0.11)])
        leaves = {"blade": [], "dry": []}
        for i in range(blades):
            share = math.sqrt((i + 0.5) / blades)
            out = compass(i * GOLDEN + rnd.uniform(-0.35, 0.35))
            foot = out * share * 0.17 * spread + UP * 0.1 * (1 - 0.5 * share**2)
            long = tall * rnd.uniform(0.72, 1.0) * (1.02 - 0.22 * share)
            lean = 0.2 + 0.72 * share * rnd.uniform(0.75, 1.15)
            old = rnd.random() < dry * (0.5 + share)
            leaves["dry" if old else "blade"].append(grass(rnd, foot, out, long * (0.8 if old else 1), lean, rnd.uniform(0.0075, 0.0115), tone(rnd, 0.25)))
        for i in range(heads):
            # Flowering stems: a thin stalk with a dark drooping spike.
            out = compass(i * GOLDEN + 0.7)
            foot, long = out * 0.05 + UP * 0.08, tall * rnd.uniform(0.86, 0.95)
            top = foot + out * long * 0.3 + UP * long * 0.95
            leaves["blade"].append(limb([foot, foot + out * long * 0.08 + UP * long * 0.55, top], lambda t, a: 0.0045 - 0.0015 * t, 3, grey(0.5), grey(1.0)))
            along = (out * 0.35 + UP).normalized()
            spike = limb([top - along * 0.02, top + along * 0.015, top + along * 0.045 + out * 0.004, top + along * 0.07 + out * 0.012], lambda t, a: 0.003 + 0.016 * t * (1.25 - t), 4, (0.5, 0.36, 0.3), (0.75, 0.5, 0.4), closed=True)
            leaves["dry"].append(spike)
        for surface, solids in leaves.items():
            add(part, surface, solids)
        return [part]

    return build


def broad_leaf(rnd, base, out, long, wide, droop, own):
    """A heart-shaped leaf from the top of its stalk at `base`."""
    side = Vector((-out.y, out.x, 0)).lerp(UP, rnd.uniform(-0.25, 0.25))
    base = base + UP * wide * 0.27  # its midrib lies that much lower
    path = [base - out * long * 0.12 + UP * long * 0.03]
    for t in (0.18, 0.5, 0.8, 1.0):
        path.append(base + out * long * t * (1 - 0.25 * droop * t) + UP * long * (0.22 * t - droop * t**2.2))
    return ribbon(path, (wide * 0.62, wide, wide * 0.85, wide * 0.42, 0), side, scaled(own, 0.8), scaled(own, 1.15), veins=6, strength=0.6, fold=0.3)


def broad_leaved():
    """After marsh marigold and bog arum: glossy hearts on juicy stalks."""
    part = Part("marsh-plants", PALETTE)
    part.random.seed(12)
    rnd = part.random
    stalks, leaves = [], []
    count = 20
    for i in range(count):
        share = math.sqrt((i + 0.4) / count)
        out = compass(i * GOLDEN + rnd.uniform(-0.25, 0.25))
        foot = out * 0.075 * share
        tall = 0.47 - 0.33 * share**1.5 + rnd.uniform(-0.03, 0.04)
        reach = 0.05 + 0.2 * share
        top = foot + out * reach + UP * tall
        own = tone(rnd, 0.2)
        stalks.append(limb([foot - UP * 0.05, foot + out * reach * 0.35 + UP * tall * 0.55, top], lambda t, a: 0.0085 - 0.004 * t, 3, (1.0, 0.6, 0.45), (1.25, 1.1, 0.8)))
        long = rnd.uniform(0.17, 0.22) * (1 - 0.12 * share)
        leaves.append(broad_leaf(rnd, top, out, long, long * rnd.uniform(0.36, 0.44), rnd.uniform(0.25, 0.65), own))
    add(part, "leaf", stalks)
    add(part, "leaf", leaves)
    return [part]


def horsetails():
    part = Part("marsh-plants-1", PALETTE)
    part.random.seed(31)
    rnd = part.random
    stems, needles = [], []
    for i, tall in enumerate((0.6, 0.5, 0.54, 0.4, 0.45, 0.3, 0.34, 0.2)):
        foot = compass(i * GOLDEN) * (0.02 + 0.075 * math.sqrt(i))
        lean = compass(rnd.uniform(0, math.tau)) * tall * rnd.uniform(0.03, 0.14)
        at = lambda t, foot=foot, lean=lean, tall=tall: foot + lean * t * t + UP * tall * t
        own = tone(rnd, 0.18)
        stems.append(limb([foot - UP * 0.05, at(0.35), at(0.7), at(1)], lambda t, a: 0.0065 * (1 - 0.6 * t), 3, scaled((0.75, 0.6, 0.45), 1), scaled(own, 1.1), closed=True))
        whorls = max(round(tall / 0.075), 3)
        for w in range(whorls):
            t = (w + 1.1) / (whorls + 0.9)
            ring = 9 if tall > 0.32 else 8
            long = (0.13 * (1 - t) ** 0.6 + 0.022) * (0.55 + 0.75 * tall)
            turn = rnd.uniform(0, 1)
            for k in range(ring):
                out = compass(math.tau * (k + turn + rnd.uniform(-0.12, 0.12)) / ring)
                start = at(t)
                tip = start + out * long * rnd.uniform(0.85, 1.05) + UP * long * rnd.uniform(0.35, 0.6)
                side = Vector((-out.y, out.x, 0))
                needles.append(ribbon([start, tip], (0.0052, 0), side, scaled(own, 0.6), scaled(own, 1.35), strength=0.0))
    add(part, "leaf", stems)
    add(part, "blade", needles)
    return [part]


def creeping_mat():
    """Pennywort and moss: runners over the mud under small round leaves."""
    part = Part("marsh-plants-2", PALETTE)
    part.random.seed(47)
    rnd = part.random
    add(part, "moss", [hummock(rnd, 0.24, 0.045, 12, 0.6)])
    stalks, leaves = [], []
    count = 56
    for i in range(count):
        share = math.sqrt((i + 0.5) / count)
        out = compass(i * GOLDEN + rnd.uniform(-0.3, 0.3))
        foot = out * share * 0.4
        foot.y *= 0.8
        tall = (0.13 * (1 - share**2) + 0.04) * rnd.uniform(0.6, 1.1)
        top = foot + compass(rnd.uniform(0, math.tau)) * 0.025 + UP * tall
        lifted = top + UP * 0.006
        radius = rnd.uniform(0.034, 0.06) * (1.1 - 0.3 * share)
        side = compass(rnd.uniform(0, math.tau))
        stalks.append(ribbon([foot - UP * 0.02, top], (0.0035, 0.0025), side, grey(0.5), grey(1.1), strength=0))
        own = tone(rnd, 0.28)
        # A round leaf dished about its stalk.
        solid = Solid()
        tilt = Vector((rnd.uniform(-0.35, 0.35), rnd.uniform(-0.35, 0.35), 1)) + out * 0.3
        turn = Matrix.Translation(lifted) @ tilt.to_track_quat("Z", "Y").to_matrix().to_4x4() @ Matrix.Rotation(rnd.uniform(0, 6), 4, "Z")
        middle = solid.point((0, 0, -0.004), scaled(own, 1.25), disc=(0.0001, 0, 0.7))
        rim = []
        sides = 7
        for k in range(sides):
            a = math.tau * k / sides
            r = radius * rnd.uniform(0.92, 1.08)
            rim.append(solid.point((r * math.cos(a), r * math.sin(a), rnd.uniform(0, 0.006)), scaled(own, 0.85), disc=(math.cos(a), math.sin(a), 0.7)))
        for k in range(sides):
            corners = (middle, rim[k], rim[(k + 1) % sides])
            solid.face(corners, [(solid.points[c].x, solid.points[c].y) for c in corners])
        leaves.append(solid.moved(turn))
    add(part, "leaf", stalks)
    add(part, "leaf", leaves)
    return [part]


# Plants that glow


def bells():
    """Thin stalks arching over, hung with bells."""
    part, glow = Part("glow-plants", PALETTE), Part("glow", PALETTE)
    part.random.seed(8)
    rnd = part.random
    stalks, leaves, flowers = [], [], []
    for i, (tall, reach, hung) in enumerate(((0.69, 0.33, 4), (0.57, 0.29, 4), (0.47, 0.26, 3))):
        out = compass(i * 2.1 + 0.4)
        foot = out * 0.025
        arch = lambda t, foot=foot, out=out, tall=tall, reach=reach: foot + out * reach * t**1.8 + UP * tall * (1.75 * t - 0.95 * t**2.4) * 1.03
        stalks.append(limb([foot - UP * 0.04] + [arch(t) for t in (0.2, 0.42, 0.62, 0.8, 0.92, 1.0)], lambda t, a: 0.0062 - 0.0042 * t, 3, (0.7, 0.55, 0.6), (0.9, 1.1, 1.3)))
        for k in range(hung):
            t = 0.55 + 0.45 * k / (hung - 1)
            size = 0.036 * (1.25 - 0.4 * (k / (hung - 1)))
            start = arch(t)
            sway = out.cross(UP) * (0.032 if k % 2 else -0.032) * (1.0 if k < hung - 1 else 0.2)
            top = start + sway + out * 0.012 - UP * (0.018 + 0.012 * rnd.random())
            stalks.append(ribbon([start, start + sway * 0.6 + UP * 0.004, top + UP * 0.003], (0.0022, 0.002, 0.0022), out, grey(0.9), (0.9, 1.1, 1.3), strength=0))
            colour = mix(BLUE, TEAL, rnd.uniform(0.1, 0.4) + 0.2 * i) if i != 1 else mix(BLUE, VIOLET, rnd.uniform(0.3, 0.6))
            pale = mix(colour, (0.6, 0.85, 1.0), 0.35)
            hang = Matrix.Translation(top) @ (sway * 1.6 + out * 0.03 + UP * 0.2).to_track_quat("Z", "Y").to_matrix().to_4x4()
            flowers.append(turned([(0, 0.0, scaled(colour, 0.35)), (size * 0.5, -size * 0.32, scaled(colour, 0.6)), (size * 0.62, -size * 1.15, colour), (size * 1.02, -size * 1.8, pale)], 6, hang, wobble=lambda i, a: 1.0))
    for i in range(9):
        out = compass(i * GOLDEN + 1.0)
        leaves.append(grass(rnd, out * 0.03, out, rnd.uniform(0.17, 0.27), rnd.uniform(0.55, 0.95), rnd.uniform(0.013, 0.018), tone(rnd, 0.2), 4))
    add(part, "leaf", stalks + leaves)
    add(glow, "plain", flowers)
    return [part, glow]


def curls():
    """Fronds rolled up like young ferns, their tips and the ends of their
    leaflets alight."""
    part, glow = Part("glow-plants-1", PALETTE), Part("glow", PALETTE)
    part.random.seed(19)
    rnd = part.random
    stems, leaflets, lights = [], [], []
    for i, tall in enumerate((0.4, 0.33, 0.27, 0.2)):
        out = compass(i * GOLDEN + 0.3)
        side = Vector((-out.y, out.x, 0))
        foot = out * 0.02 * (1 + i * 0.3)
        lean = rnd.uniform(0.16, 0.3)
        ring = 0.15 * tall
        # Up and outward, then a roll of almost one and a half turns inward.
        path = [foot - UP * 0.03]
        neck = tall - ring
        path += [foot + out * neck * lean * t**1.6 + UP * neck * t for t in (0.35, 0.7, 1.0)]
        middle = path[-1] + out * ring
        roll = []
        for s in range(1, 11):
            t = s / 10
            a = math.pi - t * math.tau * 1.45
            roll.append(middle + (out * math.cos(a) + UP * math.sin(a)) * ring * (1 - 0.8 * t))
        thick = 0.0068 * (0.6 + tall)
        stems.append(limb(path + roll[:5], lambda t, a, thick=thick: thick * (1 - 0.35 * t), 3, (0.7, 0.5, 0.42), (0.8, 1.1, 0.95)))
        colour = mix(TEAL, BLUE, 0.1 + 0.12 * i)
        bright = mix(colour, (0.4, 1.0, 0.85), 0.25)
        lights.append(limb(roll[4:], lambda t, a, thick=thick: thick * (0.68 + 0.5 * t), 4, scaled(colour, 0.3), bright, closed=False))
        # A bead at the heart of the roll.
        bead = thick * 1.6
        lights.append(turned([(0, -bead, colour), (bead * 0.95, 0, bright), (0, bead, colour)], 5, Matrix.Translation(roll[-1])))
        pairs = (8, 7, 6, 4)[i]
        for k in range(pairs):
            t = (k + 0.7) / pairs
            at = path[1].lerp(path[2], t * 2) if t < 0.5 else path[2].lerp(path[3], t * 2 - 1)
            for s in (-1, 1):
                long = (0.095 - 0.045 * t) * (0.55 + 1.2 * tall)
                way = side * s + out * 0.25 + UP * (0.35 - 0.5 * (1 - t))
                tip = at + way.normalized() * long
                mid = at.lerp(tip, 0.6) + UP * long * 0.12
                across = (UP * 0.75 + out * 0.65)
                own = tone(rnd, 0.15)
                leaflets.append(ribbon([at, mid, tip], (0, long * 0.17, long * 0.06), across, scaled(own, 0.6), scaled(own, 1.0), strength=0.3))
                drop = tip + (tip - mid) * 0.75 - UP * long * 0.03
                lights.append(ribbon([tip, drop], (long * 0.085, 0), across, scaled(colour, 0.8), bright, strength=0))
    add(part, "leaf", stems + leaflets)
    add(glow, "plain", lights)
    return [part, glow]


def bulbs():
    """Small bulbs on short necks out of a mossy tuft."""
    part, glow = Part("glow-plants-2", PALETTE), Part("glow", PALETTE)
    part.random.seed(27)
    rnd = part.random
    necks, leaves, lights = [], [], []
    add(part, "moss", [hummock(rnd, 0.1, 0.035, 11)])
    sizes = (0.033, 0.028, 0.03, 0.025, 0.027, 0.02, 0.022, 0.016)
    for i, size in enumerate(sizes):
        out = compass(i * GOLDEN)
        far = 0.05 * math.sqrt(i)
        foot = out * far * 0.7 + UP * 0.015
        base = out * far + UP * max(0.13 - 0.03 * i**0.7 + rnd.uniform(-0.01, 0.012), 0.03)
        lean = (UP + out * (0.1 + 0.09 * i**0.7)).normalized()
        necks.append(limb([foot, base + lean * size * 0.1], lambda t, a, size=size: size * (0.2 + 0.13 * t), 4, (0.6, 0.5, 0.55), (0.9, 0.95, 1.1)))
        colour = mix(VIOLET, BLUE, rnd.uniform(0, 0.35)) if i % 4 != 3 else mix(TEAL, BLUE, 0.3)
        pale = mix(colour, (0.75, 0.75, 1.0), 0.25)
        frame = Matrix.Translation(base) @ lean.to_track_quat("Z", "Y").to_matrix().to_4x4()
        round_ = 7 if i < 4 else 5
        lights.append(turned([(size * 0.3, 0, scaled(colour, 0.3)), (size * 0.92, size * 0.55, scaled(colour, 0.75)), (size * 0.88, size * 1.2, colour), (size * 0.42, size * 1.8, pale), (0, size * 2.2, pale)], round_, frame))
    for i in range(12):
        out = compass(i * GOLDEN + 0.5)
        leaves.append(grass(rnd, out * rnd.uniform(0.08, 0.11), out, rnd.uniform(0.07, 0.13), rnd.uniform(0.6, 1.0), rnd.uniform(0.008, 0.012), tone(rnd, 0.2), 3))
    add(part, "leaf", necks + leaves)
    add(glow, "plain", lights)
    return [part, glow]


# Fallen trunks


def bracket(rnd, at, out, wide, deep, colours):
    """A shelf fungus on the bark at `at`, facing `out`."""
    solid = Solid()
    side = UP.cross(out).normalized()
    inner, band, rim = colours
    thick = wide * 0.24
    root = solid.point(at - out * 0.015 + UP * thick, inner)
    under = solid.point(at - out * 0.015 - UP * thick * 1.2, scaled(rim, 0.55))
    steps = 7
    arcs = []
    phase = rnd.uniform(0, 6)
    for share, rise, hue in ((0.6, 0.75, band), (1.0, 0.0, rim)):
        arc = []
        for k in range(steps):
            a = math.pi * (k / (steps - 1) - 0.5) * 1.04
            r = share * (1 + 0.07 * math.sin(4 * a + phase))
            arc.append(solid.point(at + side * wide * r * math.sin(a) + out * (deep * r * math.cos(a) - 0.01) + UP * thick * rise, hue))
        arcs.append(arc)
    flat = lambda i: ((solid.points[i] - at).dot(side), (solid.points[i] - at).dot(out))
    for k in range(steps - 1):
        for corners in ((root, arcs[0][k], arcs[0][k + 1]), (arcs[0][k], arcs[1][k], arcs[1][k + 1], arcs[0][k + 1]), (under, arcs[1][k + 1], arcs[1][k])):
            solid.face(corners, [flat(i) for i in corners])
    return solid


def mossy_log(name, seed, long, girth, taper, bend, stubs, clusters, glowing):
    """`stubs` are (share along, angle from upright, length) of broken
    branches; `clusters` (share along, side, shelves) of fungi."""

    def build():
        part = Part(name, PALETTE)
        part.random.seed(seed)
        rnd = part.random
        rows, sides = 13, 14
        lobes = [(n, rnd.uniform(0, math.tau), rnd.uniform(0.02, 0.055)) for n in (2, 3, 5)]
        dents = [[rnd.uniform(-0.075, 0.075) for _ in range(sides)] for _ in range(rows)]

        def middle(t):
            r = girth * (1 - taper * t)
            return Vector(((t - 0.5) * long, bend * (math.sin(math.pi * t) - 0.5) + 0.03 * math.sin(9 * t), r * 0.8))

        def width(t, a):
            swell = 1 + sum(d * math.sin(n * a + s + 2.5 * t) for n, s, d in lobes)
            flare = 0.22 * max(0.0, 1 - t * 5) ** 2 * (1 + 0.5 * math.sin(4 * a + 1))
            row, k = round(t * (rows - 1)), round(a / math.tau * sides) % sides
            # Moss thickens the back of the trunk.
            pillow = 0.1 * max(0.0, math.cos(a)) * (0.6 + 0.6 * math.sin(11 * t + seed))
            return girth * (1 - taper * t) * (swell + flare + dents[row][k] + pillow)

        growth = lambda t, out: 0.5 + 0.55 * out.z + 0.12 * math.sin(8 * t + seed)
        trunk = limb([middle(i / (rows - 1)) for i in range(rows)], width, sides, grey(1), grey(0.9), moss=growth)
        # Rotten through at both ends: a ragged rim round a hollow.
        ends = []
        for t, start, way in ((0.0, 0, -1), (1.0, (rows - 1) * sides, 1)):
            rim = [start + k for k in range(sides)]
            hollow, centre = Solid(), middle(t)
            along = Vector((way, 0, 0))
            for k in rim:
                trunk.points[k] += along * rnd.uniform(-0.04, 0.09)
                trunk.moss[k] *= 0.7
            outer = [hollow.point(trunk.points[k], grey(0.8)) for k in rim]
            lip = [hollow.point(centre + (trunk.points[k] - centre) * 0.7 - along * rnd.uniform(0.0, 0.05), grey(0.75)) for k in rim]
            deep = [hollow.point(centre + (trunk.points[k] - centre) * 0.55 - along * 0.22, grey(0.07)) for k in rim]
            back = hollow.point(centre - along * 0.24, grey(0.03))
            flat = lambda i, hollow=hollow, centre=centre: ((hollow.points[i] - centre).y, (hollow.points[i] - centre).z + 0.5 * (hollow.points[i] - centre).x)
            for k in range(sides):
                n = (k + 1) % sides
                for corners in ((outer[k], outer[n], lip[n], lip[k]), (lip[k], lip[n], deep[n], deep[k]), (deep[k], deep[n], back)):
                    corners = corners if way > 0 else corners[::-1]
                    hollow.face(corners, [flat(i) for i in corners])
            ends.append(hollow)
        limbs = [trunk]

        def surface(t, a):
            """A spot on the bark, `a` from upright towards -Y, and the way
            out of it."""
            i = min(int(t * (rows - 1)), rows - 2)
            f = t * (rows - 1) - i
            k = a / math.tau * sides % sides
            j, g = int(k), k - int(k)
            at = lambda i, j: trunk.points[i * sides + j % sides]
            spot = at(i, j).lerp(at(i, j + 1), g).lerp(at(i + 1, j).lerp(at(i + 1, j + 1), g), f)
            core = middle(t)
            out = spot - core
            out.x = 0
            return spot, out.normalized()

        for t, a, reach in stubs:
            spot, out = surface(t, a)
            way = (out + Vector((0.45, 0, 0.1))).normalized()
            thick = girth * 0.27
            limbs.append(limb([spot - out * 0.09, spot + way * reach * 0.5, spot + way * reach + UP * 0.02], lambda u, b, thick=thick: thick * (1 - 0.35 * u) * (1.25 if u < 0.1 else 1), 6, grey(0.9), grey(0.8), moss=lambda u, o: 0.45 + 0.5 * o.z))
            end = spot + way * reach + UP * 0.02
            ends.append(limb([end - way * 0.02, end + way * thick * 1.1], lambda u, b, thick=thick: thick * 0.62, 5, grey(0.8), (1.1, 1.0, 0.9), closed=True))
        add(part, "bark", limbs)
        add(part, "heart", ends, crease=True)
        # Cushions of moss sunk into the bark, and tatters hanging from it.
        cushions, tatters = [], []
        count = round(long * 3)
        for i in range(count):
            t = (i + rnd.uniform(0.2, 0.8)) / count
            spot, out = surface(min(max(t, 0.06), 0.94), rnd.uniform(-0.75, 0.75))
            size = rnd.uniform(0.09, 0.17)
            frame = Matrix.Translation(spot - out * 0.012) @ out.to_track_quat("Z", "Y").to_matrix().to_4x4() @ Matrix.Diagonal((rnd.uniform(0.8, 1.0), rnd.uniform(1.0, 1.5), 1, 1))
            cushion = turned([(size * 1.1, -0.035, grey(0.7)), (size * 0.7, size * 0.27, grey(0.95)), (0, size * 0.46, grey(1.15))], 8, frame, moss=1.0)
            # Bent round the trunk, so its edge stays in the bark.
            around = Vector((0, -out.z, out.y))
            cushion.points = [p - out * ((p - spot).dot(around) ** 2 / (1.7 * girth)) for p in cushion.points]
            cushions.append(cushion)
        for i in range(round(long * 11)):
            t, s = rnd.uniform(0.04, 0.96), rnd.choice((-1, 1))
            spot, out = surface(t, s * rnd.uniform(1.0, 1.75))
            drop = rnd.uniform(0.05, 0.13)
            wide = rnd.uniform(0.012, 0.024)
            # They leave the bark before they fall, or they would sink in it.
            path = [spot + UP * 0.03 - out * 0.006, spot + out * 0.02 - UP * drop * 0.4, spot + out * 0.012 - UP * drop]
            tatter = ribbon(path, (wide, wide * 0.8, 0), (1, 0, 0), grey(0.8), grey(0.6), strength=0)
            tatter.moss = [1.0] * len(tatter.points)
            tatters.append(tatter)
        add(part, "moss", cushions + tatters)
        shelves = []
        for t, s, number in clusters:
            for i in range(number):
                spot, out = surface(t + rnd.uniform(-0.045, 0.045) + 0.028 * (i - number / 2), s * (0.95 + 0.24 * (i % 4) + rnd.uniform(-0.08, 0.08)))
                out = Vector((rnd.uniform(-0.25, 0.25), out.y, 0)).normalized()
                size = rnd.uniform(0.05, 0.105)
                if glowing:
                    own = mix(TEAL, BLUE, rnd.uniform(0, 0.2))
                    colours = (scaled(own, 0.22), scaled(own, 0.7), mix(own, (0.4, 1.0, 0.8), 0.25))
                else:
                    own = tone(rnd, 0.15)
                    colours = (scaled(own, 0.3), scaled((1.0, 0.72, 0.5), 0.75 * own[1]), scaled((1.25, 1.2, 1.1), own[1]))
                shelves.append(bracket(rnd, spot, out, size, size * rnd.uniform(0.95, 1.2), colours))
        if not glowing:
            add(part, "fungus", shelves, crease=True)
            return [part]
        glow = Part("glow", PALETTE)
        add(glow, "plain", shelves, crease=True)
        return [part, glow]

    return build


# Baking


def paint(objects, size):
    """Bakes the kit's colour and occlusion, the points' colours, veins, moss
    and mottling into one image, and gives each object a material using it."""
    images = {kind: next(i for i in bpy.data.images if i.name.startswith(f"baked-{kind}")) for kind in ("color", "orm")}
    atlas = bpy.data.images.new("atlas", size, size, alpha=True)
    atlas.generated_color = (0, 0, 0, 0)
    for index, obj in enumerate(objects):
        mat = bpy.data.materials.new("paint")
        mat.use_nodes = True
        tree = mat.node_tree
        g = _Graph(tree)

        def picture(image):
            node = tree.nodes.new("ShaderNodeTexImage")
            node.image = image
            return node.outputs["Color"]

        def attribute(name):
            node = tree.nodes.new("ShaderNodeAttribute")
            node.attribute_name = name
            return node

        def times(a, b):
            node = tree.nodes.new("ShaderNodeMix")
            node.data_type, node.blend_type, node.clamp_result = "RGBA", "MULTIPLY", False
            node.inputs["Factor"].default_value = 1.0
            g.set(node.inputs["A"], a)
            g.set(node.inputs["B"], b)
            return node.outputs["Result"]

        def split(socket):
            node = tree.nodes.new("ShaderNodeSeparateXYZ")
            tree.links.new(socket, node.inputs[0])
            return node.outputs

        def free(op, a, b=0.0):
            node = tree.nodes.new("ShaderNodeMath")
            node.operation = op
            g.set(node.inputs[0], a)
            g.set(node.inputs[1], b)
            return node.outputs[0]

        colour = times(picture(images["color"]), attribute("hue").outputs["Color"])
        shining = obj.data.name == "glow"
        if not shining:
            # Leaves turn yellow and brown in blotches.
            sick = g.math("MULTIPLY", g.ramp(g.noise(9.0, 5.0), 0.56, 0.74), 0.4)
            colour = g.mix(sick, colour, times(colour, (1.9, 1.15, 0.6, 1)))
            colour = times(colour, g.mix(g.noise(30.0, 4.0), (0.62, 0.62, 0.62, 1), (1.36, 1.36, 1.36, 1)))
        # Veins: a midrib with side veins, or rays out from a pad's stalk.
        across, along, strong = split(attribute("rib").outputs["Vector"])
        rib = g.ramp(free("ABSOLUTE", across), 0.16, 0.03)
        vein = g.ramp(free("ABSOLUTE", free("SUBTRACT", free("FRACT", free("ADD", along, 8.0)), 0.5)), 0.13, 0.03)
        lines = g.math("MULTIPLY", g.math("MAXIMUM", rib, g.math("MULTIPLY", vein, 0.55)), strong)
        x, y, strong = split(attribute("disc").outputs["Vector"])
        far = free("SQRT", free("ADD", free("MULTIPLY", x, x), free("MULTIPLY", y, y)))
        ray = free("MULTIPLY", free("ABSOLUTE", free("SINE", free("MULTIPLY", free("ARCTAN2", y, x), 5.5))), far)
        rays = g.math("MULTIPLY", g.math("MULTIPLY", g.ramp(ray, 0.13, 0.02), g.ramp(far, 1.0, 0.7)), g.math("MULTIPLY", strong, 0.6))
        colour = g.mix(g.math("MAXIMUM", lines, rays), colour, times(colour, (2.0, 1.75, 1.7, 1)))
        # Moss: clumps of two greens, creeping over what it grows on.
        clump = g.ramp(g.noise(70.0, 3.0), 0.36, 0.66)
        green = g.mix(clump, (0.016, 0.027, 0.006, 1), (0.105, 0.145, 0.03, 1))
        green = times(green, g.mix(g.noise(8.0, 3.0), (0.5, 0.6, 0.6, 1), (1.6, 1.4, 1.2, 1)))
        green = times(green, attribute("hue").outputs["Color"])
        spread = free("ADD", attribute("moss").outputs["Fac"], free("MULTIPLY", free("SUBTRACT", g.noise(7.0, 8.0), 0.5), 1.1))
        colour = g.mix(g.ramp(spread, 0.44, 0.58), colour, green)
        dark = 0.75 if shining else 0.28
        occlusion = tree.nodes.new("ShaderNodeSeparateColor")
        tree.links.new(picture(images["orm"]), occlusion.inputs[0])
        colour = times(colour, g.mix(occlusion.outputs["Red"], (dark, dark, dark, 1), (1, 1, 1, 1)))
        emit = tree.nodes.new("ShaderNodeEmission")
        tree.links.new(colour, emit.inputs["Color"])
        output = next(n for n in tree.nodes if n.type == "OUTPUT_MATERIAL")
        tree.links.new(emit.outputs[0], output.inputs["Surface"])
        target = tree.nodes.new("ShaderNodeTexImage")
        target.image = atlas
        tree.nodes.active = target
        obj.data.materials.clear()
        obj.data.materials.append(mat)
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.bake(type="EMIT", use_clear=False)
    fill(atlas)
    atlas.pack()
    for obj in objects:
        obj.data.materials.clear()
        obj.data.materials.append(final(obj, atlas))
        for name, _ in Solid.LAYERS + (("level", None),):
            if name in obj.data.attributes:
                obj.data.attributes.remove(obj.data.attributes[name])


def fill(image):
    """Grows the baked islands over the empty texels, so smaller mip levels
    do not take in black."""
    size = image.size[0]
    pixels = np.empty(size * size * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(size, size, 4)
    known = pixels[..., 3] > 0.5
    mean = pixels[known][:, :3].mean(axis=0)
    for _ in range(16):
        total, count = np.zeros((size, size, 3), np.float32), np.zeros((size, size, 1), np.float32)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            near = np.roll(known, step, axis)[..., None]
            total += np.roll(pixels[..., :3], step, axis) * near
            count += near
        grow = ~known & (count[..., 0] > 0)
        pixels[grow, :3] = (total / np.maximum(count, 1))[grow]
        known |= grow
    pixels[~known, :3] = mean
    pixels[..., 3] = 1
    image.pixels.foreach_set(pixels.ravel())


def final(obj, atlas):
    shining = obj.data.name == "glow"
    mat = bpy.data.materials.new("glow" if shining else "plant")
    mat.use_nodes = True
    tree = mat.node_tree
    shader = tree.nodes["Principled BSDF"]
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image = atlas
    tree.links.new(node.outputs["Color"], shader.inputs["Base Color"])
    shader.inputs["Metallic"].default_value = 0.0
    shader.inputs["Roughness"].default_value = 0.6 if "lily" in obj.data.name or shining else 0.9
    if shining:
        tree.links.new(node.outputs["Color"], shader.inputs["Emission Color"])
        shader.inputs["Emission Strength"].default_value = 1.0
    return mat


# name: (builder, reach of the occlusion in metres)
PLANTS = {
    "lily-pads": (lily_pads("lily-pads", 3, 1.5, 9, 11, flowers=2), 0.05),
    "lily-pads-1": (lily_pads("lily-pads-1", 7, 1.9, 10, 7, buds=3), 0.05),
    "lily-pads-2": (lily_pads("lily-pads-2", 16, 1.4, 9, 20), 0.05),
    "sedge": (sedge("sedge", 4, 74, 0.8, 1.0, 0.18), 0.12),
    "sedge-1": (sedge("sedge-1", 10, 62, 0.84, 0.95, 0.12, heads=3), 0.12),
    "sedge-2": (sedge("sedge-2", 22, 74, 0.68, 1.1, 0.4), 0.12),
    "marsh-plants": (broad_leaved, 0.12),
    "marsh-plants-1": (horsetails, 0.05),
    "marsh-plants-2": (creeping_mat, 0.08),
    "glow-plants": (bells, 0.05),
    "glow-plants-1": (curls, 0.05),
    "glow-plants-2": (bulbs, 0.05),
    "mossy-log": (mossy_log("mossy-log", 5, 3.2, 0.25, 0.25, 0.12, [(0.3, -0.9, 0.3), (0.68, 0.6, 0.22)], [(0.42, 1, 5), (0.8, -1, 4), (0.2, -1, 3)], False), 0.15),
    "mossy-log-1": (mossy_log("mossy-log-1", 13, 2.2, 0.21, 0.15, -0.1, [(0.6, -0.7, 0.26)], [(0.3, 1, 6), (0.72, 1, 3), (0.55, -1, 5)], True), 0.15),
}


def main():
    folder, only = arguments(__doc__)
    for name, (build, reach) in PLANTS.items():
        if only is None or name in only:
            reset()
            objects = finish_baked(build(), folder, 512, reach)
            paint(objects, 512)
            export(OUT / f"{name}.glb", objects)


main()
