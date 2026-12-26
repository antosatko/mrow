"""Builds what people leave on fields and what stands in swamps, in
assets/props/ from scratch: fences, bales, haystacks, potato piles, picnic
tables and reeds (`terrain/breakables.rs` holds their colliders, which these
fill), and dead trees (`terrain/swamp.rs`). Each is one mesh standing on the
origin, its length along X; numbered files are variants.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_fields.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_baked, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
PANEL = 3.0  # length of a fence panel, as in `breakables.rs`

PALETTE = {
    "rail": Surface("timber", (0.44, 0.38, 0.31), 0.8, contrast=1.5, bump=1.6, wear=0.4, bare=(0.6, 0.55, 0.47), bare_metal=0.0),
    "post": Surface("bark", (0.36, 0.31, 0.26), 0.7, contrast=1.3, bump=1.5, grime=0.7),
    "planks": Surface("timber", (0.52, 0.38, 0.24), 0.9, contrast=1.2, bump=1.2, wear=0.4, bare=(0.64, 0.55, 0.42), bare_metal=0.0),
    "iron": Surface("steel", (0.24, 0.235, 0.23), 0.5, 0.6, 1.6, wear=0.4, bare=(0.4, 0.24, 0.15), bare_metal=0.2),
    "straw": Surface("straw", (0.76, 0.63, 0.36), 0.8, contrast=1.7, bump=2.0, grime=0.25),
    "wound": Surface("straw", (0.74, 0.62, 0.36), 0.8, contrast=1.6, bump=2.0, grime=0.25, across=True),
    "stalks": Surface("straw", (0.84, 0.72, 0.44), 0.4, contrast=1.3, grime=0.1),
    "twine": Surface("canvas", (0.36, 0.5, 0.42), 0.1),
    "potato": Surface("leather", (0.62, 0.47, 0.29), 0.3, 0.0, 1.1, contrast=1.4, bump=1.2, grime=0.7),
    "earth": Surface("grain", (0.27, 0.2, 0.14), 0.5, contrast=1.4, bump=2.0),
    "reed": Surface("canvas", (0.38, 0.47, 0.19), 0.3, contrast=0.9, bump=0.5, grime=0.3),
    "dry": Surface("canvas", (0.6, 0.53, 0.3), 0.3, contrast=0.9, bump=0.5, grime=0.3),
    "cattail": Surface("leather", (0.3, 0.18, 0.09), 0.1, 0.0, 1.2, contrast=1.2, grime=0.2),
    "bark": Surface("bark", (0.44, 0.41, 0.36), 1.3, contrast=1.5, bump=2.0),
    "heart": Surface("timber", (0.62, 0.52, 0.38), 0.5, contrast=1.5, bump=1.5),
}


def tube(points, radius, sides, tile, jag=None):
    """A bent, tapering limb through `points` as a solid for `Part._batch`.
    `radius` gives its thickness from the share of the way along and the
    angle round it. `jag` moves the points of the far end along the limb."""
    points = [Vector(p) for p in points]
    rows, uvs, side, run = [], [], None, 0.0
    girth = max(round(math.tau * radius(0, 0) / tile), 1) * tile
    lengths = []
    for i, p in enumerate(points):
        along = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        side = (side - along * side.dot(along)).normalized() if side else along.orthogonal().normalized()
        up = along.cross(side)
        if i:
            run += (p - points[i - 1]).length
        lengths.append(run)
        t = i / (len(points) - 1)
        for k in range(sides):
            a = math.tau * k / sides
            at = p + radius(t, a) * (side * math.cos(a) + up * math.sin(a))
            if jag and i == len(points) - 1:
                at += along * jag[k % len(jag)]
            rows.append(at)
    faces = []
    for i in range(len(points) - 1):
        for k in range(sides):
            n = (k + 1) % sides
            faces.append((i * sides + k, i * sides + n, (i + 1) * sides + n, (i + 1) * sides + k))
            u0, u1 = girth * k / sides, girth * (k + 1) / sides
            uvs += [(u0, lengths[i]), (u1, lengths[i]), (u1, lengths[i + 1]), (u0, lengths[i + 1])]
    if not jag:
        faces.append(tuple(range((len(points) - 1) * sides, len(points) * sides)))
        uvs += [(0.02 * math.cos(math.tau * k / sides), 0.02 * math.sin(math.tau * k / sides)) for k in range(sides)]
    return rows, faces, uvs


def fence(name, seed, broken=False):
    def build():
        part = Part(name, PALETTE)
        part.random.seed(seed)
        part.vary = 0.15
        rnd = part.random
        # The post, split from a trunk, with a slanted top.
        ring = [0.082 * rnd.uniform(0.88, 1.12) for _ in range(9)]
        part._batch("post", [tube([(0, 0, -0.45), (0.005, 0.0, 0.4), (-0.008, 0.012, 1.17)], lambda t, a: ring[round(a / math.tau * 9) % 9] * (1 - 0.1 * t), 9, 0.7, [0.025 * math.cos(math.tau * k / 9) for k in range(9)])], True)
        part.lathe("heart", (-0.008, 0.012, 1.13), Z, [(0, 0.074), (0.035, 0.062), (0.045, 0)], 9)
        rails = []
        for z, lean in ((0.97, 0.014), (0.52, -0.01)):
            half = PANEL / 2 + 0.05
            path = []
            for i in range(5):
                x = -half + 2 * half * i / 4
                # Both ends keep their height, so panels meet.
                bow = rnd.uniform(-0.02, 0.02) if 0 < i < 4 else 0
                path.append((x, -0.105 + bow * 0.5, z + x * lean * 0.6 + bow))
            if broken and z < 0.7:
                # Come off its nail at one end, down in the grass.
                path = [(-half, -0.105, z), (-half * 0.4, -0.11, z - 0.06), (0.1, -0.12, z - 0.12), (half * 0.6, -0.13, z - 0.3), (half, -0.14, z - 0.44)]
            flat = [rnd.uniform(0.9, 1.1) for _ in range(6)]
            rails.append(tube(path, lambda t, a, flat=flat: 0.078 * flat[round(a / math.tau * 6) % 6] * (0.75 + 0.35 * abs(math.sin(a))), 6, 0.8))
            part.rods("iron", [((0, -0.2, z - 0.005), (0, -0.1, z), 0.011)], 6)
        part._batch("rail", rails, True)
        return part

    return build


def bale():
    """Wound round X and lying on its side, a little flattened by its
    weight."""
    part = Part("bale", PALETTE)
    part.vary = 0.12
    rnd = part.random
    r, w = 0.74, 0.65
    half = [(-w - 0.02, 0.0), (-w, 0.1), (-w - 0.025, 0.14), (-w - 0.005, 0.25), (-w - 0.03, 0.3), (-w, 0.42), (-w - 0.025, 0.48), (-w + 0.005, 0.6), (-w + 0.02, 0.67), (-w + 0.07, r - 0.02)]
    rim = [(x, r + d) for x, d in ((-0.42, 0.0), (-0.3, -0.012), (-0.12, 0.008), (0.1, -0.01), (0.3, 0.008), (0.44, -0.008))]
    part.lathe("wound", (0, 0, 0.72), X, half + rim + [(-x, d) for x, d in reversed(half)], 28, smooth=50)
    part.pieces[-1].data.transform(Matrix.Diagonal((1, 1.02, 0.985, 1)))
    # The net's edges and twine.
    for x in (-0.5, -0.25, 0.0, 0.25, 0.5):
        part.lathe("twine", (x - 0.008, 0, 0.71), X, [(0, r + 0.004), (0.004, r + 0.016), (0.012, r + 0.016), (0.016, r + 0.004)], 28)
    # Loose stalks.
    stalks = []
    for i in range(110):
        a = rnd.uniform(-0.3, math.pi + 0.3)
        if i % 3:
            x = rnd.uniform(-w, w)
            at = Vector((x, (r - 0.01) * math.cos(a), 0.72 + (r - 0.01) * math.sin(a)))
            way = Vector((rnd.uniform(-0.6, 0.6), -math.sin(a) + 0.35 * math.cos(a), math.cos(a) + 0.35 * math.sin(a)))
        else:
            s, q = rnd.choice((-1, 1)), rnd.uniform(0.2, r)
            at = Vector((s * w, q * math.cos(a), 0.72 + q * math.sin(a)))
            way = Vector((s * 0.5, rnd.uniform(-1, 1), rnd.uniform(-1, 0.6)))
        stalks.append((at, at + way.normalized() * rnd.uniform(0.06, 0.17), 0.005, 0.002))
    part.rods("stalks", stalks, 3)
    return part


def haystack():
    """A stack raked down into a rounded cone, shaggy with loose hay."""
    part = Part("haystack", PALETTE)
    part.vary = 0.22
    rnd = part.random
    waves = [(rnd.uniform(0, math.tau), n, rnd.uniform(0.02, 0.05)) for n in (2, 3, 5, 7)]
    tall = 2.5

    def radius(up, a):
        swell = 1 + sum(d * math.sin(n * a + s + up * 3) for s, n, d in waves)
        return 1.48 * max(1 - up**2.2, 0) ** 0.6 * swell

    sides, rows = 26, 14
    points, faces, uvs = [], [], []
    for i in range(rows):
        up = (i / rows) ** 0.9
        for k in range(sides):
            a = math.tau * k / sides
            r = radius(up, a) * rnd.uniform(0.95, 1.04)
            points.append(Vector((r * math.cos(a), r * math.sin(a), up * tall - 0.1 + rnd.uniform(-0.03, 0.03))))
    points.append(Vector((0, 0, tall - 0.05)))
    for i in range(rows - 1):
        for k in range(sides):
            n = (k + 1) % sides
            faces.append((i * sides + k, i * sides + n, (i + 1) * sides + n, (i + 1) * sides + k))
            uvs += [(k * 0.35, i * 0.2), ((k + 1) * 0.35, i * 0.2), ((k + 1) * 0.35, (i + 1) * 0.2), (k * 0.35, (i + 1) * 0.2)]
    for k in range(sides):
        faces.append(((rows - 1) * sides + k, (rows - 1) * sides + (k + 1) % sides, rows * sides))
        uvs += [(k * 0.35, 2.6), ((k + 1) * 0.35, 2.6), ((k + 0.5) * 0.35, 3.0)]
    part._batch("straw", [(points, faces, uvs)], True)
    # Forkfuls hanging down over each other: loose bundles that spread.
    stalks = []
    for i in range(190):
        up = rnd.uniform(0.04, 0.99)
        a = i * 2.39996
        out = Vector((math.cos(a), math.sin(a), 0))
        side = Vector((-out.y, out.x, 0))
        at = out * radius(up, a) * 0.96 + Vector((0, 0, up * tall - 0.1))
        for _ in range(4):
            low = max(up - rnd.uniform(0.07, 0.2), 0.0)
            turn = a + rnd.uniform(-0.17, 0.17)
            end = Vector((math.cos(turn), math.sin(turn), 0)) * (radius(low, turn) + rnd.uniform(0.02, 0.1)) + Vector((0, 0, low * tall - 0.1))
            stalks.append((at + side * rnd.uniform(-0.05, 0.05), end, rnd.uniform(0.018, 0.034), 0.003))
    # Single stalks standing off it.
    for _ in range(120):
        up, a = rnd.uniform(0, 0.98), rnd.uniform(0, math.tau)
        out = Vector((math.cos(a), math.sin(a), 0))
        at = out * radius(up, a) + Vector((0, 0, up * tall - 0.1))
        way = out * rnd.uniform(0.3, 1) + Vector((rnd.uniform(-0.7, 0.7), rnd.uniform(-0.7, 0.7), rnd.uniform(-1, 0.4)))
        stalks.append((at, at + way.normalized() * rnd.uniform(0.1, 0.24), 0.008, 0.002))
    part.rods("straw", stalks, 3)
    # The pole it was built round.
    part.rod("rail", (0, 0, tall - 0.4), (0.03, 0.02, tall + 0.28), 0.04, 0.03, sides=7)
    return part


def potato_pile():
    part = Part("potato-pile", PALETTE)
    part.vary = 0.25
    rnd = part.random
    part.lathe("earth", (0, 0, -0.08), Z, [(0, 1.42), (0.1, 1.33), (0.35, 0.98), (0.62, 0.6), (0.82, 0.25), (0.88, 0)], 18, smooth=70)
    count = 125
    for i in range(count):
        out = math.sqrt((i + 0.4) / count) * 1.36
        a = i * 2.39996 + rnd.uniform(-0.12, 0.12)
        z = 0.02 + 0.86 * (1 - out / 1.4) + rnd.uniform(-0.01, 0.05)
        size = rnd.uniform(0.085, 0.13)
        part.ball("potato", (0, 0, 0), size, 4, 7)
        lump = Matrix.Diagonal((rnd.uniform(1.25, 1.6), rnd.uniform(0.95, 1.15), rnd.uniform(0.8, 0.95), 1))
        turn = Matrix.Rotation(rnd.uniform(0, math.tau), 4, "Z") @ Matrix.Rotation(rnd.uniform(-0.6, 0.6), 4, "Y")
        part.pieces[-1].data.transform(Matrix.Translation((out * math.cos(a), out * math.sin(a), z)) @ turn @ lump)
    return part


def picnic_table():
    part = Part("picnic-table", PALETTE)
    part.vary = 0.2
    rnd = part.random
    for y, z, wide in [(-0.3 + i * 0.2, 0.775, 0.185) for i in range(4)] + [(s * y, 0.47, 0.135) for s in (-1, 1) for y in (0.65, 0.795)]:
        part.box("planks", (rnd.uniform(-0.012, 0.012), y, z), (1.9, wide, 0.045), 0.007, segments=1)
        part.rods("iron", [((x, y + e * wide * 0.27, z + 0.018), (x, y + e * wide * 0.27, z + 0.026), 0.009) for x in (-0.65, 0.65) for e in (-1, 1)], 6)
    for x in (-0.65, 0.65):
        s = math.copysign(1, x)
        part.box("planks", (x, 0, 0.725), (0.045, 0.72, 0.09), 0.006, segments=1)
        part.box("planks", (x, 0, 0.402), (0.045, 1.72, 0.095), 0.006, segments=1)
        for side in (-1, 1):
            part.beams("planks", [((x - s * 0.046, side * 0.66, -0.04), (x - s * 0.046, side * 0.24, 0.75), 0.045, 0.1, (0, 1, 0))])
            part.rods("iron", [((x + s * 0.02, side * 0.425, 0.402), (x + s * 0.034, side * 0.425, 0.402), 0.014), ((x + s * 0.02, side * 0.255, 0.722), (x + s * 0.034, side * 0.255, 0.722), 0.014)], 6)
        # A brace from under the top to the bench beam.
        part.beams("planks", [((x - s * 0.02, 0, 0.42), (x - s * 0.5, 0, 0.74), 0.09, 0.04)])
    return part


def blade(foot, out, side, tall, lean, wide):
    """A leaf from `foot` as a solid for `Part._batch`, bending over towards
    `out`, its width along `side`."""
    points, faces, uvs = [], [], []
    steps = 4
    for s in range(steps + 1):
        t = s / steps
        # Up, then over at the tip.
        at = foot + Vector((0, 0, tall * (t - 0.18 * lean * 3 * t**3) - 0.1 * (1 - t))) + out * tall * lean * t**2.2
        w = wide * (1 - t**2.5) + 0.002
        points += [at - side * w, at + side * w]
        if s:
            b = 2 * s
            faces.append((b - 2, b - 1, b + 1, b))
            uvs += [(0, tall * (t - 1 / steps)), (2 * wide, tall * (t - 1 / steps)), (2 * wide, tall * t), (0, tall * t)]
    return points, faces, uvs


def reeds(name, seed, blades, heads, dry, clear=0.0):
    """A clump of blades and cattails; nothing grows within `clear` metres of
    its middle."""

    def build():
        part = Part(name, PALETTE)
        part.random.seed(seed)
        part.vary = 0.25
        rnd = part.random
        leaves = {"reed": [], "dry": []}
        for i in range(blades):
            a = i * 2.39996 + rnd.uniform(-0.3, 0.3)
            out = Vector((math.cos(a), math.sin(a), 0))
            foot = out * (clear + 0.42 * math.sqrt(rnd.random()))
            tall, lean = rnd.uniform(1.0, 1.9), rnd.uniform(0.08, 0.4)
            side = Vector((-out.y, out.x, 0)).lerp(out, rnd.uniform(-0.5, 0.5)).normalized()
            wide = rnd.uniform(0.018, 0.03)
            solid = blade(foot, out, side, tall, lean, wide)
            leaves["dry" if rnd.random() < dry else "reed"].append(solid)
        for surface, solids in leaves.items():
            if solids:
                part._batch(surface, solids, True)
        for i in range(heads):
            a = i * 2.4 + rnd.uniform(-0.4, 0.4)
            foot = Vector((math.cos(a), math.sin(a), 0)) * (clear + rnd.uniform(0.05, 0.32))
            tall = rnd.uniform(1.55, 2.0)
            lean = Vector((math.cos(a), math.sin(a), 0)) * rnd.uniform(0.02, 0.14)
            top = foot + lean + Vector((0, 0, tall))
            part.rods("reed", [(foot + Vector((0, 0, -0.1)), top, 0.011, 0.006)], 4)
            along = (top - foot).normalized()
            long = rnd.uniform(0.17, 0.25)
            part.lathe("cattail", top - along * (long + 0.12), along, [(0, 0.006), (0.012, 0.024), (long * 0.5, 0.028), (long - 0.012, 0.024), (long, 0.006)], 7, smooth=70)
        return part

    return build


# name: (seed, trunk height, girth, lean, whether snapped, branches as
# (share of the way up, length, angle out from the trunk, turn))
DEAD = {
    "dead_tree": (11, 6.4, 0.29, 0.35, False, [(0.33, 0.9, 1.2, 5.4), (0.4, 2.3, 1.05, 0.2), (0.5, 2.8, 0.9, 2.5), (0.6, 2.3, 0.85, 4.4), (0.7, 1.8, 0.75, 1.2), (0.78, 1.5, 0.7, 5.6), (0.86, 1.3, 0.6, 3.4)]),
    "dead_tree-1": (23, 3.5, 0.32, 0.12, True, [(0.42, 0.6, 1.2, 5.6), (0.55, 1.9, 1.0, 1.1), (0.74, 1.0, 1.1, 3.9)]),
    "dead_tree-2": (37, 5.4, 0.27, 0.6, False, [(0.34, 3.2, 0.62, 3.4), (0.45, 0.8, 1.2, 1.6), (0.56, 2.2, 0.9, 0.7), (0.68, 1.9, 0.85, 5.0), (0.8, 1.5, 0.7, 2.3)]),
    "dead_tree-3": (41, 4.7, 0.25, 0.2, True, [(0.38, 1.0, 1.2, 0.8), (0.48, 2.1, 1.1, 5.2), (0.6, 2.5, 0.95, 2.0), (0.76, 1.7, 0.8, 3.8)]),
}


def dead_tree(name):
    seed, tall, girth, lean, snapped, branches = DEAD[name]

    def build():
        part = Part(name, PALETTE)
        part.random.seed(seed)
        part.vary = 0.1
        rnd = part.random
        solids, bare = [], []

        def grow(start, way, long, thick, steps, wander, rise):
            """A crooked path from `start`, bending upward by `rise`."""
            path, way = [Vector(start)], Vector(way).normalized()
            for _ in range(steps):
                way = (way + Vector((rnd.uniform(-1, 1), rnd.uniform(-1, 1), rnd.uniform(-0.6, 0.6))) * wander + Vector((0, 0, rise))).normalized()
                path.append(path[-1] + way * long / steps)
            return path

        def limb(path, base, tip, sides, broken):
            knots = [rnd.uniform(0.9, 1.12) for _ in range(sides)]
            jag = [rnd.uniform(-0.5, 1.0) * base * 1.6 for _ in range(sides)] if broken else None
            taper = lambda t, a: (base + (tip - base) * t**0.8) * knots[round(a / math.tau * sides) % sides]
            solids.append(tube(path, taper, sides, 1.3, jag))
            if broken:
                # Splinters standing out of the break.
                end, along = path[-1], (path[-1] - path[-2]).normalized()
                for _ in range(5 if sides > 6 else 2):
                    off = along.orthogonal().normalized()
                    off.rotate(Matrix.Rotation(rnd.uniform(0, math.tau), 3, along))
                    foot = end - along * base * 1.4 + off * tip * rnd.uniform(0.1, 0.55)
                    bare.append((foot, foot + along * base * rnd.uniform(2.0, 4.2) + off * 0.02, tip * 0.42, 0.004))

        def branch(start, way, long, thick, depth):
            path = grow(start, way, long, thick, 5 if depth else 3, 0.2, 0.07)
            broken = depth == 1 and rnd.random() < 0.3
            limb(path, thick, thick * (0.55 if broken else 0.16), 6 if depth else 4, broken)
            if not depth:
                return
            for i in range(rnd.randint(2, 4)):
                k = rnd.randint(2, len(path) - 2)
                along = (path[k + 1] - path[k]).normalized()
                off = along.orthogonal().normalized()
                off.rotate(Matrix.Rotation(rnd.uniform(0, math.tau), 3, along))
                off.z = abs(off.z) * 0.6
                branch(path[k], along * 0.7 + off, long * rnd.uniform(0.25, 0.5), thick * (1 - 0.8 * k / len(path)) * 0.5, depth - 1)

        turn = rnd.uniform(0, math.tau)
        tilt = Vector((math.cos(turn), math.sin(turn), 0)) * lean / tall
        trunk = [Vector((0, 0, -0.35)), Vector((0, 0, 0.0)), Vector((0, 0, 0.3))]
        steps = 8
        for i in range(1, steps + 1):
            t = i / steps
            sway = Vector((rnd.uniform(-1, 1), rnd.uniform(-1, 1), 0)) * 0.13 * min(t * 3, 1)
            trunk.append(Vector((0, 0, 0.3 + (tall - 0.3) * t)) + tilt * tall * t**1.5 + sway)
        sides, lobes = 11, rnd.uniform(0, math.tau)
        end = girth * (0.62 if snapped else 0.16)

        def width(t, a):
            # Swollen and lobed where it meets the ground.
            flare = max(0.0, 1 - t * 4.5) ** 2
            return (girth + (end - girth) * t**0.9) * (1 + flare * (0.55 + 0.3 * math.cos(5 * a + lobes)) + 0.05 * math.sin(3 * a + 7 * t))

        solids.append(tube(trunk, width, sides, 1.3, [rnd.uniform(-0.25, 0.4) for _ in range(sides)] if snapped else None))
        if snapped:
            top = trunk[-1]
            for i in range(9):
                a, r = i * 2.4, end * math.sqrt(rnd.random()) * 0.55
                foot = top + Vector((r * math.cos(a), r * math.sin(a), -0.35))
                bare.append((foot, foot + Vector((0.02 * math.cos(a), 0.02 * math.sin(a), rnd.uniform(0.35, 0.8))), end * 0.24, 0.006))
        # Roots reaching over the wet ground.
        for i in range(5):
            a = lobes + math.tau * (i + rnd.uniform(-0.25, 0.25)) / 5
            out = Vector((math.cos(a), math.sin(a), 0))
            far = rnd.uniform(0.7, 1.15)
            side = Vector((-out.y, out.x, 0)) * rnd.uniform(-0.2, 0.2)
            path = [out * 0.1 + Vector((0, 0, 0.32)), out * 0.36 + Vector((0, 0, 0.13)), out * far * 0.7 + side * 0.6 + Vector((0, 0, 0.03)), out * far + side + Vector((0, 0, -0.16))]
            limb(path, girth * 0.42, girth * 0.12, 6, False)
        for up, long, angle, round_ in branches:
            at = up * steps
            k = min(int(at), steps - 1)
            start = trunk[k + 2].lerp(trunk[k + 3], at - k)
            way = Vector((math.sin(angle) * math.cos(round_), math.sin(angle) * math.sin(round_), math.cos(angle)))
            branch(start, way, long, girth * (1 - 0.7 * up) * 0.5, 2 if long > 1.2 else 1)
        part._batch("bark", solids, True)
        if bare:
            part.rods("heart", bare, 4)
        return part

    return build


# name: (builder, baked texture size or None to tile, reach of the grime)
PROPS = {
    "field-fence": (fence("field-fence", 3), 512, 0.12),
    "field-fence-1": (fence("field-fence-1", 8), 512, 0.12),
    "field-fence-2": (fence("field-fence-2", 21, True), 512, 0.12),
    "bale": (bale, 1024, 0.15),
    "haystack": (haystack, 1024, 0.25),
    "potato-pile": (potato_pile, 1024, 0.1),
    "picnic-table": (picnic_table, 1024, 0.1),
    "reeds": (reeds("reeds", 5, 30, 5, 0.15), 512, 0.08),
    "reeds-1": (reeds("reeds-1", 9, 34, 2, 0.3), 512, 0.08),
    "reeds-2": (reeds("reeds-2", 14, 24, 8, 0.1), 512, 0.08),
    **{name: (dead_tree(name), None, 0.5) for name in DEAD},
}


def main():
    folder, only = arguments(__doc__)
    for name, (build, size, reach) in PROPS.items():
        if only is None or name in only:
            reset()
            part = build()
            obj = finish_baked([part], folder, size, reach)[0] if size else finish_tiled(part, folder, 512, reach)
            export(OUT / f"{name}.glb", [obj])


if __name__ == "__main__":
    main()
