"""Bumpers, arches, skirts, wings, exhausts and armour for the car editor
(`blender_parts.py`)."""

import math

import bmesh
from mathutils import Vector

from blender_bodywork import flare, rounded
from blender_parts_kit import ARCH, AXLE, HUB, X, Y, Z, block, bolt_row, both, new, pair, panel, round_lamp, slab
from blender_kit import solid
from blender_vehicles import plate


def bumper(part, y, out):
    """The stock hatchback's bumper and valance, at either end."""
    block(part, "plastic", [(x, y + out * dy, z) for x, dy, z in ((0.72, 0.09, -0.31), (0.72, 0.1, -0.21), (0.815, 0.0, -0.31), (0.82, 0.0, -0.21), (0.82, -0.26, -0.31), (0.825, -0.26, -0.21), (0.7, 0.05, -0.4), (0.79, -0.2, -0.4))], 0.018)
    part.box("accent", (0, y + out * 0.098, -0.245), (1.38, 0.006, 0.01), 0.001)
    block(part, "plastic", [(x, y + out * dy, z) for x, dy, z in ((0.7, 0.03, -0.4), (0.76, -0.16, -0.4), (0.66, 0.05, -0.58), (0.72, -0.16, -0.58))], 0.015)


def front_hatch():
    """The stock hatchback's, with driving lamps in the valance."""
    part = new("front-bumper-hatch")
    bumper(part, 1.79, 1)
    pair(part, "dark", 0.45, 1.84, -0.49, (0.22, 0.04, 0.1), 0.012)
    pair(part, "lens", 0.45, 1.855, -0.49, (0.19, 0.03, 0.075), 0.012)
    for i in range(4):
        part.box("dark", (0, 1.842, -0.53 + i * 0.028), (0.5, 0.02, 0.012), 0.002)
    plate(part, 1.893, -0.265, 1)
    part.notes["foremost"] = 1.91
    return part


def front_splitter():
    """Painted down to the road, with a wide mouth and a blade below it."""
    part = new("front-bumper-splitter")
    corners = [(0.825, 1.53, -0.205), (0.825, 1.53, -0.56), (0.825, 1.72, -0.205), (0.835, 1.74, -0.56), (0.74, 1.87, -0.205), (0.7, 1.935, -0.27), (0.72, 1.94, -0.56)]
    points = [(s * x, y, z) for s in (-1, 1) for x, y, z in corners]
    mouth = rounded([(-0.36, -0.33), (0.36, -0.33), (0.42, -0.53), (-0.42, -0.53)], 0.03)
    ducts = [rounded([(s * 0.47, -0.36), (s * 0.66, -0.31), (s * 0.68, -0.5), (s * 0.5, -0.5)], 0.03) for s in (-1, 1)]
    bm = bmesh.new()
    for point in points:
        bm.verts.new(point)
    out = bmesh.ops.convex_hull(bm, input=bm.verts)
    bmesh.ops.delete(bm, geom=list({e for e in out["geom_interior"] + out["geom_unused"] if isinstance(e, bmesh.types.BMVert)}), context="VERTS")
    part._add(bm, "paint", 0.014, 3, cuts=[solid(o, 1, 1.85, 2.1) for o in (mouth, *ducts)])
    for i in range(5):
        part.box("plastic", (0, 1.88, -0.36 - i * 0.034), (0.8, 0.012, 0.01), 0.002, segments=1)
    for x in (-0.2, 0, 0.2):
        part.box("plastic", (x, 1.878, -0.43), (0.01, 0.012, 0.19), 0.002, segments=1)
    # The blade, held by two struts, and a winglet at each corner.
    blade = [(-0.86, 1.55), (-0.87, 1.76), (-0.76, 1.96), (-0.6, 2.03), (0.6, 2.03), (0.76, 1.96), (0.87, 1.76), (0.86, 1.55)]
    panel(part, "black", blade, 2, -0.584, -0.564, 0.004)
    part.box("accent", (0, 2.0295, -0.574), (1.18, 0.006, 0.008), 0.001)

    def flank(side):
        part.rod("steel", (side * 0.3, 1.93, -0.32), (side * 0.3, 2.0, -0.566), 0.007, sides=8)
        for z in (-0.36, -0.46):
            part.hull("black", [(side * x, y, z + d) for d in (-0.004, 0.006) for x, y in ((0.8, 1.79), (0.76, 1.87), (0.87, 1.7), (0.87, 1.62), (0.82, 1.62))], 0)
        part.box("black", (side * 0.866, 1.68, -0.53), (0.012, 0.2, 0.08), 0.003)

    both(flank)
    plate(part, 1.945, -0.275, 1)
    part.notes["foremost"] = 2.035
    return part


def _chrome(part, y, out):
    """A rolled chrome blade with overriders, before a painted apron."""
    profile = [(0.0, -0.205), (0.05, -0.215), (0.07, -0.25), (0.066, -0.275), (0.07, -0.3), (0.05, -0.335), (0.0, -0.345)]
    path = [(0.835, -0.24), (0.838, -0.1), (0.82, -0.03), (0.74, 0.03), (0.5, 0.055), (0, 0.065)]
    path += [(-x, d) for x, d in path[-2::-1]]
    sweep(part, "chrome", [(x, y + out * d) for x, d in path], profile)
    block(part, "paint", [(0.79, y - out * 0.24, -0.33), (0.79, y - out * 0.08, -0.33), (0.7, y + out * 0.03, -0.33), (0.74, y - out * 0.2, -0.54), (0.74, y - out * 0.1, -0.54), (0.64, y - out * 0.01, -0.54)], 0.02)
    block(part, "dark", [(0.8, y - out * 0.22, -0.23), (0.8, y - out * 0.05, -0.23), (0.7, y + out * 0.04, -0.23), (0.8, y - out * 0.22, -0.34), (0.8, y - out * 0.05, -0.34), (0.7, y + out * 0.04, -0.34)], 0)
    for x in (-0.36, 0.36):
        part.hull("chrome", [(x + dx * k, y + out * (0.05 + d), z) for dx in (-1, 1) for k, d, z in ((0.026, 0.0, -0.21), (0.02, 0.09, -0.225), (0.03, 0.0, -0.4), (0.024, 0.095, -0.33), (0.026, 0.05, -0.41))], 0.014)
        part.box("rubber", (x, y + out * 0.147, -0.28), (0.02, 0.012, 0.09), 0.004)


def sweep(part, surface, path, profile):
    """A closed profile of (outward, z) drawn along level points (x, y) of a
    bow whose inside is the car's middle."""
    bm = bmesh.new()
    rings = []
    for i, at in enumerate(path):
        a, b = Vector(path[max(i - 1, 0)]), Vector(path[min(i + 1, len(path) - 1)])
        way = (b - a).normalized()
        out = Vector((way.y, -way.x))
        if out.dot(Vector(at)) < 0:
            out = -out
        rings.append([bm.verts.new((*(Vector(at) + out * d), z)) for d, z in profile])
    count = len(profile)
    for a, b in zip(rings, rings[1:]):
        for i in range(count):
            j = (i + 1) % count
            bm.faces.new((a[i], a[j], b[j], b[i]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1])
    part._add(bm, surface, 0.004, 1, 50)


def front_chrome():
    """A polished blade with overriders and round fog lamps."""
    part = new("front-bumper-chrome")
    _chrome(part, 1.82, 1)
    for side in (-1, 1):
        round_lamp(part, side, 0.53, 1.9, -0.415, 0.055, "amber", deep=0.07, sides=20)
        part.rod("chrome", (side * 0.53, 1.84, -0.36), (side * 0.53, 1.84, -0.33), 0.01, sides=8)
    plate(part, 1.858, -0.45, 1)
    part.notes["foremost"] = 1.985
    return part


def _tubes(part, surface, ways, radius):
    for way in ways:
        part.cable(surface, way, radius, 12, 4)


def front_bullbar():
    """Black tubes with two small lamps hung between them."""
    part = new("front-bumper-bullbar")
    bow = lambda y, z, wide: [(-wide, 1.62, z), (-wide, 1.78, z), (-wide + 0.12, y - 0.03, z), (-0.3, y, z), (0.3, y, z), (wide - 0.12, y - 0.03, z), (wide, 1.78, z), (wide, 1.62, z)]
    _tubes(part, "black", [bow(1.95, -0.245, 0.8), bow(1.97, -0.44, 0.78)], 0.032)
    for x in (-0.36, 0.36):
        part.rod("black", (x, 1.955, -0.25), (x, 1.97, -0.44), 0.024, sides=12)
        part.box("black", (x, 1.85, -0.34), (0.05, 0.2, 0.17), 0.006)
        # Hooks on shackles.
        part.ring("accent", (x + math.copysign(0.13, x), 1.985, -0.5), X, 0.03, 0.01, 14, 6)
    block(part, "black", [(0.62, 1.7, -0.22), (0.62, 1.74, -0.22), (0.62, 1.7, -0.5), (0.62, 1.74, -0.5)], 0.004)
    # A skid plate folds away beneath.
    block(part, "bare", [(0.4, 1.95, -0.455), (0.4, 1.965, -0.455), (0.36, 1.68, -0.61), (0.36, 1.69, -0.62), (0.4, 1.94, -0.47)], 0.004)
    for x in (-0.24, -0.12, 0, 0.12, 0.24):
        part.box("dark", (x, 1.84, -0.541), (0.05, 0.13, 0.006), 0.002, (0.51, 0, 0), segments=1)
    for side in (-1, 1):
        round_lamp(part, side, 0.2, 1.985, -0.345, 0.062, bezel="black", deep=0.075, sides=22)
        part.rod("black", (side * 0.2, 1.935, -0.4), (side * 0.2, 1.955, -0.44), 0.012, sides=8)
    part.notes["foremost"] = 2.005
    return part


def front_skid():
    """One bent steel plate, drilled light, with hooks to be pulled out by."""
    part = new("front-bumper-skid")
    outline = [(1.72, -0.215), (1.93, -0.215), (1.95, -0.24), (1.95, -0.36), (1.76, -0.6), (1.6, -0.62), (1.6, -0.6), (1.72, -0.55)]
    cuts = [slab((s * 0.62, 1.95, -0.29), (0.2, 0.05, 0.09)) for s in (-1, 1)]
    panel(part, "steel", outline, 0, -0.74, 0.74, 0.008, cuts=cuts)
    for side in (-1, 1):
        part.hull("steel", [(side * x, y, z) for x, y, z in ((0.735, 1.945, -0.215), (0.735, 1.945, -0.355), (0.735, 1.72, -0.215), (0.735, 1.76, -0.52), (0.835, 1.72, -0.215), (0.835, 1.6, -0.215), (0.835, 1.72, -0.35), (0.835, 1.6, -0.35), (0.79, 1.6, -0.46), (0.735, 1.6, -0.5))], 0.008)
        part.box("amber", (side * 0.62, 1.93, -0.29), (0.17, 0.02, 0.06), 0.006)
        # Hooks through the plate.
        part.box("iron", (side * 0.36, 1.955, -0.29), (0.1, 0.02, 0.11), 0.004)
        part.cable("accent", [(side * 0.36, 1.95, -0.255), (side * 0.36, 2.0, -0.25), (side * 0.36, 2.022, -0.285), (side * 0.36, 2.0, -0.325), (side * 0.36, 1.975, -0.315)], 0.013, 8, 4)
        bolt_row(part, "iron", (side * 0.32, 1.965, -0.335), (side * 0.4, 1.965, -0.335), 2, Y, 0.009)
        bolt_row(part, "iron", (side * 0.8, 1.77, -0.24), (side * 0.8, 1.77, -0.32), 2, (side, 0.6, 0), 0.011)
    for row, (y, z) in enumerate(((1.9, -0.4245), (1.825, -0.519))):
        for i in range(7 - row):
            x = (i - (6 - row) / 2) * 0.17
            part.lathe("dark", (x, y + 0.001, z - 0.001), (0, 0.784, -0.62), [(-0.002, 0.034), (0.0025, 0.034)], 14)
            part.ring("steel", (x, y + 0.001, z - 0.001), (0, 0.784, -0.62), 0.036, 0.005, 14, 4)
    part.rod("steel", (-0.2, 1.955, -0.3), (0.2, 1.955, -0.3), 0.016, sides=10)
    part.notes["foremost"] = 2.036
    return part


def rear_hatch():
    """The stock hatchback's."""
    part = new("rear-bumper-hatch")
    bumper(part, -1.83, -1)
    part.notes["rearmost"] = -1.935
    return part


def rear_diffuser():
    """Painted, with a black tunnel of fins under it."""
    part = new("rear-bumper-diffuser")
    block(part, "paint", [(0.825, -1.57, -0.205), (0.825, -1.57, -0.44), (0.825, -1.75, -0.205), (0.82, -1.77, -0.42), (0.74, -1.87, -0.205), (0.73, -1.915, -0.25), (0.72, -1.92, -0.4)], 0.016)
    block(part, "black", [(0.77, -1.58, -0.42), (0.77, -1.58, -0.52), (0.77, -1.75, -0.42), (0.74, -1.77, -0.5), (0.68, -1.89, -0.4), (0.66, -1.885, -0.46)], 0.008)
    for i in range(7):
        x = -0.54 + i * 0.18
        part.side("black", [(-1.62, -0.5), (-1.68, -0.565), (-1.9, -0.575), (-1.95, -0.52), (-1.94, -0.42), (-1.85, -0.41)], x - 0.007, x + 0.007, 0.003, 1)
    part.hull("black", [(s * 0.62, y, z) for s in (-1, 1) for y, z in ((-1.6, -0.5), (-1.6, -0.52), (-1.93, -0.45), (-1.93, -0.435))], 0.003)
    part.box("red", (0, -1.948, -0.435), (0.08, 0.014, 0.05), 0.006)
    for side in (-1, 1):
        part.box("dark", (side * 0.6, -1.914, -0.325), (0.17, 0.02, 0.08), 0.01)
        part.box("red", (side * 0.6, -1.921, -0.345), (0.15, 0.012, 0.024), 0.004)
        part.box("black", (side * 0.826, -1.68, -0.42), (0.014, 0.2, 0.05), 0.004)
    part.notes["rearmost"] = -1.955
    return part


def rear_chrome():
    """A polished blade with overriders."""
    part = new("rear-bumper-chrome")
    _chrome(part, -1.82, -1)
    for side in (-1, 1):
        round_lamp(part, side, 0.52, -1.868, -0.43, 0.034, "lens", facing=-1, deep=0.05, sides=18)
    part.notes["rearmost"] = -1.972
    return part


def rear_bar():
    """Black tubes and a hitch for towing."""
    part = new("rear-bumper-bar")
    bow = lambda y, z, wide: [(-wide, -1.62, z), (-wide, -1.78, z), (-wide + 0.12, y + 0.025, z), (-0.3, y, z), (0.3, y, z), (wide - 0.12, y + 0.025, z), (wide, -1.78, z), (wide, -1.62, z)]
    _tubes(part, "black", [bow(-1.93, -0.25, 0.8)], 0.034)
    _tubes(part, "black", [[(-0.62, -1.9, -0.26), (-0.58, -1.91, -0.42), (-0.46, -1.915, -0.45), (0.46, -1.915, -0.45), (0.58, -1.91, -0.42), (0.62, -1.9, -0.26)]], 0.026)
    block(part, "black", [(0.6, -1.74, -0.22), (0.6, -1.78, -0.22), (0.6, -1.74, -0.48), (0.6, -1.78, -0.48)], 0.004)
    for x in (-0.36, 0.36):
        part.box("black", (x, -1.84, -0.34), (0.05, 0.18, 0.2), 0.006)
        part.box("steel", (x * 1.02, -1.92, -0.21), (0.3, 0.09, 0.012), 0.004)
        for i in range(5):
            part.box("steel", (x * 1.02 - 0.12 + i * 0.06, -1.92, -0.203), (0.014, 0.075, 0.006), 0.002, (0, 0, 0.6 if i % 2 else -0.6), segments=1)
        part.ring("accent", (x * 1.45, -1.93, -0.31), X, 0.03, 0.01, 14, 6)
    # The hitch: a square socket, its tongue, ball and plug.
    part.box("iron", (0, -1.87, -0.45), (0.09, 0.16, 0.09), 0.006)
    part.box("steel", (0, -1.935, -0.45), (0.05, 0.07, 0.05), 0.004)
    part.lathe("chrome", (0, -1.945, -0.43), Z, [(0, 0.018), (0.02, 0.012), (0.03, 0.012), (0.036, 0.022), (0.052, 0.029), (0.068, 0.022), (0.075, 0.008), (0.075, 0)], 18, smooth=60)
    part.box("dark", (0.13, -1.93, -0.4), (0.05, 0.03, 0.05), 0.006)
    part.notes["rearmost"] = -1.977
    return part


def arches_hatch():
    """The stock hatchback's: thin black lips."""
    part = new("arches-hatch")
    for s in (-1, 1):
        flare(part, "plastic", s * AXLE, HUB, ARCH - 0.01, ARCH + 0.04, 0.76, 0.835)
    return part


def _bow(side, y, z, rings, surface, part, start=-4, end=184, bevel=0.006, steps=20):
    """A lip swept round a wheel arch: `rings` is its section as (radius,
    x), in order round it."""
    bm = bmesh.new()
    rows = []
    for i in range(steps + 1):
        a = math.radians(start + (end - start) * i / steps)
        rows.append([bm.verts.new((side * x, y + r * math.cos(a), z + r * math.sin(a))) for r, x in rings])
    count = len(rings)
    for a, b in zip(rows, rows[1:]):
        for i in range(count):
            k = (i + 1) % count
            bm.faces.new((a[i], a[k], b[k], b[i]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    part._add(bm, surface, bevel, 2, 50)


def arches_wide():
    """Painted, blended into the body, over wide wheels."""
    part = new("arches-wide")
    ring = [(ARCH - 0.008, 0.76), (ARCH - 0.008, 0.905), (ARCH + 0.006, 0.915), (ARCH + 0.03, 0.905), (ARCH + 0.06, 0.875), (ARCH + 0.09, 0.8), (ARCH + 0.09, 0.76)]
    for side in (-1, 1):
        for s in (-1, 1):
            _bow(side, s * AXLE, HUB, ring, "paint", part, -10, 190, 0.003, 26)
    return part


def arches_bolted():
    """Black and square, bolted on from outside."""
    part = new("arches-bolted")
    ring = [(ARCH - 0.006, 0.76), (ARCH - 0.006, 0.912), (ARCH + 0.025, 0.912), (ARCH + 0.036, 0.85), (ARCH + 0.082, 0.838), (ARCH + 0.082, 0.76)]
    for side in (-1, 1):
        for s in (-1, 1):
            _bow(side, s * AXLE, HUB, ring, "plastic", part, -6, 186, 0.004, 20)
            for i in range(9):
                a = math.radians(6 + 21 * i)
                r = ARCH + 0.06
                part.lathe("steel", (side * 0.84, s * AXLE + r * math.cos(a), HUB + r * math.sin(a)), (side, 0, 0), [(-0.004, 0.015), (0.003, 0.014), (0.012, 0.0085)], 6)
    return part


def arches_fenders():
    """Round steel mudguards that stand off the body on stays."""
    part = new("arches-fenders")
    for side in (-1, 1):
        for s in (-1, 1):
            y = s * AXLE
            section = []
            for i in range(7):
                a = math.pi * i / 6
                section.append((ARCH + 0.014 + 0.026 * math.sin(a), 0.84 + 0.078 * -math.cos(a)))
            inner = [(r - 0.012, x) for r, x in reversed(section)]
            _bow(side, y, HUB, section + inner, "paint", part, 2 if s > 0 else -14, 194 if s > 0 else 178, 0, 20)
            for degrees in (30, 90, 150):
                a = math.radians(degrees)
                way = lambda r, x: (side * x, y + r * math.cos(a), HUB + r * math.sin(a))
                part.rod("iron", way(ARCH + 0.004, 0.9), way(ARCH + 0.004, 0.77), 0.009, sides=8)
                part.lathe("steel", way(ARCH + 0.038, 0.84), (0, math.cos(a), math.sin(a)), [(0, 0.012), (0.005, 0.01), (0.007, 0)], 8)
            # A bead rolled into the outer edge.
            a0, a1 = (2, 194) if s > 0 else (-14, 178)
            part.cable("paint", [(side * 0.912, y + (ARCH + 0.01) * math.cos(math.radians(a0 + (a1 - a0) * i / 12)), HUB + (ARCH + 0.01) * math.sin(math.radians(a0 + (a1 - a0) * i / 12))) for i in range(13)], 0.008, 6, 2)
    return part


def skirts_hatch():
    """The stock hatchback's: a black sill."""
    part = new("skirts-hatch")
    pair(part, "plastic", 0.785, 0, -0.6, (0.06, 1.5, 0.09), 0.012)
    return part


def skirts_sport():
    """Painted, with a blade along the foot that flicks up at the back."""
    part = new("skirts-sport")

    def flank(side):
        part.hull("paint", [(side * x, y, z) for x, y, z in ((0.76, 0.75, -0.44), (0.76, -0.75, -0.44), (0.832, 0.74, -0.47), (0.832, -0.74, -0.45), (0.85, 0.74, -0.6), (0.862, -0.74, -0.6), (0.76, 0.74, -0.625), (0.76, -0.74, -0.625))], 0.012)
        part.hull("black", [(side * x, y, z) for z in (-0.632, -0.618) for x, y in ((0.76, 0.75), (0.86, 0.74), (0.905, 0.55), (0.915, -0.6), (0.915, -0.745), (0.76, -0.75))], 0.003)
        part.side("black", [(-0.52, -0.62), (-0.62, -0.53), (-0.745, -0.48), (-0.745, -0.62)], *sorted((side * 0.898, side * 0.912)), 0.003)
        # A duct before the rear wheel, and a groove that runs to it.
        part.hull("dark", [(side * x, y, z) for x, y, z in ((0.858, -0.68, -0.48), (0.863, -0.68, -0.57), (0.848, -0.42, -0.52), (0.85, -0.42, -0.56), (0.8, -0.68, -0.48), (0.8, -0.68, -0.57), (0.8, -0.42, -0.52), (0.8, -0.42, -0.56))], 0.004)
        for i in range(3):
            part.box("paint", (side * 0.856, -0.49 - i * 0.065, -0.528), (0.014, 0.01, 0.075), 0.002, (-0.3, 0, 0), segments=1)
        part.box("accent", (side * 0.852, 0.15, -0.585), (0.006, 1.1, 0.01), 0.001)

    both(flank)
    return part


def skirts_sliders():
    """Tubes to slide over rocks on, with a step let into them."""
    part = new("skirts-sliders")

    def flank(side):
        part.cable("black", [(side * 0.76, 0.72, -0.52), (side * 0.85, 0.68, -0.53), (side * 0.885, 0.58, -0.535), (side * 0.885, 0.0, -0.535), (side * 0.885, -0.58, -0.535), (side * 0.85, -0.68, -0.53), (side * 0.76, -0.72, -0.52)], 0.032, 12, 4)
        part.rod("black", (side * 0.775, 0.72, -0.6), (side * 0.775, -0.72, -0.6), 0.034, sides=14)
        for y in (-0.5, -0.17, 0.17, 0.5):
            part.rod("black", (side * 0.885, y, -0.535), (side * 0.76, y, -0.59), 0.02, sides=10)
        part.box("steel", (side * 0.832, 0.17, -0.526), (0.085, 0.62, 0.012), 0.003)
        for i in range(9):
            part.box("steel", (side * 0.832, -0.1 + i * 0.0675, -0.518), (0.07, 0.014, 0.006), 0.002, (0, 0, 0.6 if i % 2 else -0.6), segments=1)
        for y in (-0.62, 0.62):
            part.box("iron", (side * 0.775, y, -0.5), (0.05, 0.12, 0.09), 0.006)
            bolt_row(part, "steel", (side * 0.8, y - 0.035, -0.48), (side * 0.8, y + 0.035, -0.48), 2, (side, 0, 0), 0.01)

    both(flank)
    return part


def wing_hatch():
    """The stock hatchback's: a small black lip."""
    part = new("wing-hatch")
    block(part, "plastic", [(x, y, z) for x, y, z in ((0.6, 0.04, 0.005), (0.58, 0.04, 0.03), (0.57, -0.13, 0.01), (0.57, -0.13, -0.01), (0.6, -0.02, -0.03))], 0.01)
    return part


def wing_ducktail():
    """The body's own tail, kicked up."""
    part = new("wing-ducktail")
    section = [(0.085, -0.035), (0.085, 0.004), (0.0, 0.03), (-0.1, 0.085), (-0.165, 0.112), (-0.175, 0.1), (-0.15, 0.03), (-0.09, -0.035)]
    block(part, "paint", [(0.52, y, z) for y, z in section[:3]] + [(0.52, y, z) for y, z in section[5:]] + [(0.6, 0.075, -0.035), (0.6, 0.07, 0.002), (0.61, -0.02, 0.03), (0.6, -0.05, -0.035)], 0.008)
    panel(part, "paint", section, 0, -0.56, 0.56, 0.008)
    block(part, "black", [(0.55, -0.168, 0.106), (0.55, -0.185, 0.112), (0.55, -0.185, 0.118), (0.55, -0.16, 0.116)], 0.002)
    part.box("red", (0, -0.164, 0.07), (0.3, 0.012, 0.016), 0.003, (-0.35, 0, 0))
    return part


def _aerofoil(part, surface, half, front, z, chord, thick, tilt, bevel=0.003):
    """A wing's blade from `-half` to `half`, its nose at `front`."""
    shape = [(0.0, 0.0), (0.06, 0.45), (0.25, 0.75), (0.5, 0.6), (0.8, 0.28), (1.0, 0.06), (1.0, 0.0), (0.75, -0.12), (0.4, -0.35), (0.1, -0.35)]
    outline = []
    for along, up in shape:
        y, h = -along * chord, up * thick
        outline.append((front + y * math.cos(tilt) + h * math.sin(tilt), z - y * math.sin(tilt) + h * math.cos(tilt)))
    panel(part, surface, outline, 0, -half, half, bevel, smooth=50)


def wing_gt():
    """A flat blade on two posts."""
    part = new("wing-gt")
    _aerofoil(part, "paint", 0.72, -0.13, 0.105, 0.24, 0.032, 0.09)
    part.box("black", (0, -0.366, 0.133), (1.42, 0.008, 0.022), 0.002)

    def flank(side):
        part.side("black", [(0.075, -0.03), (0.075, 0.01), (-0.02, 0.03), (-0.18, 0.112), (-0.29, 0.122), (-0.24, 0.095), (-0.1, 0.02), (-0.06, -0.03)], *sorted((side * 0.394, side * 0.406)), 0.003)
        part.box("black", (side * 0.4, 0.02, -0.002), (0.07, 0.13, 0.014), 0.004)
        bolt_row(part, "steel", (side * 0.422, 0.06, 0.004), (side * 0.422, -0.02, 0.004), 2, Z, 0.008)
        part.side("black", [(-0.1, 0.07), (-0.1, 0.145), (-0.3, 0.157), (-0.4, 0.157), (-0.4, 0.08), (-0.2, 0.05)], *sorted((side * 0.72, side * 0.73)), 0.003)
        part.lathe("accent", (side * 0.73, -0.25, 0.108), (side, 0, 0), [(0, 0.024), (0.003, 0.024), (0.004, 0)], 18)

    both(flank)
    return part


def wing_rally():
    """A box of two blades between deep end plates."""
    part = new("wing-rally")
    _aerofoil(part, "paint", 0.72, -0.05, 0.02, 0.26, 0.036, 0.12)
    _aerofoil(part, "paint", 0.72, -0.16, 0.112, 0.2, 0.03, 0.14)
    # Feet that spread the load over the roof's edge.
    for x in (-0.46, 0, 0.46):
        part.side("black", [(0.085, -0.03), (0.085, 0.006), (0.0, 0.03), (-0.22, 0.05), (-0.22, 0.03), (-0.08, 0.0), (-0.05, -0.03)], x - 0.02, x + 0.02, 0.005)
    for x in (-0.24, 0.24):
        part.side("black", [(-0.1, 0.03), (-0.2, 0.125), (-0.32, 0.14), (-0.28, 0.05)], x - 0.007, x + 0.007, 0.003)

    def flank(side):
        part.side("paint", rounded([(-0.02, -0.02), (-0.08, 0.1), (-0.18, 0.155), (-0.42, 0.158), (-0.42, 0.0), (-0.3, -0.03)], 0.03), *sorted((side * 0.715, side * 0.735)), 0.005)
        part.side("black", rounded([(-0.15, 0.03), (-0.19, 0.11), (-0.37, 0.12), (-0.37, 0.03)], 0.02), *sorted((side * 0.735, side * 0.738)), 0)

    both(flank)
    part.box("red", (0, -0.352, 0.145), (0.34, 0.01, 0.014), 0.002)
    return part


def stock():
    """The stock hatchback's twin pipes."""
    part = new("engine-stock")
    for x in (-0.42, -0.34):
        part.tube("chrome", (x, -1.6, -0.6), (x, -1.93, -0.6), 0.03, 0.025, 18, 0.08)
    return part


def tuned():
    """One fat tip, blued by heat, and the silencer before it."""
    part = new("engine-tuned")
    part.lathe("bare", (0.4, -1.5, -0.6), (0, -1, 0), [(0, 0.03), (0.02, 0.07), (0.22, 0.07), (0.25, 0.04)], 24)
    part.lathe("chrome", (0.4, -1.72, -0.595), (0, -1, 0.04), [(0, 0.035), (0.03, 0.05), (0.21, 0.056), (0.222, 0.055), (0.222, 0.047), (0.06, 0.044), (0.06, 0)], 28)
    part.lathe("blue", (0.4, -1.8985, -0.5878), (0, -1, 0.04), [(0, 0.0565), (0.03, 0.057)], 28)
    part.rods("steel", [((0.4 + 0.012 * x, -1.79, -0.6 + 0.012 * z), (0.4 + 0.012 * x, -1.793, -0.6 + 0.012 * z), 0.004) for x in range(-2, 3) for z in range(-2, 3) if x * x + z * z < 6], 5)
    return part


def v8():
    """Side pipes that end before the rear wheels, under heat shields."""
    part = new("engine-v8")

    def flank(side):
        # Two runners come out behind the front wheel and join.
        for y, z in ((0.62, -0.63), (0.5, -0.63)):
            part.cable("chrome", [(side * 0.62, y, z), (side * 0.75, y - 0.03, z - 0.045), (side * 0.8, y - 0.14, -0.7), (side * 0.8, 0.22, -0.7)], 0.026, 12, 5)
        part.lathe("chrome", (side * 0.8, 0.27, -0.7), (0, -1, 0), [(0, 0.03), (0.06, 0.042), (0.78, 0.042), (0.84, 0.032), (0.92, 0.032)], 22, smooth=50)
        part.lathe("chrome", (side * 0.8, -0.6, -0.7), (side * 0.35, -1, 0), [(0, 0.032), (0.1, 0.036), (0.13, 0.038), (0.13, 0.032), (0.03, 0.03), (0.03, 0)], 22)
        # The shield, louvred.
        part.hull("black", [(side * x, y, z) for y in (0.17, -0.48) for x, z in ((0.842, -0.735), (0.848, -0.735), (0.848, -0.67), (0.842, -0.67))], 0.002)
        for i in range(10):
            part.box("dark", (side * 0.849, 0.12 - i * 0.062, -0.702), (0.003, 0.02, 0.046), 0, (0.3, 0, 0), segments=1)
        for y in (0.1, -0.4):
            part.box("iron", (side * 0.72, y, -0.66), (0.18, 0.03, 0.01), 0.002)

    both(flank)
    return part


def diesel():
    """A wide oval pipe, sooty at the end, under a pressed heat shield."""
    part = new("engine-diesel")
    centre, wide, tall = -0.38, 0.09, 0.04
    oval = lambda k, y: [(centre + (wide - k) * math.cos(math.tau * i / 28), (tall - k) * math.sin(math.tau * i / 28) - 0.6) for i in range(28)]
    part._add(solid(oval(0, 0), 1, -1.94, -1.58), "iron", 0.003, 2, 50, cuts=[solid(oval(0.008, 0), 1, -2.0, -1.72)])
    # The shield above it, ribbed across, hung on two straps.
    shield = [(centre + 0.115 * math.cos(math.radians(a)), -0.6 + 0.058 * math.sin(math.radians(a))) for a in range(-10, 191, 20)]
    inner = [(centre + 0.109 * math.cos(math.radians(a)), -0.6 + 0.052 * math.sin(math.radians(a))) for a in range(190, -11, -20)]
    panel(part, "bare", shield + inner, 1, -1.86, -1.6, 0.0)
    for i in range(5):
        y = -1.63 - i * 0.05
        panel(part, "bare", [(centre + (x - centre) * 1.05, -0.6 + (z + 0.6) * 1.08) for x, z in shield] + inner, 1, y - 0.008, y + 0.008, 0.0)
    part.lathe("iron", (centre, -1.3, -0.605), (0, -1, 0), [(0, 0.03), (0.04, 0.066), (0.24, 0.066), (0.29, 0.04)], 20)
    for x in (-0.09, 0.09):
        part.box("iron", (centre + x * 1.2, -1.78, -0.565), (0.02, 0.03, 0.09), 0.003)
    return part


def turbine():
    """A round jet nozzle of folding petals, still glowing a little."""
    part = new("engine-turbine")
    y, z = -1.62, -0.665
    back = (0, -1, 0)
    part.lathe("bare", (0, y + 0.12, z), back, [(0, 0.07), (0.03, 0.09), (0.18, 0.092), (0.2, 0.098), (0.21, 0.098), (0.22, 0.09), (0.3, 0.076), (0.3, 0.068), (0.12, 0.07), (0.12, 0)], 32, smooth=40)
    for i in range(14):
        a = math.tau * i / 14
        out, across = Vector((math.cos(a), 0, math.sin(a))), Vector((-math.sin(a), 0, math.cos(a)))
        at = lambda along, r, w: Vector((0, y - along, z)) + out * r + across * w
        part.hull("steel", [at(along, r + d, s * w) for s in (-1, 1) for along, r, w in ((0.06, 0.09, 0.0185), (0.29, 0.068, 0.0135)) for d in (-0.004, 0.003)], 0.0015)
        part.rod("iron", at(0.05, 0.097, 0), at(0.17, 0.086, 0), 0.004, sides=6)
    # Inside: the last turbine disc and a ring that has seen flame.
    part.lathe("blue", (0, y - 0.1, z), back, [(0, 0.071), (0.02, 0.0705), (0.02, 0.064), (0, 0.064), (0, 0.071)], 28)
    part.lathe("iron", (0, y - 0.03, z), back, [(0, 0.022), (0.06, 0.018), (0.12, 0)], 16, smooth=60)
    for i in range(16):
        a = math.tau * i / 16
        part.beams("steel", [((0.02 * math.cos(a), y - 0.05, z + 0.02 * math.sin(a)), (0.068 * math.cos(a), y - 0.05, z + 0.068 * math.sin(a)), 0.012, 0.003, (0.5 * -math.sin(a), -1, 0.5 * math.cos(a)))])
    # Fuel lines and the hanger.
    for s in (-1, 1):
        part.cable("chrome", [(s * 0.05, y + 0.15, z + 0.07), (s * 0.1, y + 0.08, z + 0.045), (s * 0.103, y, z + 0.03), (s * 0.1, y - 0.075, z + 0.02)], 0.006, 6, 4)
        part.box("iron", (s * 0.075, y + 0.02, z + 0.085), (0.02, 0.04, 0.09), 0.003)
    return part


# The door handles and the seams stay clear of these: a notch in the top edge.
FACE = [(0.68, -0.43), (0.68, 0.06), (0.64, 0.095), (-0.12, 0.095), (-0.17, 0.02), (-0.43, 0.02), (-0.47, 0.07), (-0.66, 0.07), (-0.68, 0.05), (-0.68, -0.43)]


def _standoffs(part, side, spots, out):
    for y, z in spots:
        part.rod("iron", (side * 0.8, y, z), (side * out, y, z), 0.016, sides=8)


def light():
    """Aluminium sheets, bent and bolted on."""
    part = new("armour-light")
    sheets = [
        [(0.68, -0.3), (0.68, 0.04), (0.63, 0.09), (0.255, 0.09), (0.255, -0.43), (0.6, -0.43)],
        [(0.235, -0.43), (0.235, 0.09), (-0.12, 0.09), (-0.17, 0.02), (-0.235, 0.02), (-0.235, -0.43)],
        [(-0.255, -0.43), (-0.255, 0.02), (-0.43, 0.02), (-0.47, 0.07), (-0.68, 0.07), (-0.68, -0.33), (-0.62, -0.43)],
    ]

    def flank(side):
        out = (side, 0, 0)
        for i, outline in enumerate(sheets):
            middle = sum(y for y, _ in outline) / len(outline)
            holes = [_hole(side, middle + dy, -0.2, 0.045) for dy in ((-0.09, 0.09) if i == 1 else (0.0,))]
            panel(part, "paint", outline, 0, *sorted((side * 0.853, side * 0.862)), 0.002, cuts=holes)
            low, high = min(y for y, _ in outline), max(y for y, _ in outline)
            part.hull("paint", [(side * x, y, z) for x, y, z in ((0.862, low + 0.05, -0.33), (0.862, high - 0.05, -0.33), (0.862, low + 0.05, -0.29), (0.862, high - 0.05, -0.29), (0.872, low + 0.06, -0.315), (0.872, high - 0.06, -0.315), (0.872, low + 0.06, -0.305), (0.872, high - 0.06, -0.305))], 0)
            for y, z in ((low + 0.035, -0.02), (high - 0.05, -0.02), (low + 0.075, -0.4), (high - 0.09, -0.4)):
                part.lathe("steel", (side * 0.862, y, z), out, [(0, 0.018), (0.004, 0.017), (0.012, 0.01)], 6)
                part.rod("iron", (side * 0.8, y, z), (side * 0.855, y, z), 0.013, sides=6)
        # What shows through the holes, and folded straps between the sheets.
        part.box("dark", (side * 0.846, 0.0, -0.2), (0.006, 1.16, 0.12), 0)
        for y in (0.245, -0.245):
            part.box("bare", (side * 0.864, y, -0.2), (0.005, 0.06, 0.36), 0.001, segments=1)
            bolt_row(part, "steel", (side * 0.866, y - 0.02, -0.04), (side * 0.866, y - 0.02, -0.36), 4, out, 0.0065)
            bolt_row(part, "steel", (side * 0.866, y + 0.02, -0.04), (side * 0.866, y + 0.02, -0.36), 4, out, 0.0065)

    both(flank)
    part.notes["widest"] = 0.874
    return part


def _hole(side, y, z, radius):
    return solid([(y + radius * math.cos(math.tau * i / 14), z + radius * math.sin(math.tau * i / 14)) for i in range(14)], 0, *sorted((side * 0.84, side * 0.88)))


def heavy():
    """Thick steel, flame-cut and welded, bevelled at every edge."""
    part = new("armour-heavy")

    def flank(side):
        out = (side, 0, 0)
        panel(part, "worn", FACE, 0, *sorted((side * 0.842, side * 0.878)), 0.009)
        # A second, smaller layer in two pieces, with weld beads about them.
        for outline in ([(0.6, -0.34), (0.6, 0.0), (0.56, 0.04), (0.08, 0.04), (0.08, -0.38), (0.55, -0.38)], [(0.02, -0.38), (0.02, 0.0), (-0.1, 0.0), (-0.14, -0.03), (-0.6, -0.03), (-0.6, -0.33), (-0.55, -0.38)]):
            panel(part, "worn", outline, 0, *sorted((side * 0.87, side * 0.905)), 0.012)
            bead = [(side * 0.88, y, z) for y, z in outline]
            for a, b in zip(bead, bead[1:] + bead[:1]):
                part.rod("iron", a, b, 0.009, sides=6)
        for y in (0.52, 0.16, -0.06, -0.52):
            part.lathe("iron", (side * 0.905, y, -0.32), out, [(-0.01, 0.024), (0.008, 0.024), (0.013, 0.018), (0.013, 0)], 6)
        for y in (0.47, -0.37):
            part.cable("iron", [(side * 0.9, y + 0.05, -0.1), (side * 0.918, y + 0.045, -0.1), (side * 0.918, y - 0.045, -0.1), (side * 0.9, y - 0.05, -0.1)], 0.008, 6, 3)
        _standoffs(part, side, [(0.62, -0.38), (0.62, 0.02), (0.1, 0.05), (0.1, -0.4), (-0.6, 0.02), (-0.6, -0.38)], 0.85)

    both(flank)
    part.notes["widest"] = 0.93
    return part


def slat():
    """A cage of steel slats that stands off the doors."""
    part = new("armour-slat")

    def flank(side):
        for i in range(8):
            z = 0.075 - i * 0.07
            # The top slats stop short of the door handle.
            runs = [(0.68, -0.12), (-0.47, -0.68)] if z > 0.03 else [(0.68, -0.68)]
            for a, b in runs:
                part.box("worn", (side * 0.905, (a + b) / 2, z), (0.036, a - b, 0.012), 0.002, (0, side * 0.35, 0), segments=1)
        for y in (0.6, 0.18, -0.115, -0.475, -0.63):
            low, high = -0.44, 0.095
            part.box("worn", (side * 0.884, y, (low + high) / 2), (0.014, 0.035, high - low), 0.003)
        for y in (0.6, 0.18, -0.115, -0.475):
            for z in (-0.02, -0.36):
                part.beams("iron", [((side * 0.79, y, z - 0.03), (side * 0.88, y, z), 0.03, 0.02)])
                part.lathe("steel", (side * 0.89, y, z), (side, 0, 0), [(0, 0.012), (0.006, 0.012), (0.008, 0)], 6)
        # Its ends are closed with upright bars.
        for y in (0.685, -0.685):
            part.box("worn", (side * 0.9, y, -0.182), (0.04, 0.012, 0.53), 0.002, segments=1)

    both(flank)
    part.notes["widest"] = 0.924
    return part


FRONTS = {"hatch": front_hatch, "splitter": front_splitter, "chrome": front_chrome, "bullbar": front_bullbar, "skid": front_skid}
REARS = {"hatch": rear_hatch, "diffuser": rear_diffuser, "chrome": rear_chrome, "bar": rear_bar}
ARCHES = {"hatch": arches_hatch, "wide": arches_wide, "bolted": arches_bolted, "fenders": arches_fenders}
SKIRTS = {"hatch": skirts_hatch, "sport": skirts_sport, "sliders": skirts_sliders}
WINGS = {"hatch": wing_hatch, "ducktail": wing_ducktail, "gt": wing_gt, "rally": wing_rally}
ENGINES = {"stock": stock, "tuned": tuned, "v8": v8, "diesel": diesel, "turbine": turbine}
ARMOUR = {"light": light, "heavy": heavy, "slat": slat}
