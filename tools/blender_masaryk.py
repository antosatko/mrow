"""Builds assets/ships/president-masaryk.glb from scratch: the patrol ship
President Masaryk of the Czechoslovak river flotilla as she was in 1938, with
one mast. The dinghy on her stern is a file of its own (`blender_raft.py`). `docs/design/masaryk.md` holds her
measures, their sources and what is uncertain; keep it in step with this.

The file is a set of named nodes, bow to +Y (the game's -Z), waterline at
height 0. "hull-fore" and "hull-aft" meet at `BREAK`, so the ship can lose
its bow. "turret-fore", "turret-aft", "mg-fore", "mg-aft" and "searchlight"
turn about their upright axis; "guns-..." and "mgs-..." under them tilt about
X. "flag-stern" and "flag-fore" fly from the staff and the mast.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_masaryk.py -- <texture folder>
"""

import math
import sys
from pathlib import Path

import bmesh
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_masaryk_paint as paint  # noqa: E402
from blender_kit import arguments, reset  # noqa: E402
from blender_monitor import mg_turret, mgs, searchlight  # noqa: E402
from blender_ships import (  # noqa: E402
    PALETTE, SHIPS, X, Y, Z, Fleet, Hull, block, bollards, buoy, cowl, flag, girdle, ladder, painted, port, rail, rivets, wires,
)
from blender_ships import new as fitting  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

DECK = 1.18
OUTLINE = [(0, 0.05), (1.5, 0.45), (3.6, 1.08), (5.5, 1.58), (7.2, 1.95), (9, 2.22), (11.1, 2.46), (14.8, 2.75), (19.5, 2.96), (24, 3), (33, 3), (37, 2.88), (40, 2.68), (44.8, 2.22), (47.5, 1.85)]
HULL = Hull(
    47.5,
    deck_half=OUTLINE,
    water_half=[(0, 0.03), (1.5, 0.33), (3.6, 0.83), (5.5, 1.3), (7.2, 1.7), (9, 2.02), (11.1, 2.32), (14.8, 2.66), (19.5, 2.9), (24, 2.95), (33, 2.95), (37, 2.8), (40, 2.58), (44.8, 2.1), (47.5, 1.8)],
    keel=[(0, -0.35), (0.45, -0.75), (1.2, -1.0), (3, -1.07), (33, -1.07), (37, -1.02), (42, -0.75), (46, -0.35), (47.5, -0.1)],
    # The deck rolls down at the stern.
    deck=[(0, 1.42), (7.2, 1.22), (13, DECK), (44.2, DECK), (45.6, 1.08), (46.6, 0.86), (47.2, 0.6), (47.5, 0.32)],
    rail=[(0, 2.15), (2, 2.05), (4.6, 1.92), (5.0, 1.8), (5.4, 1.48), (5.8, 1.33), (7.2, 1.28), (13, 1.23), (44.2, 1.23), (45.6, 1.13), (46.6, 0.91), (47.2, 0.65), (47.5, 0.37)],
)
# Where the ship comes apart.
BREAK = 29.95
TURRETS, MGS, LAMP = (10.5, 37.3), (13.0, 31.5), 15.75
# Heights over the deck of what the mountings stand on.
BARBETTE, MG_BASE, BRIDGE, LAMP_BASE = 0.42, 0.88, 2.87, 4.14
MG_TALL = (2.2, 1.82)
PORTS = (2.65, 4.65, 7.2, 8.2, 12.4, 13.4, 14.4, 15.4, 27.6, 33.6, 34.6, 35.6, 40.3, 41.3, 44.4)

PORT_HEIGHT = 0.78
# What stands on the deck: from, to, and half its breadth.
HOUSES = ((14.0, 17.0, 1.45), (17.0, 18.9, 1.15), (20.8, 25.0, 1.8), (25.4, 26.6, 2.05), (26.8, 29.8, 0.85), (30.1, 32.9, 1.2))

VARNISH = {"contrast": 0.35, "rough": 0.65, "bump": 0.4, "wear": 0.25, "bare": (0.62, 0.52, 0.4), "bare_metal": 0.0}
GREYS = {
    **PALETTE,
    "side": Surface(paint.SIDE, (0.545, 0.565, 0.565)),
    "deck": Surface(paint.DECK, (0.33, 0.345, 0.35)),
    "grey": painted((0.535, 0.56, 0.565), contrast=0.1, bump=0.3, wear=0.5, grime=0.9, streaks=0.42),
    "trim": painted((0.36, 0.38, 0.39), contrast=0.12, wear=0.6),
    "boot": painted(paint.RED),
    "tan": Surface("canvas", (0.66, 0.615, 0.5), 0.22, contrast=0.5, bump=0.5, grime=0.7, streaks=0.2),
    "varnish": Surface("timber", (0.47, 0.315, 0.18), 0.45, **VARNISH),
    "planks": Surface("timber", (0.55, 0.46, 0.34), 0.45, **VARNISH),
    "cable": Surface("canvas", (0.36, 0.31, 0.24), 0.1, contrast=1.2, grime=1.0),
}
paint.register((HULL.length, PORTS, PORT_HEIGHT), (HULL.length, OUTLINE, HOUSES, [(d, 1.6) for d in TURRETS] + [(MGS[0], 0.74)], (21.8,)))


def new(name):
    return fitting(name, GREYS)


def round_(radius, count):
    return [(math.cos(math.tau * i / count) * radius, math.sin(math.tau * i / count) * radius) for i in range(count)]


def capstan(part, at):
    part.lathe("black", at, Z, [(0, 0.3), (0.06, 0.28), (0.14, 0.16), (0.5, 0.15), (0.58, 0.28), (0.68, 0.27), (0.7, 0)], 18)


def hatch(part, d, x, half=0.32):
    at = HULL.on(d, x)
    part.box("grey", at + Z * 0.05, (half * 2, half * 2, 0.1), 0.012)
    part.box("trim", at + Z * 0.115, (half * 2 - 0.05, half * 2 - 0.05, 0.03), 0.01)
    part.rods("dark", [(at + Vector((-0.09, -half * 0.5, 0.155)), at + Vector((0.09, -half * 0.5, 0.155)), 0.014)], 6)
    part.beams("dark", [(at + Vector((half * s, half - 0.06, 0.12)), at + Vector((half * s, half + 0.03, 0.12)), 0.07, 0.03) for s in (-0.55, 0.55)])
    for s in (-1, 1):
        for t in (-0.5, 0.5):
            part.rod("dark", at + Vector((s * (half + 0.005), t * half, 0.1)), at + Vector((s * (half + 0.005), t * half, 0.15)), 0.018, sides=6)


def reel(part, d, x):
    """A drum wound with cable, on its stand."""
    middle = HULL.on(d, x, 0.36)
    for s in (-1, 1):
        part.lathe("black", middle + X * s * 0.215, X, [(-0.012, 0), (-0.012, 0.31), (0.012, 0.31), (0.012, 0)], 20)
        foot = middle - Z * 0.36 + X * s * 0.27
        part.beams("trim", [(foot + Y * t * 0.24, middle + X * s * 0.27, 0.05, 0.05) for t in (-1, 1)] + [(foot - Y * 0.28 + Z * 0.02, foot + Y * 0.28 + Z * 0.02, 0.07, 0.04)])
    for i in range(8):
        part.ring("cable", middle + X * (i - 3.5) * 0.05, X, 0.2 + 0.012 * (i % 2), 0.028, 18, 6)
    part.rod("dark", middle - X * 0.32, middle + X * 0.32, 0.03, sides=8)


def strap(part, a, b, out, wide=0.09):
    """A riveted strip over a seam between plates, from `a` to `b`."""
    a, b, out = Vector(a), Vector(b), Vector(out).normalized()
    across = (b - a).normalized().cross(out)
    part.beams("grey", [(a + out * 0.004, b + out * 0.004, wide, 0.014, across)])
    count = max(2, round((b - a).length / 0.13))
    rivets(part, "grey", [(a.lerp(b, (i + 0.5) / count) + across * s * wide * 0.28 + out * 0.011, out) for i in range(count) for s in (-1, 1)], 0.013)


def coil(part, at, radius=0.3, turns=3):
    for i in range(turns):
        part.ring("cable", at + Z * (0.03 + i * 0.045), Z, radius - i * 0.012, 0.026, 20, 6)


def mushroom(part, at, high=0.4, radius=0.13):
    part.lathe("grey", at, Z, [(0, radius * 0.9), (0.03, radius * 0.9), (0.04, radius * 0.6), (high * 0.6, radius * 0.6)], 14)
    part.lathe("trim", at + Z * high * 0.55, Z, [(0, 0), (0, radius * 1.3), (0.03, radius * 1.35), (high * 0.35, radius * 0.6), (high * 0.4, 0)], 16)


def door(part, at, side, wide=0.7, high=1.6):
    """An armoured door in an upright wall that faces `side` along X."""
    out = X * side
    part.box("trim", at, (0.05, wide + 0.12, high + 0.12), 0.01)
    part.box("grey", at + out * 0.025, (0.05, wide, high), 0.012)
    part.beams("dark", [(at + out * 0.06 + Vector((0, wide * 0.44, z)), at + out * 0.06 + Vector((0, wide * 0.18, z)), 0.05, 0.02) for z in (-high * 0.32, high * 0.32)])
    clips = [Vector((0, -wide * 0.42, z)) for z in (-high * 0.35, 0, high * 0.35)]
    part.rods("dark", [(at + out * 0.07 + c, at + out * 0.07 + c + Vector((0, 0.13, 0.03)), 0.015) for c in clips], 6)
    part.beams("trim", [(at + Vector((side * 0.03, -wide / 2 - 0.1, high / 2 + 0.12)), at + Vector((side * 0.03, wide / 2 + 0.1, high / 2 + 0.12)), 0.09, 0.02)])


def screen(part, a, b, high, out):
    """Canvas laced to a rail from `a` to `b`, slack between its posts."""
    a, b = Vector(a), Vector(b)
    posts = max(1, round((b - a).length / 0.55))
    count, rows = posts * 8, 8
    bm, faces = bmesh.new(), []
    for thick in (0.0, 0.012):
        grid = []
        for i in range(count + 1):
            t = i / count
            slack = math.sin(math.pi * (t * posts % 1.0))
            row = []
            for j in range(rows + 1):
                v = j / rows
                belly = slack * (0.028 * math.sin(math.pi * v) + 0.012 * math.sin(9 * v + 5 * t * posts))
                z = high * v - 0.035 * slack * v ** 4 + 0.02 * slack * (1 - v) ** 4
                row.append(bm.verts.new(a.lerp(b, t) + out * (0.02 + belly + thick) + Z * z))
            grid.append(row)
        faces.append(grid)
    for grid in faces:
        for i in range(count):
            for j in range(rows):
                bm.faces.new((grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]))
    inner, outer = faces
    rim = [(i, 0) for i in range(count)] + [(count, j) for j in range(rows)] + [(i, rows) for i in range(count, 0, -1)] + [(0, j) for j in range(rows, 0, -1)]
    for (i, j), (k, m) in zip(rim, rim[1:] + rim[:1]):
        bm.faces.new((inner[i][j], inner[k][m], outer[k][m], outer[i][j]))
    part._add(bm, "tan", smooth=60)
    for z in (0.0, high):
        laces = []
        for i in range(posts * 3 + 1):
            at = a.lerp(b, i / (posts * 3)) + Z * z
            inward = 0.05 if z else -0.05
            laces += [(at + out * 0.045 - Z * inward, at + Z * inward * 0.5, 0.007), (at + Z * inward * 0.5, at - out * 0.02 - Z * inward, 0.007)]
        part.rods("rope", laces, 5)


def arms(part, side):
    """The small painted shield at the stem: a white lion on red."""
    d, z, high = 0.34, 1.42, 0.5
    shield = [(-0.42, 0.5), (0.42, 0.5), (0.42, -0.12), (0.26, -0.38), (0, -0.55), (-0.26, -0.38), (-0.42, -0.12)]
    # Rampant. Each limb is a stroke of (x, y, half width).
    limbs = [
        [(-0.1, 0.27, 0.1), (0.03, 0.08, 0.1), (0.08, -0.14, 0.085)],
        [(-0.07, 0.17, 0.04), (-0.29, 0.22, 0.025)],
        [(-0.03, 0.06, 0.04), (-0.27, 0.05, 0.025)],
        [(0.06, -0.12, 0.07), (-0.08, -0.22, 0.04), (-0.2, -0.26, 0.02)],
        [(0.1, -0.15, 0.07), (0.06, -0.35, 0.03), (-0.04, -0.42, 0.015)],
        [(0.14, -0.13, 0.024), (0.28, -0.01, 0.02), (0.18, 0.2, 0.026), (0.28, 0.4, 0.02)],
    ]

    def solid(surface, outline, low, top):
        part.hull(surface, [HULL.skin(d - side * x * high, z + y * high, side, out) for out in (low, top) for x, y in outline], 0.002)

    solid("white", [(x * 1.12, y * 1.1) for x, y in shield], -0.02, 0.012)
    solid("red", shield, -0.02, 0.018)
    for limb in limbs:
        for ends in zip(limb, limb[1:]):
            solid("white", [(x + r * c, y + r * n) for x, y, r in ends for c, n in round_(1, 10)], 0.012, 0.025)


def bow(part):
    """The boom with its anchor, name, arms and jackstaff."""
    y = HULL.y
    part.beams("grey", [((0, y(0.95), 2.08), (0, y(-1.5), 2.3), 0.22, 0.16)])
    part.beams("grey", [((0, y(0.05), 1.55), (0, y(-0.7), 2.16), 0.07, 0.09)])
    part.lathe("dark", (-0.1, y(-1.38), 2.32), X, [(0, 0.11), (0.03, 0.11), (0.04, 0.07), (0.16, 0.07), (0.17, 0.11), (0.2, 0.11)], 14)
    shackle, crown = Vector((0, y(-1.38), 1.95)), Vector((0, y(-1.35), 1.0))
    wires(part, [(shackle, shackle + Z * 0.3), ((0, y(-1.3), 2.42), (0, y(0.9), 2.2))], 0.022)
    part.ring("grey", shackle, X, 0.07, 0.016, 12, 6)
    part.rod("grey", shackle, crown, 0.045, 0.055, sides=8)
    for a in range(4):
        way = Vector((math.cos(math.pi * a / 2), math.sin(math.pi * a / 2), 0))
        tip = crown + way * 0.5 + Z * 0.38
        part.cable("grey", [crown, crown + way * 0.35 + Z * 0.08, tip], 0.04, 6, 4)
        part.hull("grey", [tip + Z * 0.15, tip - way * 0.03 + Z.cross(way) * 0.11, tip - way * 0.03 - Z.cross(way) * 0.11, tip + way * 0.07], 0.004)
    for side in (-1, 1):
        arms(part, side)
        # Each line starts farther right than the one above.
        HULL.letter(part, "black", "PRESIDENT", 0.27, 2.02 + side * 0.2 + 0.2, 1.67, side, 0.008, 1.05)
        HULL.letter(part, "black", "MASARYK", 0.27, 2.02 - side * 0.2 + 0.2, 1.36, side, 0.008, 1.05)
    part.rod("grey", HULL.on(0.75, 0), (0, y(0.68), 5.9), 0.03, 0.015, 8)
    part.box("dark", HULL.on(2.65, 0, 0.08), (0.46, 1.3, 0.16), 0.02, taper=0.8)
    capstan(part, HULL.on(4.9, 0))
    for x in (-0.82, 0, 0.82):
        reel(part, 8.25, x)
    coil(part, HULL.on(5.9, 0.75), 0.27)
    # Stays behind the bulwark.
    for d in (1.8, 2.6, 3.4, 4.2):
        for s in (-1, 1):
            wall = HULL.half(d, HULL.rail(d)) - 0.09
            part.beams("grey", [(Vector((s * (HULL.deck_half(d) - 0.3), y(d), HULL.deck(d))), Vector((s * wall, y(d), HULL.rail(d) - 0.1)), 0.05, 0.04)])
    mushroom(part, HULL.on(6.1, -0.7), 0.5)
    for d, x in ((7.0, 0), (7.6, 0.95), (7.6, -0.95), (13.6, 1.95), (13.6, -1.95)):
        hatch(part, d, x)


def sides(part, d0, d1):
    """Portholes, rubbing strake, rails, bollards and spars on one half."""
    for side in (-1, 1):
        for d in PORTS:
            if d0 < d < d1:
                a, b, up = HULL.skin(d - 0.1, PORT_HEIGHT, side), HULL.skin(d + 0.1, PORT_HEIGHT, side), HULL.skin(d, PORT_HEIGHT + 0.1, side)
                way = ((up - a).cross(b - a)).normalized()
                port(part, HULL.skin(d, PORT_HEIGHT, side, 0.005), way if way.x * side > 0 else -way, 0.115)
        count = int((d1 - d0) / 1.5)
        run = [d0 + (d1 - d0) * i / count for i in range(count + 1)]
        run = [HULL.skin(min(d, 46.9), 0.5, side, 0.008) for d in run if d > 1]
        part.rods("grey", [(a, b, 0.03) for a, b in zip(run, run[1:])], 6)
        first, last = max(d0 + 0.3, 7.6), min(d1 - 0.3, 45.2)
        count = round((last - first) / 1.79)
        rail(part, [HULL.on(d, side * (HULL.deck_half(d) - 0.14)) for d in (first + (last - first) * i / count for i in range(count + 1))], braces=True)
        for d in (8.7, 19.7, 29.0, 35.0, 42.0):
            if d0 < d < d1:
                bollards(part, HULL.on(d, side * (HULL.deck_half(d) - 0.36)))
        # Long spars lie along the rails.
        a, b = max(d0, 25.2), min(d1, 34.6)
        part.rods("planks", [(HULL.on(a, side * 2.66, 0.96), HULL.on(b, side * 2.66, 0.96), 0.045)], 10)
        part.rods("dark", [(HULL.on(d, side * 2.66), HULL.on(d, side * 2.66, 0.94), 0.02) for d in (25.6, 28.4, 31.2, 34.2) if a < d < b], 6)


def barbette(part, d):
    at = HULL.on(d, 0)
    part.lathe("grey", at, Z, [(0, 1.6), (0.05, 1.6), (0.07, 1.5), (BARBETTE - 0.03, 1.3), (BARBETTE, 1.28), (BARBETTE, 0)], 36, 0.01)
    for x, y in round_(1, 10):
        way = Vector((x, y, 0))
        part.beams("grey", [(at + way * 1.6 + Z * 0.03, at + way * 1.28 + Z * 0.34, 0.05, 0.1)])
    girdle(part, "grey", at + Z * 0.07, 1.54, 36)


TRUNNION = Vector((0, 0.42, 0.58))


def turret():
    """The twin 66 mm mounting: a drum whose front falls away. Its guns
    pivot at `TRUNNION`."""
    part = new("turret")
    r, tall = 1.08, 1.02
    ring = round_(r, 40)

    def roof(y):
        return tall if y < 0.2 else tall - (y - 0.2) * 0.23 if y < 0.55 else 0.94 - (y - 0.55) * 1.21

    part.hull("grey", [(x, y, 0.02) for x, y in ring] + [(x, y, roof(y)) for x, y in ring] + [(s * math.sqrt(r * r - y * y), y, roof(y)) for s in (-1, 1) for y in (0.2, 0.55)], 0.015)
    part.lathe("dark", (0, 0, 0), Z, [(0, r + 0.08), (0.05, r + 0.08), (0.05, 0)], 40)
    girdle(part, "grey", (0, 0, 0.16), r, 44)
    rivets(part, "grey", [(Vector((x * 0.95, y * 0.95, tall)), Z) for x, y in ring if y < 0.15], 0.014)
    rivets(part, "grey", [(Vector((x, y, z)), Vector((x, y, 0)).normalized()) for x, y in round_(r, 6) if y < 0.6 for z in (0.3, 0.44, 0.58, 0.72, 0.86)], 0.014)
    for s in (-1, 1):
        # The slots the barrels rise in, from the front up into the roof.
        slot = [Vector((s * 0.24, y, roof(y) + 0.003)) for y in (0.05, 0.2, 0.55, 0.98)]
        part.beams("black", [(a, b, 0.2, 0.02, X) for a, b in zip(slot, slot[1:])])
        for e in (-0.12, 0.12):
            part.beams("grey", [(a + X * e, b + X * e, 0.03, 0.05, X) for a, b in zip(slot, slot[1:])])
        # Sighting ports on the sides, hatches on the roof.
        part.lathe("grey", (s * (r - 0.12), TRUNNION.y, 0.5), X * s, [(0, 0.17), (0.14, 0.17), (0.18, 0.13), (0.18, 0.09), (0.1, 0.09)], 18)
        part.lathe("pane", (s * (r + 0.02), TRUNNION.y, 0.5), X * s, [(0, 0.09), (0.02, 0.09)], 12)
        part.box("grey", (s * 0.42, -0.45, tall + 0.015), (0.5, 0.56, 0.04), 0.012)
        part.rods("dark", [((s * 0.42 - 0.1, -0.28, tall + 0.05), (s * 0.42 + 0.1, -0.28, tall + 0.05), 0.014)], 6)
    part.lathe("grey", (0, -0.02, tall - 0.01), Z, [(0, 0.11), (0.17, 0.11), (0.19, 0.08), (0.19, 0)], 14)
    ladder(part, (0, -r - 0.05, 0.08), (0, -r - 0.05, tall), 0.34)
    # Butt straps, a drip rail under the roof and handholds.
    for turn in (100, 145, 215, 260, 325, 35):
        x, y = math.cos(math.radians(turn + 90)), math.sin(math.radians(turn + 90))
        if y * r < 0.15:
            strap(part, (x * r, y * r, 0.08), (x * r, y * r, tall - 0.05), (x, y, 0), 0.1)
    rim = [Vector((x * 1.012, y * 1.012, tall - 0.03)) for x, y in round_(r, 40) if y < 0.18]
    rim.sort(key=lambda p: math.atan2(p.x, -p.y))
    part.rods("grey", [(a, b, 0.016) for a, b in zip(rim, rim[1:])], 6)
    part.rods("dark", [((s * 0.96, -0.62, 0.62), (s * 1.02, -0.5, 0.62), 0.014) for s in (-1, 1)], 6)
    part.beams("black", [((-0.09, 0.095, tall + 0.1), (0.09, 0.095, tall + 0.1), 0.02, 0.035)])
    return part


def guns():
    """Two barrels 2.32 m long, of which about a metre shows."""
    part = new("guns")
    for s in (-1, 1):
        part.lathe("gun", (s * 0.24, -0.69, 0), Y, [(0, 0.1), (1.42, 0.092), (1.45, 0.075), (1.8, 0.068), (1.82, 0.06), (2.17, 0.054), (2.18, 0.068), (2.32, 0.068), (2.32, 0.035), (1.9, 0.035)], 18)
        part.lathe("dark", (s * 0.24, 0.62, 0), Y, [(0, 0.115), (0.06, 0.115), (0.07, 0.095)], 18)
    return part


def bridge(part):
    """The conning tower with the open bridge on it, and the house behind."""
    base = HULL.on(15.5, 0)
    at, floor = (0, base.y), base.z
    front = [(-0.8, 1.5), (0.8, 1.5), (1.45, 0.85), (1.45, -1.5), (-1.45, -1.5), (-1.45, 0.85)]
    block(part, "dark", [(x * 1.015, v * 1.015) for x, v in front], floor, floor + 0.18, at)
    block(part, "grey", front, floor + 0.02, floor + BRIDGE - 0.1, at)
    for a, b in zip(front, front[1:] + front[:1]):
        a, b = Vector((*a, 0)), Vector((*b, 0))
        way = (b - a).normalized()
        out = Vector((way.y, -way.x, 0))
        out = out if out.dot((a + b) / 2) > 0 else -out
        spots = [(base + end + inward * 0.09 + Z * n * 0.26, out) for n in range(1, 10) for end, inward in ((a, way), (b, -way))]
        count = int((b - a).length / 0.16)
        spots += [(base + a.lerp(b, (n + 0.5) / count) + Z * 2.55, out) for n in range(count)]
        rivets(part, "grey", spots, 0.014)
        if (a + b).y < -2:
            continue
        wide = (b - a).length
        for t in (0.24, 0.76) if wide < 2 and abs(way.y) < 0.1 else (0.5,) if wide < 1.2 else (0.16, 0.42, 0.68):
            m = base + a.lerp(b, t) + Z * 2.3
            part.beams("black", [(m - way * 0.22 + out * 0.004, m + way * 0.22 + out * 0.004, 0.02, 0.1)])
            part.beams("grey", [(m - way * 0.27 + out * 0.03 + Z * 0.085, m + way * 0.27 + out * 0.03 + Z * 0.085, 0.07, 0.025)])
        middle = base + (a + b) / 2
        if wide > 1.2:
            strap(part, middle + Z * 0.22, middle + Z * 2.1, out)
        strap(part, base + a + way * 0.14 + Z * 1.35, base + b - way * 0.14 + Z * 1.35, out, 0.08)
    # The bridge reaches out forward, and its lamps to the sides.
    top = base + Z * BRIDGE
    deck = [(-0.85, 2.1), (0.85, 2.1), (1.5, 1.1), (1.5, -1.6), (-1.5, -1.6), (-1.5, 1.1)]
    block(part, "grey", deck, top.z - 0.12, top.z - 0.02, at, bevel=0.01)
    block(part, "planks", [(x * 0.97, v * 0.97) for x, v in deck], top.z - 0.05, top.z, at, bevel=0)
    part.beams("grey", [(base + Vector((s * 0.7, 1.5, 2.3)), base + Vector((s * 0.7, 2.02, 2.74)), 0.05, 0.06) for s in (-1, 1)])
    posts = [Vector((x * 0.98, v * 0.98, 0)) for x, v in (deck[4], deck[5], deck[0], deck[1], deck[2], deck[3], deck[4])]
    rods = []
    for i, (a, b) in enumerate(zip(posts, posts[1:])):
        # Open astern, where the ladders come up.
        if i == 5:
            continue
        rods += [(top + a + Z * h, top + b + Z * h, 0.02) for h in (0.1, 1.2)]
        rods += [(top + a.lerp(b, t), top + a.lerp(b, t) + Z * 1.22, 0.018) for t in (0, 0.33, 0.67, 1)]
        out = ((a + b) / 2).normalized() * 0.025
        screen(part, top + a + Z * 0.1, top + b + Z * 0.1, 1.08, out.normalized())
    part.rods("grey", rods, 6)
    for s, colour in ((-1, "red"), (1, "green")):
        lamp = HULL.on(14.9, s * 2.1, BRIDGE + 0.03)
        part.beams("grey", [(HULL.on(14.9, s * 1.45, 2.8), HULL.on(14.9, s * 2.27, 2.8), 0.6, 0.04), (HULL.on(14.9, s * 1.45, 2.4), HULL.on(14.9, s * 2.2, 2.77), 0.05, 0.05)])
        part.box(colour, lamp + Vector((-s * 0.1, 0, 0.2)), (0.04, 0.7, 0.4), 0.008)
        part.box(colour, lamp + Vector((s * 0.03, -0.32, 0.18)), (0.24, 0.04, 0.36), 0.008)
        part.lathe(colour, lamp + Vector((s * 0.03, -0.15, 0)), Z, [(0, 0.09), (0.18, 0.09), (0.25, 0.04), (0.28, 0)], 12)
        buoy(part, HULL.on(16.2, s * 1.56, BRIDGE + 0.68), X * s, 0.3)
        door(part, HULL.on(16.4, s * 1.46, 1.12), s)
        # A pipe and its clamps, and a rail to hold in a sea.
        pipe = HULL.on(15.75, s * 1.49)
        part.cable("trim", [pipe + Z * 0.1, pipe + Z * 2.0, pipe + Vector((0, 0.1, 2.15)), pipe + Vector((0, 0.5, 2.15))], 0.028, 8, 4)
        part.rods("grey", [(HULL.on(17.15, s * 1.21, 1.0), HULL.on(18.25, s * 1.21, 1.0), 0.016)] + [(HULL.on(d, s * 1.14, 1.0), HULL.on(d, s * 1.21, 1.0), 0.014) for d in (17.2, 18.2)], 6)
    # Wheel, telegraph and voice pipe, forward of the searchlight.
    wheel = HULL.on(14.2, 0.35, BRIDGE + 1.0)
    part.lathe("grey", wheel - Z, Z, [(0, 0.11), (0.05, 0.06), (1.05, 0.05), (1.08, 0)], 10)
    part.ring("wood", wheel - Y * 0.1, Y, 0.3, 0.025, 20, 6)
    part.rods("wood", [(wheel - Y * 0.1, wheel - Y * 0.1 + Vector((x, 0, z)), 0.016) for x, z in round_(0.42, 8)], 6)
    part.lathe("brass", HULL.on(14.15, -0.45, BRIDGE), Z, [(0, 0.1), (0.05, 0.05), (0.8, 0.05), (0.85, 0.15), (1.1, 0.15), (1.12, 0)], 12)
    drum = HULL.on(LAMP, 0, BRIDGE)
    high = LAMP_BASE - BRIDGE
    part.lathe("grey", drum, Z, [(0, 0.6), (0.06, 0.6), (0.06, 0.5), (high - 0.06, 0.5), (high - 0.06, 0.56), (high, 0.56), (high, 0)], 26, 0.008)
    girdle(part, "grey", drum + Z * (high - 0.15), 0.5, 24)

    house = HULL.on(17.95, 0)
    part.box("dark", house + Z * 0.09, (2.34, 1.94, 0.18), 0.01)
    part.box("grey", house + Z * 1.08, (2.3, 1.9, 2.1), 0.02)
    part.box("grey", house + Z * 2.12, (2.4, 1.96, 0.06), 0.015)
    for s in (-1, 1):
        part.ring("grey", house + Vector((s * 1.15, 0.22, 1.42)), X, 0.17, 0.025, 16, 6)
        part.lathe("pane", house + Vector((s * 1.14, 0.22, 1.42)), X * s, [(0, 0.16), (0.018, 0.16)], 14)
        part.box("grey", house + Vector((s * 0.72, -1.15, 1.05)), (0.75, 0.44, 1.1), 0.02)
        part.beams("dark", [(house + Vector((s * 0.72, -1.376, 0.55)), house + Vector((s * 0.72, -1.376, 1.55)), 0.02, 0.012, Y)])
        ladder(part, HULL.on(18.57, s * 1.21, 0.05), HULL.on(18.57, s * 1.21, 2.8), 0.3, Y)
        for d in (17.12, 18.8):
            strap(part, HULL.on(d, s * 1.15, 0.24), HULL.on(d, s * 1.15, 2.05), X * s, 0.08)
    mushroom(part, house + Vector((0.6, 0.45, 2.14)), 0.45)
    # The galley's tall flue, to port.
    part.lathe("grey", HULL.on(17.3, -0.7, 2.12), Z, [(0, 0.14), (0.05, 0.09), (3.56, 0.09), (3.58, 0.2), (3.62, 0.2), (3.78, 0.13), (3.78, 0)], 14)
    wires(part, [(HULL.on(17.3, -0.7, 4.4), HULL.on(17.05, -1.45, 4.0)), (HULL.on(17.3, -0.7, 4.4), HULL.on(18.7, 0, 4.6))], 0.012)


def mast(part):
    """The only mast, on a pyramid on the house; gives its head."""
    foot = HULL.on(18.7, 0, 2.12)
    part.hull("grey", [foot + Vector((x, y, 0)) for x in (-0.35, 0.35) for y in (-0.33, 0.33)] + [foot + Vector((x, y, 2.05)) for x in (-0.1, 0.1) for y in (-0.16, 0.04)], 0.02)
    base, yard, head = HULL.on(18.76, 0, 4.1), HULL.on(18.8, 0, 7.9), HULL.on(18.84, 0, 10.6)
    part.lathe("grey", base, head - base, [(0, 0.1), (3.7, 0.075), (3.72, 0.06), (6.4, 0.04), (6.42, 0.1), (6.5, 0.1), (6.52, 0)], 12)
    part.rods("grey", [(yard, yard + X * s * 1.75, 0.05, 0.028) for s in (-1, 1)] + [(yard + Z * 0.7, yard + X * s * 1.2, 0.01) for s in (-1, 1)], 8)
    stays, halyards = [], []
    for s in (-1, 1):
        for d in (17.6, 20.9):
            stays.append((yard - Z * 0.2, HULL.on(d, s * (HULL.deck_half(d) - 0.25))))
        for x in (0.7, 1.1, 1.5):
            halyards.append((yard + X * s * x, HULL.on(19.4, s * x * 1.25, 0.9)))
    wires(part, stays, 0.012)
    wires(part, halyards, 0.007, "rope")
    return head


def funnel(part, x):
    at = HULL.on(21.78, x)
    half, r = 0.15, 0.475

    def oval(out):
        n = 14
        ends = [(s, [math.pi * i / n + (0 if s > 0 else math.pi) for i in range(n + 1)]) for s in (1, -1)]
        return [((r + out) * math.cos(a), s * half + (r + out) * math.sin(a)) for s, turns in ends for a in turns]

    def loop(surface, out, z, wide):
        points = [at + Vector((px, py, z)) for px, py in oval(out)]
        part.rods(surface, [(a, b, wide) for a, b in zip(points, points[1:] + points[:1])], 8)

    block(part, "grey", oval(0.08), at.z + 0.73, at.z + 0.8, at.xy)
    block(part, "grey", oval(0), at.z + 0.74, at.z + 3.5, at.xy)
    block(part, "black", oval(0.03), at.z + 3.42, at.z + 3.66, at.xy)
    loop("black", 0.02, 3.68, 0.045)
    loop("grey", 0.005, 2.05, 0.03)
    girdle(part, "grey", at + Vector((0, half, 0.9)), r, 20, 0.012)
    loop("grey", 0.005, 1.25, 0.02)
    loop("grey", 0.005, 2.85, 0.02)
    side = math.copysign(1, x)
    strap(part, at + Vector((side * r, 0, 0.85)), at + Vector((side * r, 0, 3.4)), X * side, 0.08)
    strap(part, at + Vector((0, -half - r, 0.85)), at + Vector((0, -half - r, 3.4)), -Y, 0.08)
    ladder(part, at + Vector((side * (r + 0.07), 0.3, 0.8)), at + Vector((side * (r + 0.07), 0.3, 3.45)), 0.28, Y)
    wires(part, [(at + Vector((side * 0.4, e * 0.4, 2.85)), HULL.on(21.78 - e * 2.0, side * 2.72, 0.05)) for e in (-1, 1)], 0.01)
    for d in (-0.3, 0, 0.3):
        part.cable("black", [at + Vector((s * 0.45, d, 3.7 + 0.22 * (1 - s * s))) for s in (-1, -0.6, 0, 0.6, 1)], 0.018, 5, 2)
    part.rod("grey", HULL.on(20.95, x, 0.72), HULL.on(20.95, x, 3.2), 0.045, sides=10)


def midships(part):
    """Boiler casing, funnels, ventilators and the engine room's skylight."""
    casing = HULL.on(22.9, 0)
    part.box("dark", casing + Z * 0.07, (3.64, 4.24, 0.14), 0.01)
    part.box("grey", casing + Z * 0.4, (3.6, 4.2, 0.7), 0.03, taper=0.98)
    rivets(part, "grey", [(casing + Vector((s * 1.77, v * 0.17, 0.66)), X * s) for s in (-1, 1) for v in range(-11, 12)] + [(casing + Vector((u * 0.17, s * 2.07, 0.66)), Y * s) for s in (-1, 1) for u in range(-9, 10)], 0.014)
    # Gratings over the boiler room, mushroom vents and a hatch.
    for s in (-1, 1):
        grate = casing + Vector((s * 0.85, -1.2, 0.76))
        part.box("trim", grate, (1.1, 1.2, 0.06), 0.012)
        part.box("black", grate + Z * 0.02, (0.96, 1.06, 0.04), 0)
        part.beams("trim", [(grate + Vector((-0.48, v * 0.12, 0.045)), grate + Vector((0.48, v * 0.12, 0.045)), 0.035, 0.02) for v in range(-4, 5)])
        strap(part, casing + Vector((s * 1.79, 0.2, 0.18)), casing + Vector((s * 1.77, 0.2, 0.62)), X * s, 0.08)
        strap(part, casing + Vector((s * 1.79, -1.2, 0.18)), casing + Vector((s * 1.77, -1.2, 0.62)), X * s, 0.08)
    for d in (22.2, 24.3):
        mushroom(part, HULL.on(d, 0, 0.74), 0.42)
    for s in (-1, 1):
        funnel(part, s * 0.84)
        stand = HULL.on(26.0, s * 1.45)
        part.box("grey", stand + Z * 0.28, (1.2, 1.2, 0.54), 0.025)
        cowl(part, stand + Z * 0.54, Y, 1.5, 0.52)
        cowl(part, HULL.on(28.1, s * 1.75), Y, 1.95, 0.45)
    roof = HULL.on(28.3, 0)
    part.hull("grey", [roof + Vector((x, y, z)) for y in (-1.5, 1.5) for x, z in ((-0.85, 0), (0.85, 0), (-0.85, 0.3), (0.85, 0.3))] + [roof + Vector((0, y, 0.58)) for y in (-1.2, 1.2)], 0.015)
    for s in (-1, 1):
        way = Vector((0.28 * s, 0, 0.85)).normalized()
        for i in range(6):
            port(part, roof + Vector((s * 0.45, 1.125 - i * 0.45, 0.444)), way, 0.12)


def chocks(part):
    """What the raft (`blender_raft.py`) rests on, longer where the deck
    falls away. `ships.rs` puts it there."""
    middle, y = 1.54, HULL.y
    for d in (44.3, 46.6):
        for s in (-0.3, 0.3):
            part.beams("trim", [((middle + s, y(d), HULL.deck(d) - 0.01), (middle + s, y(d), 1.36), 0.08, 0.1)])
        part.beams("trim", [((middle - 0.42, y(d), 1.21), (middle + 0.42, y(d), 1.21), 0.1, 0.07)])


def stern(part):
    """The after deckhouse, chocks, steering gear, screws and rudder."""
    mount, y = HULL.on(MGS[1], 0), HULL.y
    part.box("dark", mount + Z * 0.08, (2.44, 2.84, 0.16), 0.01)
    part.box("grey", mount + Z * (MG_BASE / 2 + 0.02), (2.4, 2.8, MG_BASE - 0.04), 0.03)
    rivets(part, "grey", [(mount + Vector((s * 1.2, v * 0.17, 0.78)), X * s) for s in (-1, 1) for v in range(-7, 8)], 0.014)
    part.hull("grey", [mount + Vector((x, y_, z)) for x in (-0.4, 0.4) for y_, z in ((-1.4, 0), (-1.85, 0), (-1.85, 0.45), (-1.4, 0.85))], 0.02)
    for s in (-1, 1):
        part.beams("black", [(mount + Vector((s * 1.203, v - 0.24, 0.6)), mount + Vector((s * 1.203, v + 0.24, 0.6)), 0.02, 0.11) for v in (-0.9, 0, 0.9)])
        shaft = Vector((s * 0.95, y(46.15), -0.7))
        part.rod("gun", (s * 0.95, y(41.5), -0.6), shaft, 0.055, sides=10)
        part.beams("boot", [(shaft + Y * 0.3, shaft + Vector((0, 0.4, 0.5)), 0.05, 0.18, Y)])
        part.lathe("brass", shaft + Y * 0.06, -Y, [(0, 0.08), (0.16, 0.08), (0.26, 0)], 10)
        for i in range(3):
            turn = Matrix.Rotation(math.tau * i / 3, 3, "Y")
            blade = [(-0.04, 0.04, 0.05), (0.06, -0.04, 0.05), (-0.13, 0.08, 0.25), (0.13, -0.08, 0.25), (-0.06, 0.04, 0.37), (0.08, -0.04, 0.37)]
            part.hull("brass", [shaft - Y * 0.05 + turn @ Vector((bx, by + e, bz)) for bx, by, bz in blade for e in (-0.012, 0.012)], 0.004)
        # The guard over the rudder.
        part.rods("grey", [((s * 1.5, y(47.42), 0.4), (s * 1.25, y(48.9), 0.12), 0.035), ((s * 1.5, y(47.45), 0.06), (s * 1.25, y(48.9), 0.08), 0.03), ((0, y(48.9), 0.12), (s * 1.27, y(48.9), 0.12), 0.035)], 8)
        for v in (-1.3, 0, 1.3):
            strap(part, mount + Vector((s * 1.2, v, 0.18)), mount + Vector((s * 1.2, v, 0.8)), X * s, 0.07)
    door_at = mount + Vector((0.75, -1.4, 0.45))
    part.box("trim", door_at, (0.6, 0.04, 0.66), 0.01)
    part.box("grey", door_at - Y * 0.015, (0.52, 0.04, 0.58), 0.01)
    buoy(part, mount + Vector((-0.8, -1.46, 0.45)), -Y, 0.3)
    coil(part, HULL.on(41.0, 1.35))
    coil(part, HULL.on(44.9, -1.15), 0.24)
    mushroom(part, HULL.on(35.0, 0), 0.5)
    mushroom(part, HULL.on(41.3, -0.9), 0.5)
    for d, x in ((34.3, 0.7), (34.3, -0.7), (42.6, 0.2), (45.3, 0.2)):
        hatch(part, d, x, 0.32 if d < 45 else 0.28)
    capstan(part, HULL.on(44.0, -0.95))
    chocks(part)
    part.hull("boot", [(x, y(d), z) for x in (-0.045, 0.045) for d, z in ((47.52, 0.1), (48.75, 0.1), (48.9, -0.85), (47.6, -0.75))], 0.02)
    part.rod("grey", (0, y(47.56), -0.7), (0, y(47.56), 0.36), 0.055, sides=10)
    part.rod("grey", *STAFF, 0.03, 0.018, 8)


# The ensign's staff, which leans aft: its foot and head.
STAFF = Vector((-0.45, HULL.y(47.1), 0.6)), Vector((-0.45, HULL.y(47.75), 3.4))


def build(folder):
    fleet = Fleet(folder)
    fore, aft = new("hull-fore"), new("hull-aft")
    HULL.loft(fore, 0, BREAK, step=0.25)
    HULL.loft(aft, BREAK, HULL.length, step=0.25)
    sides(fore, 0, BREAK)
    sides(aft, BREAK, HULL.length)
    bow(fore)
    barbette(fore, TURRETS[0])
    barbette(aft, TURRETS[1])
    bridge(fore)
    head = mast(fore)
    midships(fore)
    stern(aft)

    lamp, lens = searchlight()
    fore_mesh, = fleet.meshes([fore], 2048)
    # In one go: what is finished stays at the origin, and would shade the
    # first part of the next.
    aft_mesh, drum, pair, *pots, twin, lamp = fleet.meshes([aft, turret(), guns(), *(mg_turret(tall) for tall in MG_TALL), mgs(), lamp], 2048)
    lens, = fleet.meshes([lens], 0)
    hulls = fleet.node("hull-fore", fore_mesh), fleet.node("hull-aft", aft_mesh)
    for i, end in enumerate(("fore", "aft")):
        turn = i * math.pi
        mount = fleet.node(f"turret-{end}", drum, HULL.on(TURRETS[i], 0, BARBETTE), turn, hulls[i])
        fleet.node(f"guns-{end}", pair, TRUNNION, 0, mount)
        mount = fleet.node(f"mg-{end}", pots[i], HULL.on(MGS[i], 0, MG_BASE * i), turn, hulls[i])
        fleet.node(f"mgs-{end}", twin, (0, 0.25, MG_TALL[i] - 0.33), 0, mount)
    lamp = fleet.node("searchlight", lamp, HULL.on(LAMP, 0, LAMP_BASE), 0, hulls[0])
    fleet.node("searchlight-lens", lens, (0, 0, 0), 0, lamp)
    cloth = fleet.cloth(flag(width=1.7))
    foot, top = STAFF
    lean = math.atan2(foot.y - top.y, top.z - foot.z)
    ensign = fleet.node("flag-stern", cloth, foot.lerp(top, 0.56), 0, hulls[1])
    ensign.rotation_euler = (lean, 0, 0)
    fleet.node("flag-fore", cloth, head - Z * 4.0 - Y * 0.06, 0, hulls[0], 0.88)
    fleet.write(SHIPS / "president-masaryk.glb")
    print("portholes:", [(round(d - HULL.length / 2, 2), round(HULL.half(d, PORT_HEIGHT), 3)) for d in PORTS])


if __name__ == "__main__":
    where, _ = arguments(__doc__)
    reset()
    build(where)
