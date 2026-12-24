"""Builds what hunts the player off the roads, in assets/hunters/: a T-34 hung
with fir boughs, and an armed transport helicopter after the Mi-4.

Each file is a set of named nodes, front to +Y (the game's -Z).

tank.glb stands on the ground at height 0. "hull" holds "turret" (turns about
its upright axis) and in it "guns" (tilts about X); "wheel-<l|r><0..4>" from
the front, "idler-<l|r>" and "sprocket-<l|r>", which roll about X; and "link",
one link of the tracks lying on the ground at the origin, `PITCH` long, which
the game lays round the wheels (`gameplay/hunters/tracks.rs`, which holds the
same measures).

heli.glb has its origin in the middle of the cabin under the mast. "hull" holds
"rotor" (turns about its upright axis), "tail-rotor" (about X), and "mount"
(turns) with "guns" (tilts) under the belly.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_hunters.py -- <texture folder> [tank,heli]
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

# The running gear: places ahead of the middle and heights of the axles, and
# the wheels' radii without the track; the track's middle, width and pitch.
WHEELS, WHEEL = (1.86, 0.93, 0.0, -0.93, -1.86), 0.4
IDLER, SPROCKET = (2.6, 0.68, 0.24), (-2.62, 0.66, 0.27)
TRACK, WIDE, PITCH, THICK = 1.22, 0.5, 0.172, 0.05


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


# ---- The tank ----

def hull():
    part = new("hull", LOOKS)
    # The tub between the tracks, and the body that leans in over them.
    part.side("green", [(2.92, 1.02), (2.42, 0.42), (-2.5, 0.42), (-2.92, 0.98), (-2.4, 1.1), (2.4, 1.1)], -0.93, 0.93, 0.015)
    part.hull("green", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((1.47, 2.62, 1.06), (1.47, -2.72, 1.06), (0.93, 2.92, 1.0), (0.93, -2.92, 0.98), (1.02, 1.72, 1.68), (1.02, -2.3, 1.62), (1.02, -1.0, 1.68))], 0.02)
    for s in (-1, 1):
        # Mudguards, bent down at the front.
        part.box("green", (s * 1.23, -0.1, 1.05), (0.53, 5.7, 0.024), 0.006)
        part.hull("green", [(s * x, y, z) for x in (0.965, 1.495) for y, z in ((2.72, 1.062), (2.72, 1.038), (3.06, 0.9), (3.04, 0.885))], 0.006)
        # Tow hooks, front and back.
        for y, t in ((2.68, 1), (-2.74, -1)):
            part.box("olive", (s * 0.62, y, 0.74), (0.08, 0.16, 0.18), 0.02)
            part.ring("iron", (s * 0.62, y + t * 0.09, 0.72), X, 0.06, 0.02, 12, 6)
        # Suspension housings in the tub's wall, between the wheels.
        for y in (1.4, 0.46, -0.46, -1.4):
            part.box("olive", (s * 0.94, y, 0.72), (0.05, 0.34, 0.4), 0.02)
        lean = Vector((s * 0.62, 0, 0.45)).normalized()
        wall = lambda y, z: Vector((s * (1.47 - 0.45 * (z - 1.06) / 0.62), y, z))  # noqa: E731
        for y in (0.9, -0.75):
            soviet.grab(part, wall(y + 0.4, 1.46), wall(y - 0.4, 1.46), lean)
        # Drums of fuel at the back.
        y0 = -1.55 if s > 0 else -1.75
        part.lathe("olive", (s * 1.33, y0 - 0.42, 1.36), Y, [(0, 0.16), (0.02, 0.185), (0.82, 0.185), (0.84, 0.16), (0.84, 0)], 20, 0.006)
        for e in (-0.24, 0.24):
            part.ring("dark", (s * 1.33, y0 + e, 1.36), Y, 0.19, 0.012, 20, 5)
            part.beams("dark", [((s * 1.33, y0 + e, 1.08), (s * 1.33, y0 + e, 1.2), 0.24, 0.05, Y)])
        # Exhausts under armoured hoods.
        part.lathe("iron", (s * 0.52, -2.55, 1.32), Vector((0, -1, -0.35)), [(0, 0.13), (0.3, 0.105), (0.34, 0.1), (0.34, 0.075), (0.1, 0.075)], 16)
        part.lathe("green", (s * 0.52, -2.5, 1.35), Vector((0, -1, -0.35)), [(0, 0.2), (0.16, 0.16), (0.18, 0)], 18)
    # The glacis: the driver's hatch, the hull gun, spare links, a lamp.
    slope, ahead = Vector((0, -1.2, 0.68)).normalized(), Vector((0, 0.68, 1.2)).normalized()
    on = lambda x, t, off=0.0: Vector((x, 2.92, 1.0)) + slope * t * 1.38 + ahead * off  # noqa: E731
    part.hull("green", [on(-0.42 + a * 0.3, t, o) for a in (-1, 1) for t, o in ((0.42, 0.0), (0.42, 0.07), (0.94, 0.0), (0.94, 0.1))], 0.018)
    part.rods("olive", [(on(-0.42 + e * 0.17 - 0.07, 0.95, 0.09), on(-0.42 + e * 0.17 + 0.07, 0.95, 0.09), 0.035) for e in (-1, 1)], 9)
    part.beams("black", [(on(-0.42 + e * 0.13 - 0.06, 0.8, 0.1), on(-0.42 + e * 0.13 + 0.06, 0.8, 0.1), 0.05, 0.02, ahead) for e in (-1, 1)])
    ball = on(0.45, 0.68, -0.02)
    part.lathe("green", ball, ahead.lerp(Y, 0.6), [(0, 0.23), (0.1, 0.2), (0.16, 0.13), (0.19, 0.06), (0.19, 0)], 20)
    part.lathe("gun", ball + ahead.lerp(Y, 0.6) * 0.15, Y, [(0, 0.024), (0.3, 0.024), (0.3, 0.009), (0.2, 0.009)], 10)
    for k in range(3):
        for t in (0.1, 0.24):
            plate = on(-0.27 + 0.27 * k, t, 0.03)
            part.beams("track", [(plate - X * 0.12, plate + X * 0.12, 0.16, 0.04, ahead)])
    part.lathe("black", on(-0.86, 0.5, 0.05), Y, [(0, 0.05), (0.04, 0.1), (0.12, 0.1), (0.12, 0.085), (0.08, 0.085), (0.08, 0)], 16)
    rivets(part, "olive", [(on(x, 0.03, 0.0), ahead) for x in (-0.8, -0.6, -0.4, -0.2, 0.0, 0.2, 0.4, 0.6, 0.8)], 0.017)
    # The engine deck: a raised hatch, louvres over the radiators, a net.
    part.hull("green", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.5, -0.75, 1.66), (0.5, -1.62, 1.64), (0.42, -0.85, 1.76), (0.42, -1.55, 1.74))], 0.015)
    part.beams("black", [((-0.3, y, 1.757), (0.3, y, 1.757), 0.045, 0.014) for y in (-1.0, -1.12, -1.24, -1.36)])
    for s in (-1, 1):
        part.beams("olive", [((s * 0.6, -0.85 - 0.11 * k, 1.68), (s * 0.94, -0.85 - 0.11 * k, 1.68), 0.075, 0.02, Vector((0, 0.5, 1))) for k in range(7)])
    part.beams("black", [((-0.8, -1.82 - 0.075 * k, 1.645 - 0.004 * k), (0.8, -1.82 - 0.075 * k, 1.645 - 0.004 * k), 0.035, 0.012) for k in range(6)])
    # A log to climb out of mud with, a rolled sheet, a box of tools, a saw.
    part.lathe("log", (1.29, 1.95, 1.2), -Y, [(0, 0.1), (1.7, 0.115), (1.7, 0)], 11, 0.01)
    part.rod("tarp", (-1.27, 1.7, 1.2), (-1.27, 0.55, 1.2), 0.12, sides=12, bevel=0.03)
    part.box("olive", (-1.27, -0.35, 1.2), (0.32, 0.86, 0.24), 0.015)
    for y in (1.6, 0.62):
        part.ring("dark", (1.29, y, 1.2), Y, 0.125, 0.012, 14, 5)
        part.ring("dark", (-1.27, y, 1.2), Y, 0.13, 0.012, 14, 5)
    lots = part.random
    for x, y, z, way in ((-0.9, 2.05, 1.52, (-0.3, 1, -0.5)), (0.8, 2.0, 1.5, (0.4, 1, -0.5)), (1.05, 1.2, 1.62, (1, 0.5, -0.5)), (-1.0, 0.9, 1.66, (-1, 0.1, -0.45)), (1.0, -0.3, 1.66, (1, -0.4, -0.45)), (-1.0, -0.9, 1.66, (-1, -0.5, -0.4)), (0.7, -1.7, 1.68, (0.5, -1, -0.1)), (-0.6, -1.8, 1.68, (-0.3, -1, -0.12)), (0.0, -1.5, 1.8, (0.15, -1, -0.05)), (-1.1, 1.6, 1.45, (-1, 0.5, -0.5))):
        for _ in range(2):
            bough(part, (x, y, z), Vector(way) + Vector((lots.uniform(-0.35, 0.35), lots.uniform(-0.35, 0.35), 0)), lots.uniform(0.8, 1.25))
    return part


def road_wheel():
    """A dished pair with a tyre each, seen from outside at +X."""
    part = new("wheel", LOOKS)
    for x in (-0.13, 0.13):
        part.lathe("rubber", (x - 0.075, 0, 0), X, [(0, 0.33), (0, WHEEL - 0.01), (0.012, WHEEL), (0.138, WHEEL), (0.15, WHEEL - 0.01), (0.15, 0.33), (0, 0.33)], 32)
        part.lathe("green", (x - 0.07, 0, 0), X, [(0, 0.332), (0.14, 0.332), (0.14, 0.3), (0.09, 0.27), (0.08, 0.1), (0.0, 0.1)], 28)
    out = 0.13 + 0.07
    part.lathe("green", (out - 0.06, 0, 0), X, [(0, 0.15), (0.06, 0.13), (0.09, 0.09), (0.1, 0)], 20)
    part.bolts("olive", (out - 0.03, 0, 0), X, 0.15, 6, 0.017)
    # Holes between ribs, as on the cast wheels.
    for i in range(6):
        a = math.tau * i / 6
        at = Vector((out - 0.055, 0.215 * math.cos(a), 0.215 * math.sin(a)))
        part.lathe("black", at, X, [(0, 0.042), (0.004, 0.042), (0.004, 0)], 12)
        b = a + math.tau / 12
        rib = Vector((0, math.cos(b), math.sin(b)))
        part.beams("olive", [(rib * 0.12 + X * (out - 0.045), rib * 0.3 + X * (out - 0.045), 0.035, 0.03, X)])
    return part


def idler():
    part = new("idler", LOOKS)
    r = IDLER[2]
    for x in (-0.12, 0.12):
        part.lathe("green", (x - 0.06, 0, 0), X, [(0, r - 0.05), (0, r), (0.12, r), (0.12, r - 0.05), (0.07, r - 0.07), (0.07, 0.06), (0, 0.06)], 26)
    part.lathe("olive", (-0.18, 0, 0), X, [(0, 0.075), (0.36, 0.075), (0.39, 0.05), (0.39, 0)], 16)
    part.bolts("olive", (0.13, 0, 0), X, 0.12, 6, 0.014)
    return part


def sprocket():
    """The drive wheel, whose rollers push the links' horns."""
    part = new("sprocket", LOOKS)
    r = SPROCKET[2]
    for x in (-0.13, 0.13):
        part.lathe("green", (x - 0.05, 0, 0), X, [(0, r), (0.1, r), (0.1, r - 0.06), (0.06, r - 0.08), (0.06, 0.08), (0, 0.08)], 28)
    part.rods("iron", [((-0.14, (r - 0.05) * math.cos(a), (r - 0.05) * math.sin(a)), (0.14, (r - 0.05) * math.cos(a), (r - 0.05) * math.sin(a)), 0.032) for a in (math.tau * i / 6 for i in range(6))], 10)
    part.lathe("green", (-0.18, 0, 0), X, [(0, 0.1), (0.36, 0.1), (0.4, 0.07), (0.41, 0)], 18)
    part.bolts("olive", (0.17, 0, 0), X, 0.15, 12, 0.013)
    return part


def link():
    """One link lying on the ground, its horn up, where the wheels run."""
    part = new("link", LOOKS)
    part.box("track", (0, 0, 0.022), (WIDE, PITCH - 0.022, 0.03), 0.006, segments=1)
    for s in (-1, 1):
        part.box("track", (s * 0.15, 0, 0.007), (0.17, 0.045, 0.026), 0.005, segments=1)
        part.box("track", (s * 0.235, 0, 0.012), (0.028, PITCH - 0.03, 0.024), 0.004, segments=1)
    part.hull("track", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.03, -0.045, 0.03), (0.03, 0.045, 0.03), (0.016, -0.02, 0.115), (0.016, 0.02, 0.115))], 0.004)
    for x in (-0.19, -0.065, 0.065, 0.19):
        part.rod("track", (x - 0.045, PITCH / 2, 0.022), (x + 0.045, PITCH / 2, 0.022), 0.019, sides=7)
    return part


def build_tank(folder):
    drum, gun = soviet.t34(new, LOOKS, "14")
    lots = drum.random
    for s in (-1, 1):
        for y, z in ((0.25, 0.62), (-0.2, 0.68), (-0.7, 0.66)):
            bough(drum, (s * 0.6, y, z), (s, lots.uniform(-0.6, 0.2), -0.55), lots.uniform(0.6, 0.95))
    bough(drum, (0.1, -0.9, 0.76), (0.2, -1, -0.15), 0.9)
    bough(drum, (-0.3, -0.7, 0.76), (-0.5, -1, -0.15), 0.8)
    fleet = Fleet(folder)
    body, drum, gun, wheel, front, back, shoe = fleet.meshes([hull(), drum, gun, road_wheel(), idler(), sprocket(), link()], 2048)
    body = fleet.node("hull", body)
    drum = fleet.node("turret", drum, (0, 0.55, 1.67), 0, body)
    fleet.node("guns", gun, soviet.PIVOT["t34"], 0, drum)
    for side, s in (("l", -1), ("r", 1)):
        turn = 0 if s > 0 else math.pi
        for i, y in enumerate(WHEELS):
            fleet.node(f"wheel-{side}{i}", wheel, (s * TRACK, y, WHEEL + THICK), turn, body)
        for name, mesh, (y, z, _) in (("idler", front, IDLER), ("sprocket", back, SPROCKET)):
            fleet.node(f"{name}-{side}", mesh, (s * TRACK, y, z), turn, body)
    fleet.node("link", shoe, (0, 0, 0), 0, body)
    fleet.write(OUT / "tank.glb")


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


BUILDS = {"tank": build_tank, "heli": build_heli}


if __name__ == "__main__":
    textures, only = arguments(__doc__)
    for wanted, make in BUILDS.items():
        if only is None or wanted in only:
            reset()
            make(textures)
