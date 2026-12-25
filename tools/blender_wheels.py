"""Wheels of the vehicles and farm machines (`blender_farm.py`,
`blender_vehicles.py`)."""

import math

from mathutils import Vector


def tyre(part, centre, side, radius, width, rim, blocks=36, rows=4, depth=0.018, surface="rubber"):
    """A road or off-road tyre with a block tread. `side` is the way its
    outer face points along X; `rim` the radius of its bead."""
    x, y, z = centre
    r, w = radius - depth, width / 2
    part.lathe(surface, (x, y, z), (side, 0, 0), [
        (-w * 0.86, rim), (-w * 0.98, rim + (r - rim) * 0.3), (-w, rim + (r - rim) * 0.62), (-w * 0.93, r - (r - rim) * 0.14), (-w * 0.8, r),
        (w * 0.8, r), (w * 0.93, r - (r - rim) * 0.14), (w, rim + (r - rim) * 0.62), (w * 0.98, rim + (r - rim) * 0.3), (w * 0.86, rim), (-w * 0.86, rim),
    ], 48, smooth=50)
    lane = 2 * w * 0.88 / rows
    items = []
    for row in range(rows):
        at = -w * 0.88 + lane * (row + 0.5)
        outer = row in (0, rows - 1)
        for i in range(blocks):
            a = math.tau * (i + 0.5 * (row % 2)) / blocks
            long = math.tau * radius / blocks * 0.7
            out, along = Vector((0, math.cos(a), math.sin(a))), Vector((0, -math.sin(a), math.cos(a)))
            mid = Vector((x + at, y, z)) + out * (r + depth * 0.5 - (0.006 if outer else 0) * radius / 0.35)
            items.append((mid - along * long / 2, mid + along * long / 2, lane * 0.8, depth, out))
    if items:
        part.beams(surface, items)


def lugged(part, centre, side, radius, width, rim, lugs=20, surface="rubber"):
    """A tractor tyre with chevron lugs."""
    x, y, z = centre
    depth = radius * 0.06
    r, w = radius - depth, width / 2
    part.lathe(surface, (x, y, z), (side, 0, 0), [
        (-w * 0.8, rim), (-w, rim + (r - rim) * 0.45), (-w * 0.9, r * 0.97), (-w * 0.5, r), (w * 0.5, r), (w * 0.9, r * 0.97), (w, rim + (r - rim) * 0.45), (w * 0.8, rim), (-w * 0.8, rim),
    ], 40, smooth=50)
    items = []
    for i in range(lugs):
        for half in (-1, 1):
            a = math.tau * (i + 0.25 * half) / lugs
            lead = 0.55 * math.tau / lugs
            ends = []
            for t, turn in ((0.04, a + lead), (0.97, a - lead)):
                fall = 0.05 * r * t * t
                ends.append(Vector((x + half * w * t, y + (r + depth * 0.4 - fall) * math.cos(turn), z + (r + depth * 0.4 - fall) * math.sin(turn))))
            items.append((ends[0], ends[1], radius * 0.055, depth * 1.3, (0, math.cos(a), math.sin(a))))
    part.beams(surface, items)


def dish(part, centre, side, radius, width, surface, bolts=8, hub="iron", deep=0.35, holes=0):
    """A pressed steel rim with its hub and nuts, inside a tyre's bead."""
    face = width / 2
    x, y, z = centre
    inner = face * (1 - deep * 2)
    part.lathe(surface, (x, y, z), (side, 0, 0), [
        (-face * 0.85, radius), (-face * 0.85, radius * 0.9), (inner - 0.02, radius * 0.86), (inner, radius * 0.7), (inner + radius * 0.1, radius * 0.5), (inner + radius * 0.08, 0),
    ], 40, 0.0, smooth=50)
    part.lathe(surface, (x, y, z), (side, 0, 0), [(face * 0.8, radius * 1.02), (face * 0.92, radius * 1.05), (face * 0.94, radius * 0.97), (face * 0.7, radius * 0.92), (inner - 0.02, radius * 0.86), (inner - 0.04, radius * 0.9), (face * 0.6, radius * 1.0), (face * 0.8, radius * 1.02)], 40, smooth=50)
    out = inner + radius * 0.08
    part.lathe(hub, (x + side * out, y, z), (side, 0, 0), [(0, radius * 0.24), (radius * 0.12, radius * 0.22), (radius * 0.16, radius * 0.14), (radius * 0.16, 0)], 20, smooth=40)
    part.bolts(hub, (x + side * out, y, z), (side, 0, 0), radius * 0.37, bolts, radius * 0.055)
    for i in range(holes):
        a = math.tau * (i + 0.5) / holes
        part.lathe("dark", (x + side * (inner + radius * 0.045), y + radius * 0.6 * math.cos(a), z + radius * 0.6 * math.sin(a)), (side, 0, 0), [(0, radius * 0.085), (0.012, radius * 0.085)], 10)


