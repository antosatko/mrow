"""Builds assets/ships/president-masaryk.glb from scratch: the patrol ship of
the Czechoslovak navy, 50 m long, as commissioned in 1932. It follows period
photographs, and photographs of scale models for its colours and fittings.

The file is a set of named nodes, bow to +Y (the game's -Z), waterline at
height 0. "hull-fore" and "hull-aft" meet at `BREAK`, so the ship can lose
its bow. "turret-fore", "turret-aft", "mg-fore", "mg-aft" and "searchlight"
turn about their upright axis; the guns under each tilt about X. "mine-1" to
"mine-10" stand on the stern, and "flag-..." fly from the staffs.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_masaryk.py -- <texture folder>
"""

import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import arguments, reset  # noqa: E402
from blender_ships import (  # noqa: E402
    LENS, SHIPS, X, Y, Z, Fleet, Hull, block, bollards, buoy, cowl, flag, girdle, ladder, new, port, rail, reel, rivets, wires,
)

HULL = Hull(
    50.0,
    deck_half=[(0, 0.07), (1.5, 0.75), (3.5, 1.4), (6, 2.05), (9, 2.62), (13, 2.95), (18, 3.0), (34, 3.0), (41, 2.8), (46, 2.45), (50, 2.05)],
    water_half=[(0, 0.04), (1.5, 0.42), (3.5, 0.95), (6, 1.6), (9, 2.25), (13, 2.75), (18, 2.93), (34, 2.93), (41, 2.7), (46, 2.3), (50, 1.85)],
    keel=[(0, -0.62), (0.6, -0.9), (2, -1.05), (5, -1.07), (36, -1.07), (43, -0.85), (50, -0.3)],
    deck=[(0, 1.62), (6, 1.48), (14, 1.42), (50, 1.36)],
    rail=[(0, 2.3), (3.4, 2.12), (3.9, 2.02), (4.5, 1.68), (5.0, 1.56), (6.2, 1.53), (14, 1.47), (50, 1.41)],
)
# Where the ship comes apart.
BREAK = 29.8
TURRETS, MGS = (10.5, 39.3), (13.0, 32.5)
LAMP = 16.0
# Heights over the deck of what the mountings stand on.
BARBETTE, MG_BASE, BRIDGE = 0.42, 0.78, 2.35


def lion(part, d, z, side, high):
    """The Bohemian lion on a shield."""
    shield = [(-0.42, 0.5), (0.42, 0.5), (0.42, -0.12), (0.26, -0.38), (0, -0.55), (-0.26, -0.38), (-0.42, -0.12)]
    # Rampant, to the left. Each limb is a stroke of (x, y, half width).
    limbs = [
        [(-0.03, 0.2, 0.1), (0.03, 0.08, 0.1), (0.07, -0.05, 0.075), (0.08, -0.14, 0.085)],  # body
        [(-0.03, 0.22, 0.09), (-0.09, 0.29, 0.075), (-0.16, 0.27, 0.035)],  # mane, muzzle
        [(-0.17, 0.235, 0.014), (-0.11, 0.22, 0.02)],  # jaw
        [(-0.07, 0.17, 0.04), (-0.2, 0.17, 0.028), (-0.27, 0.23, 0.026), (-0.31, 0.225, 0.012)],
        [(-0.03, 0.09, 0.04), (-0.17, 0.03, 0.028), (-0.25, 0.07, 0.026), (-0.29, 0.06, 0.012)],
        [(0.06, -0.12, 0.07), (-0.05, -0.18, 0.045), (-0.1, -0.27, 0.027), (-0.19, -0.27, 0.024), (-0.22, -0.25, 0.012)],
        [(0.1, -0.15, 0.07), (0.12, -0.26, 0.042), (0.06, -0.35, 0.027), (0.05, -0.41, 0.026), (-0.05, -0.42, 0.012)],
        [(0.14, -0.13, 0.024), (0.24, -0.12, 0.02), (0.28, -0.01, 0.02), (0.2, 0.08, 0.02), (0.18, 0.2, 0.026), (0.25, 0.33, 0.04), (0.29, 0.41, 0.01)],
        [(0.2, 0.08, 0.02), (0.29, 0.13, 0.02), (0.33, 0.24, 0.032), (0.37, 0.31, 0.01)],  # the second tail
    ]
    crown = [[(-0.15, 0.355), (-0.03, 0.375), (-0.03, 0.4), (-0.15, 0.38)]]
    crown += [[(x - 0.022, y), (x + 0.022, y + 0.007), (x - 0.004, y + 0.075)] for x, y in ((-0.13, 0.375), (-0.09, 0.385), (-0.05, 0.39))]

    def solid(surface, outline, low, top):
        points = [HULL.skin(d - side * x * high, z + y * high, side, out) for out in (low, top) for x, y in outline]
        part.hull(surface, points, 0.004)

    solid("brass", [(x * 1.1, y * 1.08) for x, y in shield], -0.03, 0.03)
    solid("red", shield, -0.02, 0.036)
    turn = [(math.cos(math.tau * k / 10), math.sin(math.tau * k / 10)) for k in range(10)]
    for limb in limbs:
        for ends in zip(limb, limb[1:]):
            solid("white", [(x + r * c, y + r * n) for x, y, r in ends for c, n in turn], 0.03, 0.05)
    for shape in crown:
        solid("brass", shape, 0.03, 0.055)


def bow(part):
    """Anchor, name and arms, staff."""
    stem = Vector((0, HULL.y(0), 2.08))
    part.lathe("grey", stem - Y * 0.7, Y, [(0, 0.15), (0.85, 0.15), (1.2, 0.1), (1.24, 0.13), (1.36, 0.13), (1.38, 0)], 14)
    head = stem + Y * 0.6
    part.box("dark", head - Z * 0.28, (0.12, 0.14, 0.3), 0.02)
    shackle = head - Z * 0.75
    wires(part, [(head - Z * 0.4, shackle), (head - Z * 0.3, stem - Z * 0.35 + Y * 0.02)], 0.022)
    # Four flukes, folded against the stem.
    crown = shackle + Vector((0, 0.05, -0.95))
    part.rod("grey", shackle, crown, 0.045, sides=8)
    for a in range(4):
        way = Vector((math.cos(math.pi * (a / 2 + 0.25)), 0.55 * math.sin(math.pi * (a / 2 + 0.25)), 0))
        tip = crown + way * 0.62 + Z * 0.4
        part.cable("grey", [crown, crown + way * 0.38 + Z * 0.06, tip], 0.04, 6, 4)
        part.hull("grey", [tip + Z * 0.17, tip - way * 0.03 + Z.cross(way) * 0.11, tip - way * 0.03 - Z.cross(way) * 0.11, tip + way * 0.08], 0.004)
    for side in (-1, 1):
        lion(part, 0.95, 1.42, side, 0.62)
        plate = [HULL.skin(2.75 + a, 1.4 + b, side, out) for a in (-0.8, 0.8) for b in (-0.27, 0.27) for out in (-0.03, 0.022)]
        part.hull("white", plate, 0.004)
        HULL.letter(part, "black", "PRESIDENT", 0.23, 2.75 + side * 0.13, 1.51, side, 0.026, 1.05)
        HULL.letter(part, "black", "MASARYK", 0.23, 2.75 - side * 0.13, 1.28, side, 0.026, 1.05)
    part.rod("grey", HULL.on(0.8, 0), HULL.on(0.8, 0, 3.6), 0.03, 0.015, 8)


def sides(part, d0, d1):
    """Windows, rubbing strake, rails, bollards and hatches on one half."""
    places = [4.9, 6.6, 9.1, 9.9, 12.4, 14.0, 14.8, 15.6, 18.8, 26.0, 28.6, 31.2, 32.0, 35.6, 36.5, 41.4, 42.2, 46.6]
    for side in (-1, 1):
        for d in places:
            if d0 < d < d1:
                a, b, up = HULL.skin(d - 0.1, 0.98, side), HULL.skin(d + 0.1, 0.98, side), HULL.skin(d, 1.08, side)
                way = ((up - a).cross(b - a)).normalized()
                way = way if way.x * side > 0 else -way
                port(part, HULL.skin(d, 0.98, side, 0.005), way, 0.115)
        count = int((d1 - d0) / 1.5)
        run = [d0 + (d1 - d0) * i / count for i in range(count + 1)]
        run = [HULL.skin(d, 0.6, side, 0.012) for d in run if d > 1]
        part.rods("grey", [(a, b, 0.03) for a, b in zip(run, run[1:])], 6)
        first, last = max(d0, 5.6) + 0.4, min(d1, 49.8) - 0.3
        count = round((last - first) / 1.75)
        rail(part, [HULL.on(d, side * (HULL.deck_half(d) - 0.14)) for d in (first + (last - first) * i / count for i in range(count + 1))], braces=True)
        for d in (5.2, 7.3, 18.9, 29.0, 36.6, 43.9):
            if d0 < d < d1:
                bollards(part, HULL.on(d, side * (HULL.deck_half(d) - 0.45)))
        for d in (8.2, 34.9, 37.0, 41.7, 45.2):
            if d0 < d < d1:
                x = side * (1.25 if d < 9 else 0.95 if d > 41 else 1.7)
                part.box("dark", HULL.on(d, x, 0.05), (0.62, 0.72, 0.1), 0.02)
                part.rods("gun", [(HULL.on(d - 0.2, x + s * 0.2, 0.12), HULL.on(d + 0.2, x + s * 0.2, 0.12), 0.02) for s in (-1, 1)], 6)
                port(part, HULL.on(d + 0.62, x, 0.02), Z, 0.12)
        # The booms that swing the gangplanks out, over their gratings.
        for d in (13.2, 35.4):
            if d0 < d < d1:
                foot = HULL.on(d, side * (HULL.deck_half(d) - 0.33))
                part.box("grey", foot + Z * 0.2, (0.24, 0.3, 0.4), 0.02, taper=0.7)
                part.rods("grey", [(foot + Z * 0.35, foot + Z * 1.0, 0.035), (foot + Z * 0.95, foot + Vector((side * 0.1, -1.6, 1.35)), 0.03), (foot + Z * 0.4, foot + Vector((side * 0.05, -0.8, 1.1)), 0.02)], 8)
                bars = []
                for i in range(6):
                    t = (i / 5 - 0.5) * 0.9
                    bars.append((HULL.skin(d + t, 1.36, side, 0.04), HULL.skin(d + t, 0.62 + 0.25 * abs(t), side, 0.04), 0.014))
                for z in (0.72, 0.88, 1.04, 1.2, 1.36):
                    bars.append((HULL.skin(d - 0.47, z, side, 0.045), HULL.skin(d + 0.47, z, side, 0.045), 0.014))
                part.rods("grey", bars, 5)


def barbette(part, d):
    at = HULL.on(d, 0)
    part.lathe("dark", at, Z, [(0, 1.62), (0.06, 1.62), (0.12, 1.5), (BARBETTE - 0.04, 1.34), (BARBETTE - 0.04, 0)], 32, 0.01)
    for i in range(12):
        way = Vector((math.cos(math.tau * i / 12), math.sin(math.tau * i / 12), 0))
        part.beams("dark", [(at + way * 1.72 + Z * 0.03, at + way * 1.3 + Z * 0.26, 0.04, 0.1)])
    girdle(part, "gun", at + Z * 0.09, 1.55, 36)


def turret():
    """The twin 66 mm mounting. Its guns pivot at `TRUNNION`."""
    part = new("turret")
    ring = [(math.cos(math.tau * i / 36), math.sin(math.tau * i / 36)) for i in range(36)]
    r = 1.22
    # The roof falls away in front, over the guns.
    points = [(x * r, y * r, 0.02) for x, y in ring] + [(x * r, y * r, 1.08 - max(0, y * r - 0.15) * 0.42) for x, y in ring]
    part.hull("grey", points, 0.02)
    part.lathe("dark", (0, 0, 0), Z, [(0, 1.3), (0.06, 1.3), (0.06, 0)], 36)
    girdle(part, "grey", (0, 0, 0.13), r, 44)
    girdle(part, "grey", (0, 0, 0.58), r, 44)
    spots = [(Vector((x * (r - 0.06), y * (r - 0.06), 1.075)), Z) for x, y in ring if y < 0.1]
    rivets(part, "grey", spots, 0.015)
    for z in (0.13, 0.35, 0.58):
        rivets(part, "grey", [(Vector((math.cos(a) * r, math.sin(a) * r, z + 0.1)), Vector((math.cos(a), math.sin(a), 0))) for a in (math.pi * 1.25, math.pi * 1.75)], 0.015)
    # The mask the barrels pass through.
    part.box("dark", (0, r - 0.05, 0.52), (0.95, 0.2, 0.5), 0.05)
    for s in (-1, 1):
        part.lathe("grey", (s * (r - 0.08), 0.42, 0.62), X * s, [(0, 0.17), (0.2, 0.17), (0.24, 0.13), (0.24, 0.09), (0.16, 0.09)], 16)
        part.lathe("pane", (s * (r + 0.05), 0.42, 0.62), X * s, [(0, 0.09), (0.03, 0.09)], 12)
        part.box("grey", (s * 0.5, -0.52, 1.1), (0.52, 0.6, 0.05), 0.015)
        part.rods("dark", [((s * 0.5 - 0.1, -0.35, 1.15), (s * 0.5 + 0.1, -0.35, 1.15), 0.015)], 6)
    part.lathe("dark", (0, 0.05, 1.07), Z, [(0, 0.1), (0.2, 0.09), (0.24, 0.12), (0.34, 0.1), (0.36, 0)], 12)
    ladder(part, (0, -r - 0.05, 0.1), (0, -r - 0.05, 1.05), 0.36)
    return part


TRUNNION = Vector((0, 0.85, 0.56))


def guns():
    part = new("guns")
    for s in (-1, 1):
        x = s * 0.235
        part.lathe("grey", (x, 0.15, 0), Y, [(0, 0.15), (0.5, 0.125), (0.52, 0.09)], 16)
        part.lathe("gun", (x, 0.6, 0), Y, [(0, 0.085), (0.75, 0.072), (0.78, 0.06), (2.05, 0.05), (2.06, 0.064), (2.2, 0.064), (2.2, 0.034), (1.8, 0.034)], 16)
    part.box("dark", (0, 0.12, 0), (0.8, 0.3, 0.34), 0.05)
    return part


def mg_turret(tall):
    part = new("mg-turret")
    r = 0.64
    ring = [(math.cos(math.tau * i / 28), math.sin(math.tau * i / 28)) for i in range(28)]
    part.lathe("grey", (0, 0, 0), Z, [(0, r + 0.1), (0.07, r + 0.1), (0.12, r + 0.02), (0.12, r), (tall - 0.65, r)], 28, 0.006)
    points = [(x * r, y * r, tall - 0.66) for x, y in ring] + [(x * r, y * r, tall - max(0, y * r - 0.1) * 0.75) for x, y in ring]
    part.hull("grey", points, 0.015)
    for z in (0.18, tall - 0.7, tall - 0.58):
        girdle(part, "grey", (0, 0, z), r, 30, 0.013)
    part.box("dark", (0, r - 0.06, tall - 0.33), (0.5, 0.12, 0.3), 0.03)
    part.box("grey", (0, -0.2, tall + 0.015), (0.5, 0.42, 0.04), 0.012)
    part.box("dark", (r - 0.02, 0.2, tall - 0.3), (0.14, 0.16, 0.12), 0.02)
    return part


def mgs():
    """A pair of water-cooled vz. 24s."""
    part = new("mgs")
    for s in (-1, 1):
        x = s * 0.13
        part.lathe("grey", (x, 0, 0), Y, [(0, 0.062), (0.03, 0.068), (0.6, 0.068), (0.63, 0.04), (0.7, 0.04), (0.72, 0.05), (0.8, 0.045), (0.8, 0.015), (0.7, 0.015)], 12)
        part.box("dark", (x, -0.12, 0), (0.1, 0.3, 0.16), 0.01)
    return part


def searchlight():
    part, lens = new("searchlight"), new("lens", LENS)
    part.lathe("grey", (0, 0, 0), Z, [(0, 0.2), (0.1, 0.16), (0.14, 0.16)], 14)
    part.beams("dark", [((s * 0.52, 0, 0.3), (s * 0.52, 0, 0.92), 0.14, 0.05, X) for s in (-1, 1)] + [((-0.54, 0, 0.3), (0.54, 0, 0.3), 0.14, 0.05), ((0, 0, 0.12), (0, 0, 0.3), 0.2, 0.2)])
    part.lathe("black", (0, -0.36, 0.88), Y, [(0, 0), (0, 0.3), (0.1, 0.42), (0.14, 0.45), (0.7, 0.45), (0.7, 0.48), (0.76, 0.48), (0.76, 0.43), (0.66, 0.43), (0.66, 0)], 28)
    part.box("black", (0, -0.08, 1.36), (0.3, 0.3, 0.14), 0.03)
    part.rods("dark", [((-0.56, 0, 0.88), (0.56, 0, 0.88), 0.04)] + [((x, 0.38, 0.88 - math.sqrt(0.18 - x * x)), (x, 0.38, 0.88 + math.sqrt(0.18 - x * x)), 0.009) for x in (-0.27, -0.135, 0, 0.135, 0.27)], 6)
    lens.lathe("lens", (0, 0.31, 0.88), Y, [(0, 0.42), (0.02, 0.4), (0.045, 0.2), (0.05, 0)], 28)
    return part, lens


def mine():
    part = new("mine")
    part.beams("grey", [((x, -0.36, 0.09), (x, 0.36, 0.09), 0.08, 0.08) for x in (-0.27, 0.27)] + [((-0.32, y, 0.15), (0.32, y, 0.15), 0.08, 0.06) for y in (-0.24, 0.24)])
    part.rods("dark", [((x - 0.03, y, 0.05), (x + 0.03, y, 0.05), 0.05) for x in (-0.27, 0.27) for y in (-0.28, 0.28)], 8)
    part.lathe("grey", (0, 0, 0.17), Z, [(0, 0.2), (0.12, 0.3), (0.16, 0.3), (0.16, 0.315), (0.2, 0.315), (0.2, 0.3), (0.58, 0.3), (0.72, 0.26), (0.82, 0.16), (0.86, 0)], 20)
    girdle(part, "grey", (0, 0, 0.7), 0.3, 12, 0.014)
    for i in range(5):
        a = math.tau * i / 5
        way = Vector((math.cos(a) * 0.7, math.sin(a) * 0.7, 0.7))
        root = Vector((0, 0, 0.8)) + way * 0.24
        part.rods("brass", [(root, root + way * 0.12, 0.022, 0.016)], 7)
    return part


def bridge(part):
    y = HULL.y
    base = HULL.on(15.4, 0)
    # The armoured conning tower, on a black foot.
    front = [(-1.05, 1.3), (1.05, 1.3), (1.42, 0.75), (1.42, -1.2), (-1.42, -1.2), (-1.42, 0.75)]
    at, floor = (0, base.y), base.z
    block(part, "dark", [(x * 1.02, v * 1.02) for x, v in front], floor, floor + 0.2, at)
    block(part, "grey", front, floor + 0.02, floor + BRIDGE - 0.1, at)
    # Its slits, and rows of rivets at the corners.
    sides_ = list(zip(front, front[1:] + front[:1]))
    for a, b in sides_:
        a, b = Vector((*a, 0)), Vector((*b, 0))
        way = (b - a).normalized()
        out = Vector((way.y, -way.x, 0))
        out = out if out.dot((a + b) / 2) > 0 else -out
        spots = []
        for n in range(1, 9):
            for end, inward in ((a, way), (b, -way)):
                spots.append((base + end + inward * 0.09 + out * 0.001 + Z * n * 0.25, out))
        count = int((b - a).length / 0.16)
        spots += [(base + a.lerp(b, (n + 0.5) / count) + Z * (BRIDGE - 0.17), out) for n in range(count)]
        rivets(part, "grey", spots, 0.014)
        if (a + b).y > -2:
            wide = (b - a).length
            for t in (0.3, 0.7) if wide > 1.2 else (0.5,):
                m = base + a.lerp(b, t) + Z * 1.95
                part.beams("black", [(m - way * 0.24 + out * 0.004, m + way * 0.24 + out * 0.004, 0.02, 0.09)])
                part.beams("grey", [(m - way * 0.3 + out * 0.03 + Z * 0.08, m + way * 0.3 + out * 0.03 + Z * 0.08, 0.07, 0.025)])
    # The house behind it, with doors and lockers.
    house = HULL.on(17.35, 0)
    part.box("dark", house + Z * 0.1, (2.24, 1.6, 0.2), 0.01)
    part.box("grey", house + Z * 0.98, (2.2, 1.56, 1.9), 0.02)
    part.box("grey", house + Z * 1.96, (2.36, 1.72, 0.06), 0.015)
    for s in (-1, 1):
        part.box("grey", house + Vector((s * 1.12, 0.3, 0.98)), (0.06, 0.62, 1.55), 0.015)
        part.rods("dark", [(house + Vector((s * 1.17, 0.08, 1.0)), house + Vector((s * 1.17, 0.08, 1.2)), 0.02)], 6)
        part.box("pane", house + Vector((s * 1.101, -0.45, 1.4)), (0.02, 0.3, 0.36), 0.004)
        part.box("grey", house + Vector((s * 0.62, -0.95, 0.8)), (0.72, 0.42, 1.1), 0.02)
        part.beams("dark", [(house + Vector((s * 0.62, -1.165, 0.3)), house + Vector((s * 0.62, -1.165, 1.3)), 0.02, 0.012, Y)])
        door = base + Vector((s * 1.44, -0.55, 0.98))
        part.box("grey", door, (0.06, 0.72, 1.5), 0.02)
        part.rods("dark", [(door + Vector((s * 0.05, 0.24, 0.0)), door + Vector((s * 0.05, 0.24, 0.22)), 0.02)], 6)
        part.box("dark", door + Vector((s * 0.2, 0, -0.86)), (0.36, 0.6, 0.14), 0.01)
        buoy(part, base + Vector((s * 1.52, 0.35, 1.2)), X * s)
        ladder(part, house + Vector((s * 1.19, 0.72, 0.1)), house + Vector((s * 1.19, 0.72, 2.7)), 0.36, Y)
    part.lathe("brass", house + Vector((-0.2, -1.05, 1.62)), Z, [(0, 0.12), (0.03, 0.115), (0.12, 0.07), (0.17, 0.05), (0.19, 0)], 14)
    # The open bridge on top, behind a canvas screen.
    top = base + Z * BRIDGE
    deck = [(-1.25, 1.55), (1.25, 1.55), (1.68, 0.9), (1.68, -1.35), (-1.68, -1.35), (-1.68, 0.9)]
    block(part, "grey", deck, top.z - 0.1, top.z - 0.02, at, bevel=0.01)
    block(part, "deck", [(x * 0.97, v * 0.97) for x, v in deck], top.z - 0.05, top.z, at, bevel=0)
    for s in (-1, 1):
        part.beams("grey", [(base + Vector((s * 1.42, v, BRIDGE - 0.5)), base + Vector((s * 1.66, v, BRIDGE - 0.1)), 0.05, 0.05) for v in (0.6, -0.2, -1.1)])
    posts = [Vector((x * 0.97, v * 0.97, 0)) for x, v in (deck[4], deck[5], deck[0], deck[1], deck[2], deck[3])]
    rods = []
    for a, b in zip(posts, posts[1:]):
        rods += [(top + a + Z * h, top + b + Z * h, 0.022) for h in (0.12, 1.0)]
        rods += [(top + a.lerp(b, t), top + a.lerp(b, t) + Z * 1.0, 0.018) for t in (0, 0.5, 1)]
        out = (a + b).normalized() * 0.025
        part.beams("canvas", [(top + a + out + Z * 0.55, top + b + out + Z * 0.55, 0.02, 0.8)])
    part.rods("grey", rods, 6)
    # Wheel, telegraph and voice pipe.
    wheel = top + Vector((0.45, 0.75, 1.0))
    part.lathe("grey", wheel - Z, Z, [(0, 0.11), (0.05, 0.06), (1.05, 0.05), (1.08, 0)], 10)
    part.ring("wood", wheel - Y * 0.1, Y, 0.3, 0.025, 20, 6)
    part.rods("wood", [(wheel - Y * 0.1, wheel - Y * 0.1 + Vector((math.cos(a * math.pi / 4) * 0.42, 0, math.sin(a * math.pi / 4) * 0.42)), 0.016) for a in range(8)], 6)
    part.lathe("brass", top + Vector((-0.4, 0.8, 0)), Z, [(0, 0.1), (0.05, 0.05), (0.8, 0.05), (0.85, 0.15), (1.1, 0.15), (1.12, 0)], 12)
    part.cable("brass", [top + Vector((0.95, 0.9, 0)), top + Vector((0.95, 0.9, 0.85)), top + Vector((0.95, 0.78, 1.0))], 0.035, 8, 5)
    # The drum the searchlight stands on.
    drum = HULL.on(LAMP, 0, BRIDGE)
    part.lathe("grey", drum, Z, [(0, 0.72), (0.06, 0.72), (0.06, 0.66), (0.55, 0.66), (0.6, 0.6), (0.6, 0)], 24, 0.008)
    girdle(part, "grey", drum + Z * 0.5, 0.66, 24)
    # Side lamps: red to port, green to starboard.
    for s, colour in ((-1, "red"), (1, "green")):
        lamp = top + Vector((s * 1.78, 0.45, 0.1))
        part.box(colour, lamp + Vector((-s * 0.06, 0, 0.12)), (0.04, 0.6, 0.34), 0.008)
        part.box(colour, lamp + Vector((s * 0.06, -0.24, 0.1)), (0.24, 0.05, 0.3), 0.008)
        part.lathe(colour, lamp + Vector((s * 0.07, -0.08, 0)), Z, [(0, 0.09), (0.18, 0.09), (0.25, 0.04), (0.28, 0)], 12)
    # The galley's tall flue, and the crane for signals.
    part.lathe("grey", house + Vector((-0.85, 0.05, 1.95)), Z, [(0, 0.13), (0.04, 0.09), (3.4, 0.085), (3.42, 0.15), (3.52, 0.15), (3.66, 0.03)], 12)
    part.rods("grey", [(top + Vector((1.45, -1.1, 0)), top + Vector((1.45, -1.1, 1.9)), 0.03), (top + Vector((1.45, -1.1, 1.0)), top + Vector((1.45, -0.2, 2.6)), 0.025), (top + Vector((1.45, -1.1, 1.9)), top + Vector((1.45, -0.2, 2.6)), 0.018)], 7)


def mast(part, d, tall, yard, foot, rake=0.03):
    """A pole mast with a yard, stays and halyards; its top."""
    base = HULL.on(d, 0, foot)
    lean = Vector((0, -rake, 1))
    top = base + lean * (tall - foot)
    part.lathe("grey", base, lean, [(0, 0.13), ((tall - foot) * 0.55, 0.095), ((tall - foot) * 0.56, 0.075), (tall - foot, 0.045), (tall - foot + 0.02, 0.09), (tall - foot + 0.08, 0.07), (tall - foot + 0.12, 0)], 12)
    cross = base + lean * (yard - foot)
    part.rods("grey", [(cross, cross + X * s * 1.75, 0.05, 0.028) for s in (-1, 1)] + [(cross + Z * 0.7, cross + X * s * 1.2, 0.01) for s in (-1, 1)], 8)
    runs, lines = [], []
    for s in (-1, 1):
        for reach in (0.9, -0.4):
            at = d + reach
            runs.append((base + lean * (yard - foot - 0.3), HULL.on(at, s * (HULL.deck_half(at) - 0.3))))
        for x in (0.7, 1.1, 1.5):
            lines.append((cross + X * s * x, HULL.on(d + 0.5, s * (0.75 + x * 0.35), 0.9)))
    wires(part, runs, 0.012)
    wires(part, lines, 0.007, "rope")
    return top, cross


def funnel(part, d, x):
    at = HULL.on(d, x, 0.72)
    part.lathe("grey", at, Z, [(0, 0.72), (0.05, 0.72), (0.07, 0.62), (2.45, 0.6)], 28)
    part.lathe("black", at + Z * 2.4, Z, [(0, 0.606), (0.55, 0.606), (0.55, 0.66), (0.62, 0.66), (0.62, 0.55), (0.0, 0.52)], 28)
    part.lathe("black", at + Z * 2.5, Z, [(0, 0.53), (0.02, 0.53)], 20)
    part.lathe("grey", at + Z * 1.15, Z, [(0, 0.618), (0.02, 0.635), (0.09, 0.635), (0.11, 0.615)], 28)
    girdle(part, "grey", at + Z * 1.21, 0.63, 20)
    for a in range(3):
        way = Vector((math.cos(math.pi * a / 3), math.sin(math.pi * a / 3), 0))
        part.cable("black", [at + way * s * 0.6 + Z * (3.02 + 0.2 * (1 - s * s)) for s in (-1, -0.6, 0, 0.6, 1)], 0.018, 5, 2)
    part.rods("grey", [(at + Vector((math.copysign(0.7, x), 0.2, 0)), at + Vector((math.copysign(0.7, x), 0.2, 2.9)), 0.035)], 8)


def midships(part):
    """Boiler casing, funnels, ventilators and the engine room's skylight."""
    casing = HULL.on(22.05, 0)
    part.box("dark", casing + Z * 0.08, (3.04, 3.14, 0.16), 0.01)
    part.box("grey", casing + Z * 0.42, (3.0, 3.1, 0.68), 0.03, taper=0.97)
    rivets(part, "grey", [(casing + Vector((s * 1.49, v * 0.17, 0.66)), X * s) for s in (-1, 1) for v in range(-8, 9)] + [(casing + Vector((u * 0.17, s * 1.54, 0.66)), Y * s) for s in (-1, 1) for u in range(-8, 9)], 0.014)
    for s in (-1, 1):
        funnel(part, 21.9, s * 0.74)
        port(part, casing + Vector((s * 1.1, -1.56, 0.4)), -Y, 0.13)
        stand = HULL.on(24.65, s * 0.82)
        part.box("dark", stand + Z * 0.08, (1.02, 1.02, 0.16), 0.01)
        block(part, "grey", [(-0.42, -0.42), (0.42, -0.42), (0.42, 0.42), (-0.42, 0.42)], stand.z + 0.1, stand.z + 0.52, stand.xy, 1.25, 0.02)
        cowl(part, stand + Z * 0.5, Y, 1.45, 0.52)
        cowl(part, HULL.on(26.5, s * 1.35), Y if s > 0 else -Y, 1.35, 0.3)
        # Gangplanks and boat hooks stowed along the rail.
        x = s * 2.55
        part.box("wood", HULL.on(23.2, x, 0.33), (0.07, 5.2, 0.62), 0.01)
        part.beams("dark", [(HULL.on(21.0 + i * 1.1, x - s * 0.045, 0.03), HULL.on(21.0 + i * 1.1, x - s * 0.045, 0.66), 0.09, 0.02, X) for i in range(5)])
        part.rods("wood", [(HULL.on(20.5, x + s * a, 0.72 + b), HULL.on(26.2, x + s * a, 0.72 + b), 0.035, 0.028) for a, b in ((0, 0), (0.08, 0.05), (-0.08, 0.03))], 8)
        buoy(part, HULL.on(19.9, s * 2.62, 0.5), X * s)
    # Skylight: two leaves of brass-bound lights.
    roof = HULL.on(28.0, 0)
    part.hull("grey", [roof + Vector((x, y, z)) for y in (-1.15, 1.15) for x, z in ((-0.95, 0), (0.95, 0), (-0.95, 0.24), (0.95, 0.24), (0, 0.6))], 0.015)
    slope = Vector((0.36, 0, 0.95)).normalized()
    for s in (-1, 1):
        way = Vector((slope.x * s, 0, slope.z))
        for i in range(4):
            for t in (0.27, 0.68):
                port(part, roof + Vector((s * 0.95 * t, -0.84 + i * 0.56, 0.6 - 0.36 * t + 0.012)), way, 0.13)


def stern(part):
    mount = HULL.on(MGS[1], 0)
    part.box("dark", mount + Z * 0.1, (2.5, 2.9, 0.2), 0.01)
    part.box("grey", mount + Z * (MG_BASE / 2 + 0.03), (2.4, 2.8, MG_BASE - 0.06), 0.03)
    rivets(part, "grey", [(mount + Vector((s * 1.2, v * 0.17, 0.68)), X * s) for s in (-1, 1) for v in range(-7, 8)], 0.014)
    for s in (-1, 1):
        for v in (-0.8, 0, 0.8):
            part.beams("black", [(mount + Vector((s * 1.203, v - 0.22, 0.42)), mount + Vector((s * 1.203, v + 0.22, 0.42)), 0.02, 0.08)])
        buoy(part, HULL.on(30.75, s * 0.42, 1.1), -Y, 0.33)
        # Rails for the mines.
        part.beams("dark", [(HULL.on(42.3, s * 1.65 + e), HULL.on(49.7, s * 1.45 + e), 0.06, 0.08) for e in (-0.27, 0.27)])
        for d in (37.6, 41.2):
            reel(part, HULL.on(d, s * (1.95 if d < 40 else 1.55)), X)
        # Boat hooks, banded red and white.
        a, b = HULL.on(35.0, s * 2.5, 0.12), HULL.on(39.0, s * 2.45, 0.12)
        part.rods("wood", [(a, b, 0.03)], 8)
        part.rods("red", [(a.lerp(b, t), a.lerp(b, t + 0.07), 0.034) for t in (0.02, 0.18, 0.34)], 8)
        part.rods("white", [(a.lerp(b, t), a.lerp(b, t + 0.07), 0.034) for t in (0.1, 0.26, 0.42)], 8)
        shaft = Vector((s * 0.95, HULL.y(47.6), -0.62))
        part.rod("gun", (s * 0.95, HULL.y(43), -0.55), shaft, 0.06, sides=10)
        part.beams("boot", [(shaft + Y * 0.4, shaft + Vector((0, 0.5, 0.6)), 0.06, 0.2, Y)])
        part.lathe("brass", shaft + Y * 0.06, -Y, [(0, 0.09), (0.18, 0.09), (0.3, 0)], 10)
        for i in range(3):
            turn = Matrix.Rotation(math.tau * i / 3, 3, "Y")
            blade = [(-0.05, 0.05, 0.05), (0.08, -0.05, 0.05), (-0.17, 0.1, 0.34), (0.17, -0.1, 0.34), (-0.08, 0.05, 0.5), (0.1, -0.05, 0.5)]
            part.hull("brass", [shaft - Y * 0.05 + turn @ Vector((x, y + e, z)) for x, y, z in blade for e in (-0.012, 0.012)], 0.004)
    # The after companion, steering gear and rudder.
    way = HULL.on(44.2, 0)
    part.hull("grey", [way + Vector((x, y, z)) for x in (-0.38, 0.38) for y, z in ((0.6, 0), (-0.6, 0), (0.6, 0.62), (-0.1, 0.62), (-0.6, 0.3))], 0.03)
    part.lathe("grey", way + Vector((0, 1.0, 0)), Z, [(0, 0.28), (0.3, 0.25), (0.36, 0.16), (0.6, 0.16), (0.62, 0.27), (0.76, 0.24), (0.78, 0)], 16)
    part.lathe("black", HULL.on(46.6, 0), Z, [(0, 0.3), (0.06, 0.28), (0.12, 0.15), (0.5, 0.13), (0.56, 0.26), (0.62, 0.25), (0.64, 0)], 16)
    for i in range(4):
        part.ring("rope", HULL.on(48.2, 0, 0.03 + i * 0.045), Z, 0.34 - i * 0.015, 0.028, 18, 6)
    part.hull("boot", [(x, HULL.y(50) + y, z) for x in (-0.045, 0.045) for y, z in ((0.05, 0.25), (-1.25, 0.25), (-1.3, 0.05), (-1.15, -0.95), (0.05, -0.8))], 0.02)
    part.rod("grey", (0, HULL.y(50) - 0.08, -0.4), (0, HULL.y(50) - 0.08, 1.2), 0.06, sides=10)
    part.rod("grey", HULL.on(49.75, 0), HULL.on(49.95, 0, 2.7), 0.03, 0.018, 8)


def build(folder):
    fleet = Fleet(folder)
    fore, aft = new("hull-fore"), new("hull-aft")
    HULL.loft(fore, 0, BREAK)
    HULL.loft(aft, BREAK, HULL.length)
    sides(fore, 0, BREAK)
    sides(aft, BREAK, HULL.length)
    bow(fore)
    barbette(fore, TURRETS[0])
    barbette(aft, TURRETS[1])
    for s in (-1, 1):
        reel(fore, HULL.on(8.35, s * 0.55), X)
        fore.rods("wood", [(HULL.on(6.4, s * 1.75, 0.12), HULL.on(11.2, s * 2.42, 0.12), 0.032)], 8)
    fore.lathe("black", HULL.on(3.2, 0), Z, [(0, 0.3), (0.06, 0.28), (0.12, 0.15), (0.45, 0.13), (0.52, 0.26), (0.58, 0.25), (0.6, 0)], 16)
    bridge(fore)
    midships(fore)
    # The foremast stands on a pyramid behind the bridge.
    foot = HULL.on(19.1, 0)
    fore.hull("grey", [foot + Vector((x, y, 0)) for x in (-0.5, 0.5) for y in (-0.45, 0.45)] + [foot + Vector((x, y, 2.9)) for x in (-0.13, 0.13) for y in (-0.22, 0.04)], 0.02)
    top, cross = mast(fore, 19.1, 10.5, 7.9, 2.6)
    after = HULL.on(30.25, 0)
    for s in (-1, 1):
        aft.beams("grey", [(after + Vector((s * 0.2, 0.1, 0)), after + Vector((s * 0.13, 0, 2.2)), 0.05, 0.3, Y)])
    top2, cross2 = mast(aft, 30.25, 10.0, 7.4, 0.0)
    stern(aft)

    lamp, lens = searchlight()
    fore_mesh, = fleet.meshes([fore], 2048)
    aft_mesh, drum, pair, *pots, twin, lamp, egg = fleet.meshes([aft, turret(), guns(), mg_turret(1.85), mg_turret(1.6), mgs(), lamp, mine()], 2048)
    lens, = fleet.meshes([lens], 0)
    hull_fore = fleet.node("hull-fore", fore_mesh)
    hull_aft = fleet.node("hull-aft", aft_mesh)
    for i, (end, hull) in enumerate((("fore", hull_fore), ("aft", hull_aft))):
        turn = i * math.pi
        mount = fleet.node(f"turret-{end}", drum, HULL.on(TURRETS[i], 0, BARBETTE), turn, hull)
        fleet.node(f"guns-{end}", pair, TRUNNION, 0, mount)
        mount = fleet.node(f"mg-{end}", pots[i], HULL.on(MGS[i], 0, MG_BASE * i), turn, hull)
        fleet.node(f"mgs-{end}", twin, (0, 0.6, (1.85, 1.6)[i] - 0.33), 0, mount)
    lamp = fleet.node("searchlight", lamp, HULL.on(LAMP, 0, BRIDGE + 0.6), 0, hull_fore)
    fleet.node("searchlight-lens", lens, (0, 0, 0), 0, lamp)
    for i in range(10):
        s, d = (-1, 1)[i % 2], 43.4 + (i // 2) * 1.4
        fleet.node(f"mine-{i + 1}", egg, HULL.on(d, s * (1.65 - 0.2 * (d - 42.3) / 7.4), 0.04), 0, hull_aft)
    cloth = fleet.cloth(flag())
    fleet.node("flag-stern", cloth, HULL.on(49.87, 0, 1.55), 0, hull_aft)
    fleet.node("flag-fore", cloth, top - Z * 0.75, 0, hull_fore, 0.62)
    fleet.node("flag-main", cloth, top2 - Z * 0.75, 0, hull_aft, 0.62)
    fleet.write(SHIPS / "president-masaryk.glb")


if __name__ == "__main__":
    where, _ = arguments(__doc__)
    reset()
    build(where)
