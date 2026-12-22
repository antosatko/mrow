"""Builds what stands in the streets, gardens and parks of towns, in
assets/props/ from scratch, one mesh each with its foot at the origin, and
its front facing -Y (the game's +Z). Lengths of fence and hedge run
along X and are 2.4 m long (`terrain/towns/furniture.rs` lays them end to end).
The parked cars are the players' vehicles, thinned out and repainted.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_street.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

ASSETS = Path(__file__).resolve().parent.parent / "assets"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def plain(tint, rough=1.0, texture="rubber", tile=0.6):
    return Surface(texture, tint, tile, 0.0, rough, contrast=0.35, bump=0.3)


PALETTE = {
    "iron": Surface("steel", (0.07, 0.085, 0.08), 0.6, 0.35, 1.5, contrast=1.2),
    "steel": Surface("steel", (0.55, 0.56, 0.57), 0.8, 0.7, 1.2),
    "gold": Surface("steel", (0.7, 0.5, 0.16), 0.6, 0.6, 1.0),
    "bronze": Surface("rust", (0.2, 0.33, 0.27), 0.9, 0.35, 0.9, contrast=0.9),
    "stone": Surface("concrete", (0.68, 0.65, 0.58), 1.6, contrast=1.2),
    "rubble": Surface("stones", (0.52, 0.49, 0.44), 1.5, contrast=1.2, bump=1.4),
    "wood": Surface("timber", (0.42, 0.27, 0.15), 1.1, contrast=1.1),
    "white": Surface("timber", (0.82, 0.81, 0.77), 1.2, contrast=0.6),
    "green": Surface("timber", (0.13, 0.27, 0.2), 1.2, contrast=0.7),
    "roof": Surface("steel", (0.24, 0.38, 0.33), 1.0, 0.3, 1.5, contrast=1.4),
    "soil": Surface("grain", (0.16, 0.11, 0.07), 0.8),
    "glass": Surface("steel", (0.6, 0.66, 0.66), 1.0, 0.0, 0.2, contrast=0.3, bump=0.1),
    "milk": plain((0.9, 0.88, 0.8), 0.5),
    "red": plain((0.62, 0.05, 0.045), 0.7, "steel", 1.0),
    "blue": plain((0.08, 0.2, 0.42), 0.8, "steel", 1.0),
    "cloth": Surface("canvas", (0.85, 0.82, 0.73), 0.4),
    "cloth-red": Surface("canvas", (0.6, 0.13, 0.11), 0.4),
    "leaf": plain((0.13, 0.25, 0.055)),
    "leaf-dark": plain((0.085, 0.165, 0.045)),
    "leaf-light": plain((0.24, 0.37, 0.09)),
    "petal-red": plain((0.72, 0.06, 0.07)),
    "petal-yellow": plain((0.9, 0.68, 0.1)),
    "petal-pink": plain((0.86, 0.42, 0.56)),
    "petal-white": plain((0.9, 0.89, 0.85)),
    "petal-blue": plain((0.3, 0.27, 0.68)),
}
PETALS = ("petal-red", "petal-yellow", "petal-pink", "petal-white", "petal-blue")


def leaves(part, at, count, size, surfaces=("leaf", "leaf", "leaf-light")):
    """`count` leaf blades where `at()` puts them: (point, way out)."""
    rnd = part.random
    sheets = {name: [] for name in surfaces}
    for _ in range(count):
        point, out = at()
        out = (Vector(out) + Vector([rnd.uniform(-0.8, 0.8) for _ in range(3)])).normalized()
        side = out.orthogonal().normalized()
        side.rotate(Matrix.Rotation(rnd.uniform(0, math.tau), 3, out))
        up = out.cross(side)
        s = size * rnd.uniform(0.7, 1.3)
        p = Vector(point)
        corners = [p - up * s, p + side * s * 0.5 + out * s * 0.2, p + up * s, p - side * s * 0.5 + out * s * 0.2]
        # Both sides, since materials here are culled from behind.
        uvs = [(0, 0), (s, s), (0, 2 * s), (-s, s)]
        sheets[rnd.choice(surfaces)].append((corners, [(0, 1, 2, 3)], uvs))
    for name, solids in sheets.items():
        if solids:
            part._batch(name, solids, False)


def on_box(rnd, low, high):
    """Points on the top and sides of a box, by area."""
    size = [b - a for a, b in zip(low, high)]
    areas = [size[0] * size[1], size[0] * size[2] * 2, size[1] * size[2] * 2]

    def at():
        pick = rnd.uniform(0, sum(areas))
        p = [rnd.uniform(a, b) for a, b in zip(low, high)]
        axis = 2 if pick < areas[0] else 1 if pick < areas[0] + areas[1] else 0
        way = 1 if axis == 2 else rnd.choice((-1, 1))
        p[axis] = high[axis] if way > 0 else low[axis]
        out = [0, 0, 0]
        out[axis] = way
        return p, out

    return at


def on_ball(rnd, centre, radius, squash=1.0, low=-0.2):
    def at():
        z = rnd.uniform(low, 1)
        a, r = rnd.uniform(0, math.tau), math.sqrt(1 - z * z)
        out = Vector((r * math.cos(a), r * math.sin(a), z))
        return Vector(centre) + Vector((out.x * radius, out.y * radius, out.z * radius * squash)), out

    return at


def lantern(part, x, y, z, s=1.0):
    """A four-sided glazed lantern, its foot at `z`."""
    put = lambda k, r, h: [(x + a * r * s, y + b * r * s, z + h * s) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))][k]
    part.lathe("iron", (x, y, z - 0.06 * s), Z, [(0, 0.05 * s), (0.06 * s, 0.13 * s), (0.08 * s, 0)], 8)
    part.hull("milk", [put(k, r, h) for k in range(4) for r, h in ((0.105, 0.03), (0.175, 0.45))], 0)
    part.beams("iron", [(put(k, 0.115, 0.0), put(k, 0.19, 0.47), 0.026 * s, 0.026 * s) for k in range(4)] + [(put(k, 0.19, 0.46), put((k + 1) % 4, 0.19, 0.46), 0.035 * s, 0.035 * s) for k in range(4)])
    part.hull("iron", [put(k, r, h) for k in range(4) for r, h in ((0.24, 0.48), (0.08, 0.64), (0.05, 0.72))], 0.004)
    part.ball("gold", (x, y, z + 0.75 * s), 0.035 * s, 4, 8)


def column(part, tall):
    """A fluted cast-iron column on a stepped base."""
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.2), (0.12, 0.2), (0.14, 0.16), (0.55, 0.13), (0.6, 0.16), (0.66, 0.15), (0.72, 0.085), (0.9, 0.075), (tall - 0.5, 0.05), (tall - 0.46, 0.085), (tall - 0.4, 0.085), (tall - 0.36, 0.05), (tall, 0.045), (tall, 0)], 14)
    part.rods("iron", [((math.cos(a) * 0.07, math.sin(a) * 0.07, 0.8), (math.cos(a) * 0.046, math.sin(a) * 0.046, tall - 0.5), 0.012) for a in [math.tau * i / 8 for i in range(8)]], 4)


def street_lamp():
    part = Part("street-lamp", PALETTE)
    column(part, 3.7)
    part.beams("iron", [((-0.3, 0, 3.25), (0.3, 0, 3.25), 0.03, 0.03)])
    lantern(part, 0, 0, 3.78, 1.25)
    return part


def street_lamp_double():
    part = Part("street-lamp-1", PALETTE)
    column(part, 4.3)
    for s in (-1, 1):
        part.cable("iron", [(0, 0, 3.75), (s * 0.28, 0, 3.72), (s * 0.55, 0, 3.95), (s * 0.68, 0, 4.12)], 0.025, 6, 4)
        part.cable("iron", [(0, 0, 4.1), (s * 0.2, 0, 4.16), (s * 0.34, 0, 4.02), (s * 0.24, 0, 3.9), (s * 0.16, 0, 3.98)], 0.014, 5, 3)
        lantern(part, s * 0.68, 0, 4.2, 1.05)
    part.lathe("gold", (0, 0, 4.3), Z, [(0, 0.05), (0.1, 0.07), (0.25, 0.015), (0.4, 0)], 8)
    return part


def town_bench():
    part = Part("town-bench", PALETTE)
    part.vary = 0.12
    part.beams("wood", [((-0.95, -0.42 + i * 0.105, 0.45 - (i == 3) * 0.012), (0.95, -0.42 + i * 0.105, 0.45 - (i == 3) * 0.012), 0.09, 0.035) for i in range(5)])
    part.beams("wood", [((-0.95, 0.05 + i * 0.035, 0.58 + i * 0.125), (0.95, 0.05 + i * 0.035, 0.58 + i * 0.125), 0.1, 0.03, (0, -1, 0.28)) for i in range(4)])
    for x in (-0.8, 0.8):
        part.cable("iron", [(x, -0.46, 0), (x, -0.4, 0.22), (x, -0.42, 0.42), (x, 0.0, 0.42), (x, 0.08, 0.7), (x, 0.19, 1.02)], 0.024, 6, 3)
        part.cable("iron", [(x, 0.2, 0), (x, 0.06, 0.2), (x, 0.0, 0.42)], 0.024, 6, 3)
        part.cable("iron", [(x, 0.1, 0.72), (x, -0.2, 0.7), (x, -0.42, 0.66), (x, -0.4, 0.45)], 0.02, 6, 3)
    return part


def litter_bin():
    part = Part("litter-bin", PALETTE)
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.2), (0.06, 0.2), (0.08, 0.17), (0.09, 0)], 16)
    part.lathe("iron", (0, 0, 0.09), Z, [(0, 0.22), (0.7, 0.22), (0.7, 0.19), (0.3, 0.19), (0.3, 0)], 16)
    part.beams("green", [((math.cos(a) * 0.235, math.sin(a) * 0.235, 0.14), (math.cos(a) * 0.235, math.sin(a) * 0.235, 0.74), 0.075, 0.02, (math.cos(a), math.sin(a), 0)) for a in [math.tau * i / 16 for i in range(16)]])
    for z in (0.12, 0.76):
        part.ring("gold" if z > 0.5 else "iron", (0, 0, z), Z, 0.245, 0.014, 18, 5)
    part.lathe("iron", (0, 0, 0.98), Z, [(0, 0.26), (0.04, 0.25), (0.14, 0.1), (0.17, 0)], 16)
    part.beams("iron", [((math.cos(a) * 0.2, math.sin(a) * 0.2, 0.78), (math.cos(a) * 0.2, math.sin(a) * 0.2, 1.0), 0.03, 0.02) for a in [math.tau * i / 4 for i in range(4)]])
    return part


def bollard():
    part = Part("bollard", PALETTE)
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.12), (0.1, 0.12), (0.13, 0.085), (0.72, 0.065), (0.74, 0.09), (0.79, 0.09), (0.81, 0.06), (0.86, 0.08), (0.94, 0.06), (0.98, 0)], 14)
    part.lathe("gold", (0, 0, 0.66), Z, [(0, 0.072), (0.04, 0.071)], 14)
    return part


def flowers(part, at, count, size, surfaces):
    rnd = part.random
    for name in surfaces:
        solids = []
        for _ in range(count // len(surfaces)):
            p, out = at()
            p = Vector(p) + Vector(out) * size * rnd.uniform(0.6, 1.5)
            turn = rnd.uniform(0, 1)
            points = [p + Vector((0, 0, size * 0.35))] + [p + Vector((math.cos(turn + math.tau * i / 5) * size, math.sin(turn + math.tau * i / 5) * size, rnd.uniform(-0.2, 0.2) * size)) for i in range(5)]
            solids.append((points, [(0, 1 + i, 1 + (i + 1) % 5) for i in range(5)], [(0, 0), (size, 0), (0, size)] * 5))
        part._batch(name, solids, False)


def planter(name, colours):
    part = Part(name, PALETTE)
    part.lathe("stone", (0, 0, 0), Z, [(0, 0.42), (0.08, 0.42), (0.12, 0.3), (0.18, 0.3), (0.45, 0.55), (0.55, 0.6), (0.62, 0.62), (0.64, 0.56), (0.55, 0.52), (0.55, 0)], 20)
    part.ball("leaf-dark", (0, 0, 0.66), 0.46, 5, 10, 0.55)
    dome = on_ball(part.random, (0, 0, 0.68), 0.5, 0.62, 0.0)
    leaves(part, dome, 150, 0.07)
    flowers(part, dome, 54, 0.055, colours)
    return part


def flower_bed(name, colours):
    """3 m by 1.3 m, edged with stone."""
    part = Part(name, PALETTE)
    part.beams("stone", [((-1.5, s * 0.6, 0.06), (1.5, s * 0.6, 0.06), 0.1, 0.22) for s in (-1, 1)] + [((s * 1.45, -0.55, 0.06), (s * 1.45, 0.55, 0.06), 0.1, 0.22) for s in (-1, 1)])
    part.box("soil", (0, 0, 0.05), (2.8, 1.1, 0.16), 0)
    rnd = part.random
    field = lambda: ((rnd.uniform(-1.35, 1.35), rnd.uniform(-0.5, 0.5), 0.2 + rnd.uniform(-0.05, 0.1)), (0, 0, 1))
    leaves(part, field, 260, 0.085)
    # Rows of one colour each, as gardeners plant them.
    rows = len(colours)
    for i, colour in enumerate(colours):
        y = -0.42 + 0.84 * (i + 0.5) / rows
        line = lambda y=y: ((rnd.uniform(-1.35, 1.35), y + rnd.uniform(-0.12, 0.12), 0.27 + rnd.uniform(-0.04, 0.08)), (0, 0, 1))
        flowers(part, line, 46, 0.062, (colour,))
    return part


FENCE = 2.4


def fence_picket():
    part = Part("garden-fence", PALETTE)
    part.vary = 0.08
    h = FENCE / 2
    part.beams("white", [((s * (h - 0.05), 0, -0.3), (s * (h - 0.05), 0, 1.08), 0.09, 0.09) for s in (-1, 1)] + [((-h, 0.035, z), (h, 0.035, z), 0.03, 0.08) for z in (0.3, 0.8)])
    n = 15
    for i in range(n):
        x = -h + 0.2 + i * (FENCE - 0.4) / (n - 1)
        part.beams("white", [((x, 0, 0.08), (x, 0, 0.93), 0.085, 0.022, Y)])
        part.hull("white", [(x + s * 0.0425, y, 0.93) for s in (-1, 1) for y in (-0.011, 0.011)] + [(x, y, 1.0) for y in (-0.011, 0.011)], 0)
    part.beams("white", [((s * (h - 0.05), 0, 1.08), (s * (h - 0.05), 0, 1.12), 0.12, 0.12) for s in (-1, 1)])
    return part


def fence_wall():
    """A low rubble wall with iron rails on it."""
    part = Part("garden-fence-1", PALETTE)
    h = FENCE / 2
    part.box("rubble", (0, 0, 0.12), (FENCE, 0.3, 0.84), 0)
    part.box("stone", (0, 0, 0.57), (FENCE, 0.38, 0.08), 0)
    part.box("stone", (-h + 0.16, 0, 0.45), (0.34, 0.36, 1.5), 0)
    part.box("stone", (-h + 0.16, 0, 1.23), (0.42, 0.44, 0.09), 0)
    n = 13
    part.beams("iron", [((-h + 0.33, 0, z), (h, 0, z), 0.03, 0.03) for z in (0.68, 1.02)] + [((x, 0, 0.6), (x, 0, 1.12), 0.018, 0.018) for x in [-h + 0.45 + i * (FENCE - 0.5) / n for i in range(n)]])
    return part


def hedge(name, tall, deep):
    part = Part(name, PALETTE)
    low, high = (-FENCE / 2, -deep / 2, 0), (FENCE / 2, deep / 2, tall)
    part.box("leaf-dark", (0, 0, tall / 2 - 0.1), (FENCE - 0.04, deep - 0.1, tall + 0.12), 0)
    leaves(part, on_box(part.random, low, high), 620, 0.062, ("leaf", "leaf", "leaf-dark", "leaf-light"))
    return part


def fence_boards():
    part = Part("garden-fence-3", PALETTE)
    part.vary = 0.16
    h = FENCE / 2
    part.beams("wood", [((s * (h - 0.06), 0.03, -0.3), (s * (h - 0.06), 0.03, 1.15), 0.11, 0.11) for s in (-1, 1)])
    part.beams("wood", [((-h, -0.03 * (-1) ** i, 0.2 + i * 0.21), (h, -0.03 * (-1) ** i, 0.2 + i * 0.21), 0.025, 0.17) for i in range(5)])
    return part


def park_fence():
    part = Part("park-fence", PALETTE)
    h = FENCE / 2
    part.box("stone", (0, 0, 0.02), (FENCE, 0.24, 0.32), 0)
    part.beams("iron", [((-h, 0, z), (h, 0, z), 0.035, 0.03) for z in (0.32, 1.22)] + [((-h + 0.03, 0, 0.1), (-h + 0.03, 0, 1.5), 0.055, 0.055)])
    part.ball("gold", (-h + 0.03, 0, 1.54), 0.045, 4, 8)
    n = 16
    for i in range(1, n):
        x = -h + 0.03 + i * FENCE / n
        part.beams("iron", [((x, 0, 0.18), (x, 0, 1.34), 0.02, 0.02)])
        part.rods("iron", [((x, 0, 1.33), (x, 0, 1.43), 0.022, 0.002)], 4)
    return part


def gate_post():
    part = Part("gate-post", PALETTE)
    part.box("stone", (0, 0, 0.12), (0.72, 0.72, 0.5), 0.015)
    part.box("stone", (0, 0, 1.15), (0.56, 0.56, 1.7), 0.012)
    for z in (0.75, 1.15, 1.55):
        part.box("stone", (0, 0, z), (0.6, 0.6, 0.3), 0.02)
    part.box("stone", (0, 0, 2.05), (0.76, 0.76, 0.14), 0.02)
    part.lathe("stone", (0, 0, 2.1), Z, [(0, 0.26), (0.08, 0.2), (0.12, 0.12), (0.2, 0.2), (0.35, 0.25), (0.5, 0.2), (0.6, 0.06), (0.66, 0)], 14, smooth=60)
    return part


def bandstand():
    """An eight-sided iron pavilion 7 m across on a stone floor."""
    part = Part("bandstand", PALETTE)
    part.vary = 0.08
    r = 3.3
    ring = lambda radius, z, n=8: [Vector((radius * math.cos(math.tau * (i + 0.5) / n), radius * math.sin(math.tau * (i + 0.5) / n), z)) for i in range(n)]
    part.hull("rubble", [*ring(r + 0.25, -0.6), *ring(r + 0.25, 0.72)], 0)
    part.hull("stone", [*ring(r + 0.4, 0.72), *ring(r + 0.4, 0.84)], 0.01)
    n = 18
    part.beams("wood", [((-3.0 + 0.0, -3.0 + (i + 0.5) * 6 / n, 0.845), (3.0, -3.0 + (i + 0.5) * 6 / n, 0.845), 6 / n - 0.02, 0.03) for i in range(3, n - 3)])
    for i in range(4):
        part.box("stone", (0, -r - 0.15 - 0.32 * i, 0.62 - i * 0.2), (2.1, 0.36, 0.2 + 0.02), 0.01)
        part.box("stone", (0, -r - 0.15 - 0.16 * i, 0.3 - i * 0.1), (2.0, 0.4 + 0.32 * i, 0.5), 0)
    posts = ring(r - 0.1, 0.84)
    for p in posts:
        part.lathe("green", p, Z, [(0, 0.13), (0.3, 0.13), (0.34, 0.07), (2.5, 0.055), (2.55, 0.1), (2.7, 0.12), (2.75, 0)], 10)
        inward = -Vector((p.x, p.y, 0)).normalized()
    tops = ring(r - 0.1, 3.5)
    for i in range(8):
        a, b = posts[i], posts[(i + 1) % 8]
        ta, tb = tops[i], tops[(i + 1) % 8]
        part.beams("green", [(ta, tb, 0.12, 0.2)])
        # Lacework under the eave.
        for k in range(9):
            t = (k + 0.5) / 9
            drop = 0.14 + 0.42 * abs(2 * t - 1) ** 2.2
            q = ta.lerp(tb, t)
            part.beams("white", [(q, q - Vector((0, 0, drop)), 0.035, 0.035)])
        curve = [ta.lerp(tb, t) - Vector((0, 0, 0.14 + 0.42 * abs(2 * t - 1) ** 2.2)) for t in (0.03, 0.2, 0.4, 0.6, 0.8, 0.97)]
        part.beams("white", [(p, q, 0.04, 0.04) for p, q in zip(curve, curve[1:])])
        # Railing, open where the steps are.
        if (a + b).y / 2 < -r * 0.85:
            continue
        part.beams("green", [(a + Vector((0, 0, z)), b + Vector((0, 0, z)), 0.05, 0.05) for z in (0.12, 0.88)])
        part.beams("iron", [(a.lerp(b, (k + 0.5) / 12) + Vector((0, 0, 0.12)), a.lerp(b, (k + 0.5) / 12) + Vector((0, 0, 0.88)), 0.02, 0.02) for k in range(12)])
    # A roof that sweeps up to a finial.
    levels = [(r + 0.55, 3.5), (r - 0.4, 3.95), (r - 1.5, 4.6), (1.0, 5.25), (0.55, 5.8)]
    for (ra, za), (rb, zb) in zip(levels, levels[1:]):
        low, high = ring(ra, za), ring(rb, zb)
        for i in range(8):
            j = (i + 1) % 8
            out = (low[i] + low[j]) / 2
            up = Vector((out.x, out.y, 0)).normalized() * (zb - za) + Vector((0, 0, ra - rb))
            t = up.normalized() * 0.05
            part.hull("roof", [low[i], low[j], high[j], high[i], low[i] + t, low[j] + t, high[j] + t, high[i] + t], 0)
        part.rods("roof", [(low[i] + Vector((0, 0, 0.05)), high[i] + Vector((0, 0, 0.05)), 0.04) for i in range(8)], 5)
    part.beams("white", [(a - Vector((0, 0, 0.08)), b - Vector((0, 0, 0.08)), 0.05, 0.2) for a, b in zip(ring(r + 0.55, 3.5), ring(r + 0.55, 3.5)[1:] + ring(r + 0.55, 3.5)[:1])])
    part.lathe("gold", (0, 0, 5.78), Z, [(0, 0.5), (0.08, 0.42), (0.2, 0.12), (0.4, 0.2), (0.55, 0.12), (0.7, 0.03), (1.3, 0.01), (1.3, 0)], 12, smooth=60)
    return part


def statue():
    """A bronze horse and rider on a stone plinth."""
    part = Part("statue", PALETTE)
    for size, z, h in (((3.6, 2.4), 0.1, 0.5), ((3.0, 1.8), 0.5, 0.4)):
        part.box("stone", (0, 0, z), (*size, h), 0.02)
    part.box("stone", (0, 0, 1.55), (2.5, 1.25, 1.8), 0.02)
    part.box("stone", (0, 0, 2.52), (2.8, 1.5, 0.2), 0.03)
    part.box("gold", (0, -0.635, 1.6), (1.1, 0.03, 0.6), 0.01)
    z = 2.62
    b = "bronze"
    # The horse walks towards +X, one foreleg raised.
    part.box(b, (0, 0, z + 0.04), (2.3, 0.9, 0.08), 0.02)
    part.lathe(b, (-0.85, 0, z + 1.42), X, [(0, 0.0), (0.05, 0.22), (0.3, 0.37), (0.8, 0.34), (1.3, 0.37), (1.6, 0.28), (1.7, 0.0)], 16, smooth=80)
    part.cable(b, [(0.6, 0, z + 1.55), (0.95, 0, z + 1.95), (1.12, 0, z + 2.3)], 0.19, 10, 5)
    part.lathe(b, (1.02, 0, z + 2.42), (0.86, 0, -0.5), [(0, 0.05), (0.06, 0.16), (0.28, 0.14), (0.52, 0.09), (0.6, 0.08), (0.64, 0)], 10, smooth=80)
    for s in (-1, 1):
        part.rods(b, [((1.05, s * 0.07, z + 2.5), (1.06, s * 0.08, z + 2.68), 0.045, 0.01)], 6)
    part.hull(b, [(x, y, h) for y in (-0.04, 0.04) for x, h in ((0.55, z + 1.85), (0.95, z + 2.58), (1.05, z + 2.55), (0.8, z + 1.95))], 0.01)
    # Each leg from its joint at the body: knee, fetlock, hoof.
    legs = [((-0.66, 0.2), [(-0.62, 0.78), (-0.84, 0.42), (-0.78, 0.12)]), ((-0.62, -0.2), [(-0.42, 0.8), (-0.6, 0.42), (-0.5, 0.12)]), ((0.6, 0.18), [(0.62, 0.7), (0.62, 0.4), (0.6, 0.12)]), ((0.64, -0.18), [(1.0, 1.08), (0.92, 0.74), (0.8, 0.62)])]
    for (x, y), ((kx, kz), (fx, fz), (hx, hz)) in legs:
        top, knee, low, hoof = ((x, y, z + 1.45), (kx, y, z + kz), (fx, y, z + fz), (hx, y, z + hz))
        part.rods(b, [(top, knee, 0.2, 0.085)], 10)
        part.rods(b, [(knee, low, 0.075, 0.052), (low, hoof, 0.055, 0.05)], 8)
        part.ball(b, knee, 0.09, 5, 8)
        part.lathe(b, (hx, y, z + hz - 0.09), Z, [(0, 0.1), (0.1, 0.065), (0.12, 0)], 10)
    part.rods(b, [((-0.88, 0, z + 1.62), (-1.08, 0, z + 1.42), 0.05, 0.1), ((-1.08, 0, z + 1.42), (-1.12, 0, z + 0.8), 0.1, 0.03)], 8)
    # The rider, a sword raised.
    part.lathe(b, (-0.02, 0, z + 1.75), Z, [(0, 0.2), (0.2, 0.19), (0.5, 0.25), (0.68, 0.22), (0.74, 0.08), (0.84, 0.07)], 12, smooth=70)
    part.ball(b, (0.0, 0, z + 2.72), 0.135, 7, 10, 1.15)
    part.lathe(b, (-0.02, 0, z + 2.76), Z, [(0, 0.27), (0.03, 0.25), (0.04, 0.14), (0.16, 0.12), (0.18, 0)], 12)
    for s in (-1, 1):
        part.cable(b, [(0, s * 0.12, z + 1.78), (0.25, s * 0.38, z + 1.55), (0.12, s * 0.42, z + 1.05), (0.2, s * 0.42, z + 0.92)], 0.085, 8, 4)
    part.cable(b, [(0, 0.24, z + 2.35), (0.2, 0.34, z + 2.05), (0.5, 0.14, z + 2.0)], 0.06, 7, 4)
    part.cable(b, [(0, -0.24, z + 2.38), (0.25, -0.42, z + 2.6), (0.42, -0.4, z + 2.95)], 0.06, 7, 4)
    part.rods(b, [((0.4, -0.4, z + 2.9), (0.75, -0.42, z + 3.75), 0.022, 0.006)], 6)
    part.hull(b, [(-0.1, s * 0.25, z + 2.42) for s in (-1, 1)] + [(-0.55, s * 0.45, z + 1.5) for s in (-1, 1)] + [(-0.45, s * 0.42, z + 1.46) for s in (-1, 1)], 0.02)
    return part


def swings():
    part = Part("swings", PALETTE)
    for x in (-1.9, 1.9):
        part.rods("red", [((x, s * 0.95, -0.2), (x, 0, 2.5), 0.045) for s in (-1, 1)], 8)
    part.rods("red", [((-2.0, 0, 2.5), (2.0, 0, 2.5), 0.05)], 8)
    for x, lean in ((-0.85, 0.12), (0.85, -0.2)):
        part.rods("steel", [((x + s * 0.24, 0, 2.48), (x + s * 0.24, lean, 0.55), 0.01) for s in (-1, 1)], 4)
        part.box("wood", (x, lean, 0.53), (0.56, 0.2, 0.04), 0)
    return part


def slide():
    part = Part("slide", PALETTE)
    part.beams("steel", [((0, -0.55, 1.8), (0, -3.0, 0.35), 0.5, 0.03, (0, -0.5, 1)), ((0, -3.0, 0.35), (0, -3.6, 0.3), 0.5, 0.03)])
    part.beams("blue", [((s * 0.27, -0.5, 1.92), (s * 0.27, -3.0, 0.47), 0.05, 0.2) for s in (-1, 1)] + [((s * 0.27, -3.0, 0.42), (s * 0.27, -3.6, 0.36), 0.05, 0.12) for s in (-1, 1)])
    part.box("wood", (0, 0, 1.78), (0.8, 1.1, 0.06), 0)
    part.beams("blue", [((s * 0.4, y, -0.2), (s * 0.4, y, 2.7), 0.07, 0.07) for s in (-1, 1) for y in (-0.5, 0.5)] + [((s * 0.4, -0.5, 2.4), (s * 0.4, 0.5, 2.4), 0.05, 0.05) for s in (-1, 1)])
    part.beams("red", [((s * 0.62, 0, 2.6), (0, 0, 3.1), 1.4, 0.04, (s * 0.5, 0, 0.62)) for s in (-1, 1)])
    part.beams("blue", [((s * 0.25, 1.35, -0.1), (s * 0.25, 0.5, 1.8), 0.05, 0.05) for s in (-1, 1)])
    part.beams("steel", [((-0.25, 1.2 - i * 0.17, 0.24 + i * 0.36), (0.25, 1.2 - i * 0.17, 0.24 + i * 0.36), 0.05, 0.03) for i in range(5)])
    return part


def bus_shelter():
    """4 m long, open to the street in front."""
    part = Part("bus-shelter", PALETTE)
    part.beams("green", [((x, y, -0.2), (x, y, 2.35), 0.09, 0.09) for x in (-2, 0, 2) for y in (0.6,)] + [((x, -0.5, -0.2), (x, -0.5, 2.45), 0.09, 0.09) for x in (-2, 2)])
    part.beams("green", [((-2, 0.6, z), (2, 0.6, z), 0.05, 0.08) for z in (0.35, 1.2, 2.3)] + [((s * 2, -0.5, z), (s * 2, 0.6, z), 0.05, 0.08) for s in (-1, 1) for z in (0.35, 2.3)])
    part.beams("glass", [((x, 0.6, 0.4), (x, 0.6, 2.26), 1.86, 0.015, Y) for x in (-1, 1)] + [((s * 2, 0.08, 0.4), (s * 2, 0.08, 2.26), 0.95, 0.015, X) for s in (-1, 1)])
    part.beams("roof", [((0, 0.85, 2.38), (0, -0.85, 2.55), 4.5, 0.08)])
    part.beams("white", [((-2.25, -0.87, 2.54), (2.25, -0.87, 2.54), 0.04, 0.2)])
    part.beams("wood", [((-1.7, 0.42 - i * 0.12, 0.48), (1.7, 0.42 - i * 0.12, 0.48), 0.1, 0.04) for i in range(3)])
    part.beams("iron", [((x, 0.3, 0), (x, 0.3, 0.46), 0.05, 0.25) for x in (-1.4, 0, 1.4)])
    part.box("blue", (1.2, 0.575, 1.55), (0.62, 0.03, 0.9), 0.005)
    part.box("white", (1.2, 0.555, 1.5), (0.52, 0.02, 0.66), 0)
    part.rods("iron", [((2.5, -0.65, -0.2), (2.5, -0.65, 2.7), 0.035)], 8)
    part.lathe("red", (2.48, -0.65, 2.55), X, [(0, 0.24), (0.04, 0.24)], 18)
    part.beams("white", [((2.5, -0.87, 2.55), (2.5, -0.43, 2.55), 0.06, 0.12)])
    return part


def phone_box():
    part = Part("phone-box", PALETTE)
    part.box("red", (0, 0, 0.08), (0.95, 0.95, 0.24), 0.01)
    part.box("glass", (0, 0, 1.2), (0.76, 0.76, 2.0), 0)
    part.beams("red", [((a * 0.41, b * 0.41, 0.15), (a * 0.41, b * 0.41, 2.3), 0.11, 0.11) for a in (-1, 1) for b in (-1, 1)])
    bars = []
    for i in range(9):
        z = 0.42 + i * 0.21
        bars += [((-0.38, s * 0.39, z), (0.38, s * 0.39, z), 0.03, 0.03) for s in (-1, 1)] + [((s * 0.39, -0.38, z), (s * 0.39, 0.38, z), 0.03, 0.03) for s in (-1, 1)]
    for t in (-0.2, 0.2):
        bars += [((t, s * 0.39, 0.3), (t, s * 0.39, 2.2), 0.03, 0.03) for s in (-1, 1)] + [((s * 0.39, t, 0.3), (s * 0.39, t, 2.2), 0.03, 0.03) for s in (-1, 1)]
    part.beams("red", bars)
    part.box("red", (0, 0, 0.3), (0.86, 0.86, 0.28), 0)
    part.box("red", (0, 0, 2.38), (0.98, 0.98, 0.3), 0.01)
    part.beams("white", [((-0.3, s * 0.495, 2.38), (0.3, s * 0.495, 2.38), 0.012, 0.14) for s in (-1, 1)])
    part.hull("red", [(a * r, b * r, z) for a in (-1, 1) for b in (-1, 1) for r, z in ((0.47, 2.52), (0.3, 2.68), (0.1, 2.74))], 0.01)
    return part


def post_box():
    part = Part("post-box", PALETTE)
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.27), (0.14, 0.27), (0.16, 0.24)], 20)
    part.lathe("red", (0, 0, 0.14), Z, [(0, 0.23), (1.15, 0.23), (1.16, 0.28), (1.23, 0.28), (1.3, 0.2), (1.34, 0)], 20)
    part.box("iron", (0, -0.225, 1.12), (0.27, 0.03, 0.05), 0)
    part.box("white", (0, -0.226, 0.86), (0.2, 0.02, 0.22), 0)
    part.ring("gold", (0, 0, 0.5), Z, 0.232, 0.008, 20, 4)
    return part


def cafe_table(name, cloth):
    """A round table with two chairs under a parasol."""
    part = Part(name, PALETTE)
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.28), (0.04, 0.26), (0.06, 0.04), (0.7, 0.03), (0.7, 0)], 12)
    part.lathe("white", (0, 0, 0.7), Z, [(0, 0.4), (0.035, 0.4), (0.035, 0)], 20)
    part.rods("steel", [((0, 0, 0.7), (0, 0, 2.5), 0.022)], 8)
    n = 8
    for i in range(n):
        a, b = math.tau * i / n, math.tau * (i + 1) / n
        corner = lambda t, r, z: Vector((r * math.cos(t), r * math.sin(t), z))
        colour = cloth if i % 2 else "cloth"
        t = Vector((0, 0, 0.012))
        rim = [corner(a, 1.35, 2.12), corner(b, 1.35, 2.12)]
        part.hull(colour, [*rim, corner(a, 0.03, 2.52), corner(b, 0.03, 2.52), *[p + t for p in rim], corner(a, 0.03, 2.535)], 0)
        part.hull(colour, [*rim, *[p - Vector((0, 0, 0.13)) for p in rim], *[p * 0.99 + Vector((0, 0, 0.02)) for p in rim]], 0)
    for side in (-1, 1):
        x = side * 0.72
        part.lathe("wood", (x, 0, 0.44), Z, [(0, 0.2), (0.03, 0.2), (0.03, 0)], 12)
        part.rods("iron", [((x + a * 0.13, b * 0.13, 0.45), (x + a * 0.2, b * 0.19, 0), 0.012) for a in (-1, 1) for b in (-1, 1)], 5)
        part.cable("iron", [(x + side * 0.1, -0.17, 0.45), (x + side * 0.24, -0.16, 0.8), (x + side * 0.26, 0, 0.92), (x + side * 0.24, 0.16, 0.8), (x + side * 0.1, 0.17, 0.45)], 0.014, 5, 4)
    return part


def bike_rack():
    part = Part("bike-rack", PALETTE)
    for i in range(3):
        x = -0.8 + i * 0.8
        part.cable("steel", [(x, -0.4, -0.1), (x, -0.4, 0.6), (x, -0.25, 0.8), (x, 0.25, 0.8), (x, 0.4, 0.6), (x, 0.4, -0.1)], 0.025, 7, 4)
    # Two bicycles leaning in it.
    for x, colour in ((-0.68, "blue"), (0.92, "red")):
        for y in (-0.5, 0.5):
            part.ring("iron", (x, y, 0.34), X, 0.32, 0.017, 20, 5)
            part.rods("steel", [((x, y, 0.34), (x, y + 0.31 * math.cos(a), 0.34 + 0.31 * math.sin(a)), 0.004) for a in [math.tau * k / 8 for k in range(8)]], 3)
        lines = [((-0.5, 0.34), (-0.32, 0.86)), ((-0.36, 0.76), (0.16, 0.8)), ((-0.36, 0.7), (0.05, 0.32)), ((0.05, 0.32), (0.18, 0.92)), ((0.5, 0.34), (0.05, 0.32)), ((0.5, 0.34), (0.16, 0.78))]
        part.rods(colour, [((x, *a), (x, *b), 0.017) for a, b in lines], 6)
        part.rods("iron", [((x - 0.25, -0.36, 0.95), (x + 0.25, -0.36, 0.95), 0.014), ((x, -0.32, 0.84), (x, -0.36, 0.96), 0.014)], 6)
        part.box("iron", (x, 0.2, 0.95), (0.13, 0.26, 0.06), 0.01)
    return part


def signpost():
    """A finger post: ways to places, without words."""
    part = Part("signpost", PALETTE)
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.13), (0.3, 0.12), (0.35, 0.06), (2.9, 0.045), (2.92, 0.08), (3.0, 0.08), (3.1, 0)], 10)
    part.ball("gold", (0, 0, 3.12), 0.07, 5, 8)
    for i, (turn, long, colour) in enumerate(((0.2, 1.05, "green"), (2.6, 0.9, "green"), (4.4, 1.0, "blue"))):
        z = 2.72 - i * 0.25
        way, up = Vector((math.cos(turn), math.sin(turn), 0)), Vector((0, 0, 1))
        side = way.cross(up) * 0.018
        outline = [(0.05, -0.09), (long, -0.09), (long + 0.12, 0), (long, 0.09), (0.05, 0.09)]
        part.hull(colour, [way * a + up * (z + b) + side * s for a, b in outline for s in (-1, 1)], 0)
        part.hull("white", [way * a + up * (z + b) + side * s * 1.2 for a, b in ((0.18, -0.02), (long - 0.1, -0.02), (long - 0.1, 0.02), (0.18, 0.02)) for s in (-1, 1)], 0)
    return part


def trimmed_tree():
    """A box tree clipped into a ball over a cone, in a tub."""
    part = Part("topiary", PALETTE)
    part.box("wood", (0, 0, 0.28), (0.62, 0.62, 0.56), 0)
    part.beams("iron", [((-0.32, s * 0.315, z), (0.32, s * 0.315, z), 0.02, 0.05) for s in (-1, 1) for z in (0.12, 0.46)] + [((s * 0.315, -0.32, z), (s * 0.315, 0.32, z), 0.02, 0.05) for s in (-1, 1) for z in (0.12, 0.46)])
    part.rods("wood", [((0, 0, 0.5), (0, 0, 1.7), 0.04)], 7)
    for z, r in ((1.0, 0.38), (1.72, 0.28)):
        part.ball("leaf-dark", (0, 0, z), r * 0.93, 7, 12)
        leaves(part, on_ball(part.random, (0, 0, z), r, 1.0, -1.0), int(1500 * r * r), 0.05, ("leaf", "leaf-dark", "leaf-light"))
    return part


BUILDS = {
    "street-lamp": street_lamp,
    "street-lamp-1": street_lamp_double,
    "town-bench": town_bench,
    "litter-bin": litter_bin,
    "bollard": bollard,
    "planter": lambda: planter("planter", ("petal-red", "petal-white")),
    "planter-1": lambda: planter("planter-1", ("petal-pink", "petal-blue")),
    "flower-bed": lambda: flower_bed("flower-bed", ("petal-red", "petal-yellow", "petal-red")),
    "flower-bed-1": lambda: flower_bed("flower-bed-1", ("petal-blue", "petal-white", "petal-pink")),
    "garden-fence": fence_picket,
    "garden-fence-1": fence_wall,
    "garden-fence-2": lambda: hedge("garden-fence-2", 1.15, 0.6),
    "garden-fence-3": fence_boards,
    "park-fence": park_fence,
    "hedge": lambda: hedge("hedge", 0.6, 0.5),
    "gate-post": gate_post,
    "bandstand": bandstand,
    "statue": statue,
    "swings": swings,
    "slide": slide,
    "bus-shelter": bus_shelter,
    "phone-box": phone_box,
    "post-box": post_box,
    "cafe-table": lambda: cafe_table("cafe-table", "cloth-red"),
    "cafe-table-1": lambda: cafe_table("cafe-table-1", "green"),
    "bike-rack": bike_rack,
    "signpost": signpost,
    "topiary": trimmed_tree,
}
LEAFY = {"garden-fence-2", "hedge", "planter", "planter-1", "flower-bed", "flower-bed-1", "topiary"}

# name: the vehicle, its axle's half width and half length, wheel radius and
# how far the wheels tuck in (`vehicle.rs`), and its new paint (or its own).
CARS = {
    "parked-car": ("hatchback", (0.12, 0.24, 0.4)),
    "parked-car-1": ("hatchback", (0.68, 0.66, 0.6)),
    "parked-car-2": ("truck", (0.16, 0.27, 0.17)),
    "parked-car-3": ("hatchback", (0.5, 0.36, 0.1)),
    "parked-car-4": ("truck", (0.6, 0.58, 0.53)),
}
MOUNTS = {"hatchback": (0.76, 1.16, 0.31), "truck": (0.92, 1.6, 0.38)}


def repaint(image, hue, tint):
    """Gives the texels near `hue` (0 to 1) the colour `tint` instead."""
    pixels = np.empty(image.size[0] * image.size[1] * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    rgb = pixels.reshape(-1, 4)[:, :3]
    high, low = rgb.max(1), rgb.min(1)
    span = np.maximum(high - low, 1e-4)
    r, g, b = rgb.T
    own = np.where(high == r, ((g - b) / span) % 6, np.where(high == g, (b - r) / span + 2, (r - g) / span + 4)) / 6
    near = np.abs((own - hue + 0.5) % 1 - 0.5) < 0.06
    share = (np.clip((span / np.maximum(high, 1e-3) - 0.45) / 0.25, 0, 1) * near)[:, None]
    painted = high[(share[:, 0] > 0.9)]
    level = high[:, None] / (np.median(painted) if len(painted) else 1)
    rgb[:] = rgb * (1 - share) + np.clip(np.array(tint) * level, 0, 1) * share
    image.pixels.foreach_set(pixels)
    image.update()


def parked_car(name):
    model, tint = CARS[name]
    across, along, radius = MOUNTS[model]
    bpy.ops.import_scene.gltf(filepath=str(ASSETS / "vehicles" / f"{model}.glb"))
    meshes = sorted((o for o in bpy.context.scene.objects if o.type == "MESH"), key=lambda o: -max(o.dimensions))
    body, wheel = meshes[0], meshes[1]
    for obj in (body, wheel):
        obj.data.transform(obj.matrix_world)
        obj.matrix_world = Matrix()
        obj.parent = None
    objects = [body]
    for x in (-1, 1):
        for y in (-1, 1):
            copy = bpy.data.objects.new("wheel", wheel.data.copy())
            bpy.context.scene.collection.objects.link(copy)
            turn = Matrix.Rotation(0 if x > 0 else math.pi, 4, "Z")
            copy.data.transform(Matrix.Translation((x * across, y * along, -0.5)) @ turn @ Matrix.Scale(radius, 4))
            objects.append(copy)
    bpy.data.objects.remove(wheel)
    for obj, limit in zip(objects, (5200, 500, 500, 500, 500)):
        count = sum(len(p.vertices) - 2 for p in obj.data.polygons)
        bpy.context.view_layer.objects.active = obj
        if count > limit:
            thin = obj.modifiers.new("thin", "DECIMATE")
            thin.ratio = limit / count
            bpy.ops.object.modifier_apply(modifier=thin.name)
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    body.data.transform(Matrix.Translation((0, 0, 0.5 + radius)))
    body.data.name = name
    done = set()
    for slot in body.material_slots:
        for node in slot.material.node_tree.nodes:
            if node.type == "TEX_IMAGE" and node.image and node.image.name not in done:
                done.add(node.image.name)
                node.image.scale(1024, 1024)
                if any(link.to_socket.name in ("Base Color", "A", "Color") for out in node.outputs for link in out.links) and node.image.colorspace_settings.name == "sRGB":
                    repaint(node.image, {"hatchback": 0.0, "truck": 0.11}[model], tint)
                node.image.pack()
    return body


def main():
    folder, only = arguments(__doc__)
    for name, build in BUILDS.items():
        if only is None or name in only:
            reset()
            part = build()
            assert part.name == name, name
            size = 256 if name in LEAFY else 512
            export(ASSETS / "props" / f"{name}.glb", [finish_tiled(part, folder, size, 0.35)])
    for name in CARS:
        if only is None or name in only:
            reset()
            export(ASSETS / "props" / f"{name}.glb", [parked_car(name)])


main()
