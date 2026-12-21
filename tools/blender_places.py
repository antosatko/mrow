"""Builds the places beside roads in assets/props/ from scratch: warehouses
and their containers, the gas station, the forecast station, and a rest
site's shelter and sign. One mesh each. The warehouse, the gas station and
the forecast station hold all that stands there, in the site's own frame (the
road along X, the site towards +Y); the others stand on the origin. Numbered
variants differ in colour. Sizes and places match the colliders in
`places/layout.rs`.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_places.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

import bmesh
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_tiled, reset  # noqa: E402
from blender_timber import courses, window  # noqa: E402
from blender_yard import BLUE, PALETTE, RED, bollard, clad, cooler, digits, floodlight, painted, pane  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def warehouse(wall, band):
    part = Part("warehouse", {**PALETTE, "wall": painted(wall), "band": painted(band)})
    part.vary = 0.07
    # The hall.
    cx, cy, w, d, eave, ridge = -5.0, 36.0, 21.0, 10.0, 8.0, 10.2
    front = cy - d
    part.box("concrete", (cx, cy, 0.3), (2 * w + 0.16, 2 * d + 0.16, 1.0), 0.02)
    part.hull("grey", [(cx + s * (w - 0.06), cy + t * (d - 0.06), z) for s in (-1, 1) for t in (-1, 1) for z in (0.7, eave - 0.05)] + [(cx + s * (w - 0.06), cy, ridge - 0.08) for s in (-1, 1)], 0)
    for t in (-1, 1):
        clad(part, "wall", (cx - w, cy + t * d), (cx + w, cy + t * d), 0.8, 6.7, (0, t, 0))
        clad(part, "band", (cx - w, cy + t * d), (cx + w, cy + t * d), 6.7, eave - 0.1, (0, t, 0))
    for s in (-1, 1):
        clad(part, "wall", (cx + s * w, cy - d), (cx + s * w, cy + d), 0.8, 6.7, (s, 0, 0))
        clad(part, "band", (cx + s * w, cy - d), (cx + s * w, cy + d), 6.7, 7.95, (s, 0, 0))
        sheets = []
        for i in range(20):
            y = -d + i + 0.5
            sheets.append(((cx + s * w, cy + y, 7.95), (cx + s * w, cy + y, eave + (ridge - eave) * (1 - (abs(y) + 0.5) / d) + 0.05), 0.98, 0.04, X))
        part.beams("wall", sheets)
        part.beams("band", [((cx + s * (w + 0.03), cy + t * (d + 0.03), 0.8), (cx + s * (w + 0.03), cy + t * (d + 0.03), eave - 0.05), 0.24, 0.24) for t in (-1, 1)])
        # A louvre in each gable.
        part.beams("zinc", [((cx + s * (w + 0.06), cy - 0.9, 8.2 + i * 0.12), (cx + s * (w + 0.06), cy + 0.9, 8.2 + i * 0.12), 0.11, 0.02, (s, 0, 0.8)) for i in range(9)])
    # Its roof: ribbed sheets, every fourth with a skylight.
    slope = (ridge - eave) / d
    for t in (-1, 1):
        low, high = Vector((0, cy + t * (d + 0.4), eave - 0.4 * slope + 0.06)), Vector((0, cy, ridge + 0.06))
        up = Vector((0, t * slope, 1)).normalized()
        n = 43
        each = (2 * w + 0.8) / n
        sheets, ribs, lights = [], [], []
        for i in range(n):
            x = Vector((cx - w - 0.4 + (i + 0.5) * each, 0, 0))
            for a, b in ((0, 0.34), (0.34, 0.67), (0.67, 1)):
                bright = i % 7 == 3 and a == 0.34
                (lights if bright else sheets).append((low.lerp(high, a) + x, low.lerp(high, b) + x, each, 0.05, up))
            ribs.append((low + x - Vector((each / 2, 0, 0)) + up * 0.05, high + x - Vector((each / 2, 0, 0)) + up * 0.05, 0.07, 0.07, up))
        part.beams("roof", sheets + ribs)
        part.beams("lamp", lights)
        part.beams("zinc", [((cx - w - 0.4, low.y + t * 0.09, low.z - 0.04), (cx + w + 0.4, low.y + t * 0.09, low.z - 0.04), 0.18, 0.16)])
        for x in (-w + 0.5, -7, 7, w - 0.5) if t > 0 else (-w + 0.3, w - 0.3):
            part.rods("zinc", [((cx + x, cy + t * (d + 0.13), 0.3), (cx + x, cy + t * (d + 0.13), low.z - 0.1), 0.07)], 8)
    part.beams("roof", [((cx - w - 0.42, cy, ridge + 0.14), (cx + w + 0.42, cy, ridge + 0.14), 0.7, 0.06)])
    for x in (-15, -5, 5, 15):
        part.lathe("zinc", (cx + x, cy, ridge + 0.1), Z, [(0, 0.3), (0.35, 0.3), (0.4, 0.42), (0.6, 0.48), (0.8, 0.42), (0.92, 0.2), (0.95, 0)], 16, smooth=60)
        part.beams("grey", [((cx + x + 0.46 * math.cos(a), cy + 0.46 * math.sin(a), ridge + 0.52), (cx + x + 0.44 * math.cos(a + 0.2), cy + 0.44 * math.sin(a + 0.2), ridge + 0.88), 0.05, 0.02, (math.cos(a), math.sin(a), 0)) for a in (math.tau * i / 14 for i in range(14))])
    # The docks.
    for i in range(5):
        x = cx + (i - 2) * 7.6
        y = front - 0.08
        part.beams("band", [((x + s * 2.0, y, 0), (x + s * 2.0, y, 4.6), 0.4, 0.14, Y) for s in (-1, 1)] + [((x - 2.2, y, 4.4), (x + 2.2, y, 4.4), 0.14, 0.42)])
        part.beams("white", [((x - 1.8, y + 0.02, 0.24 + k * 0.6), (x + 1.8, y + 0.02, 0.24 + k * 0.6), 0.07, 0.575) for k in range(7)])
        part.beams("grey", [((x - 1.7, y - 0.03, 0.12 + k * 0.6 + e), (x + 1.7, y - 0.03, 0.12 + k * 0.6 + e), 0.03, 0.03) for k in range(7) for e in (0.03, 0.2)])
        part.beams("glass", [((x + s * 0.6 - 0.3, y - 0.03, 1.72), (x + s * 0.6 + 0.3, y - 0.03, 1.72), 0.03, 0.26) for s in (-2, 0, 2)])
        part.box("black", (x, y - 0.06, 0.08), (3.5, 0.1, 0.1), 0.01)
        for s in (-1, 1):
            part.box("black", (x + s * 2.0, y - 0.16, 0.75), (0.24, 0.18, 0.7), 0.03)
            bollard(part, x + s * 2.5, front - 0.9)
        part.box("white", (x, y - 0.1, 5.75), (0.95, 0.05, 0.95), 0.01)
        digits(part, "black", str(i + 1), (x, y - 0.13, 5.75), X, 0.62)
        floodlight(part, x + 3.8 if i < 4 else x + 2.9, front - 0.05, 4.2, -1)
    part.beams("roof", [((cx - 18.5 + (i + 0.5) * 37 / 24, front, 5.12), (cx - 18.5 + (i + 0.5) * 37 / 24, front - 2.8, 5.02), 37 / 24 - 0.01, 0.08) for i in range(24)])
    part.beams("band", [((cx - 18.55, front - 2.8, 5.0), (cx + 18.55, front - 2.8, 5.0), 0.08, 0.32)])
    part.rods("iron", [((cx + x, front, 6.5), (cx + x, front - 2.6, 5.06), 0.03) for x in range(-18, 19, 6)], 8)
    # A side door at the hall's left end, and one behind.
    for at, out in (((cx - w - 0.06, cy - 6, 1.1), (-1, 0, 0)), ((cx + 9, cy + d + 0.06, 1.1), (0, 1, 0))):
        at, out = Vector(at), Vector(out)
        side = out.cross(Vector(Z))
        part.beams("band", [(at - Vector((0, 0, 1.1)), at + Vector((0, 0, 1.05)), 1.0, 0.1, out)])
        part.beams("grey", [(at + side * (s * 0.55) - Vector((0, 0, 1.1)), at + side * (s * 0.55) + Vector((0, 0, 1.12)), 0.1, 0.16, out) for s in (-1, 1)])
        part.rods("iron", [(at + side * 0.35 + out * 0.1, at + side * 0.2 + out * 0.1, 0.02)], 6)

    # The office.
    ox, oy, hx, hy, top = 21.5, 32.0, 5.5, 6.0, 5.6
    part.box("concrete", (ox, oy, 0.1), (2 * hx + 0.1, 2 * hy + 0.1, 0.6), 0.02)
    part.box("grey", (ox, oy, top / 2 + 0.2), (2 * hx - 0.1, 2 * hy - 0.1, top - 0.4), 0)
    f = oy - hy
    levels = [(0.4, 2.8), (2.8, top)]
    for z0, z1 in levels:
        for n, a, b, out in ((8, (ox - hx, f), (ox + hx, f), (0, -1, 0)), (8, (ox - hx, oy + hy), (ox + hx, oy + hy), (0, 1, 0)), (9, (ox + hx, oy - hy), (ox + hx, oy + hy), (1, 0, 0))):
            a, b = Vector((*a, 0)), Vector((*b, 0))
            part.beams("plaster", [(a.lerp(b, (i + 0.5) / n) + Vector((0, 0, z0 + 0.008)), a.lerp(b, (i + 0.5) / n) + Vector((0, 0, z1 - 0.008)), (b - a).length / n - 0.014, 0.08, out) for i in range(n)])
    pane(part, (ox + 1.3, f - 0.05, 1.65), (0, -1, 0), 7.0, 1.3, 6)
    pane(part, (ox, f - 0.05, 4.15), (0, -1, 0), 9.6, 1.3, 8)
    for z in (1.65, 4.15):
        pane(part, (ox + hx + 0.05, oy, z), (1, 0, 0), 9.0, 1.3, 8)
        pane(part, (ox, oy + hy + 0.05, z), (0, 1, 0), 6.0, 1.3, 5)
    part.beams("glass", [((ox - 4.0, f - 0.06, 0.1), (ox - 4.0, f - 0.06, 2.3), 1.05, 0.05, Y)])
    part.beams("band", [((ox - 4.0 + s * 0.58, f - 0.08, 0), (ox - 4.0 + s * 0.58, f - 0.08, 2.4), 0.12, 0.12, Y) for s in (-1, 1)] + [((ox - 4.64, f - 0.08, 2.4), (ox - 3.36, f - 0.08, 2.4), 0.12, 0.12)])
    part.rods("zinc", [((ox - 3.62, f - 0.13, 0.9), (ox - 3.62, f - 0.13, 1.5), 0.018)], 6)
    part.box("band", (ox - 4.0, f - 0.6, 2.68), (2.0, 1.3, 0.14), 0.02)
    part.box("concrete", (ox - 4.0, f - 0.5, 0.02), (1.8, 1.0, 0.14), 0.01)
    part.box("roof", (ox, oy, top + 0.05), (2 * hx + 0.1, 2 * hy + 0.1, 0.1), 0)
    part.beams("band", [((ox - hx - 0.12, oy + s * (hy + 0.08), top + 0.14), (ox + hx + 0.12, oy + s * (hy + 0.08), top + 0.14), 0.12, 0.44) for s in (-1, 1)] + [((ox + s * (hx + 0.08), oy - hy, top + 0.14), (ox + s * (hx + 0.08), oy + hy, top + 0.14), 0.12, 0.44) for s in (-1, 1)])
    cooler(part, ox + 2, oy + 1.5, top + 0.1)
    cooler(part, ox - 1.5, oy + 2.5, top + 0.1, 0.8)
    part.rods("zinc", [((ox - 3.5, oy - 1, top), (ox - 3.5, oy - 1, top + 1.0), 0.1)], 10)

    # Lamps by the road.
    for x in (-24, 24):
        part.lathe("concrete", (x, 8, -0.1), Z, [(0, 0.3), (0.4, 0.28), (0.42, 0)], 14)
        part.rod("zinc", (x, 8, 0), (x, 8, 7.9), 0.125, 0.075)
        part.bolts("iron", (x, 8, 0.32), Z, 0.2, 4, 0.025)
        part.cable("zinc", [(x, 8, 7.7), (x, 8.1, 7.98), (x, 8.7, 8.12), (x, 9.1, 8.12)], 0.05, 10, 4)
        part.hull("grey", [(x + a * 0.2, y, 8.1 + h) for a in (-1, 1) for y, h in ((8.95, 0), (8.95, 0.12), (9.8, 0), (9.8, 0.05))], 0.015)
        part.box("lamp", (x, 9.4, 8.09), (0.3, 0.6, 0.03), 0)
    # The sign: a crate and an arrow towards the yard.
    x, y = 44, 8.5
    for s in (-1, 1):
        part.rod("zinc", (x + s * 1.8, y, -0.1), (x + s * 1.8, y, 3.9), 0.09)
        part.lathe("concrete", (x + s * 1.8, y, -0.1), Z, [(0, 0.25), (0.25, 0.24), (0.27, 0)], 14)
    part.box("band", (x, y, 3.2), (5.0, 0.16, 1.6), 0.03)
    part.beams("zinc", [((x - 2.54, y, 3.2 + s * 0.82), (x + 2.54, y, 3.2 + s * 0.82), 0.22, 0.07) for s in (-1, 1)])
    for s in (-1, 1):
        q = y + s * 0.09
        face = (0, s, 0)
        part.beams("white", [((x - 1.9, q, 2.72 + i * 0.95), (x - 0.7, q, 2.72 + i * 0.95), 0.03, 0.1) for i in (0, 1)] + [((x - 1.9 + i * 1.2, q, 2.68), (x - 1.9 + i * 1.2, q, 3.72), 0.1, 0.03, face) for i in (0, 1)] + [((x - 1.9, q, 2.72), (x - 0.7, q, 3.67), 0.1, 0.025, face)])
        part.beams("white", [((x + 1.9, q, 3.2), (x + 0.2, q, 3.2), 0.24, 0.03, face), ((x + 0.12, q, 3.2), (x + 0.65, q, 3.65), 0.2, 0.028, face), ((x + 0.12, q, 3.2), (x + 0.65, q, 2.75), 0.2, 0.026, face)])
    return part


def container(tint):
    part = Part("container", {**PALETTE, "wall": painted(tint, tile=1.8, chips=0.3)})
    part.vary = 0.05
    l, w, h = 3.05, 1.22, 2.6
    part.box("wall", (0, 0, h / 2), (2 * l - 0.16, 2 * w - 0.14, h - 0.12), 0)
    part.beams("wall", [((s * (l - 0.08), t * (w - 0.08), 0.02), (s * (l - 0.08), t * (w - 0.08), h - 0.02), 0.15, 0.15) for s in (-1, 1) for t in (-1, 1)]
               + [((-l, t * (w - 0.07), z), (l, t * (w - 0.07), z), 0.13, 0.15) for t in (-1, 1) for z in (0.1, h - 0.08)]
               + [((s * (l - 0.07), -w, z), (s * (l - 0.07), w, z), 0.13, 0.15) for s in (-1, 1) for z in (0.1, h - 0.08)])
    n = 21
    each = (2 * l - 0.3) / n
    part.beams("wall", [((-l + 0.15 + (i + 0.5) * each, t * (w - 0.045), 0.17), (-l + 0.15 + (i + 0.5) * each, t * (w - 0.045), h - 0.15), each * 0.5, 0.06, Y) for i in range(n) for t in (-1, 1)])
    part.beams("wall", [((-l + 0.15 + (i + 0.5) * each, -w + 0.14, h - 0.05), (-l + 0.15 + (i + 0.5) * each, w - 0.14, h - 0.05), each * 0.5, 0.04) for i in range(n)])
    part.beams("wall", [((-l + 0.05, -w + 0.15 + (i + 0.5) * 0.268, 0.17), (-l + 0.05, -w + 0.15 + (i + 0.5) * 0.268, h - 0.15), 0.13, 0.06, X) for i in range(8)])
    # Corner castings.
    for s in (-1, 1):
        for t in (-1, 1):
            for z in (0.06, h - 0.06):
                part.box("iron", (s * (l - 0.085), t * (w - 0.08), z), (0.18, 0.165, 0.12), 0.01)
    # Doors on the +X end.
    for t in (-1, 1):
        part.box("wall", (l - 0.04, t * 0.54, h / 2), (0.05, 1.04, h - 0.34), 0.01)
        for y in (0.25, 0.8):
            part.rods("zinc", [((l + 0.02, t * y, 0.14), (l + 0.02, t * y, h - 0.14), 0.02)], 8)
            part.beams("zinc", [((l + 0.02, t * y - 0.05, z), (l + 0.02, t * y + 0.05, z), 0.05, 0.07) for z in (0.25, 0.9, 1.7, h - 0.25)])
        part.beams("zinc", [((l + 0.04, t * 0.8, 1.05), (l + 0.04, t * 0.42, 1.02), 0.02, 0.05)])
        part.beams("iron", [((l - 0.0, t * 1.09, z - 0.07), (l - 0.0, t * 1.09, z + 0.07), 0.06, 0.05, X) for z in (0.4, 1.0, 1.6, 2.2)])
    digits(part, "white", "447120", (l - 0.012, 0.54, 2.12), Y, 0.13)
    digits(part, "white", "447120", (-1.9, -w - 0.01, 2.2), X, 0.2)
    digits(part, "white", "447120", (1.9, w + 0.01, 2.2), (-1, 0, 0), 0.2)
    part.beams("white", [((l - 0.013, -0.85 + 0.1, 1.95 - i * 0.07), (l - 0.013, -0.85 + 0.55 - 0.08 * (i % 3), 1.95 - i * 0.07), 0.01, 0.025) for i in range(6)])
    return part


def pump(part, x, y):
    part.box("concrete", (x, y, 0.24), (0.8, 0.6, 0.1), 0.01)
    part.box("red", (x, y, 0.72), (0.68, 0.46, 0.9), 0.03)
    part.box("white", (x, y, 1.42), (0.66, 0.44, 0.54), 0.03)
    part.box("red", (x, y, 1.78), (0.72, 0.5, 0.2), 0.03)
    for s in (-1, 1):
        f = y + s * 0.225
        part.box("black", (x, f, 1.5), (0.5, 0.02, 0.28), 0.005)
        right = (-s, 0, 0)
        digits(part, "lamp", "42.80", (x, f + s * 0.012, 1.56), right, 0.075)
        digits(part, "lamp", "1.67", (x, f + s * 0.012, 1.45), right, 0.06)
        part.box("grey", (x + s * 0.17, f + s * 0.005, 1.24), (0.16, 0.02, 0.12), 0.004)
        for i, tint in enumerate(("yellow", "white", "black")):
            part.box(tint, (x - 0.2 + i * 0.13, f + s * 0.01, 1.24), (0.09, 0.02, 0.07), 0.006)
        part.beams("white", [((x - 0.3, f + s * 0.008, 0.62), (x + 0.3, f + s * 0.008, 0.62), 0.02, 0.09)])
        # Nozzles in their holsters at the ends, with their hoses.
        e = x + s * 0.34
        part.box("black", (e + s * 0.02, y + s * 0.08, 1.05), (0.06, 0.13, 0.3), 0.01)
        part.rods("zinc", [((e + s * 0.07, y + s * 0.08, 0.98), (e + s * 0.12, y + s * 0.08, 1.2), 0.018)], 8)
        part.hull("black", [(e + s * a, y + s * 0.08 + b, z) for a, z in ((0.07, 1.14), (0.17, 1.14), (0.17, 1.22), (0.08, 1.26)) for b in (-0.022, 0.022)], 0.006)
        part.cable("black", [(e + s * 0.15, y + s * 0.08, 1.15), (e + s * 0.24, y + s * 0.05, 0.75), (e + s * 0.2, y - s * 0.02, 0.38), (e + s * 0.13, y - s * 0.1, 0.8), (e + s * 0.06, y - s * 0.12, 1.6), (e - s * 0.02, y - s * 0.12, 1.72)], 0.017, 8, 6)


def pump_icon(part, surface, centre, right, size):
    """A pump's outline, as on road signs."""
    c, r, up = Vector(centre), Vector(right), Vector(Z)
    out = r.cross(up)
    p = lambda a, b, d=0.0: c + r * (a * size) + up * (b * size) + out * d
    part.beams(surface, [
        (p(-0.12, -0.5), p(-0.12, -0.02), size * 0.5, 0.02, out),
        (p(-0.33, 0.0), p(-0.33, 0.5), size * 0.08, 0.02, out), (p(0.09, 0.0), p(0.09, 0.5), size * 0.08, 0.02, out), (p(-0.37, 0.46), p(0.13, 0.46), size * 0.09, 0.022, out),
        (p(-0.45, -0.5), p(0.21, -0.5), size * 0.08, 0.022, out),
        (p(0.13, 0.05), p(0.26, 0.05), size * 0.06, 0.018, out), (p(0.26, 0.08), p(0.26, -0.38), size * 0.06, 0.02, out), (p(0.23, -0.36), p(0.42, -0.36), size * 0.06, 0.018, out), (p(0.4, -0.38), p(0.4, 0.2), size * 0.06, 0.02, out), (p(0.41, 0.18), p(0.24, 0.42), size * 0.06, 0.018, out),
    ])


def gas_station():
    part = Part("gas-station", PALETTE)
    part.vary = 0.06
    # The canopy.
    cy = 11.0
    for x in (-4.5, 4.5):
        for t in (-1, 1):
            y = cy + t * 3
            part.box("white", (x, y, 2.35), (0.34, 0.34, 4.7), 0.02)
            part.box("red", (x, y, 0.5), (0.42, 0.42, 1.0), 0.02)
            part.box("concrete", (x, y, 0.05), (0.7, 0.7, 0.3), 0.02)
    part.beams("white", [((-6 + (i + 0.5) * 0.75, cy - 4.2, 4.66), (-6 + (i + 0.5) * 0.75, cy + 4.2, 4.66), 0.735, 0.05) for i in range(16)])
    part.beams("roof", [((-6 + (i + 0.5) * 1.5, cy - 4.2, 5.12), (-6 + (i + 0.5) * 1.5, cy + 4.2, 5.12), 1.48, 0.05) for i in range(8)])
    for low, high, surface, grow in ((4.52, 4.88, "red", 0.1), (4.88, 4.96, "yellow", 0.12), (4.96, 5.26, "white", 0.08)):
        z, tall = (low + high) / 2, high - low
        part.beams(surface, [((-6 - grow, cy + t * (4.2 + grow / 2), z), (6 + grow, cy + t * (4.2 + grow / 2), z), grow, tall) for t in (-1, 1)] + [((s * (6 + grow / 2), cy - 4.2, z), (s * (6 + grow / 2), cy + 4.2, z), grow, tall) for s in (-1, 1)])
    for x in (-4, -1.33, 1.33, 4):
        for t in (-1, 1):
            part.box("zinc", (x, cy + t * 1.9, 4.62), (0.8, 0.8, 0.05), 0.01)
            part.box("lamp", (x, cy + t * 1.9, 4.59), (0.66, 0.66, 0.03), 0)
    for s in (-1, 1):
        pump_icon(part, "red", (s * 5.2, cy - 4.3, 5.11), X, 0.24)
    # The island and its pumps.
    part.box("concrete", (0, cy, 0.08), (7.0, 1.2, 0.24), 0.04)
    part.beams("yellow", [((-3.5 + i * 0.7, cy + t * 0.603, 0.1), (-3.5 + i * 0.7 + 0.35, cy + t * 0.603, 0.1), 0.01, 0.16) for i in range(10) for t in (-1, 1)])
    for x in (-2, 2):
        pump(part, x, cy)
    for x in (-3.25, 3.25):
        bollard(part, x, cy, 1.0)
    part.box("grey", (0, cy, 0.62), (0.4, 0.4, 0.85), 0.03)
    part.box("black", (0, cy, 1.07), (0.44, 0.44, 0.08), 0.02)
    part.rods("zinc", [((0.4, cy, 0.2), (0.4, cy, 1.3), 0.02)], 8)
    part.lathe("blue", (0.62, cy, 0.18), Z, [(0, 0.12), (0.26, 0.15), (0.26, 0.13), (0.1, 0.11), (0.1, 0)], 16)

    # The shop.
    sx, sy, f = 6.0, 3.0, 17.0
    cy = f + sy
    part.box("concrete", (0, cy, 0.05), (2 * sx + 0.1, 2 * sy + 0.1, 0.4), 0.02)
    part.box("grey", (0, cy, 1.85), (2 * sx - 0.1, 2 * sy - 0.1, 3.4), 0)
    for n, a, b, out in ((9, (-sx, f), (sx, f), (0, -1, 0)), (9, (-sx, f + 2 * sy), (sx, f + 2 * sy), (0, 1, 0)), (5, (-sx, f), (-sx, f + 2 * sy), (-1, 0, 0)), (5, (sx, f), (sx, f + 2 * sy), (1, 0, 0))):
        a, b = Vector((*a, 0)), Vector((*b, 0))
        part.beams("plaster", [(a.lerp(b, (i + 0.5) / n) + Vector((0, 0, z0)), a.lerp(b, (i + 0.5) / n) + Vector((0, 0, z1)), (b - a).length / n - 0.008, 0.08, out) for i in range(n) for z0, z1 in ((0.7, 2.1), (2.1, 3.5))])
        part.beams("red", [(a.lerp(b, (i + 0.5) / n) + Vector((0, 0, 0.2)), a.lerp(b, (i + 0.5) / n) + Vector((0, 0, 0.7)), (b - a).length / n, 0.1, out) for i in range(n)])
    pane(part, (-2.75, f - 0.07, 1.55), (0, -1, 0), 3.5, 2.1, 3, frame="zinc")
    pane(part, (2.75, f - 0.07, 1.55), (0, -1, 0), 3.5, 2.1, 3, frame="zinc")
    pane(part, (0, f - 0.09, 1.3), (0, -1, 0), 1.9, 2.5, 2, frame="red")
    part.rods("zinc", [((s * 0.12, f - 0.17, 0.95), (s * 0.12, f - 0.17, 1.55), 0.018) for s in (-1, 1)], 6)
    part.box("black", (0, f - 0.7, 0.03), (1.8, 0.9, 0.03), 0.005)
    # Posters in the windows.
    for x, z, w, h, tint in ((-3.95, 1.9, 0.6, 0.85, "yellow"), (-2.75, 1.0, 0.8, 0.5, "red"), (2.2, 1.9, 0.5, 0.7, "blue"), (3.9, 1.1, 0.7, 0.6, "white")):
        part.box(tint, (x, f - 0.092, z), (w, 0.01, h), 0)
        part.box("white" if tint != "white" else "red", (x, f - 0.099, z + h * 0.2), (w * 0.7, 0.008, h * 0.22), 0)
        part.box("white" if tint != "white" else "red", (x, f - 0.099, z - h * 0.2), (w * 0.5, 0.008, h * 0.12), 0)
    part.box("roof", (0, cy, 3.62), (2 * sx + 0.2, 2 * sy + 0.2, 0.1), 0)
    for low, high, surface, grow in ((3.42, 3.78, "red", 0.2), (3.78, 3.86, "yellow", 0.22), (3.86, 4.06, "white", 0.18)):
        z, tall = (low + high) / 2, high - low
        part.beams(surface, [((-sx - grow, cy + t * (sy + grow / 2), z), (sx + grow, cy + t * (sy + grow / 2), z), grow, tall) for t in (-1, 1)] + [((s * (sx + grow / 2), cy - sy, z), (s * (sx + grow / 2), cy + sy, z), grow, tall) for s in (-1, 1)])
    cooler(part, 2.5, cy + 0.8, 3.67, 0.9)
    part.rods("zinc", [((-3, cy + 1, 3.6), (-3, cy + 1, 4.4), 0.09), ((-3.5, cy + 1.2, 3.6), (-3.5, cy + 1.2, 4.15), 0.06)], 10)
    for x in (-5.2, 0, 5.2):
        floodlight(part, x, f - 0.12, 3.2, -1)
    # By the wall: an ice chest, a cage of gas bottles, a bin.
    part.box("white", (-5.2, f - 0.42, 0.95), (1.1, 0.66, 1.6), 0.03)
    for s in (-1, 1):
        part.box("blue", (-5.2 + s * 0.27, f - 0.76, 1.0), (0.5, 0.03, 1.3), 0.01)
        part.rods("zinc", [((-5.2 + s * 0.07, f - 0.8, 0.8), (-5.2 + s * 0.07, f - 0.8, 1.2), 0.014)], 6)
    gx, gy = 5.25, f - 0.4
    part.beams("zinc", [((gx + a * 0.6, gy + b * 0.3, 0.05), (gx + a * 0.6, gy + b * 0.3, 1.5), 0.04, 0.04) for a in (-1, 1) for b in (-1, 1)] + [((gx - 0.62, gy, z), (gx + 0.62, gy, z), 0.62, 0.03) for z in (0.12, 0.8, 1.5)])
    part.rods("zinc", [((gx - 0.6 + i * 0.1, gy - 0.3, 0.12), (gx - 0.6 + i * 0.1, gy - 0.3, 1.5), 0.006) for i in range(1, 12)], 5)
    for i in range(4):
        for z in (0.14, 0.82):
            part.lathe("blue" if i % 2 else "red", (gx - 0.42 + i * 0.28, gy + 0.03, z), Z, [(0, 0.12), (0.36, 0.125), (0.44, 0.08), (0.46, 0.05), (0.54, 0.05), (0.54, 0)], 14, smooth=60)
    part.lathe("grey", (1.55, f - 0.4, 0.0), Z, [(0, 0.22), (0.75, 0.25), (0.8, 0.27), (0.9, 0.2), (0.92, 0)], 18)
    # Behind, a door and a tank's vents.
    part.beams("grey", [((-3, f + 2 * sy + 0.06, 0.2), (-3, f + 2 * sy + 0.06, 2.3), 1.0, 0.08, Y)])

    # The sign by the road, read along it.
    x, y = 13.5, 7.5
    part.lathe("concrete", (x, y, -0.1), Z, [(0, 0.45), (0.4, 0.42), (0.42, 0)], 18)
    part.rod("white", (x, y, 0), (x, y, 8.6), 0.15, sides=18)
    part.box("white", (x, y, 7.6), (0.3, 2.8, 1.8), 0.05)
    part.beams("zinc", [((x, y - 1.44, 7.6 + s * 0.92), (x, y + 1.44, 7.6 + s * 0.92), 0.36, 0.08) for s in (-1, 1)])
    part.box("red", (x, y, 5.95), (0.26, 2.2, 1.2), 0.03)
    for s in (-1, 1):
        q = x + s * 0.152
        right = (0, s, 0)
        part.box("red", (q, y - s * 0.75, 7.6), (0.012, 1.1, 1.6), 0)
        pump_icon(part, "white", (q + s * 0.01, y - s * 0.75, 7.6), right, 1.1)
        for i, price in enumerate(("1.67", "1.59")):
            part.box("black", (q, y + s * 0.6, 7.95 - i * 0.7), (0.012, 1.3, 0.56), 0)
            digits(part, "lamp", price, (q + s * 0.012, y + s * 0.6, 7.95 - i * 0.7), right, 0.36)
        # A cup and a wrench stand for the shop and repairs.
        q = x + s * 0.132
        c = Vector((q, y - s * 0.5, 5.95))
        r = Vector(right)
        part.beams("white", [(c + Vector((0, 0, -0.25)), c + Vector((0, 0, 0.22)), 0.42, 0.02, X), (c + r * 0.21 + Vector((0, 0, 0.12)), c + r * 0.36 + Vector((0, 0, 0.12)), 0.05, 0.02, X), (c + r * 0.34 + Vector((0, 0, 0.14)), c + r * 0.34 + Vector((0, 0, -0.14)), 0.05, 0.02, X), (c + r * 0.21 + Vector((0, 0, -0.12)), c + r * 0.36 + Vector((0, 0, -0.12)), 0.05, 0.02, X), (c - r * 0.3 + Vector((0, 0, -0.33)), c + r * 0.3 + Vector((0, 0, -0.33)), 0.05, 0.02, X)])
        c = Vector((q, y + s * 0.5, 5.95))
        part.beams("white", [(c - r * 0.24 - Vector((0, 0, 0.24)), c + r * 0.16 + Vector((0, 0, 0.16)), 0.12, 0.02, X), (c + r * 0.13 + Vector((0, 0, 0.2)), c + r * 0.17 + Vector((0, 0, 0.42)), 0.1, 0.02, X), (c + r * 0.2 + Vector((0, 0, 0.13)), c + r * 0.42 + Vector((0, 0, 0.17)), 0.1, 0.02, X)])
    return part


def weather_station():
    part = Part("weather-station", PALETTE)
    part.vary = 0.1
    # The hut, of white boards under a red roof.
    cx, cy, w, d, wall, ridge = -4.0, 3.5, 3.0, 2.25, 3.0, 5.0
    part.box("concrete", (cx, cy, 0.05), (2 * w + 0.1, 2 * d + 0.1, 0.5), 0.02)
    part.hull("timber", [(cx + s * (w - 0.05), cy + t * (d - 0.05), z) for s in (-1, 1) for t in (-1, 1) for z in (0.3, wall)] + [(cx + s * (w - 0.05), cy, ridge - 0.08) for s in (-1, 1)], 0)
    boards = []
    n = 26
    for i in range(n):
        x = cx - w + (i + 0.5) * 2 * w / n
        boards += [((x, cy + t * (d - 0.02), 0.28), (x, cy + t * (d - 0.02), wall), 2 * w / n - 0.012, 0.05, Y) for t in (-1, 1)]
    n = 20
    for i in range(n):
        y = -d + (i + 0.5) * 2 * d / n
        top = wall + (ridge - wall) * (1 - (abs(y) + d / n) / d)
        boards += [((cx + s * (w - 0.02), cy + y, 0.28), (cx + s * (w - 0.02), cy + y, top), 2 * d / n - 0.012, 0.05, X) for s in (-1, 1)]
    part.beams("timber", boards)
    part.beams("trim", [((cx + s * w, cy + t * d, 0.28), (cx + s * w, cy + t * d, wall), 0.14, 0.14) for s in (-1, 1) for t in (-1, 1)])
    slope = (ridge - wall) / d
    for t in (-1, 1):
        low, high = (cy + t * (d + 0.35), wall - 0.35 * slope + 0.08), (cy, ridge + 0.08)
        part.beams("wood", [((cx, *low), (cx, *high), 2 * w + 0.6, 0.06, (0, t * slope, 1))])
        courses(part, "shingles", low, high, cx - w - 0.32, cx + w + 0.32)
        part.beams("trim", [((cx + s * (w + 0.31), low[0], low[1] - 0.04), (cx + s * (w + 0.31), cy, ridge + 0.04), 0.05, 0.2, (0, t * slope, 1)) for s in (-1, 1)])
    part.beams("shingles", [((cx - w - 0.33, cy, ridge + 0.15), (cx + w + 0.33, cy, ridge + 0.15), 0.28, 0.06)])
    f = cy - d
    for x in (-1.85, 1.85):
        window(part, (cx + x, f - 0.03, 1.75), (0, -1, 0), 0.95, 1.0)
    window(part, (cx + w + 0.03, cy, 1.75), (1, 0, 0), 1.0, 1.0)
    part.beams("blue", [((cx + (i - 1.5) * 0.24, f - 0.03, 0.28), (cx + (i - 1.5) * 0.24, f - 0.03, 2.3), 0.232, 0.06, Y) for i in range(4)])
    part.beams("trim", [((cx + s * 0.54, f - 0.05, 0.28), (cx + s * 0.54, f - 0.05, 2.42), 0.12, 0.1, Y) for s in (-1, 1)] + [((cx - 0.62, f - 0.05, 2.38), (cx + 0.62, f - 0.05, 2.38), 0.12, 0.13)])
    part.ball("iron", (cx + 0.37, f - 0.1, 1.25), 0.035, 5, 8)
    part.box("concrete", (cx, f - 0.45, 0.04), (1.4, 0.9, 0.24), 0.02)
    # On the hut: a dish, a flue, and a panel on the sunny side.
    part.tube("iron", (cx + 1.6, cy + 0.9, 3.9), (cx + 1.6, cy + 0.9, 5.5), 0.09, 0.07, 14)
    part.lathe("iron", (cx + 1.6, cy + 0.9, 5.6), Z, [(0, 0.17), (0.12, 0.02), (0.12, 0)], 14)
    up = Vector((0, -slope, 1)).normalized()
    a, b = Vector((cx - 1.4, f + 0.35, wall + 0.35 * slope + 0.24)), Vector((cx - 1.4, f + 1.55, wall + 1.55 * slope + 0.24))
    part.beams("zinc", [(a, b, 1.94, 0.05, up)])
    part.beams("glass", [(a.lerp(b, 0.03 + j * 0.24) + Vector((i * 0.31, 0, 0)) + up * 0.03, a.lerp(b, 0.25 + j * 0.24) + Vector((i * 0.31, 0, 0)) + up * 0.03, 0.295, 0.01, up) for i in (-2.5, -1.5, -0.5, 0.5, 1.5, 2.5) for j in range(4)])
    out = Vector((-0.75, -0.45, 0.5)).normalized()
    at = Vector((cx - w - 0.35, cy + 0.6, 2.75))
    part.cable("zinc", [(cx - w, cy + 0.6, 2.3), (cx - w - 0.25, cy + 0.6, 2.35), at], 0.03, 8, 4)
    part.lathe("white", at, out, [(0, 0), (0.03, 0.2), (0.12, 0.42), (0.135, 0.42), (0.04, 0.2), (0.015, 0)], 24, smooth=60)
    part.rods("zinc", [(at + out * 0.02, at + out * 0.42, 0.012)], 6)
    part.ball("grey", at + out * 0.43, 0.045, 5, 8)

    # The radar.
    x, y = 4.5, 4.0
    part.lathe("concrete", (x, y, -0.1), Z, [(0, 1.15), (0.35, 1.12), (0.37, 0.9), (5.1, 0.86), (5.1, 0)], 28)
    for z in (1.6, 2.9, 4.2):
        part.lathe("concrete", (x, y, z), Z, [(0, 0.88), (0.02, 0.9), (0.08, 0.9), (0.1, 0.88)], 28)
    part.lathe("zinc", (x, y, 5.0), Z, [(0, 1.7), (0.14, 1.72), (0.3, 1.72), (0.3, 1.0), (0.3, 0)], 32)
    part.beams("zinc", [((x + 0.85 * math.cos(a), y + 0.85 * math.sin(a), 4.2), (x + 1.6 * math.cos(a), y + 1.6 * math.sin(a), 5.0), 0.09, 0.09) for a in (math.tau * i / 8 for i in range(8))])
    ball = bmesh.new()
    bmesh.ops.create_icosphere(ball, subdivisions=3, radius=1.9)
    centre = Vector((x, y, 6.9))
    points = [v.co + centre for v in ball.verts]
    panels = bmesh.new()
    bmesh.ops.create_icosphere(panels, subdivisions=2, radius=1.9)
    part.rods("grey", [(e.verts[0].co * 1.0 + centre, e.verts[1].co * 1.0 + centre, 0.02) for e in panels.edges if min(v.co.z for v in e.verts) > -1.65], 5)
    faces = [[v.index for v in face.verts] for face in panels.faces]
    corners = [v.co + centre for v in panels.verts]
    part._batch("white", [([corners[i] for i in face], [(0, 1, 2)], [(0, 0), (1.1, 0), (0.55, 0.95)]) for face in faces], False)
    ball.free()
    panels.free()
    ring = [Vector((x + 1.66 * math.cos(math.tau * i / 16), y + 1.66 * math.sin(math.tau * i / 16), 0)) for i in range(16)]
    part.rods("yellow", [(p + Vector((0, 0, 5.3)), p + Vector((0, 0, 6.0)), 0.018) for p in ring] + [(p + Vector((0, 0, z)), q + Vector((0, 0, z)), 0.018) for p, q in zip(ring, ring[1:] + ring[:1]) for z in (5.65, 6.0)], 6)
    rail = [Vector((x + s * 0.22, y - 1.06, 0)) for s in (-1, 1)]
    part.rods("zinc", [(p + Vector((0, 0, 0.2)), p + Vector((0, -0.7, 0)) * 0 + Vector((0, 0, 5.0)), 0.022) for p in rail] + [(rail[0] + Vector((0, 0, 0.4 + i * 0.3)), rail[1] + Vector((0, 0, 0.4 + i * 0.3)), 0.014) for i in range(15)] + [(p + Vector((0, 0, z)), p + Vector((0, 0.22, z)), 0.016) for p in rail for z in (1.0, 2.6, 4.4)], 6)
    part.beams("grey", [((x + 0.9, y, 0.25), (x + 0.9, y, 2.2), 0.8, 0.06, X)])

    # The mast: a lattice in red and white, stayed by wires. The game hangs
    # its lamp over it.
    x, y = -6.5, -4.0
    part.box("concrete", (x, y, 0.05), (0.8, 0.8, 0.4), 0.03)
    legs = [Vector((x + 0.17 * math.cos(math.tau * i / 3), y + 0.17 * math.sin(math.tau * i / 3), 0)) for i in range(3)]
    for band in range(6):
        low = band * 2.5 + (0.2 if band == 0 else 0)
        high = (band + 1) * 2.5 - (0.15 if band == 5 else 0)
        items = [(p + Vector((0, 0, low)), p + Vector((0, 0, high)), 0.024) for p in legs]
        steps = 7
        for k in range(steps):
            z0, z1 = low + (high - low) * k / steps, low + (high - low) * (k + 1) / steps
            for i in range(3):
                p, q = legs[i], legs[(i + 1) % 3]
                p, q = (p, q) if k % 2 else (q, p)
                items.append((p + Vector((0, 0, z0)), q + Vector((0, 0, z1)), 0.011))
        part.rods("red" if band % 2 == 0 else "white", items, 6)
    part.lathe("grey", (x, y, 14.8), Z, [(0, 0.22), (0.06, 0.22), (0.06, 0)], 16)
    part.rods("iron", [((x + 0.16 * math.cos(a), y + 0.16 * math.sin(a), z), (x + 2.6 * math.cos(a), y + 2.6 * math.sin(a), 0), 0.009) for a in (math.tau * i / 3 for i in range(3)) for z in (7.4, 12.2)], 5)
    for i in range(3):
        a = math.tau * i / 3
        part.box("concrete", (x + 2.6 * math.cos(a), y + 2.6 * math.sin(a), 0), (0.4, 0.4, 0.2), 0.02)
    part.rods("zinc", [((x - 1.1, y, 13.2), (x + 1.1, y, 13.2), 0.03), ((x - 1.05, y, 13.2), (x - 1.05, y, 13.6), 0.018), ((x + 1.05, y, 13.2), (x + 1.05, y, 13.55), 0.018)], 8)
    for i in range(3):
        a = math.tau * i / 3
        out = Vector((math.cos(a), math.sin(a), 0))
        hub = Vector((x - 1.05, y, 13.6))
        part.rods("iron", [(hub, hub + out * 0.2, 0.008)], 5)
        part.ball("black", hub + out * 0.22, 0.055, 6, 10)
    vane = Vector((x + 1.05, y, 13.58))
    part.rods("iron", [(vane + Vector((-0.25, 0.1, 0)), vane + Vector((0.3, -0.12, 0)), 0.01)], 6)
    part.hull("red", [vane + Vector(p) for p in ((-0.25, 0.1, 0.12), (-0.25, 0.1, -0.12), (-0.42, 0.17, 0.12), (-0.42, 0.17, -0.12), (-0.24, 0.105, 0))], 0)

    # The louvred box of thermometers.
    x, y = 5.5, -4.5
    part.beams("timber", [((x + a * 0.33, y + b * 0.33, -0.1), (x + a * 0.33, y + b * 0.33, 2.0), 0.07, 0.07) for a in (-1, 1) for b in (-1, 1)])
    part.box("timber", (x, y, 1.6), (0.6, 0.6, 0.6), 0)
    slats = []
    for i in range(8):
        z = 1.29 + i * 0.085
        for s in (-1, 1):
            slats += [((x - 0.31, y + s * 0.35, z), (x + 0.31, y + s * 0.35, z), 0.08, 0.014, (0, s * 0.8, 0.7)), ((x + s * 0.35, y - 0.31, z), (x + s * 0.35, y + 0.31, z), 0.08, 0.014, (s * 0.8, 0, 0.7))]
    part.beams("timber", slats)
    part.box("timber", (x, y, 1.24), (0.8, 0.8, 0.05), 0.005)
    part.box("timber", (x, y, 2.02), (0.95, 0.95, 0.05), 0.005, turn=(0.09, 0, 0))
    part.beams("wood", [((x - 0.3, y - 0.6 - i * 0.22, 0.52 - i * 0.24), (x + 0.3, y - 0.6 - i * 0.22, 0.52 - i * 0.24), 0.2, 0.04) for i in range(2)] + [((x + s * 0.3, y - 0.48, 0.56), (x + s * 0.3, y - 0.98, 0.0), 0.05, 0.12) for s in (-1, 1)])
    # A rain gauge.
    part.lathe("zinc", (3.6, -4.9, -0.05), Z, [(0, 0.1), (0.5, 0.1), (0.5, 0.13), (0.75, 0.13), (0.75, 0.115), (0.62, 0.02), (0.62, 0)], 18)
    return part


def rest_shelter():
    part = Part("rest-shelter", PALETTE)
    part.vary = 0.15
    posts = [(s * 1.8, t * 1.2) for s in (-1, 1) for t in (-1, 1)]
    part.beams("wood", [((x, y, -0.3), (x, y, 2.4), 0.16, 0.16) for x, y in posts])
    for x, y in posts:
        part.box("iron", (x, y, 0.1), (0.2, 0.2, 0.3), 0.008)
    part.beams("wood", [((-2.35, t * 1.2, 2.42), (2.35, t * 1.2, 2.42), 0.14, 0.18) for t in (-1, 1)] + [((s * 1.8, -1.5, 2.36), (s * 1.8, 1.5, 2.36), 0.12, 0.16) for s in (-1, 1)])
    part.beams("wood", [((x, y, 1.75), (x - math.copysign(0.55, x), y, 2.36), 0.09, 0.09, Y) for x, y in posts] + [((x, y, 1.8), (x, y - math.copysign(0.5, y), 2.32), 0.09, 0.09, X) for x, y in posts])
    eave, ridge, reach = 2.36, 3.3, 1.8
    slope = (ridge - eave) / reach
    for t in (-1, 1):
        part.beams("wood", [((x, t * reach, eave + 0.02), (x, 0, ridge + 0.02), 0.08, 0.12, (0, t * slope, 1)) for x in (-2.35, -1.57, -0.78, 0, 0.78, 1.57, 2.35)])
        low, high = Vector((0, t * (reach + 0.05), eave + 0.07)), Vector((0, 0, ridge + 0.1))
        part.beams("planks", [(low.lerp(high, i / 9) + Vector((-2.45, 0, 0)), low.lerp(high, i / 9) + Vector((2.45, 0, 0)), 0.21, 0.03, (0, t * slope, 1)) for i in range(10)])
        courses(part, "tiles", (low.y + t * 0.05, low.z), (0, ridge + 0.1), -2.5, 2.5)
    part.beams("tiles", [((-2.52, 0, ridge + 0.19), (2.52, 0, ridge + 0.19), 0.28, 0.05)])
    part.beams("wood", [((s * 1.8, 0, 2.4), (s * 1.8, 0, ridge), 0.11, 0.11) for s in (-1, 1)])
    # A table with its benches.
    part.beams("planks", [((-0.95, (i - 2) * 0.155, 0.75), (0.95, (i - 2) * 0.155, 0.75), 0.145, 0.045) for i in range(5)] + [((-0.95, t * (0.62 + i * 0.15), 0.45), (0.95, t * (0.62 + i * 0.15), 0.45), 0.14, 0.045) for t in (-1, 1) for i in range(2)])
    part.beams("wood", [((x, t * 0.62, -0.2), (x, t * 0.22, 0.72), 0.09, 0.06, X) for x in (-0.7, 0.7) for t in (-1, 1)] + [((x, -0.84, 0.39), (x, 0.84, 0.39), 0.06, 0.1) for x in (-0.7, 0.7)] + [((x, -0.36, 0.69), (x, 0.36, 0.69), 0.06, 0.08) for x in (-0.7, 0.7)])
    # A board with a map on the back posts.
    part.beams("wood", [((-1.8, 1.2, z), (1.8, 1.2, z), 0.05, 0.09) for z in (1.0, 1.95)])
    part.box("planks", (0, 1.19, 1.48), (1.5, 0.05, 0.9), 0.006)
    part.box("white", (0, 1.155, 1.48), (1.3, 0.02, 0.74), 0)
    part.box("blue", (-0.42, 1.143, 1.42), (0.34, 0.01, 0.5), 0)
    part.beams("red", [((-0.1, 1.143, 1.25), (0.12, 1.143, 1.5), 0.02, 0.01, Y), ((0.12, 1.143, 1.5), (0.5, 1.143, 1.62), 0.02, 0.01, Y)])
    part.beams("black", [((0.05, 1.143, 1.4 - i * 0.06), (0.55 - 0.1 * (i % 2), 1.143, 1.4 - i * 0.06), 0.01, 0.015) for i in range(3)])
    return part


def parking_sign():
    """A blue P on both faces, read along X."""
    part = Part("parking-sign", PALETTE)
    part.rod("zinc", (0, 0, -0.4), (0, 0, 3.55), 0.045, sides=14)
    part.ball("zinc", (0, 0, 3.55), 0.046, 5, 10)
    part.lathe("concrete", (0, 0, -0.3), Z, [(0, 0.2), (0.36, 0.18), (0.38, 0)], 14)
    part.beams("zinc", [((0, -0.4, z), (0, 0.4, z), 0.1, 0.04) for z in (2.6, 3.2)])
    for s in (-1, 1):
        part.box("zinc", (s * 0.052, 0, 2.9), (0.02, 1.2, 1.2), 0.006)
        part.box("blue", (s * 0.063, 0, 2.9), (0.012, 1.16, 1.16), 0)
        q, r = s * 0.072, s
        face = (s, 0, 0)
        part.beams("white", [((q, -0.555, 2.9 + t * 0.555), (q, 0.555, 2.9 + t * 0.555), 0.012, 0.035) for t in (-1, 1)] + [((q, t * 0.555, 2.35), (q, t * 0.555, 3.45), 0.035, 0.012, face) for t in (-1, 1)])
        # The stem on the reader's left, the bowl round to its right.
        part.beams("white", [((q, -r * 0.2, 2.5), (q, -r * 0.2, 3.3), 0.15, 0.014, face)])
        middle = Vector((q, r * 0.02, 3.065))
        bowl = [middle + Vector((0, r * 0.165 * math.cos(a), 0.165 * math.sin(a))) for a in (math.pi * (i / 8 - 0.5) for i in range(9))]
        bowl = [Vector((q, -r * 0.2, bowl[0].z)), *bowl, Vector((q, -r * 0.2, bowl[-1].z))]
        part.beams("white", [(a - (b - a).normalized() * 0.02, b + (b - a).normalized() * 0.02, 0.14, 0.012, face) for a, b in zip(bowl, bowl[1:])])
    return part


STEEL, WHITE, CREAM = (0.55, 0.58, 0.6), (0.76, 0.75, 0.72), (0.72, 0.65, 0.5)
BUILDS = {
    "warehouse": lambda: warehouse(STEEL, BLUE),
    "warehouse-1": lambda: warehouse(WHITE, RED),
    "warehouse-2": lambda: warehouse(CREAM, (0.2, 0.3, 0.22)),
    "container": lambda: container(BLUE),
    "container-1": lambda: container(RED),
    "container-2": lambda: container((0.68, 0.42, 0.14)),
    "container-3": lambda: container((0.48, 0.5, 0.51)),
    "container-4": lambda: container((0.18, 0.33, 0.24)),
    "gas-station": gas_station,
    "weather-station": weather_station,
    "rest-shelter": rest_shelter,
    "parking-sign": parking_sign,
}


def main():
    folder, only = arguments(__doc__)
    for name, build in BUILDS.items():
        if only is None or name in only:
            reset()
            export(OUT / f"{name}.glb", [finish_tiled(build(), folder, occlusion=1.0)])


main()
