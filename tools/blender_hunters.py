"""Builds assets/hunters/heli.glb: an armed transport helicopter after the
Mi-4. The tank's builder (`blender_t17.py`) shares its paints and fir boughs.

Named nodes, front to +Y (the game's -Z), with the origin in the middle of the
cabin under the mast. "hull" holds "rotor" (turns about its upright axis),
"tail-rotor" (about X), and "mount" (turns) with "guns" (tilts) under the belly.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_hunters.py -- <texture folder>
"""

import math
import sys
from pathlib import Path

import bmesh
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_soviet as soviet  # noqa: E402
from blender_kit import arguments, reset  # noqa: E402
from blender_ships import PALETTE, X, Y, Z, Fleet, girdle, new, painted, rivets  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "hunters"

LOOKS = {
    **PALETTE,
    **soviet.LOOKS,
    "iron": Surface("steel", (0.2, 0.19, 0.18), 0.6, 0.6, 1.6, contrast=2.0),
    "track": Surface("rust", (0.19, 0.165, 0.145), 0.7, 0.45, 1.1, contrast=1.8, wear=0.9, bare=(0.52, 0.5, 0.47), grime=1.2),
    "rubber": Surface("rubber", (0.075, 0.075, 0.075), 0.5, grime=1.4),
    "tarp": Surface("canvas", (0.21, 0.225, 0.14), 0.5, contrast=1.2, grime=1.0),
    "log": Surface("bark", (0.27, 0.215, 0.16), 0.7, contrast=1.3),
    "needles": Surface("canvas", (0.085, 0.135, 0.055), 0.25, contrast=1.4, rough=1.1),
    "yellow": painted((0.62, 0.47, 0.08)),
    "belly": painted((0.36, 0.42, 0.44), tile=1.9, wear=0.4, grime=1.3),
}


def bough(part, foot, way, long, flat=Z):
    """A fir bough lying along `way`."""
    foot, way = Vector(foot), Vector(way).normalized()
    side = way.cross(flat).normalized()
    lots = part.random
    tip = foot + way * long - Z * long * 0.08
    part.rods("log", [(foot, tip, 0.014, 0.005)], 5)
    slats = []
    count = int(long / 0.038)
    for i in range(count):
        t = (i + 0.5) / count
        reach = 0.3 * long * (1 - t) ** 0.7 * lots.uniform(0.75, 1.1) + 0.05
        for s in (-1, 1):
            a = foot.lerp(tip, t)
            b = a + (side * s + way * 0.75).normalized() * reach + Vector(flat) * lots.uniform(-0.035, 0.05)
            slats.append((a, b, 0.024, 0.01, flat))
    part.beams("needles", slats)


# ---- The helicopter ----

def loft(part, surface, stations, sides=24, power=2.6):
    """A body through (y, half width, low, high) stations, its sections
    between an oval and a box."""
    bm = bmesh.new()
    rows = []
    for y, half, low, high in stations:
        row = []
        for i in range(sides):
            c, s = math.cos(math.tau * i / sides), math.sin(math.tau * i / sides)
            x = half * math.copysign(abs(c) ** (2 / power), c)
            z = (low + high) / 2 + (high - low) / 2 * math.copysign(abs(s) ** (2 / power), s)
            row.append(bm.verts.new((x, y, z)))
        rows.append(row)
    for a, b in zip(rows, rows[1:]):
        for i in range(sides):
            j = (i + 1) % sides
            bm.faces.new((a[i], a[j], b[j], b[i]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    part._add(bm, surface, smooth=50)


NOSE = [(4.32, 0.34, -0.42, 0.26), (4.24, 0.6, -0.68, 0.5), (3.95, 0.82, -0.9, 0.72), (3.3, 0.96, -1.05, 0.9), (2.4, 1.0, -1.1, 0.98), (0.6, 1.0, -1.1, 1.02), (-1.4, 1.0, -1.08, 1.02), (-2.2, 0.95, -0.88, 1.01), (-3.0, 0.76, -0.4, 1.0), (-3.7, 0.54, 0.02, 0.98), (-4.6, 0.38, 0.28, 0.94), (-6.2, 0.29, 0.42, 0.9), (-7.9, 0.2, 0.52, 0.86), (-8.15, 0.1, 0.6, 0.8)]


def airframe():
    part = new("hull", LOOKS)
    loft(part, "green", NOSE)
    # A paler belly, a shade proud of it.
    loft(part, "belly", [(3.1, 0.7, -1.075, -0.75), (2.4, 0.86, -1.115, -0.7), (-1.4, 0.86, -1.095, -0.7), (-1.9, 0.7, -0.98, -0.65)], 20)
    # The engine behind the nose: a round intake with vanes, and exhausts.
    part.lathe("olive", (0, 4.22, -0.08), Y, [(0, 0.42), (0.13, 0.4), (0.15, 0.36), (0.15, 0.31), (0.05, 0.3)], 28)
    part.lathe("black", (0, 4.24, -0.08), Y, [(0, 0.31), (0.05, 0.31), (0.05, 0)], 24)
    part.beams("olive", [((0.31 * math.cos(a), 4.33, -0.08 + 0.31 * math.sin(a)), (0.07 * math.cos(a), 4.33, -0.08 + 0.07 * math.sin(a)), 0.03, 0.05, Y) for a in (math.tau * i / 12 for i in range(12))])
    part.lathe("olive", (0, 4.26, -0.08), Y, [(0, 0.09), (0.08, 0.08), (0.11, 0)], 14)
    for s in (-1, 1):
        for k in range(3):
            y = 3.55 - 0.24 * k
            part.lathe("iron", (s * 0.86, y, -0.36), Vector((s, -0.55, -0.25)), [(0, 0.06), (0.24, 0.055), (0.24, 0.042), (0.05, 0.042)], 12)
        part.beams("black", [((s * 0.95, 3.05 - 0.1 * k, 0.05), (s * 0.95, 3.05 - 0.1 * k, 0.5), 0.045, 0.07, X) for k in range(5)])
        rivets(part, "olive", [(Vector((s * 1.0, y, z)), X * s) for y in (2.3, 1.05, -0.45, -1.3) for z in (-0.5, -0.32, -0.14, 0.04, 0.22, 0.4)], 0.012)
    # The cockpit, high over the engine: posts round dark glass.
    foot, roof = [(0.86, 2.95), (0.92, 2.2), (0.86, 1.1)], [(0.56, 2.28), (0.68, 1.95), (0.66, 1.05)]
    low, high = 0.86, 1.78
    part.hull("pane", [(s * x * 0.985, y - 0.01, z) for ring, z in ((foot, low), (roof, high - 0.03)) for x, y in ring for s in (-1, 1)], 0.02)
    posts = []
    for s in (-1, 1):
        for (ax, ay), (bx, by) in zip(foot, roof):
            posts.append(((s * ax, ay, low), (s * bx, by, high), 0.075, 0.05, X))
        for (a, za), (b, zb) in (((foot[1], low), (foot[2], low)), ((foot[0], low), (foot[1], low))):
            posts.append(((s * a[0], a[1], za + 0.05), (s * b[0], b[1], zb + 0.05), 0.12, 0.05, X))
        posts.append(((s * 0.79, 1.62, low), (s * 0.67, 1.52, high), 0.05, 0.05, X))
    posts += [((-0.86, 2.95, low + 0.03), (0.86, 2.95, low + 0.03), 0.1, 0.06, Y), ((0, 2.96, low), (0, 2.28, high), 0.05, 0.05, X), ((-0.56, 2.28, high - 0.02), (0.56, 2.28, high - 0.02), 0.08, 0.06)]
    part.beams("green", posts)
    part.hull("green", [(s * x, y, z) for s in (-1, 1) for x, y in ((0.6, 2.34), (0.72, 1.95), (0.7, 1.0)) for z in (high - 0.05, high + 0.02)], 0.02)
    # The gearbox's fairing and the mast.
    part.hull("green", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.8, 1.15, 0.9), (0.8, -1.2, 0.95), (0.4, -3.2, 0.95), (0.62, 1.1, 1.8), (0.55, -0.7, 1.72), (0.2, -2.4, 1.2))], 0.08)
    for s in (-1, 1):
        part.beams("black", [((s * 0.73, 0.75 - 0.13 * k, 1.12), (s * 0.66, 0.75 - 0.13 * k, 1.56), 0.06, 0.05, X) for k in range(8)])
    part.lathe("olive", (0, 0, 1.68), Z, [(0, 0.36), (0.1, 0.3), (0.16, 0.13), (0.42, 0.11), (0.42, 0)], 20)
    part.rods("iron", [((0.26 * math.cos(a), 0.26 * math.sin(a), 1.74), (0.14 * math.cos(a), 0.14 * math.sin(a), 2.08), 0.022) for a in (0.4, 2.5, 4.6)], 7)
    # Doors, windows and the number.
    for s in (-1, 1):
        for y in (0.55, -0.15, -0.85):
            part.lathe("olive", (s * 0.985, y, 0.34), X * s, [(0, 0.2), (0.025, 0.2), (0.025, 0.16)], 18)
            part.lathe("pane", (s * 0.985, y, 0.34), X * s, [(0, 0.165), (0.018, 0.165), (0.018, 0)], 16)
    part.box("green", (-1.01, 1.55, -0.12), (0.035, 0.95, 1.4), 0.02)
    part.rods("iron", [((-1.045, -0.5, 0.62), (-1.045, 2.2, 0.62), 0.018), ((-1.045, 1.9, -0.1), (-1.045, 1.9, 0.12), 0.014)], 7)
    for s in (-1, 1):
        soviet.number(part, "61", Vector((s * 0.862, -2.6, 0.2)), Vector((-s * 0.24, -1, 0)).normalized(), Vector((s, -0.24, -0.14)).normalized(), 0.42)
    part.beams("yellow", [((s * 0.345, -5.2, z), (s * 0.345, -4.95, z), 0.06, 0.01, X) for s in (-1, 1) for z in (0.5, 0.66)])
    # The fin that lifts the tail rotor, the tailplane, a skid.
    part.side("green", [(-7.3, 0.82), (-8.1, 0.62), (-8.85, 2.25), (-8.35, 2.32)], -0.08, 0.08, 0.03)
    part.lathe("olive", (0.02, -8.5, 2.12), X, [(0, 0.16), (0.16, 0.13), (0.2, 0.05), (0.26, 0.05), (0.26, 0)], 16)
    part.hull("green", [(s * x, y, 0.72 + e) for s in (-1, 1) for x, y in ((0.2, -6.3), (0.2, -6.95), (1.45, -6.5), (1.45, -6.9)) for e in (-0.025, 0.025)], 0.012)
    part.rods("iron", [((0, -7.4, 0.55), (0, -8.0, 0.0), 0.03), ((0, -8.0, 0.0), (0, -8.3, 0.0), 0.03)], 8)
    # Four legs with wheels.
    for s in (-1, 1):
        for y, x, r in ((3.0, 0.85, 0.24), (-0.9, 1.55, 0.31)):
            hub = Vector((s * x, y, -1.72))
            part.lathe("rubber", hub - X * 0.075, X, [(0, r * 0.55), (0, r * 0.88), (0.03, r), (0.12, r), (0.15, r * 0.88), (0.15, r * 0.55), (0, r * 0.55)], 22)
            part.lathe("olive", hub - X * 0.06, X, [(0, r * 0.58), (0.12, r * 0.58), (0.12, 0)], 18)
            top = Vector((s * 0.88, y, -0.35 if x > 1 else -0.8))
            part.rods("olive", [(hub + X * -s * 0.1, top, 0.045)], 9)
            part.rods("iron", [(hub + X * -s * 0.1, Vector((s * 0.72, y - 0.75, -0.98)), 0.03), (hub + X * -s * 0.1, Vector((s * 0.72, y + 0.55, -0.98)), 0.03)], 8)
    # Outriggers with pods of sixteen rockets.
    for s in (-1, 1):
        part.hull("olive", [(s * x, y, z) for x, z in ((0.95, -0.28), (1.85, -0.42)) for y, e in ((0.85, 0.0), (0.2, 0.05), (-0.3, 0.0)) for z in (z + e, z - e - 0.03)], 0.01)
        part.rods("iron", [((s * 0.96, 0.3, -0.85), (s * 1.6, 0.3, -0.45), 0.03)], 8)
        pod = Vector((s * 1.62, -0.55, -0.78))
        part.beams("olive", [(pod + Vector((0, 0.5, 0.2)), pod + Vector((0, 1.2, 0.2)), 0.09, 0.28)])
        part.lathe("green", pod, Y, [(0, 0.12), (0.22, 0.225), (1.72, 0.225), (1.76, 0.2), (1.76, 0)], 24)
        for e in (0.55, 1.15):
            part.ring("olive", pod + Y * e, Y, 0.226, 0.01, 22, 5)
        holes = [(0.165 * math.cos(math.tau * i / 11), 0.165 * math.sin(math.tau * i / 11)) for i in range(11)] + [(0.08 * math.cos(math.tau * i / 5), 0.08 * math.sin(math.tau * i / 5)) for i in range(5)]
        part.lathe("black", pod + Y * 1.74, Y, [(0, 0.196), (0.024, 0.196), (0.024, 0)], 22)
        part.rods("gun", [(pod + Vector((x, 1.7, z)), pod + Vector((x, 1.79, z)), 0.03) for x, z in holes], 8)
    # The gunner's tub under the belly, and a lamp beside it.
    loft(part, "green", [(2.5, 0.1, -1.3, -1.0), (2.35, 0.3, -1.42, -0.95), (1.7, 0.38, -1.5, -0.95), (0.6, 0.36, -1.48, -0.95), (-0.3, 0.12, -1.15, -0.95)], 18)
    for s in (-1, 1):
        part.box("pane", (s * 0.355, 1.6, -1.22), (0.03, 0.5, 0.13), 0.01)
    part.lathe("black", (0, 3.35, -1.05), Vector((0, 1, -0.5)), [(0, 0.05), (0.05, 0.15), (0.2, 0.15), (0.2, 0.13), (0.14, 0.13), (0.14, 0)], 18)
    part.rods("dark", [((0.15, -3.6, 0.98), (0.15, -3.6, 1.55), 0.01), ((0.15, -3.6, 1.5), (0.02, -8.2, 2.1), 0.005)], 5)
    return part


def rotor():
    """Four long blades, hanging a little."""
    part = new("rotor", LOOKS)
    part.lathe("iron", (0, 0, -0.08), Z, [(0, 0.16), (0.08, 0.2), (0.14, 0.2), (0.2, 0.12), (0.28, 0.1), (0.31, 0)], 18)
    for i in range(4):
        turn = Matrix.Rotation(math.tau * i / 4, 3, "Z")
        at = lambda x, y, z: turn @ Vector((x, y, z))  # noqa: E731, B023
        part.beams("iron", [(at(0, 0.1, 0), at(0, 0.75, 0.01), 0.1, 0.07)])
        part.rods("iron", [(at(0.12, 0.3, -0.06), at(0.12, 0.7, 0.0), 0.02)], 7)
        for a, b, look in ((0.7, 7.35, "black"), (7.35, 7.7, "yellow")):
            drop = lambda y: 0.02 - 0.0045 * y * y  # noqa: E731
            steps = 4 if look == "black" else 1
            for k in range(steps):
                y0, y1 = a + (b - a) * k / steps, a + (b - a) * (k + 1) / steps
                part.hull(look, [at(x, y, drop(y) + z) for y in (y0, y1) for x, z in ((0.14, 0.0), (0.1, 0.028), (0.0, 0.03), (-0.26, 0.0), (0.1, -0.014))], 0)
    return part


def tail_rotor():
    part = new("tail-rotor", LOOKS)
    part.lathe("iron", (-0.04, 0, 0), X, [(0, 0.09), (0.1, 0.09), (0.12, 0.04), (0.12, 0)], 14)
    for i in range(3):
        turn = Matrix.Rotation(math.tau * i / 3, 3, "X")
        for a, b, look in ((0.06, 1.05, "black"), (1.05, 1.2, "yellow")):
            part.hull(look, [turn @ Vector((x, y, z)) for z in (a, b) for x, y in ((0.0, 0.085), (0.025, 0.02), (0.0, -0.1), (0.01, 0.02))], 0)
    return part


def belly_gun():
    """A heavy machine gun in a ball: the ball turns, the gun tilts."""
    mount, guns = new("mount", LOOKS), new("guns", LOOKS)
    mount.ball("olive", (0, 0, 0), 0.2, 8, 16)
    mount.beams("dark", [((s * 0.11, 0.05, 0), (s * 0.11, 0.24, 0), 0.03, 0.16) for s in (-1, 1)])
    girdle(mount, "iron", (0, 0, 0.02), 0.2, 14, 0.01)
    guns.box("dark", (0, 0.12, 0), (0.13, 0.4, 0.13), 0.02)
    guns.lathe("gun", (0, 0.3, 0), Y, [(0, 0.045), (0.3, 0.045), (0.32, 0.026), (0.9, 0.022), (0.91, 0.042), (1.05, 0.045), (1.05, 0.014), (0.8, 0.014)], 14)
    guns.beams("dark", [((-0.04, 0.42 + 0.06 * k, 0), (0.04, 0.42 + 0.06 * k, 0), 0.02, 0.1) for k in range(4)])
    return mount, guns


def build_heli(folder):
    ball, gun = belly_gun()
    fleet = Fleet(folder)
    body, blades, tail, ball, gun = fleet.meshes([airframe(), rotor(), tail_rotor(), ball, gun], 2048)
    body = fleet.node("hull", body)
    fleet.node("rotor", blades, (0, 0, 2.12), 0, body)
    fleet.node("tail-rotor", tail, (0.26, -8.5, 2.12), 0, body)
    ball = fleet.node("mount", ball, (0, 2.38, -1.3), 0, body)
    fleet.node("guns", gun, (0, 0, -0.02), 0, ball)
    fleet.write(OUT / "heli.glb")


if __name__ == "__main__":
    textures, _ = arguments(__doc__)
    reset()
    build_heli(textures)
