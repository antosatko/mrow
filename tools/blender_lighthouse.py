"""Builds the lighthouse and what stands beside it in assets/props/ from
scratch: an oil store, a fog horn, a signal mast, a buoy laid up beside an
anchor, and a length of wall. Each stands on the origin with its front (a
door, the horn's mouth) toward -Y, the game's +Z.

`lighthouse.glb` holds three nodes: `reflector`, the lens with its mirrors,
whose origin is on the axis it turns about, `FOCUS` metres up; the tower; and
the lantern's panes. The reflector comes first and its lens is its first
material, which `terrain/fixtures/lighthouse.rs` relies on.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_lighthouse.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
FOCUS = 19.95
DECK = 17.7

PALETTE = {
    "white": Surface("whitewash", (0.83, 0.82, 0.78), 2.6, contrast=1.3, bump=1.4),
    "red": Surface("whitewash", (0.6, 0.115, 0.08), 2.6, contrast=1.5, bump=1.4),
    "granite": Surface("granite", (0.47, 0.46, 0.44), 2.2, contrast=1.3, bump=1.5),
    # The same laid level on what is longer than high.
    "footing": Surface("granite", (0.47, 0.46, 0.44), 2.2, contrast=1.3, bump=1.5, across=True),
    "stone": Surface("concrete", (0.56, 0.55, 0.52), 1.2, contrast=1.7, bump=1.6),
    "slates": Surface("slates", (0.27, 0.3, 0.33), 2.0, contrast=1.4, bump=1.5),
    "iron": Surface("steel", (0.1, 0.11, 0.115), 0.6, 0.5, 1.6, contrast=1.6),
    "paint": Surface("chipped", (0.62, 0.11, 0.075), 1.4, 0.0, 1.2, contrast=0.9, chips=0.4),
    "cream": Surface("chipped", (0.8, 0.79, 0.74), 1.4, 0.0, 1.2, contrast=0.9, chips=0.35),
    "door": Surface("timber", (0.1, 0.27, 0.29), 1.0, contrast=1.3),
    "timber": Surface("timber", (0.42, 0.37, 0.31), 1.0, contrast=1.3),
    "copper": Surface("rust", (0.25, 0.44, 0.38), 0.9, 0.3, 1.0, contrast=1.1),
    "rust": Surface("rust", (0.33, 0.19, 0.12), 1.4, 0.3, contrast=0.8),
    "rope": Surface("canvas", (0.55, 0.45, 0.3), 0.12, contrast=1.3),
    "moss": Surface("grain", (0.27, 0.33, 0.14), 0.35, contrast=1.8, bump=2.5),
    "glass": Surface("steel", (0.09, 0.13, 0.15), 1.0, 0.0, 0.14, bump=0.1),
    "yellow": Surface("canvas", (0.8, 0.6, 0.1), 0.25, contrast=0.8),
    "blue": Surface("canvas", (0.08, 0.17, 0.42), 0.25, contrast=0.8),
    "flag": Surface("canvas", (0.72, 0.12, 0.1), 0.25, contrast=0.8),
    "linen": Surface("canvas", (0.82, 0.8, 0.74), 0.25, contrast=0.8),
}
LENS = {
    "lens": Surface("steel", (0.62, 0.78, 0.74), 0.8, 0.0, 0.1, contrast=0.4, bump=0.1),
    "brass": Surface("scratched", (0.78, 0.56, 0.25), 0.4, 1.0, 0.8),
    "mirror": Surface("scratched", (0.86, 0.88, 0.9), 0.6, 1.0, 0.28, contrast=0.4, bump=0.3),
}
PANES = {"panes": Surface("steel", (0.55, 0.68, 0.7), 1.5, 0.0, 0.12, contrast=0.3, bump=0.1)}


def wall(z):
    """The tower's radius at height `z`."""
    return 2.15 + 1.35 * (1 - min(z / 16.6, 1)) ** 1.6


def around(count, start=0.0):
    return [start + math.tau * i / count for i in range(count)]


def polar(r, a, z):
    return Vector((r * math.cos(a), r * math.sin(a), z))


def on(part, surface, a, r, z, size, bevel=0.01, side=0.0):
    """A box on a round wall: `size` is along the wall, out of it, and up."""
    at = polar(r, a, z) + Vector((-math.sin(a), math.cos(a), 0)) * side
    part.box(surface, at, size, bevel, (0, 0, a - math.pi / 2))


def pane(part, a, r, z, wide, high, bars=2):
    """A sash window in a stone surround, on a round wall."""
    on(part, "glass", a, r - 0.02, z, (wide, 0.12, high), 0)
    for s in (-1, 1):
        on(part, "stone", a, r - 0.02, z, (0.2, 0.36, high + 0.1), 0.02, s * (wide / 2 + 0.1))
    on(part, "stone", a, r, z + high / 2 + 0.13, (wide + 0.56, 0.4, 0.26), 0.02)
    on(part, "stone", a, r + 0.03, z - high / 2 - 0.09, (wide + 0.6, 0.48, 0.16), 0.02)
    on(part, "cream", a, r + 0.03, z, (0.05, 0.07, high), 0)
    for i in range(bars):
        on(part, "cream", a, r + 0.03, z - high / 2 + high * (i + 1) / (bars + 1), (wide, 0.06, 0.045), 0)
    for s in (-1, 1):
        on(part, "cream", a, r + 0.03, z, (0.07, 0.08, high), 0, s * (wide / 2 - 0.035))


def boards(part, x0, x1, y, z0, z1, count, surface="door"):
    step = (x1 - x0) / count
    part.beams(surface, [((x0 + (i + 0.5) * step, y, z0), (x0 + (i + 0.5) * step, y, z1), step * 0.94, 0.06, Y) for i in range(count)])


def tower():
    part = Part("lighthouse", PALETTE)
    part.vary = 0.05
    # Plinth of granite, deep enough for a slope.
    part.lathe("granite", (0, 0, -2.5), Z, [(0, 4.05), (2.5, 3.95), (3.4, 3.88)], 40, 0.0)
    part.lathe("stone", (0, 0, 0.88), Z, [(0, 3.98), (0.2, 3.98), (0.3, 3.7)], 40, 0.03)
    # Whitewash and red bands, each course a little proud of the next.
    edges = [(1.1, "white"), (4.6, "red"), (7.6, "white"), (10.6, "red"), (13.6, "white"), (16.6, None)]
    for (low, surface), (high, _) in zip(edges, edges[1:]):
        proud = 0.012 if surface == "red" else 0.0
        steps = 4
        part.lathe(surface, (0, 0, low), Z, [((high - low) * i / steps, wall(low + (high - low) * i / steps) + proud) for i in range(steps + 1)], 40)
    # Windows wind up with the stairs.
    for a, z in ((0.5, 3.4), (1.9, 5.9), (3.3, 8.4), (4.71, 10.9), (0.2, 13.2)):
        pane(part, a, wall(z), z, 0.62, 1.15)
    pane(part, 3.6, wall(3.4), 3.4, 0.62, 1.15)
    # The door: steps, jambs, a gabled hood on brackets, a lamp.
    front = -math.pi / 2
    y = -3.62
    for i in range(6):
        part.box("stone", (0, -4.0 - i * 0.32, 1.0 - 0.18 * i - 0.6), (2.0 + i * 0.12, 0.55, 1.2), 0.025)
    for s in (-1, 1):
        part.box("footing", (s * 1.25, -4.55, 0.35), (0.34, 1.9, 1.3), 0.03)
        part.box("stone", (s * 1.25, -4.55, 1.04), (0.44, 2.0, 0.12), 0.02)
        part.box("stone", (s * 0.78, y + 0.12, 2.2), (0.32, 0.8, 2.4), 0.03)
        part.rod("iron", (s * 1.25, -5.4, 1.05), (s * 1.25, -5.4, 2.0), 0.025, sides=8)
        part.rod("iron", (s * 1.25, -5.4, 2.0), (s * 1.0, y - 0.2, 2.35), 0.025, sides=8)
    boards(part, -0.62, 0.62, y - 0.02, 1.02, 3.3, 7)
    for z in (1.5, 2.8):
        part.box("iron", (-0.12, y - 0.07, z), (0.95, 0.03, 0.08), 0.005)
    part.ring("iron", (0.42, y - 0.1, 2.15), Y, 0.07, 0.014, 14, 6)
    part.box("stone", (0, y + 0.1, 3.5), (2.2, 0.95, 0.28), 0.03)
    part.hull("stone", [(x, yy, z) for yy in (y - 0.42, y + 0.6) for x, z in ((-1.2, 3.64), (1.2, 3.64), (0, 4.3))], 0.03)
    part.hull("slates", [(x, yy, z) for yy in (y - 0.5, y + 0.6) for x, z in ((-1.34, 3.62), (0, 4.36), (0, 4.45), (-1.4, 3.7))], 0.01)
    part.hull("slates", [(x, yy, z) for yy in (y - 0.5, y + 0.6) for x, z in ((1.34, 3.62), (0, 4.36), (0, 4.45), (1.4, 3.7))], 0.01)
    # Cornice, brackets and the gallery.
    part.lathe("white", (0, 0, 16.6), Z, [(0, 2.16), (0.1, 2.3), (0.2, 2.3), (0.28, 2.2), (0.6, 2.32), (0.86, 2.75)], 40, 0.0)
    for a in around(20):
        out = polar(1, a, 0)
        side = Vector((-out.y, out.x, 0)) * 0.09
        shape = [(2.15, 16.75), (2.3, 16.75), (3.02, 17.35), (3.02, 17.46), (2.15, 17.46)]
        part.hull("stone", [out * r + side * s + Vector((0, 0, z)) for s in (-1, 1) for r, z in shape], 0.015)
    part.lathe("stone", (0, 0, 17.44), Z, [(0, 3.1), (0.07, 3.2), (0.2, 3.2), (0.26, 3.12)], 48, 0.0)
    rail = 3.02
    for a in around(20, 0.157):
        part.rod("iron", polar(rail, a, DECK - 0.02), polar(rail, a, DECK + 1.12), 0.03, sides=8)
        part.ball("iron", polar(rail, a, DECK + 1.15), 0.055, 5, 8)
    part.rods("iron", [(polar(rail, a, DECK + 0.1), polar(rail, a, DECK + 1.08), 0.011) for a in around(100)], 5)
    for z, r in ((0.1, 0.018), (1.08, 0.032)):
        part.ring("iron", (0, 0, DECK + z), Z, rail, r, 60, 6)
    # The lantern: a panelled wall, twelve panes, a copper dome.
    low, high = DECK + 0.95, DECK + 3.4
    part.lathe("paint", (0, 0, DECK), Z, [(0, 1.92), (0.12, 1.92), (0.16, 1.82), (0.8, 1.82), (0.84, 1.95), (0.95, 1.95), (0.95, 1.5), (0.02, 1.5)], 36, 0.0, 30)
    part.lathe("iron", (0, 0, DECK), Z, [(0, 1.55), (0.03, 1.55)], 24)
    for a in around(12, math.pi / 12):
        on(part, "paint", a, 1.84, DECK + 0.48, (0.07, 0.08, 0.66), 0.01)
    on(part, "iron", math.pi / 2, 1.83, DECK + 0.47, (0.62, 0.07, 0.7), 0.02)
    corners = [polar(1.78, a, 0) for a in around(12, math.pi / 12)]
    for i, corner in enumerate(corners):
        after = corners[(i + 1) % 12]
        up = lambda p, z: p + Vector((0, 0, z))
        part.rod("paint", up(corner, low), up(corner, high), 0.045, sides=8)
        for z in (low + 0.03, (low * 2 + high) / 3, (low + high * 2) / 3, high - 0.03):
            part.rod("paint", up(corner, z), up(after, z), 0.028, sides=6)
    part.lathe("paint", (0, 0, high), Z, [(0, 1.7), (0, 1.98), (0.1, 2.12), (0.2, 2.12), (0.24, 2.0), (0.24, 1.7), (0, 1.7)], 36, 0.0, 30)
    dome = [(0.16, 2.1)] + [(0.24 + 1.15 * math.sin(t), 1.98 * math.cos(t) ** 0.9) for t in (0.08, 0.25, 0.45, 0.65, 0.85, 1.05, 1.22, 1.35)]
    part.lathe("copper", (0, 0, high), Z, dome, 36, 0.0, 50)
    for a in around(12, math.pi / 12):
        path = [polar(r + 0.015, a, high + z) for z, r in dome[1:]]
        part.rods("copper", [(p, q, 0.028) for p, q in zip(path, path[1:])], 6)
    top = high + 1.36
    part.lathe("copper", (0, 0, top - 0.02), Z, [(0, 0.42), (0.1, 0.42), (0.14, 0.3), (0.42, 0.3), (0.46, 0.46), (0.54, 0.46), (0.72, 0.2), (0.78, 0)], 20, 0.0, 35)
    part.ball("copper", (0, 0, top + 0.86), 0.16, 8, 14)
    part.rod("iron", (0, 0, top + 0.9), (0, 0, top + 2.3), 0.025, 0.012, 8)
    part.rod("iron", (-0.6, 0.15, top + 1.5), (0.55, -0.14, top + 1.5), 0.016, sides=6)
    part.hull("iron", [(0.5, -0.13, top + 1.38), (0.5, -0.13, top + 1.62), (0.82, -0.21, top + 1.5), (0.51, -0.10, top + 1.5)], 0)
    part.hull("iron", [(-0.85, 0.21, top + 1.72), (-0.85, 0.21, top + 1.28), (-0.35, 0.09, top + 1.5), (-0.84, 0.24, top + 1.5)], 0)
    # The pedestal the reflector turns on, and the lightning rod's strap.
    part.lathe("iron", (0, 0, DECK), Z, [(0, 0.55), (0.1, 0.55), (0.16, 0.3), (0.75, 0.24), (0.82, 0.5), (0.9, 0.5)], 24, 0.0)
    strap = [polar(wall(z) + 0.03, 2.6, z) for z in (1.2, 4, 7, 10, 13, 16.5)]
    part.rods("copper", [(p, q, 0.018) for p, q in zip(strap, strap[1:])], 5)
    # Weed and damp at the foot.
    for a in (0.3, 1.1, 2.4, 3.7, 5.6):
        part.ball("moss", polar(4.0, a, -0.02), 0.3, 5, 9, 0.35)
    return part


def reflector():
    """Two bull's-eye lenses back to back with mirrors between, round a
    lamp. The origin is the lamp."""
    part = Part("reflector", LENS)
    for s in (-1, 1):
        axis = (0, s, 0)
        bulge = lambda r: 0.98 - 0.32 * r * r
        part.lathe("lens", (0, s * (bulge(0) - 0.08), 0), axis, [(0, 0.2), (0.05, 0.19), (0.1, 0.12), (0.12, 0)], 24, smooth=60)
        for i in range(8):
            r = 0.255 + i * 0.083
            part.lathe("lens", (0, s * (bulge(r) - 0.08), 0), axis, [(0, r - 0.036), (0.1, r - 0.03), (0.02, r + 0.036), (0, r + 0.036), (0, r - 0.036)], 36, smooth=25)
        rim = 0.93
        part.lathe("brass", (0, s * (bulge(rim) - 0.12), 0), axis, [(0, rim - 0.03), (0.18, rim - 0.03), (0.18, rim + 0.04), (0, rim + 0.04), (0, rim - 0.03)], 40)
        for a in around(6, math.pi / 6):
            way = Vector((math.cos(a), 0, math.sin(a)))
            part.rods("brass", [(way * 0.2 + Vector((0, s * (bulge(0.2) - 0.1), 0)), way * 0.93 + Vector((0, s * (bulge(0.93) - 0.1), 0)), 0.014)], 6)
        # Mirrors behind the lamp, to either side.
        for i in range(7):
            a = (i - 3) * 0.19
            part.box("mirror", (s * 0.82 * math.cos(a), 0.82 * math.sin(a), 0), (0.03, 0.17, 1.72 - 0.05 * abs(i - 3) ** 2), 0.008, (0, 0, a if s > 0 else -a))
        for z in (-0.55, 0.0, 0.55):
            part.box("brass", (s * 0.85, 0, z), (0.05, 0.95, 0.05), 0.01)
    for z in (-0.98, 0.98):
        part.ring("brass", (0, 0, z), Z, 0.82, 0.04, 40, 8)
        s = 1 if z > 0 else -1
        for i in range(3):
            r = 0.72 - i * 0.15
            part.lathe("lens", (0, 0, z + s * i * 0.07), (0, 0, s), [(0, r - 0.06), (0.09, r - 0.05), (0.03, r + 0.06), (0, r + 0.06), (0, r - 0.06)], 32, smooth=25)
    for a in around(4, math.pi / 4):
        part.rod("brass", polar(0.82, a, -1.0), polar(0.82, a, 1.0), 0.03, sides=8)
    # The turntable with its toothed ring.
    part.lathe("brass", (0, 0, -1.38), Z, [(0, 0.5), (0.05, 0.72), (0.12, 0.72), (0.16, 0.6), (0.3, 0.6), (0.34, 0.86), (0.4, 0.86)], 36)
    for a in around(36):
        on(part, "brass", a, 0.735, -1.295, (0.06, 0.07, 0.06), 0)
    part.rod("brass", (0, 0, -1.0), (0, 0, -0.2), 0.07, 0.05, 10)
    part.ball("lens", (0, 0, 0), 0.17, 8, 14, 1.25)
    return part


def panes():
    part = Part("panes", PANES)
    corners = [polar(1.77, a, 0) for a in around(12, math.pi / 12)]
    low, high = DECK + 0.95, DECK + 3.4
    solids = []
    for a, b in zip(corners, corners[1:] + corners[:1]):
        wide = (b - a).length
        points = [Vector((*p.xy, z)) for p, z in ((a, low), (b, low), (b, high), (a, high))]
        solids.append((points, [(0, 1, 2, 3)], [(0, 0), (wide, 0), (wide, high - low), (0, high - low)]))
    part._batch("panes", solids, False)
    return part


def store():
    """The oil store: whitewashed, slated, with a chimney."""
    part = Part("oil-store", PALETTE)
    part.vary = 0.08
    w, d, h, peak = 2.9, 1.9, 2.75, 4.35
    part.box("footing", (0, 0, -0.55), (2 * w + 0.3, 2 * d + 0.3, 1.8), 0.03)
    part.box("white", (0, 0, h / 2 + 0.1), (2 * w, 2 * d, h), 0.03)
    part.hull("white", [(x, y, z) for x in (-w, w) for y, z in ((-d, h), (d, h), (0, peak))], 0.01)
    for s in (-1, 1):
        a, b = Vector((0, s * (d + 0.28), h - 0.16)), Vector((0, 0, peak + 0.08))
        up = Vector((0, s * (b.z - a.z), abs(a.y))).normalized()
        rows = 11
        for i in range(rows):
            p, q = a.lerp(b, i / rows), a.lerp(b, min((i + 1.25) / rows, 1))
            lift = up * 0.05
            part.hull("slates", [Vector((x, v.y, v.z)) + up * t for x in (-w - 0.02, w + 0.02) for v, t in ((p, 0), (p, 0.075), (q, 0), (q, 0.03))], 0.0)
        # Raised gable copings.
        for x in (-w - 0.02, w + 0.02):
            part.beams("stone", [(a + Vector((x, 0, 0.08)), b + Vector((x, 0, 0.08)), 0.3, 0.16, up)])
        part.rod("iron", (-w, s * (d + 0.36), h - 0.12), (w, s * (d + 0.36), h - 0.16), 0.06, sides=10)
        part.rod("iron", (w - 0.15, s * (d + 0.36), h - 0.15), (w - 0.15, s * (d + 0.08), 0.35), 0.04, sides=8)
        for x in (-w, w):
            for i in range(5):
                part.box("stone", (x, s * d, 0.55 + i * 0.5), (0.5 if i % 2 else 0.32, 0.32 if i % 2 else 0.5, 0.42), 0.025)
    part.rods("slates", [((-w, 0, peak + 0.13), (w, 0, peak + 0.13), 0.1)], 8)
    part.box("white", (-w + 0.42, 0, peak + 0.35), (0.62, 0.72, 1.5), 0.03)
    part.box("stone", (-w + 0.42, 0, peak + 1.12), (0.76, 0.86, 0.14), 0.02)
    part.lathe("rust", (-w + 0.42, 0, peak + 1.18), Z, [(0, 0.17), (0.4, 0.13), (0.4, 0.09), (0.1, 0.09)], 14)
    # Front: a boarded door and two windows.
    y = -d
    boards(part, -0.5, 0.5, y - 0.02, 0.38, 2.3, 6)
    for z in (0.75, 1.95):
        part.box("iron", (-0.1, y - 0.07, z), (0.75, 0.03, 0.07), 0.005)
    part.ball("iron", (0.38, y - 0.09, 1.3), 0.04, 5, 8)
    for s in (-1, 1):
        part.box("stone", (s * 0.6, y - 0.02, 1.35), (0.2, 0.22, 2.0), 0.02)
    part.box("stone", (0, y - 0.02, 2.44), (1.6, 0.26, 0.24), 0.02)
    part.box("stone", (0, y - 0.4, 0.17), (1.5, 0.7, 0.34), 0.03)
    for x, face in ((-1.75, -1), (1.75, -1), (-1.5, 1), (1.5, 1)):
        pane(part_at := _Shifted(part, x, face, d), 0, 0, 1.5, 0.75, 0.95, 1)
    # What stands against the wall: drums of oil and a ladder.
    for x, z in ((w + 0.45, -0.1), (w + 0.5, 0.78)):
        for dy in ((-0.7, 0.0, 0.72) if z < 0 else (-0.35,)):
            part.lathe("paint" if dy != 0.0 else "rust", (x, dy, z), Z, [(0, 0.27), (0.02, 0.29), (0.28, 0.285), (0.3, 0.3), (0.33, 0.285), (0.56, 0.285), (0.59, 0.3), (0.62, 0.285), (0.86, 0.29), (0.88, 0.27), (0.86, 0.25)], 20)
    part.beams("timber", [((-w - 0.75, dy, 0), (-w - 0.1, dy, 3.0), 0.05, 0.09, Y) for dy in (-0.25, 0.25)])
    part.rods("timber", [((-w - 0.75 + 0.65 * t, -0.25, 3 * t), (-w - 0.75 + 0.65 * t, 0.25, 3 * t), 0.02) for t in [0.1 * i for i in range(1, 10)]], 6)
    return part


class _Shifted:
    """Places what `pane` puts on a round wall on a flat one facing -Y or +Y."""

    def __init__(self, part, x, face, out):
        self.part, self.x, self.face, self.out = part, x, face, out

    def box(self, surface, at, size, bevel, _):
        # `pane` was asked for angle 0: X is out of the wall and Y along it.
        self.part.box(surface, (self.x + at.y, self.face * (self.out + at.x), at.z), size, bevel)


def horn():
    """A diaphragm fog horn on its engine house of cast concrete."""
    part = Part("fog-horn", PALETTE)
    part.vary = 0.06
    part.box("stone", (0, 0.2, -0.3), (2.3, 3.0, 1.2), 0.04)
    part.box("white", (0, 0.5, 0.95), (1.7, 2.0, 1.4), 0.04)
    part.box("stone", (0, 0.5, 1.7), (1.95, 2.25, 0.14), 0.03)
    boards(part, -0.35, 0.35, 1.53, 0.35, 1.5, 4)
    for s in (-1, 1):
        for i in range(5):
            part.box("iron", (s * 0.86, 0.5, 0.75 + i * 0.13), (0.05, 0.9, 0.05), 0.0, (0, s * 0.5, 0))
    # The trumpet: a cradle, the sound box, and the flare.
    z = 2.45
    for y in (0.0, 0.95):
        part.hull("iron", [(x, y + t, h) for t in (-0.06, 0.06) for x, h in ((-0.42, 1.76), (0.42, 1.76), (0.2, z - 0.1), (-0.2, z - 0.1))], 0.01)
    part.lathe("iron", (0, 1.35, z), (0, -1, 0), [(0, 0.3), (0.06, 0.42), (0.3, 0.42), (0.36, 0.3), (0.42, 0.16)], 24, 0.01)
    part.bolts("iron", (0, 1.05, z), (0, -1, 0), 0.36, 10, 0.03)
    flare = [(0, 0.14), (0.5, 0.17), (1.0, 0.23), (1.5, 0.33), (1.85, 0.46), (2.1, 0.64), (2.2, 0.78)]
    part.lathe("paint", (0, 0.95, z), (0, -1, 0), flare + [(2.24, 0.78)] + [(a, r - 0.03) for a, r in flare[:0:-1]] + [(0.3, 0.02)], 32, 0.0, 50)
    part.ring("cream", (0, -1.27, z), Y, 0.775, 0.035, 36, 8)
    for a in (0.0, 0.5):
        part.lathe("iron", (0, 0.45 - a * 1.6, z), (0, -1, 0), [(0, 0.19 + a * 0.12), (0.05, 0.19 + a * 0.12)], 20)
    # Air receiver and pipes.
    part.lathe("cream", (1.35, 1.3, 0.62), (0, -1, 0), [(0, 0.0), (0.05, 0.2), (0.12, 0.31), (1.7, 0.31), (1.77, 0.2), (1.82, 0)], 24, 0.0, 50)
    for y in (-0.1, 0.9):
        part.box("iron", (1.35, y, 0.28), (0.5, 0.1, 0.2), 0.01)
        part.lathe("iron", (1.35, y + 0.03, 0.62), Y, [(0, 0.3), (0, 0.322), (0.06, 0.322), (0.06, 0.3), (0, 0.3)], 24)
    part.cable("copper", [(1.35, 0.9, 0.9), (1.35, 0.9, 1.6), (1.2, 1.1, 2.1), (0.7, 1.2, 2.4), (0.35, 1.2, 2.45)], 0.045, 8, 5)
    part.lathe("iron", (1.35, 0.4, 0.9), Z, [(0, 0.04), (0.16, 0.04), (0.16, 0.09), (0.2, 0.09)], 12)
    return part


def mast():
    """A signal mast: a stayed pole with a yard, and flags flying."""
    part = Part("signal-mast", PALETTE)
    part.lathe("stone", (0, 0, -0.4), Z, [(0, 0.55), (0.6, 0.5), (0.66, 0.42)], 16, 0.02)
    part.rod("cream", (0, 0, 0.2), (0, 0, 7.2), 0.12, 0.09, 14)
    part.rod("cream", (0, 0.14, 6.4), (0, 0.14, 10.6), 0.075, 0.045, 12)
    for z in (6.5, 7.1):
        part.box("iron", (0, 0.07, z), (0.26, 0.4, 0.07), 0.01)
    part.rod("cream", (-2.2, -0.12, 6.2), (2.2, -0.12, 6.2), 0.05, sides=10)
    part.lathe("copper", (0, 0.14, 10.58), Z, [(0, 0.09), (0.05, 0.12), (0.1, 0.05), (0.14, 0)], 12)
    lines = []
    for a in around(4, math.pi / 4):
        foot = polar(2.3, a, 0)
        lines.append((foot, Vector((0, 0, 7.0)), 0.011))
        part.rod("iron", foot - Vector((0, 0, 0.3)), foot + Vector((0, 0, 0.16)), 0.035, sides=8)
    lines += [((s * 2.1, -0.12, 6.2), (0, 0.1, 8.8), 0.009) for s in (-1, 1)]
    lines += [((s * 2.0, -0.12, 6.2), (s * 0.25, -0.1, 1.2), 0.009) for s in (-1, 1)]
    part.rods("iron", lines, 5)
    part.box("iron", (0, -0.14, 1.2), (0.6, 0.08, 0.1), 0.01)

    def flag(top, wide, high, colours, phase):
        """Strips of cloth along X, blown into waves."""
        cells = 12
        for row, colour in enumerate(colours):
            z0 = top.z - high * row / len(colours)
            z1 = top.z - high * (row + 1) / len(colours)
            at = lambda i, z: Vector((top.x + wide * i / cells, top.y + 0.14 * (i / cells) * math.sin(i * 0.85 + phase + z * 0.6), z - 0.12 * (i / cells) ** 2))
            points, faces, uvs = [], [], []
            for i in range(cells + 1):
                for z in (z0, z1):
                    for t in (-0.006, 0.006):
                        points.append(at(i, z) + Vector((0, t, 0)))
            for i in range(cells):
                k = 4 * i
                step = wide / cells
                for f in ((k, k + 2, k + 6, k + 4), (k + 1, k + 5, k + 7, k + 3)):
                    faces.append(f)
                    uvs += [(points[j].x, points[j].z) for j in f]
            part._batch(colour, [(points, faces, uvs)], True)

    flag(Vector((0.05, 0.14, 10.4)), 1.7, 1.0, ("linen", "blue", "linen"), 0.3)
    # Where the halyard is at each flag's height.
    for z, colours in ((5.7, ("yellow", "blue")), (4.75, ("flag", "linen", "flag")), (3.8, ("blue", "linen"))):
        t = (z - 1.2) / 5.0
        flag(Vector((0.25 + 1.75 * t, -0.1, z)), 0.95, 0.72, colours, z)
    return part


def buoy():
    """An old buoy on chocks, its chain, and an anchor leaning on it."""
    part = Part("old-buoy", PALETTE)
    part.vary = 0.1
    tilt = Vector((0.16, 0.05, 1)).normalized()
    foot = Vector((0, 0, 0.16))
    part.lathe("paint", foot, tilt, [(0, 0.45), (0.12, 0.8), (0.3, 0.92), (0.95, 0.92), (1.12, 0.8), (1.22, 0.4)], 28, 0.0, 35)
    for z in (0.32, 0.92):
        part.lathe("rust", foot + tilt * z, tilt, [(0, 0.9), (0, 0.955), (0.06, 0.955), (0.06, 0.9), (0, 0.9)], 28)
    part.bolts("rust", foot + tilt * 1.13, tilt, 0.68, 12, 0.03)
    side = tilt.orthogonal().normalized()
    other = tilt.cross(side)
    head = foot + tilt * 2.75
    for a in around(4):
        way = side * math.cos(a) + other * math.sin(a)
        part.rod("paint", foot + tilt * 1.15 + way * 0.55, head + way * 0.2, 0.035, sides=8)
    for z, r in ((1.75, 0.43), (2.3, 0.29)):
        part.ring("paint", foot + tilt * z, tilt, r, 0.025, 20, 6)
    part.lathe("rust", head, tilt, [(0, 0.26), (0.05, 0.26), (0.08, 0.14), (0.3, 0.14), (0.38, 0)], 16)
    part.lathe("copper", foot + tilt * 1.95, tilt, [(0, 0.2), (0.05, 0.19), (0.2, 0.13), (0.3, 0.05)], 16)
    for y in (-0.55, 0.55):
        part.beams("timber", [((-1.05, y, 0.1), (1.05, y, 0.1), 0.26, 0.24)])
    # The anchor.
    ring, crown = Vector((-0.55, -1.1, 1.75)), Vector((-0.95, -1.95, 0.14))
    along = (crown - ring).normalized()
    part.rod("rust", ring, crown, 0.055, 0.085, 10)
    part.ring("rust", ring - along * 0.14, X, 0.14, 0.028, 18, 8)
    stock = along.cross(Vector(X)).normalized()
    part.rod("timber", ring + along * 0.22 - stock * 0.7, ring + along * 0.22 + stock * 0.7, 0.07, sides=8)
    for s in (-1, 1):
        arm = [crown + Vector(X) * s * 0.75 * t - along * 0.55 * t * t for t in (0.0, 0.25, 0.5, 0.75, 1.0)]
        part.cable("rust", arm, 0.07, 8, 3)
        tip = arm[-1]
        part.hull("rust", [tip + stock * 0.17 * k + Vector(X) * s * x - along * u for k in (-1, 1) for x, u in ((-0.3, -0.12), (-0.28, -0.17), (0.0, 0.0))] + [tip + Vector(X) * s * 0.06 - along * 0.14], 0.01)
    # Chain from the buoy, heaped beside it.
    links = [Vector((1.0 + 0.55 * math.cos(i * 0.62) * (1 - i / 40), -0.9 + 0.55 * math.sin(i * 0.62) * (1 - i / 40), 0.05 + 0.006 * i)) for i in range(30)]
    for i, (a, b) in enumerate(zip(links, links[1:])):
        way = (b - a).normalized()
        part.ring("rust", (a + b) / 2, Vector(Z) if i % 2 else way.cross(Vector(Z)), 0.13, 0.03, 10, 5)
    return part


def low_wall():
    """Four metres of whitewashed wall along X, with a stone coping."""
    part = Part("sea-wall", PALETTE)
    part.vary = 0.16
    part.box("footing", (0, 0, -0.45), (4.0, 0.62, 1.3), 0.02)
    part.box("white", (0, 0, 0.55), (4.0, 0.46, 0.8), 0.02)
    x = -2.0
    while x < 1.95:
        wide = min(part.random.uniform(0.5, 0.75), 2.0 - x)
        if 2.0 - x - wide < 0.3:
            wide = 2.0 - x
        part.box("stone", (x + wide / 2, 0, 1.0 + part.random.uniform(-0.01, 0.015)), (wide - 0.015, 0.62, 0.17), 0.03)
        x += wide
    return part


BUILDS = {"oil-store": store, "fog-horn": horn, "signal-mast": mast, "old-buoy": buoy, "sea-wall": low_wall}


def clear_panes(document):
    """Names the nodes, and makes the lantern's glass see-through."""
    for node in document["nodes"]:
        node["name"] = document["meshes"][node["mesh"]]["name"]
    for material in document["materials"]:
        if material["name"].startswith("panes"):
            material["alphaMode"] = "BLEND"
            material["pbrMetallicRoughness"]["baseColorFactor"] = [1, 1, 1, 0.16]
    lens = document["meshes"][0]["primitives"]
    assert len(lens) == 3 and document["materials"][lens[0]["material"]]["name"].startswith("lens")


def main():
    folder, only = arguments(__doc__)
    if only is None or "lighthouse" in only:
        reset()
        turning = finish_tiled(reflector(), folder, 512, 0.3, None)
        turning.location = (0, 0, FOCUS)
        export(OUT / "lighthouse.glb", [turning, finish_tiled(tower(), folder), finish_tiled(panes(), folder, 64)], clear_panes)
    for name, build in BUILDS.items():
        if only is None or name in only:
            reset()
            export(OUT / f"{name}.glb", [finish_tiled(build(), folder)])


if __name__ == "__main__":
    main()
