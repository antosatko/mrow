"""Rims and tyres for the car editor (`blender_parts.py`), made at the
hatchback's true size round the origin, their outer face to +X."""

import math

from mathutils import Vector

from blender_bodywork import alloy as cast
from blender_parts_kit import X, new
from blender_wheels import tyre

RADIUS, WIDTH, INWARD = 0.31, 0.2, 0.01
RIM = RADIUS * 0.62


def alloy():
    """The stock hatchback's five spokes."""
    part = new("rims-alloy")
    cast(part, RIM, WIDTH * 0.98, 5, "paint", "chrome")
    return part


def barrel(part, surface="paint", lip=None, deep=0.0):
    """The rim's hoop with a dark well and a brake disc in it; `lip` paints
    its outer edge apart, and `deep` moves the well inward."""
    face, r = WIDTH * 0.49, RIM
    inner = [(-face * 0.9, r), (-face * 0.9, r * 0.9), (face * 0.45, r * 0.87), (face * 0.75, r * 0.93)]
    edge = [(face * 0.75, r * 0.93), (face * 0.88, r * 0.96), (face * 0.94, r * 1.02), (face * 0.84, r * 1.05), (face * 0.7, r)]
    if lip:
        part.lathe(surface, (0, 0, 0), X, inner + [(face * 0.7, r), inner[0]], 48)
        part.lathe(lip, (0, 0, 0), X, edge + [edge[0]], 48)
    else:
        part.lathe(surface, (0, 0, 0), X, inner + edge[1:] + [inner[0]], 48)
    back = -face * (0.5 + deep)
    part.lathe("dark", (back, 0, 0), X, [(0, r * 0.9), (0.004, r * 0.9)], 40)
    part.lathe("steel", (back + 0.005, 0, 0), X, [(0, r * 0.68), (0.012, r * 0.68)], 40, 0.002)
    return face


def turned(x, r, along, angle):
    """A point at radius `r` and `along` across it, turned about the hub."""
    c, s = math.cos(angle), math.sin(angle)
    return (x, r * c - along * s, r * s + along * c)


def cap(part, x, radius, surface="chrome"):
    part.lathe(surface, (x, 0, 0), X, [(-0.03, radius), (0, radius), (0.008, radius * 0.85), (0.01, 0)], 24, 0.002)


def steel():
    """Pressed steel with a row of vents and a small hubcap."""
    part = new("rims-steel")
    face = barrel(part)
    disc = [(face * 0.35, RIM * 0.9), (face * 0.18, RIM * 0.84), (face * 0.22, RIM * 0.7), (face * 0.42, RIM * 0.55), (face * 0.44, RIM * 0.42), (face * 0.3, RIM * 0.36), (face * 0.3, 0)]
    part.lathe("paint", (0, 0, 0), X, [(face * 0.05, 0), (face * 0.05, RIM * 0.88), *disc], 48, smooth=50)
    for i in range(12):
        a = math.tau * i / 12
        for surface, out, grow in (("paint", 0.0, 1.22), ("dark", 0.0025, 1.0)):
            r, x = RIM * 0.665, face * 0.27 + out
            part.hull(surface, [turned(x + d * 0.01 + (r1 - r) * -0.45, r1, w * grow * 0.013, a) for d in (-1, 0) for r1 in (r - 0.015 * grow, r + 0.015 * grow) for w in (-1, 1)], 0.003)
    part.lathe("chrome", (face * 0.3, 0, 0), X, [(0, RIM * 0.34), (0.012, RIM * 0.33), (0.026, RIM * 0.24), (0.032, RIM * 0.1), (0.032, 0)], 32, smooth=60)
    part.bolts("iron", (face * 0.44, 0, 0), X, RIM * 0.475, 5, 0.008)
    return part


def mesh():
    """Fine crossed spokes behind a polished, riveted lip."""
    part = new("rims-mesh")
    face = barrel(part, lip="chrome")
    count = 14
    for i in range(count):
        a = math.tau * i / count
        for lean in (-1, 1):
            b = a + lean * math.tau / count
            points = []
            for angle, r, x, half in ((a, RIM * 0.24, face * 0.62, 0.0065), (b, RIM * 0.9, face * 0.62, 0.0055)):
                for d, w in ((0, 0.6), (-0.018, 1.0)):
                    points += [turned(x + d, r, s * half * w, angle) for s in (-1, 1)]
            part.hull("paint", points, 0.0015)
    part.lathe("paint", (0, 0, 0), X, [(face * 0.35, RIM * 0.86), (face * 0.62, RIM * 0.86), (face * 0.68, RIM * 0.9), (face * 0.7, RIM * 0.94), (face * 0.35, RIM * 0.94), (face * 0.35, RIM * 0.86)], 48)
    part.lathe("paint", (0, 0, 0), X, [(face * 0.2, RIM * 0.27), (face * 0.62, RIM * 0.27), (face * 0.68, RIM * 0.23), (face * 0.68, 0)], 32, 0.002)
    for i in range(28):
        at = turned(face * 0.7, RIM * 0.915, 0, math.tau * (i + 0.5) / 28)
        part.lathe("steel", at, X, [(-0.004, 0.0035), (0.002, 0.0035), (0.003, 0.002), (0.003, 0)], 6)
    part.lathe("chrome", (face * 0.68, 0, 0), X, [(-0.01, RIM * 0.17), (0.012, RIM * 0.16), (0.016, RIM * 0.12), (0.016, 0)], 6, 0.002)
    return part


def deep():
    """Five broad spokes far down a polished dish."""
    part = new("rims-deep")
    face, r = barrel(part, lip="chrome", deep=0.3), RIM
    part.lathe("chrome", (0, 0, 0), X, [(-face * 0.1, r * 0.8), (-face * 0.1, r * 0.83), (face * 0.45, r * 0.855), (face * 0.76, r * 0.935), (face * 0.76, r * 0.95), (face * 0.4, r * 0.88), (-face * 0.2, r * 0.9), (-face * 0.2, r * 0.8), (-face * 0.1, r * 0.8)], 48, smooth=40)
    out = face * 0.12
    for i in range(5):
        a = math.tau * i / 5
        points = []
        for radius, half, front in ((r * 0.2, 0.026, out), (r * 0.5, 0.0235, out + 0.004), (r * 0.84, 0.037, -face * 0.06)):
            for x, w in ((front, 0.7), (front - 0.028, 1.0)):
                points += [turned(x, radius, s * half * w, a) for s in (-1, 1)]
        part.hull("paint", points, 0.005)
        part.hull("dark", [turned(x, radius, s * half, a) for x, radius, half in ((out + 0.0035, r * 0.42, 0.004), (out - 0.004, r * 0.42, 0.004), (out - 0.0045, r * 0.7, 0.009), (out - 0.012, r * 0.7, 0.009)) for s in (-1, 1)], 0.001)
    part.lathe("paint", (out - 0.03, 0, 0), X, [(0, r * 0.3), (0.03, r * 0.3), (0.036, r * 0.27), (0.036, 0)], 32, 0.002)
    cap(part, out + 0.014, r * 0.13)
    part.bolts("chrome", (out + 0.006, 0, 0), X, r * 0.21, 5, 0.007)
    return part


def turbine():
    """Blades like a fan's, sweeping air off the brakes."""
    part = new("rims-turbine")
    face, r = barrel(part), RIM
    count = 18
    for i in range(count):
        a = math.tau * i / count
        points = []
        for radius, turn, x, half in ((r * 0.3, 0.0, face * 0.62, 0.0075), (r * 0.6, 0.1, face * 0.66, 0.0135), (r * 0.91, 0.2, face * 0.7, 0.019)):
            points += [turned(x, radius, half, a + turn), turned(x - 0.004, radius, half * 0.5, a + turn), turned(x - 0.022, radius, -half, a + turn), turned(x - 0.028, radius, -half * 0.6, a + turn)]
        part.hull("paint", points, 0.0015)
    part.lathe("paint", (0, 0, 0), X, [(face * 0.2, r * 0.34), (face * 0.66, r * 0.34), (face * 0.74, r * 0.3), (face * 0.8, r * 0.18), (face * 0.8, 0)], 36, smooth=50)
    part.lathe("chrome", (face * 0.8, 0, 0), X, [(-0.004, r * 0.14), (0.003, r * 0.135), (0.005, r * 0.1), (0.005, 0)], 24)
    part.lathe("dark", (face * 0.8, 0, 0), X, [(0, r * 0.085), (0.0055, r * 0.085)], 6)
    return part


def beadlock():
    """Eight thick spokes, and a ring of bolts that grips the tyre."""
    part = new("rims-beadlock")
    face, r = barrel(part), RIM
    for i in range(8):
        a = math.tau * i / 8
        points = []
        for radius, half, front in ((r * 0.2, 0.0135, face * 0.45), (r * 0.62, 0.014, face * 0.55), (r * 0.92, 0.023, face * 0.6)):
            for x, w in ((front, 0.75), (front - 0.03, 1.0)):
                points += [turned(x, radius, s * half * w, a) for s in (-1, 1)]
        part.hull("paint", points, 0.004)
    part.lathe("paint", (0, 0, 0), X, [(0, r * 0.32), (face * 0.5, r * 0.32), (face * 0.56, r * 0.28), (face * 0.56, 0)], 32, 0.002)
    part.lathe("bare", (face * 0.9, 0, 0), X, [(-0.006, r * 1.09), (0.008, r * 1.09), (0.012, r * 1.05), (0.012, r * 0.94), (0.008, r * 0.91), (-0.012, r * 0.91), (-0.006, r * 1.09)], 48, smooth=30)
    for i in range(20):
        at = turned(face * 0.9 + 0.012, r * 1.0, 0, math.tau * i / 20)
        part.lathe("iron", at, X, [(0, 0.0075), (0.006, 0.0075), (0.007, 0.005), (0.007, 0)], 6)
    part.lathe("iron", (face * 0.56, 0, 0), X, [(-0.01, r * 0.15), (0.022, r * 0.145), (0.026, r * 0.11), (0.026, 0)], 24)
    part.bolts("iron", (face * 0.56, 0, 0), X, r * 0.22, 6, 0.007)
    return part


def wire():
    """Laced wire spokes and a winged nut."""
    part = new("rims-wire")
    face, r = barrel(part), RIM
    spokes = []
    for i in range(36):
        a = math.tau * i / 36
        lean = 0.32 if i % 2 else -0.32
        spokes.append((turned(face * 0.72, r * 0.2, 0, a), turned(face * 0.25, r * 0.89, 0, a + lean), 0.0024))
        if i % 2:
            spokes.append((turned(face * 0.1, r * 0.24, 0, a), turned(face * 0.55, r * 0.89, 0, a + lean * 0.8), 0.0024))
    part.rods("paint", spokes, 5)
    part.lathe("paint", (0, 0, 0), X, [(-face * 0.2, r * 0.26), (face * 0.12, r * 0.26), (face * 0.2, r * 0.2), (face * 0.62, r * 0.18), (face * 0.68, r * 0.215), (face * 0.76, r * 0.215), (face * 0.78, r * 0.15), (face * 0.78, 0)], 32, smooth=35)
    part.lathe("chrome", (face * 0.78, 0, 0), X, [(-0.004, r * 0.17), (0.01, r * 0.15), (0.018, r * 0.09), (0.019, 0)], 24, smooth=60)
    for a in (0.0, math.pi):
        part.hull("chrome", [turned(x, radius, w, a + 0.4) for x, radius, w in ((face * 0.78, 0.01, -0.009), (face * 0.78, 0.01, 0.009), (face * 0.78 + 0.016, 0.01, -0.006), (face * 0.78 + 0.016, 0.01, 0.006), (face * 0.78 + 0.006, r * 0.3, -0.005), (face * 0.78 + 0.006, r * 0.3, 0.005), (face * 0.78 + 0.014, r * 0.29, 0.0))], 0.003)
    for i in range(36):
        a = math.tau * i / 36 + (0.32 if i % 2 else -0.32)
        part.lathe("steel", turned(face * 0.25, r * 0.885, 0, a), turned(0, -1, 0, a), [(-0.004, 0.0045), (0.008, 0.003)], 5)
    return part


def road():
    """The stock hatchback's."""
    part = new("tyres-road")
    tyre(part, (0, 0, 0), 1, RADIUS, WIDTH, RIM, 60, 5, 0.007)
    return part


def carcass(part, width, profile, radius=RADIUS, sides=56):
    """A plain tyre turned from (share of the half width, share of the way
    from the bead to the tread) points, from the inner bead to the outer."""
    points = [(x * width / 2, RIM + (radius - RIM) * h) for x, h in profile]
    part.lathe("rubber", (0, 0, 0), X, points + [points[0]], sides, smooth=50)


SIDEWALL = [(-0.86, 0), (-0.97, 0.25), (-1, 0.55), (-0.95, 0.84), (-0.84, 0.965)]


def walls(crown):
    return SIDEWALL + crown + [(-x, h) for x, h in reversed(SIDEWALL)]


def ribs(part, width, height, deep=0.0015):
    """Rings moulded into the outer wall at a share of its height."""
    for h, w in height:
        r = RIM + (RADIUS - RIM) * h
        x = width / 2 * w
        part.lathe("rubber", (x - 0.004, 0, 0), X, [(0, r + 0.002), (0.004 + deep, r + 0.0015), (0.004 + deep, r - 0.0015), (0, r - 0.002), (0, r + 0.002)], 56)


def slick():
    """Wide and smooth, with only holes to read its wear by."""
    part = new("tyres-slick")
    wide = 0.23
    carcass(part, wide, walls([(-0.7, 1.0), (0.7, 1.0)]), sides=64)
    ribs(part, wide, ((0.3, 0.98), (0.75, 0.97)))
    for i in range(12):
        for x in (-0.6, -0.2, 0.2, 0.6):
            a = math.tau * (i + (0.5 if abs(x) < 0.4 else 0)) / 12
            part.lathe("dark", turned(x * wide / 2, RADIUS - 0.0045, 0, a), turned(0, 1, 0, a), [(0, 0.0035), (0.0045, 0.0035)], 6)
    _lettering(part, wide / 2 * 0.985, 0.52, "white")
    return part


def _lettering(part, x, height, surface):
    """Bars that read as a maker's name, twice round the outer wall."""
    r = RIM + (RADIUS - RIM) * height
    for start in (math.pi / 2, -math.pi / 2):
        for i, wide in enumerate((0.018, 0.016, 0.007, 0.018, 0.016, 0.012, 0.018)):
            a = start + 0.42 - i * 0.135
            part.hull(surface, [turned(x + d, r + h, s * wide / 2, a) for d in (-0.004, 0.0022) for h in (-0.014, 0.014) for s in (-1, 1)], 0)
            if wide > 0.013:
                part.hull("rubber", [turned(x + d, r + h, s * wide / 5, a) for d in (0, 0.0026) for h in (-0.006, 0.006) for s in (-1, 1)], 0)


def gravel():
    """Square blocks, narrow and stiff."""
    part = new("tyres-gravel")
    wide, depth = 0.2, 0.013
    carcass(part, wide, walls([(-0.8, 1.0), (0.8, 1.0)]), RADIUS - depth, 48)
    solids = []
    for row, (x, across, along, count) in enumerate(((-0.78, 0.036, 0.034, 32), (-0.3, 0.05, 0.036, 26), (0.3, 0.05, 0.036, 26), (0.78, 0.036, 0.034, 32))):
        for i in range(count):
            a = math.tau * (i + 0.5 * (row % 2)) / count
            drop = 0.004 if row in (0, 3) else 0.0015
            high, low = RADIUS - drop, RADIUS - depth - 0.006
            solids.append(_block(x * wide / 2, across, along, low, high, a, 0.35 * (1 if x > 0 else -1) if abs(x) < 0.5 else 0.0))
    part._batch("rubber", solids, False)
    ribs(part, wide, ((0.3, 0.985), (0.62, 1.0)))
    for i in range(32):
        a = math.tau * (i + 0.5) / 32
        part.beams("rubber", [(turned(s * wide * 0.487, RADIUS * 0.86, 0, a), turned(s * wide * 0.455, RADIUS * 0.965, 0, a), 0.024, 0.009, X) for s in (-1, 1)])
    return part


def _block(x, across, along, low, high, a, skew=0.0):
    """A tread block as `Part._batch` takes them, narrower at its top."""
    points = []
    for r, k in ((low, 1.12), (high, 0.94)):
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            du, dv = u * across / 2 * k, v * along / 2 * k
            points.append(turned(x + du * math.cos(skew) - dv * math.sin(skew), math.sqrt(r * r - dv * dv), du * math.sin(skew) + dv * math.cos(skew), a))
    points = [Vector(p) for p in points]
    faces = [(4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    middle = sum(points, Vector()) / 8
    out, uvs = [], []
    for face in faces:
        normal = (points[face[1]] - points[face[0]]).cross(points[face[2]] - points[face[1]])
        if normal.dot(sum((points[k] for k in face), Vector()) / 4 - middle) < 0:
            face = face[::-1]
        out.append(face)
        uvs += [(0, 0), (across, 0), (across, along), (0, along)]
    return points, out, uvs


def mud():
    """Wide, with deep chevron lugs that climb the walls."""
    part = new("tyres-mud")
    wide, depth = 0.23, 0.024
    carcass(part, wide * 0.95, walls([(-0.7, 1.0), (0.7, 1.0)]), RADIUS - depth, 44)
    solids = []
    count = 16
    for i in range(count):
        for side in (-1, 1):
            a = math.tau * (i + (0.5 if side > 0 else 0)) / count
            # Each lug in three lengths, falling away over the shoulder.
            path = [(0.02, 0.0, 0.001), (0.42, 0.1, 0.001), (0.8, 0.17, 0.006), (0.99, 0.18, 0.036)]
            for (x0, t0, d0), (x1, t1, d1) in zip(path, path[1:]):
                points = []
                for x, t, drop in ((x0, t0, d0), (x1, t1, d1)):
                    for r, half in ((RADIUS - depth - 0.012 - drop * 0.6, 0.019), (math.sqrt((RADIUS - drop) ** 2 - 0.013**2), 0.013)):
                        points += [Vector(turned(side * x * wide / 2, r, s * half, a + t)) for s in (-1, 1)]
                middle = sum(points, Vector()) / 8
                out, uvs = [], []
                for face in ((2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5), (0, 1, 3, 2), (4, 5, 7, 6)):
                    normal = (points[face[1]] - points[face[0]]).cross(points[face[2]] - points[face[1]])
                    if normal.dot(sum((points[k] for k in face), Vector()) / 4 - middle) < 0:
                        face = face[::-1]
                    out.append(face)
                    uvs += [(0, 0), (0.03, 0), (0.03, 0.05), (0, 0.05)]
                solids.append((points, out, uvs))
    part._batch("rubber", solids, False)
    ribs(part, wide * 0.95, ((0.28, 0.98), (0.6, 1.0)), 0.002)
    _lettering(part, wide / 2 * 0.95, 0.44, "rubber")
    return part


def whitewall():
    """A narrow tread with a broad white band on the outer wall."""
    part = new("tyres-whitewall")
    wide = 0.19
    # Shallow grooves, so that the tread unwraps in one piece.
    crown = []
    for x in (-0.6, -0.36, -0.12, 0.12, 0.36, 0.6):
        crown += [(x - 0.09, 1.0), (x + 0.09, 1.0), (x + 0.12, 0.983)]
    carcass(part, wide, walls([(-0.72, 0.983)] + crown))
    # The band follows the wall's own bulge.
    wall = [(x, h) for x, h in ((0.915, 0.16), (0.978, 0.27), (0.993, 0.42), (1.0, 0.55), (0.985, 0.66), (0.963, 0.76))]
    points = [(x * wide / 2 + 0.0025, RIM + (RADIUS - RIM) * h) for x, h in wall]
    back = [(x - 0.006, r) for x, r in reversed(points)]
    part.lathe("white", (0, 0, 0), X, points + back + [points[0]], 64, smooth=60)
    for i in range(36):
        for side in (-1, 1):
            a = math.tau * (i + 0.5) / 36
            part.beams("dark", [(turned(side * wide * 0.4, RADIUS * 0.9905, 0, a), turned(side * wide * 0.445, RADIUS * 0.975, 0, a), 0.004, 0.0035, turned(0, 1, 0, a))])
    return part


RIMS = {"alloy": alloy, "steel": steel, "mesh": mesh, "deep": deep, "turbine": turbine, "beadlock": beadlock, "wire": wire}
TYRES = {"road": road, "slick": slick, "gravel": gravel, "mud": mud, "whitewall": whitewall}
