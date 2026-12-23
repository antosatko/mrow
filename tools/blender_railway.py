"""Builds the railway's models in assets/props/ from scratch: a diesel engine,
a coach, a station, what a car knocks over on its platforms (lamps, a length of
fence, a name board) and the sign and post at a level crossing. One mesh each. The
engine and the coach stand on the rails, middle at the origin, front towards
+Y. The station's track runs along X, its town lies towards +Y, and the
origin is on the track's bed; its sizes match the colliders in
`places/layout/rail_station.rs`. What stands on the platforms has its foot at
the origin; the sign, the lamp and the board face -Y, the fence runs along X.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_railway.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_timber import courses, window  # noqa: E402
from blender_yard import PALETTE, clad, cooler, painted  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
GAUGE = 0.7175
GREEN, CREAM = (0.09, 0.2, 0.15), (0.7, 0.63, 0.48)
LIVERY = {
    **PALETTE,
    "body": painted(GREEN, tile=3.0, chips=0.03),
    "stripe": painted(CREAM, tile=3.0, chips=0.03),
    "top": painted((0.2, 0.2, 0.2), tile=2.4, rough=1.7),
    "grime": Surface("rust", (0.2, 0.165, 0.14), 1.1, 0.2, 1.4),
}


def bogie(part, y, base=2.5, wheel=0.46):
    """Two axles in a frame round `y`."""
    for a in (-1, 1):
        at = y + a * base / 2
        part.rod("iron", (-0.95, at, wheel), (0.95, at, wheel), 0.09, sides=10)
        for s in (-1, 1):
            # Tread, flange and a dished face.
            part.lathe("iron", (s * (GAUGE - 0.04), at, wheel), (s, 0, 0), [(0, 0.2), (0, wheel + 0.03), (0.03, wheel + 0.03), (0.035, wheel), (0.14, wheel - 0.004), (0.14, wheel - 0.07), (0.08, wheel - 0.1), (0.08, 0.17), (0.18, 0.15), (0.18, 0)], 28, smooth=30)
            part.box("grime", (s * 1.03, at, wheel), (0.2, 0.34, 0.36), 0.03)
            part.lathe("iron", (s * 1.13, at, wheel), (s, 0, 0), [(0, 0.11), (0.04, 0.1), (0.05, 0)], 12)
            for e in (-1, 1):
                for k in range(5):
                    part.ring("grime", (s * 1.03, at + e * 0.3, wheel + 0.0 + k * 0.055), Z, 0.075, 0.02, 12, 6)
    for s in (-1, 1):
        part.side("grime", [(y - base / 2 - 0.5, 0.74), (y - base / 2 - 0.5, 0.9), (y + base / 2 + 0.5, 0.9), (y + base / 2 + 0.5, 0.74), (y + 0.75, 0.66), (y + 0.45, 0.42), (y - 0.45, 0.42), (y - 0.75, 0.66)], s * 1.03 - 0.07, s * 1.03 + 0.07, 0.015)
        part.rod("zinc", (s * 1.14, y - 0.35, 0.45), (s * 1.17, y - 0.05, 1.05), 0.04, sides=8)
    part.box("grime", (0, y, 0.72), (1.9, 0.6, 0.26), 0.03)


def ends(part, half, floor):
    """Buffers, coupling and hoses at both ends."""
    for t in (-1, 1):
        y = t * half
        part.box("black", (0, y - t * 0.06, floor - 0.12), (2.6, 0.16, 0.42), 0.02)
        for s in (-1, 1):
            part.rod("iron", (s * 0.88, y, 1.05), (s * 0.88, y + t * 0.42, 1.05), 0.09, sides=14)
            part.lathe("iron", (s * 0.88, y + t * 0.42, 1.05), (0, t, 0), [(0, 0.09), (0.01, 0.23), (0.05, 0.22), (0.07, 0)], 20, smooth=50)
            part.cable("black", [(s * 0.4, y, 0.92), (s * 0.41, y + t * 0.14, 0.7), (s * 0.36, y + t * 0.18, 0.5)], 0.024, 6, 4)
        part.box("iron", (0, y + t * 0.16, 0.98), (0.1, 0.34, 0.16), 0.02)


def engine():
    part = Part("train-engine", LIVERY)
    part.vary = 0.05
    half, w, floor = 8.4, 1.42, 1.3
    ends(part, half, floor)
    for y in (-5.0, 5.0):
        bogie(part, y, 2.7, 0.5)
    # Frame, tank and boxes between the bogies.
    part.box("grime", (0, 0, 1.12), (2.7, 2 * half - 0.2, 0.3), 0.02)
    part.box("grime", (0, 0, 0.68), (2.3, 4.6, 0.66), 0.09)
    part.beams("iron", [((-1.17, y, 0.38), (-1.17, y, 1.0), 0.08, 0.03, X) for y in (-1.9, 0, 1.9)] + [((1.17, y, 0.38), (1.17, y, 1.0), 0.08, 0.03, X) for y in (-1.9, 0, 1.9)])
    for s in (-1, 1):
        part.rod("zinc", (s * 1.12, -1.2, 0.86), (s * 1.12, 1.2, 0.86), 0.08, sides=10)
    # The body: engine room between two raked cabs.
    room = half - 2.5
    part.box("body", (0, 0, 2.32), (2 * w, 2 * room, 2.04), 0.03)
    part.hull("top", [(s * x, t * room, z) for s in (-1, 1) for t in (-1, 1) for x, z in ((w, 3.32), (w - 0.12, 3.6), (0.72, 3.86))], 0.03)
    part.beams("stripe", [((s * (w + 0.004), -room, 1.98), (s * (w + 0.004), room, 1.98), 0.34, 0.016, X) for s in (-1, 1)])
    part.beams("body", [((s * (w + 0.01), y, 2.2), (s * (w + 0.01), y, 3.28), 0.05, 0.03, X) for s in (-1, 1) for y in (-room + 0.05, -3.0, -0.02, 3.0, room - 0.05)])
    for s in (-1, 1):
        # Air intakes, doors, handles.
        for y0, y1 in ((-5.6, -3.3), (0.4, 2.7)):
            part.box("iron", (s * (w + 0.004), (y0 + y1) / 2, 2.78), (0.03, y1 - y0 + 0.1, 0.92), 0.005)
            part.beams("grey", [((s * (w + 0.03), y0, 2.38 + i * 0.09), (s * (w + 0.03), y1, 2.38 + i * 0.09), 0.075, 0.02, (s, 0, 0.9)) for i in range(10)])
        for y in (-2.4, -1.5, -0.6, 3.6, 4.5, 5.4):
            part.box("body", (s * (w + 0.012), y, 2.76), (0.03, 0.8, 0.98), 0.012)
            part.rods("zinc", [((s * (w + 0.05), y + 0.3, 2.6), (s * (w + 0.05), y + 0.3, 2.9), 0.014)], 6)
        part.beams("iron", [((s * (w - 0.02), -room, 1.33), (s * (w - 0.02), room, 1.33), 0.08, 0.1)])
    for t in (-1, 1):
        a, b, c = t * (room - 0.02), t * (half - 0.45), t * (half - 0.02)
        part.hull("body", [(s * (w - 0.02), y, z) for s in (-1, 1) for y, z in ((a, 1.3), (c, 1.3), (c, 2.2), (a, 2.2))], 0.05)
        part.hull("body", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((w - 0.02, a, 2.18), (w - 0.06, c - t * 0.02, 2.18), (w - 0.06, a, 3.3), (w - 0.2, b - t * 0.22, 3.3))], 0.04)
        part.hull("top", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((w - 0.02, a, 3.28), (w - 0.16, b - t * 0.12, 3.28), (0.8, a, 3.74), (0.72, b - t * 0.5, 3.62))], 0.03)
        part.beams("stripe", [((s * (w - 0.008), a, 1.98), (s * (w - 0.008), c - t * 0.05, 1.98), 0.34, 0.016, X) for s in (-1, 1)])
        part.box("stripe", (0, c + t * 0.004, 1.98), (2 * w - 0.14, 0.016, 0.34), 0)
        # The windscreen lies on the raked front.
        low, high = Vector((0, c + t * 0.0, 2.32)), Vector((0, b - t * 0.16, 3.2))
        way = (high - low).normalized()
        out = Vector((0, -way.z * -t, way.y * -t)).normalized()
        out = out if out.y * t > 0 else -out
        for s in (-1, 1):
            foot, head = low + Vector((s * 0.62, 0, 0)), high + Vector((s * 0.58, 0, 0))
            part.beams("glass", [(foot.lerp(head, 0.12) + out * 0.02, foot.lerp(head, 0.95) + out * 0.02, 1.05, 0.04, out)])
            part.beams("black", [(foot.lerp(head, k) + out * 0.03 - Vector((0.58, 0, 0)), foot.lerp(head, k) + out * 0.03 + Vector((0.58, 0, 0)), 0.06, 0.04, out) for k in (0.1, 0.97)])
            part.rods("iron", [(foot.lerp(head, 0.1) + out * 0.07, foot.lerp(head, 0.7) + out * 0.06 + Vector((s * 0.25, 0, 0)), 0.012)], 5)
            # Lights, side windows, doors and rails.
            part.lathe("zinc", (s * 1.0, c - t * 0.02, 1.62), (0, t, 0), [(0, 0.17), (0.07, 0.17), (0.07, 0.14), (0.04, 0.13)], 18)
            part.lathe("lamp", (s * 1.0, c, 1.62), (0, t, 0), [(0, 0.13), (0.035, 0.12), (0.045, 0)], 18)
            part.box("glass", (s * (w - 0.02), t * (room + 1.45), 2.76), (0.03, 0.8, 0.62), 0.004)
            part.beams("black", [((s * (w - 0.01), t * (room + 1.45) - 0.43, 2.76 + e * 0.34), (s * (w - 0.01), t * (room + 1.45) + 0.43, 2.76 + e * 0.34), 0.06, 0.05) for e in (-1, 1)])
            part.box("body", (s * (w - 0.002), t * (room + 0.5), 2.28), (0.03, 0.66, 1.86), 0.012)
            part.box("glass", (s * (w + 0.014), t * (room + 0.5), 2.8), (0.02, 0.44, 0.56), 0.004)
            part.rods("zinc", [((s * (w + 0.06), t * (room + 0.5) + e * 0.42, 1.5), (s * (w + 0.06), t * (room + 0.5) + e * 0.42, 2.7), 0.018) for e in (-1, 1)], 6)
            part.beams("iron", [((s * (w - 0.1), t * (room + 0.5) - 0.26, z), (s * (w - 0.1), t * (room + 0.5) + 0.26, z), 0.24, 0.04) for z in (0.55, 0.9)])
        part.lathe("lamp", (0, b - t * 0.18, 3.42), (0, t, 0), [(0, 0.12), (0.06, 0.11), (0.07, 0)], 16)
    # On the roof: exhausts, fans, horns.
    for y in (-4.4, 1.6):
        part.lathe("iron", (0, y, 3.8), Z, [(0, 0.66), (0.14, 0.64), (0.14, 0.56), (0.05, 0.54), (0.05, 0)], 24)
        part.beams("grey", [((0.54 * math.cos(a), y + 0.54 * math.sin(a), 3.9), (-0.54 * math.cos(a), y - 0.54 * math.sin(a), 3.9), 0.03, 0.03) for a in (math.pi * i / 6 for i in range(6))])
    for y in (-0.9, -1.5):
        part.box("grime", (0, y, 3.92), (0.7, 0.3, 0.2), 0.03)
    for s in (-1, 1):
        part.lathe("zinc", (s * 0.16, 6.1, 3.82), Y, [(0, 0.03), (0.25, 0.035), (0.4, 0.09), (0.41, 0.07), (0.3, 0)], 12)
    return part


def coach():
    part = Part("train-coach", LIVERY)
    part.vary = 0.04
    half, w, floor = 9.7, 1.42, 1.22
    ends(part, half, floor)
    for y in (-6.9, 6.9):
        bogie(part, y)
    part.box("grime", (0, 0, 1.08), (2.7, 2 * half - 0.2, 0.26), 0.02)
    for y, l, s in ((-2.6, 2.0, 1), (0.4, 1.4, -1), (2.7, 1.7, 1), (-2.2, 1.2, -1)):
        part.box("grime", (s * 0.75, y, 0.74), (0.95, l, 0.5), 0.04)
    part.rod("iron", (-0.6, 1.7, 0.72), (-0.6, 3.7, 0.72), 0.2, sides=16)
    # Sides: green below, glass between posts, cream above.
    part.box("black", (0, 0, 2.3), (2 * w - 0.12, 2 * half - 0.3, 2.1), 0)
    for s in (-1, 1):
        part.box("body", (s * (w - 0.03), 0, 1.72), (0.08, 2 * half - 0.04, 1.02), 0.01)
        part.box("stripe", (s * (w - 0.03), 0, 3.24), (0.08, 2 * half - 0.04, 0.34), 0.01)
        part.beams("stripe", [((s * (w + 0.012), -half + 0.05, 2.14), (s * (w + 0.012), half - 0.05, 2.14), 0.07, 0.02, X)])
        part.beams("glass", [((s * (w - 0.05), -8.0 + i * 1.6 + 0.8 - 0.72, 2.66), (s * (w - 0.05), -8.0 + i * 1.6 + 0.8 + 0.72, 2.66), 0.84, 0.03, X) for i in range(10)])
        part.beams("body", [((s * (w - 0.03), -8.0 + i * 1.6, 2.2), (s * (w - 0.03), -8.0 + i * 1.6, 3.1), 0.32, 0.08, X) for i in range(11)])
        part.beams("zinc", [((s * (w + 0.008), -8.0 + i * 1.6 + 0.17, z), (s * (w + 0.008), -8.0 + i * 1.6 + 1.43, z), 0.035, 0.02, X) for i in range(10) for z in (2.24, 2.82, 3.06)])
        for t in (-1, 1):
            y = t * (half - 0.82)
            part.box("body", (s * (w - 0.028), y, 2.66), (0.08, 1.62, 0.94), 0.006)
            part.box("stripe", (s * (w + 0.004), y, 2.28), (0.05, 0.86, 2.1), 0.014)
            part.box("glass", (s * (w + 0.022), y, 2.72), (0.03, 0.52, 0.76), 0.004)
            part.rods("zinc", [((s * (w + 0.06), y + e * 0.52, 1.5), (s * (w + 0.06), y + e * 0.52, 2.6), 0.018) for e in (-1, 1)], 6)
            part.beams("iron", [((s * (w - 0.06), y - 0.4, z), (s * (w - 0.06), y + 0.4, z), 0.26, 0.04) for z in (0.6, 0.92)])
    arc = [(math.cos(math.pi * i / 12), math.sin(math.pi * i / 12)) for i in range(13)]
    part.hull("top", [((w + 0.03) * c, y, 3.38 + 0.46 * h) for c, h in arc for y in (-half + 0.02, half - 0.02)], 0.02)
    part.beams("top", [(((w + 0.035) * a[0], y, 3.385 + 0.465 * a[1]), ((w + 0.035) * b[0], y, 3.385 + 0.465 * b[1]), 0.05, 0.03, (0.4 * (a[0] + b[0]), 0, a[1] + b[1] + 0.05)) for y in range(-9, 10, 2) for a, b in zip(arc, arc[1:])])
    for y in (-7.0, -3.5, 0, 3.5, 7.0):
        part.lathe("grey", (0, y, 3.8), Z, [(0, 0.24), (0.08, 0.24), (0.1, 0.3), (0.16, 0.28), (0.2, 0)], 16)
    for t in (-1, 1):
        part.box("body", (0, t * (half - 0.05), 2.3), (2 * w - 0.02, 0.1, 2.2), 0.02)
        # The gangway.
        part.box("black", (0, t * (half + 0.12), 2.2), (1.1, 0.34, 2.1), 0.05)
        part.beams("iron", [((-0.57, t * (half + 0.02 + i * 0.09), 2.2), (0.57, t * (half + 0.02 + i * 0.09), 2.2), 2.14, 0.03, Y) for i in range(3)])
        for s in (-1, 1):
            part.lathe("red", (s * 1.14, t * half, 1.6), (0, t, 0), [(0, 0.09), (0.04, 0.085), (0.05, 0)], 14)
    return part


BRICK = {
    **PALETTE,
    "brick": Surface("stones", (0.46, 0.27, 0.2), 1.5, contrast=1.1),
    "stone": Surface("stones", (0.55, 0.53, 0.48), 1.8, contrast=1.1),
    "slab": Surface("concrete", (0.5, 0.49, 0.46), 2.6, contrast=1.3),
    "pave": Surface("concrete", (0.4, 0.4, 0.39), 1.9, contrast=1.5),
    "trim": Surface("timber", (0.62, 0.58, 0.48), 1.2, contrast=1.0),
    "frame": painted(GREEN),
}
# Half the platforms' length, their edge from the track's middle, their top.
LONG, EDGE, TOP = 70.0, 3.85, 1.15


def name_board(part, x, y, z, out):
    part.box("frame", (x, y, z), (2.7, 0.07, 0.62), 0.01)
    part.box("white", (x, y + out * 0.04, z), (2.56, 0.02, 0.48), 0)
    rnd = part.random
    at = -1.0
    while at < 0.95:
        wide = rnd.uniform(0.1, 0.17)
        tall = 0.26 if at == -1.0 else rnd.choice((0.16, 0.16, 0.24))
        part.beams("black", [((x + at, y + out * 0.055, z - 0.12), (x + at, y + out * 0.055, z - 0.12 + tall), 0.035, 0.01, Y), ((x + at, y + out * 0.055, z - 0.1), (x + at + wide, y + out * 0.055, z - 0.1), 0.01, 0.035)])
        at += wide + 0.07


def lamp_post(part, x, y, base, reach):
    part.lathe("frame", (x, y, base), Z, [(0, 0.13), (0.5, 0.11), (0.55, 0.07), (3.6, 0.05), (3.62, 0)], 12)
    for e in reach:
        part.cable("frame", [(x, y, base + 3.4), (x, y + e * 0.2, base + 3.75), (x, y + e * 0.65, base + 3.7)], 0.025, 6, 4)
        part.lathe("frame", (x, y + e * 0.68, base + 3.42), Z, [(0, 0.24), (0.1, 0.14), (0.24, 0.05), (0.3, 0)], 14)
        part.ball("lamp", (x, y + e * 0.68, base + 3.38), 0.1, 5, 10)


def bench(part, x, y, base, back):
    part.beams("wood", [((x - 0.95, y - back * i * 0.12, base + 0.45), (x + 0.95, y - back * i * 0.12, base + 0.45), 0.1, 0.035) for i in range(4)] + [((x - 0.95, y + back * 0.1, base + 0.62 + i * 0.13), (x + 0.95, y + back * 0.1, base + 0.62 + i * 0.13), 0.035, 0.1) for i in range(3)])
    part.beams("iron", [((x + s * 0.75, y + back * 0.08, base), (x + s * 0.75, y + back * 0.12, base + 0.95), 0.06, 0.05) for s in (-1, 1)] + [((x + s * 0.75, y - back * 0.36, base), (x + s * 0.75, y - back * 0.36, base + 0.44), 0.06, 0.05) for s in (-1, 1)])


def station():
    part = Part("rail-station", BRICK)
    part.vary = 0.1
    # Platforms: a wall, an edge of slabs with a white line, paving.
    for t, deep in ((1, 5.0), (-1, 4.0)):
        near, far = t * EDGE, t * (EDGE + deep)
        n = 56
        each = 2 * LONG / n
        part.beams("stone", [((-LONG + i * 5 + 0.02, t * (EDGE + 0.22), TOP / 2 - 0.3), (-LONG + (i + 1) * 5 - 0.02, t * (EDGE + 0.22), TOP / 2 - 0.3), 0.3, TOP + 0.5) for i in range(28)])
        part.beams("slab", [((-LONG + (i + 0.5) * each, near - t * 0.12, TOP - 0.06), (-LONG + (i + 0.5) * each, near + t * 0.85, TOP - 0.06), each - 0.02, 0.12) for i in range(n)])
        part.beams("white", [((-LONG, near + t * 0.6, TOP + 0.003), (LONG, near + t * 0.6, TOP + 0.003), 0.11, 0.01)])
        rows = math.ceil((deep - 0.85) / 1.05)
        wide = (deep - 0.85) / rows
        part.beams("pave", [((-LONG + (i + 0.5) * each * 2, near + t * (0.85 + k * wide + 0.01), TOP - 0.07), (-LONG + (i + 0.5) * each * 2, near + t * (0.85 + (k + 1) * wide - 0.01), TOP - 0.07), each * 2 - 0.02, 0.13) for i in range(n // 2) for k in range(rows)])
        part.beams("stone", [((-LONG, far - t * 0.12, TOP / 2 - 0.3), (LONG, far - t * 0.12, TOP / 2 - 0.3), 0.24, TOP + 0.5)])
        for s in (-1, 1):
            # A ramp down at each end.
            y0, y1 = sorted((near, far))
            part.hull("slab", [(s * x, y, z) for y in (y0, y1) for x, z in ((LONG, TOP), (LONG, -0.4), (LONG + 8.0, -0.4), (LONG + 8.0, 0.0))], 0)
        for x in (-32, -24, 24, 32) if t > 0 else (-40, -18, 18, 40):
            bench(part, x, far - t * 0.75, TOP, t)
    # The building: brick over a stone foot, under a shingled roof.
    x0, x1, y0, y1, foot, eave, ridge = -11.0, 11.0, EDGE + 5.0, EDGE + 12.0, TOP, 5.0, 7.9
    mid, reach = (y0 + y1) / 2, (y1 - y0) / 2
    part.box("stone", (0, mid, foot / 2 - 0.2), (x1 - x0 + 0.2, y1 - y0 + 0.2, foot + 0.6), 0.03)
    part.box("brick", (0, mid, (foot + eave) / 2), (x1 - x0, y1 - y0, eave - foot), 0.01)
    for s in (-1, 1):
        part.hull("brick", [(s * x, y, z) for x in (x1 - 0.3, x1) for y, z in ((y0, eave - 0.02), (y1, eave - 0.02), (mid, ridge - 0.1))], 0)
        window(part, (s * (x1 + 0.01), mid, eave + 1.0), (s, 0, 0), 0.9, 1.0)
        part.beams("stone", [((s * (x1 - 0.2), y, foot), (s * (x1 - 0.2), y, eave), 0.5, 0.5) for y in (y0 + 0.2, y1 - 0.2)])
        for y in (mid - 1.8, mid + 1.8):
            window(part, (s * (x1 + 0.02), y, 2.9), (s, 0, 0), 1.1, 1.7, (2, 3))
    part.beams("stone", [((x0 - 0.03, y, eave - 0.12), (x1 + 0.03, y, eave - 0.12), 0.12, 0.24) for y in (y0 - 0.02, y1 + 0.02)])
    for out, y in ((-1, y0), (1, y1)):
        for x in (-9.2, -6.6, -3.4, 3.4, 6.6, 9.2):
            window(part, (x, y + out * 0.02, 2.9), (0, out, 0), 1.2, 1.8, (2, 3))
            part.box("stone", (x, y + out * 0.05, 4.05), (1.7, 0.14, 0.26), 0.02)
        for s in (-1, 1):
            part.box("frame", (s * 0.62, y + out * 0.03, foot + 1.15), (1.2, 0.1, 2.3), 0.02)
            part.box("glass", (s * 0.62, y + out * 0.07, foot + 1.55), (0.8, 0.05, 1.1), 0.005)
        part.beams("trim", [((s * 1.35, y + out * 0.05, foot), (s * 1.35, y + out * 0.05, foot + 2.45), 0.18, 0.16) for s in (-1, 1)] + [((-1.5, y + out * 0.05, foot + 2.5), (1.5, y + out * 0.05, foot + 2.5), 0.16, 0.22)])
    # Steps down to the yard, and a clock over them.
    for i in range(6):
        part.box("slab", (0, y1 + 0.35 + i * 0.36, foot - 0.12 - i * 0.19 - 0.4), (4.0, 0.72, 0.8), 0.02)
    part.hull("brick", [(x, y1 + e, z) for e in (-0.3, 0.12) for x, z in ((-2.0, eave - 0.3), (2.0, eave - 0.3), (2.0, eave + 0.6), (-2.0, eave + 0.6), (0, eave + 2.1))], 0.02)
    part.lathe("trim", (0, y1 + 0.1, eave + 0.6), Y, [(0, 0.66), (0.08, 0.66), (0.08, 0.58), (0.05, 0.58)], 28)
    part.lathe("white", (0, y1 + 0.12, eave + 0.6), Y, [(0, 0.58), (0.03, 0.58), (0.031, 0)], 28)
    part.beams("black", [((0.46 * math.sin(a), y1 + 0.16, eave + 0.6 + 0.46 * math.cos(a)), (0.54 * math.sin(a), y1 + 0.16, eave + 0.6 + 0.54 * math.cos(a)), 0.03, 0.02, Y) for a in (math.tau * i / 12 for i in range(12))] + [((0, y1 + 0.165, eave + 0.6), (0.2, y1 + 0.165, eave + 0.82), 0.04, 0.02, Y), ((0, y1 + 0.17, eave + 0.6), (-0.14, y1 + 0.17, eave + 1.02), 0.03, 0.02, Y)])
    slope = (ridge - eave) / reach
    for t in (-1, 1):
        low, high = (mid + t * (reach + 0.55), eave - 0.55 * slope + 0.1), (mid, ridge + 0.1)
        part.beams("wood", [((x, low[0], low[1] - 0.06), (x, high[0], high[1] - 0.06), 0.12, 0.14, (0, t * slope, 1)) for x in [-11.5 + i * 23 / 16 for i in range(17)]])
        part.beams("planks", [((-11.6, low[0], low[1]), (-11.6, high[0], high[1]), 0.02, 0.02)])
        part.hull("planks", [(x, y, z + e) for x in (-11.6, 11.6) for y, z in (low, high) for e in (0, 0.05)], 0)
        courses(part, "tiles", (low[0] + t * 0.05, low[1] + 0.05), (high[0], high[1] + 0.05), -11.65, 11.65, 0.34, 0.32)
        part.rods("zinc", [((-11.6, low[0] + t * 0.1, low[1] - 0.02), (11.6, low[0] + t * 0.1, low[1] - 0.02), 0.075)] + [((s * 10.7, mid + t * (reach + 0.08), foot), (s * 10.7, mid + t * (reach + 0.08), low[1] + 0.2), 0.05) for s in (-1, 1)], 8)
    part.beams("tiles", [((-11.65, mid, ridge + 0.2), (11.65, mid, ridge + 0.2), 0.34, 0.06)])
    for x in (-6.5, 7.0):
        part.box("brick", (x, mid + 0.8, ridge + 0.1), (0.8, 0.8, 2.6), 0.02)
        part.box("stone", (x, mid + 0.8, ridge + 1.45), (1.0, 1.0, 0.16), 0.03)
        part.lathe("tiles", (x, mid + 0.8, ridge + 1.5), Z, [(0, 0.17), (0.4, 0.14), (0.4, 0.1), (0.1, 0.1)], 12)
    # The canopy over the platform, on iron posts with brackets.
    front = EDGE + 0.95
    part.beams("frame", [((x, front + 0.6, TOP), (x, front + 0.6, 4.35), 0.13, 0.13) for x in range(-20, 21, 5)])
    part.beams("frame", [((x, front + 0.6, 3.55), (x + s * 0.9, front + 0.6, 4.32), 0.07, 0.07) for x in range(-20, 21, 5) for s in (-1, 1) if abs(x + s) < 21] + [((x, front + 0.6, 3.6), (x, front + 1.4, 4.4), 0.07, 0.07) for x in range(-20, 21, 5)])
    part.beams("frame", [((-20.6, front + 0.6, 4.4), (20.6, front + 0.6, 4.4), 0.16, 0.2), ((-20.6, y0 - 0.1, 4.75), (20.6, y0 - 0.1, 4.75), 0.14, 0.2)])
    part.beams("frame", [((x, front, 4.44), (x, y0, 4.78), 0.09, 0.14) for x in range(-20, 21, 5)])
    part.beams("roof", [((-20.6 + (i + 0.5) * 41.2 / 42, front - 0.2, 4.5), (-20.6 + (i + 0.5) * 41.2 / 42, y0 + 0.02, 4.86), 41.2 / 42 - 0.01, 0.05) for i in range(42)] + [((-20.6 + i * 41.2 / 42, front - 0.2, 4.54), (-20.6 + i * 41.2 / 42, y0 + 0.02, 4.9), 0.05, 0.06) for i in range(43)])
    # A toothed valance along its edge.
    part.beams("trim", [((-20.6 + (i + 0.5) * 0.2, front - 0.2, 4.55), (-20.6 + (i + 0.5) * 0.2, front - 0.2, 4.1 + 0.07 * (i % 2)), 0.185, 0.03, Y) for i in range(206)])
    for x in (-16, 16):
        for s in (-1, 1):
            name_board(part, x, front + 0.9 + s * 0.045, 3.7, s)
    cooler(part, 9.0, y1 + 0.9, 0.0, 0.8)
    return part


def station_lamp():
    part = Part("station-lamp", BRICK)
    lamp_post(part, 0.0, 0.0, 0.0, (-1,))
    return part


def station_fence():
    """4 m of it, a post every 2 m."""
    part = Part("station-fence", BRICK)
    part.beams("frame", [((x, 0, 0), (x, 0, 1.1), 0.07, 0.07) for x in (-1, 1)])
    part.beams("frame", [((-2, 0, z), (2, 0, z), 0.04, 0.05) for z in (0.35, 0.7, 1.05)])
    return part


def station_board():
    part = Part("station-board", BRICK)
    name_board(part, 0.0, 0.0, 2.0, -1)
    part.beams("frame", [((x, 0, 0), (x, 0, 2.3), 0.08, 0.08) for x in (-1.2, 1.2)])
    return part


def crossing_post():
    """A square white post with red bands and a reflector on both faces."""
    part = Part("crossing-post", PALETTE)
    part.box("white", (0, 0, 0.35), (0.13, 0.13, 1.5), 0.012)
    for z in (0.3, 0.62, 0.94):
        part.box("red", (0, 0, z), (0.134, 0.134, 0.16), 0.012)
    part.hull("red", [(x, y, 1.1) for x in (-0.067, 0.067) for y in (-0.067, 0.067)] + [(0, 0, 1.15)], 0)
    for s in (-1, 1):
        part.box("lamp", (0, s * 0.068, 0.78), (0.07, 0.012, 0.1), 0.003)
    return part


def crossing_sign():
    """Crossed white boards with red ends over a pair of lamps."""
    part = Part("crossing-sign", PALETTE)
    part.lathe("concrete", (0, 0, -0.4), Z, [(0, 0.26), (0.5, 0.24), (0.52, 0)], 14)
    part.rod("zinc", (0, 0, -0.2), (0, 0, 3.5), 0.055, sides=14)
    for z in (0.5, 1.1):
        part.lathe("red", (0, 0, z), Z, [(0, 0.058), (0.3, 0.058)], 14)
    middle = Vector((0, -0.075, 3.05))
    for k, s in enumerate((-1, 1)):
        way = Vector((math.cos(0.6), 0, s * math.sin(0.6)))
        at = middle - Vector((0, k * 0.022, 0))
        part.beams("white", [(at - way * 0.72, at + way * 0.72, 0.2, 0.02, Y)])
        part.beams("red", [(at + way * (e * 0.54) - Vector((0, 0.004, 0)), at + way * (e * 0.72) - Vector((0, 0.004, 0)), 0.202, 0.022, Y) for e in (-1, 1)])
        part.beams("zinc", [(at - way * 0.6 + Vector((0, 0.03, 0)), at + way * 0.6 + Vector((0, 0.03, 0)), 0.05, 0.03, Y)])
    part.box("black", (0, -0.09, 2.15), (0.9, 0.04, 0.5), 0.02)
    part.beams("zinc", [((-0.45, -0.04, 2.15), (0.45, -0.04, 2.15), 0.06, 0.06)])
    for s in (-1, 1):
        part.lathe("black", (s * 0.22, -0.1, 2.15), (0, -1, 0), [(0, 0.15), (0.2, 0.15), (0.2, 0.135), (0.04, 0.13)], 18)
        part.lathe("red", (s * 0.22, -0.11, 2.15), (0, -1, 0), [(0, 0.125), (0.05, 0.11), (0.07, 0)], 18, smooth=60)
    part.box("grey", (0.0, 0.12, 1.3), (0.34, 0.2, 0.5), 0.01)
    return part


BUILDS = {
    "train-engine": engine,
    "train-coach": coach,
    "rail-station": station,
    "station-lamp": station_lamp,
    "station-fence": station_fence,
    "station-board": station_board,
    "crossing-sign": crossing_sign,
    "crossing-post": crossing_post,
}


def main():
    folder, only = arguments(__doc__)
    for name, build in BUILDS.items():
        if only is None or name in only:
            reset()
            export(OUT / f"{name}.glb", [finish_tiled(build(), folder, occlusion=1.0)])


if __name__ == "__main__":
    main()
