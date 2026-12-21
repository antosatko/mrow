"""Builds the farm's buildings in assets/props/ from scratch: the barn, the
farmhouse and the tall silo. One mesh each, standing on the origin, its front
facing -Y (the game's +Z). Their sizes match the colliders in
`places/layout.rs`.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_buildings.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_timber import courses, window  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)

PALETTE = {
    "red": Surface("timber", (0.44, 0.13, 0.09), 1.5, contrast=1.3),
    "red-dark": Surface("timber", (0.35, 0.1, 0.075), 1.3, contrast=1.3),
    "white": Surface("timber", (0.74, 0.72, 0.67), 1.4, contrast=0.8),
    "cream": Surface("timber", (0.77, 0.7, 0.55), 1.6, contrast=0.6),
    "trim": Surface("timber", (0.72, 0.7, 0.65), 1.4, contrast=0.8),
    "door": Surface("timber", (0.16, 0.27, 0.24), 1.2, contrast=1.0),
    "wood": Surface("timber", None, 1.3),
    "planks": Surface("timber", (0.46, 0.38, 0.29), 1.1, contrast=1.1),
    "shingles": Surface("timber", (0.36, 0.23, 0.18), 0.9, contrast=1.3),
    "stones": Surface("stones", (0.45, 0.43, 0.4), 1.6, contrast=1.3, bump=1.6),
    "concrete": Surface("concrete", (0.58, 0.56, 0.52), 1.8, contrast=1.3),
    "iron": Surface("steel", (0.2, 0.195, 0.19), 0.6, 0.6, 1.7, contrast=2.0),
    "zinc": Surface("steel", (0.6, 0.61, 0.62), 1.2, 0.55, 1.6, contrast=2.0),
    "roof": Surface("rust", None, 3.4, 0.3, 1.0),
    "glass": Surface("steel", (0.09, 0.12, 0.14), 1.0, 0.0, 0.14, bump=0.1),
    "rope": Surface("canvas", (0.6, 0.5, 0.34), 0.1),
    "lamp": Surface("rubber", (0.85, 0.8, 0.62), 0.3, 0.0, 0.4, contrast=0.2, bump=0.2),
}


def braced(part, centre, out, wide, tall, thick=0.07, frame=0.17):
    """A boarded door with a white frame and a cross, facing `out` (+-Y)."""
    centre = Vector(centre)
    put = lambda s, h, d=0.0: centre + Vector((s, out * d, h))
    n = max(round(wide / 0.24), 2)
    w, h = wide / 2, tall / 2
    face = (0, out, 0)
    part.beams("red-dark", [(put(-w + (i + 0.5) * wide / n, -h, thick / 2), put(-w + (i + 0.5) * wide / n, h, thick / 2), wide / n - 0.012, thick, face) for i in range(n)])
    e = frame / 2
    at = thick + 0.02
    bars = [(put(s * (w - e), -h, at), put(s * (w - e), h, at), frame, 0.045, face) for s in (-1, 1)]
    bars += [(put(-w + frame, z, at), put(w - frame, z, at), frame, 0.045, face) for z in (-h + e, h - e)]
    for low, high in ((-h, 0), (0, h)) if tall > wide * 1.3 else ((-h, h),):
        if low == 0:
            bars.append((put(-w + frame, 0, at), put(w - frame, 0, at), frame, 0.045, face))
        for s in (-1, 1):
            bars.append((put(-s * (w - frame), low + frame, at - 0.006 * (s + 1)), put(s * (w - frame), high - frame, at - 0.006 * (s + 1)), frame * 0.8, 0.035, face))
    part.beams("white", bars)


def lantern(part, x, y, z, out):
    """A tin shade on a bent arm."""
    part.cable("iron", [(x, y, z), (x, y + out * 0.25, z + 0.18), (x, y + out * 0.5, z + 0.12), (x, y + out * 0.55, z)], 0.018, 6, 4)
    part.lathe("iron", (x, y + out * 0.55, z + 0.02), (0, 0, -1), [(0, 0.04), (0.06, 0.07), (0.16, 0.2), (0.15, 0.19), (0.05, 0.05)], 14)
    part.ball("lamp", (x, y + out * 0.55, z - 0.1), 0.05, 5, 8)


def barn():
    part = Part("barn", PALETTE)
    part.vary = 0.2
    rnd = part.random
    w, d, base = 7.0, 5.0, 0.4
    eave, knee, ridge = (w, 5.0), (4.5, 8.4), (0.0, 10.4)

    def under(x):
        x = abs(x)
        (a, b) = (ridge, knee) if x < knee[0] else (knee, eave)
        return a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])

    part.box("stones", (0, 0, base / 2 - 0.05), (2 * w + 0.1, 2 * d + 0.1, base + 0.1), 0.02)
    outline = [(-w, base), (w, base), eave, knee, ridge, (-knee[0], knee[1]), (-w, eave[1])]
    part.hull("red-dark", [(x * 0.99, s * (d - 0.06), z - 0.02) for x, z in outline for s in (-1, 1)], 0)
    # Upright boards, none quite level with the next.
    count = 50
    each = 2 * w / count
    boards = []
    for i in range(count):
        x = -w + (i + 0.5) * each
        for s in (-1, 1):
            top = min(under(x - each / 2), under(x + each / 2)) - 0.02
            boards.append(((x, s * (d - 0.02 + rnd.uniform(0, 0.012)), base - rnd.uniform(0, 0.05)), (x, s * (d - 0.02), top), each - 0.014, 0.05, Y))
    count = 36
    each = 2 * d / count
    for i in range(count):
        y = -d + (i + 0.5) * each
        for s in (-1, 1):
            boards.append(((s * (w - 0.02 + rnd.uniform(0, 0.012)), y, base - rnd.uniform(0, 0.05)), (s * (w - 0.02), y, eave[1]), each - 0.014, 0.05, X))
    part.beams("red", boards)
    part.beams("white", [((s * (w - 0.05), t * (d + 0.025), base), (s * (w - 0.05), t * (d + 0.025), eave[1] - 0.05), 0.22, 0.05, Y) for s in (-1, 1) for t in (-1, 1)]
               + [((s * (w + 0.025), t * (d - 0.06), base), (s * (w + 0.025), t * (d - 0.06), eave[1]), 0.22, 0.05, X) for s in (-1, 1) for t in (-1, 1)])

    # Roof: sheets of tin with rolled seams, white boards along its ends.
    over = d + 0.42
    sheets = 16
    each = 2 * over / sheets
    for s in (-1, 1):
        low = Vector((s * (w + 0.36), 0, eave[1] - 0.49))
        mid, top = Vector((s * knee[0], 0, knee[1])), Vector((0, 0, ridge[1]))
        for a, b in ((low, mid), (mid, top)):
            normal = (b - a).cross(Vector(Y)).normalized()
            normal = normal if normal.z > 0 else -normal
            lift = normal * 0.09
            run = (b - a).normalized() * 0.06
            part.beams("wood", [(a + normal * 0.03 + Vector((0, y, 0)), b + normal * 0.03 + Vector((0, y, 0)), 0.1, 0.1, normal) for y in [-over + 0.06 + i * (2 * over - 0.12) / 10 for i in range(11)]])
            items, seams = [], []
            for i in range(sheets):
                y = Vector((0, -over + (i + 0.5) * each, 0))
                items.append((a - run + y + lift, b + run + y + lift, each - 0.004, 0.025, normal))
            for i in range(sheets + 1):
                y = Vector((0, -over + i * each, 0))
                seams.append((a - run + y + lift * 1.2, b + run + y + lift * 1.2, 0.024))
            part.beams("roof", items)
            part.rods("roof", seams, 6)
            part.beams("white", [(a + Vector((0, t * (over - 0.02), 0)) + normal * 0.0, b + Vector((0, t * (over - 0.02), 0)) + normal * 0.0, 0.05, 0.24, normal) for t in (-1, 1)])
    part.rods("zinc", [((0, -over, ridge[1] + 0.1), (0, over, ridge[1] + 0.1), 0.09)], 8)

    # Sliding doors on an iron rail, front and back.
    for out, wide in ((-1, 2.15), (1, 1.6)):
        y = out * (d + 0.04)
        for s in (-1, 1):
            braced(part, (s * (wide / 2 + 0.01), y, base - 0.2 + 1.85), out, wide, 3.7)
            part.beams("iron", [((s * wide * 0.5 + t * wide * 0.3, y + out * 0.13, 3.75), (s * wide * 0.5 + t * wide * 0.3, y + out * 0.13, 4.12), 0.07, 0.02, Y) for t in (-1, 1)])
        part.beams("iron", [((-wide * 1.85, y + out * 0.07, 4.08), (wide * 1.85, y + out * 0.07, 4.08), 0.12, 0.09)])
        part.beams("white", [((-wide * 1.95, y + out * 0.06, 4.25), (wide * 1.95, y + out * 0.06, 4.25), 0.2, 0.16)])
        for s in (-1, 1):
            part.rods("iron", [((s * 0.16, y + out * 0.16, 1.5), (s * 0.16, y + out * 0.16, 1.95), 0.018)], 6)
        # The loft door, and the beam that hoists hay to it.
        braced(part, (0, y, 6.75), out, 1.7, 1.75, frame=0.15)
        part.beams("white", [((s * 0.94, y + out * 0.02, 5.8), (s * 0.94, y + out * 0.02, 7.75), 0.14, 0.09, Y) for s in (-1, 1)] + [((-1.02, y + out * 0.03, 7.72), (1.02, y + out * 0.03, 7.72), 0.13, 0.15), ((-1.02, y + out * 0.05, 5.8), (1.02, y + out * 0.05, 5.8), 0.17, 0.1)])
    for x in (-4.7, 4.7):
        window(part, (x, -d - 0.03, 2.35), (0, -1, 0), 1.05, 1.25, (2, 3))
        window(part, (x, d + 0.03, 2.35), (0, 1, 0), 1.05, 1.25, (2, 3))
        lantern(part, x * 0.98, -d, 3.55, -1)
    for y in (-2.9, 0, 2.9):
        for s in (-1, 1):
            window(part, (s * (w + 0.03), y, 2.5), (s, 0, 0), 1.0, 1.0)
    part.beams("wood", [((0, -d + 0.5, 9.0), (0, -d - 1.25, 9.0), 0.17, 0.22)])
    part.lathe("iron", (-0.04, -d - 1.05, 8.72), X, [(0, 0.13), (0.02, 0.13), (0.03, 0.1), (0.05, 0.1), (0.06, 0.13), (0.08, 0.13)], 16)
    part.rods("iron", [((0, -d - 1.05, 8.72), (0, -d - 1.05, 8.92), 0.014)], 6)
    part.cable("rope", [(0, -d - 1.17, 8.72), (0, -d - 1.18, 7.8), (0.02, -d - 1.15, 6.9)], 0.018, 6, 3)
    part.ring("iron", (0.02, -d - 1.15, 6.82), X, 0.07, 0.014, 12, 6)

    # A louvred cupola with a weathervane.
    z = ridge[1] - 0.3
    part.box("white", (0, 0, z + 0.25), (1.35, 1.35, 0.7), 0.02)
    part.box("red-dark", (0, 0, z + 1.0), (1.0, 1.0, 0.95), 0)
    part.beams("white", [((a * 0.53, b * 0.53, z + 0.6), (a * 0.53, b * 0.53, z + 1.5), 0.14, 0.14) for a in (-1, 1) for b in (-1, 1)])
    slats = []
    for i in range(6):
        h = z + 0.72 + i * 0.13
        for s in (-1, 1):
            slats.append(((-0.46, s * 0.53, h), (0.46, s * 0.53, h), 0.1, 0.02, (0, s * 0.7, 0.7)))
            slats.append(((s * 0.53, -0.46, h), (s * 0.53, 0.46, h), 0.1, 0.02, (s * 0.7, 0, 0.7)))
    part.beams("white", slats)
    part.hull("roof", [(a * 0.85, b * 0.85, z + 1.48) for a in (-1, 1) for b in (-1, 1)] + [(a * 0.85, b * 0.85, z + 1.55) for a in (-1, 1) for b in (-1, 1)] + [(0, 0, z + 2.2)], 0.01)
    part.rods("iron", [((0, 0, z + 2.1), (0, 0, z + 3.2), 0.02, 0.012), ((-0.35, 0, z + 2.6), (0.35, 0, z + 2.6), 0.01), ((0, -0.35, z + 2.6), (0, 0.35, z + 2.6), 0.01), ((-0.4, 0.2, z + 3.0), (0.4, -0.2, z + 3.0), 0.014)], 6)
    part.ball("iron", (0, 0, z + 2.35), 0.07, 5, 8)
    part.hull("iron", [Vector((0.4, -0.2, z + 3.0)) + Vector(p) for p in ((0.14, -0.07, 0), (-0.02, 0.01, 0.08), (-0.02, 0.01, -0.08), (0, 0.01, 0))], 0)
    part.hull("iron", [Vector((-0.4, 0.2, z + 3.0)) + Vector(p) for p in ((-0.16, 0.08, 0.12), (-0.16, 0.08, -0.12), (0.12, -0.06, 0), (-0.1, 0.06, 0))], 0)
    return part


def farmhouse():
    part = Part("farmhouse", PALETTE)
    part.vary = 0.1
    w, d, base, wall, ridge = 4.0, 3.5, 0.45, 4.0, 7.2
    part.box("stones", (0, 0, base / 2 - 0.05), (2 * w + 0.12, 2 * d + 0.12, base + 0.1), 0.02)
    part.hull("cream", [(s * (w - 0.04), t * (d - 0.04), z) for s in (-1, 1) for t in (-1, 1) for z in (base, wall)] + [(s * (w - 0.04), 0, ridge - 0.05) for s in (-1, 1)], 0)
    # Lapped siding: each board leans out over the one below.
    rows = []
    row = 0.19
    z = base
    while z < ridge - 0.3:
        if z < wall - 0.05:
            for s in (-1, 1):
                rows.append(((-w, s * (d - 0.005), z + row / 2), (w, s * (d - 0.005), z + row / 2), row + 0.02, 0.03, (0, s, 0.16)))
        reach = d if z + row < wall else d * (ridge - z - row) / (ridge - wall)
        for s in (-1, 1):
            rows.append(((s * (w - 0.005), -reach, z + row / 2), (s * (w - 0.005), reach, z + row / 2), row + 0.02, 0.03, (s, 0, 0.16)))
        z += row
    # Short boards, so that each is shaded by what is near it.
    boards = []
    for i, (a, b, *rest) in enumerate(rows):
        a, b = Vector(a), Vector(b)
        n = max(round((b - a).length / 0.9), 1)
        cuts = [0, *[(k + 0.5 * (i // 2 % 2)) / n for k in range(1, n)], 1]
        boards += [(a.lerp(b, t), a.lerp(b, u), *rest) for t, u in zip(cuts, cuts[1:])]
    part.beams("cream", boards)
    part.beams("white", [((s * (w - 0.04), t * (d + 0.03), base), (s * (w - 0.04), t * (d + 0.03), wall), 0.17, 0.04, Y) for s in (-1, 1) for t in (-1, 1)]
               + [((s * (w + 0.03), t * (d - 0.03), base), (s * (w + 0.03), t * (d - 0.03), wall), 0.17, 0.04, X) for s in (-1, 1) for t in (-1, 1)])

    # Roof, with its boards and gutters.
    slope = (ridge - wall) / d
    out = 0.42
    for s in (-1, 1):
        low, high = (s * (d + out), wall - out * slope + 0.1), (0, ridge + 0.1)
        part.beams("wood", [((0, *low), (0, *high), 2 * w + 0.7, 0.06, (0, s * slope, 1))])
        courses(part, "shingles", low, high, -w - 0.37, w + 0.37)
        part.beams("white", [((t * (w + 0.36), low[0], low[1] - 0.05), (t * (w + 0.36), 0, ridge + 0.05), 0.05, 0.22, (0, s * slope, 1)) for t in (-1, 1)])
        part.beams("white", [((-w - 0.36, low[0], low[1] - 0.05), (w + 0.36, low[0], low[1] - 0.05), 0.04, 0.2)])
        part.rods("zinc", [((-w - 0.38, low[0] + s * 0.07, low[1] - 0.03), (w + 0.38, low[0] + s * 0.07, low[1] - 0.03), 0.06)], 8)
        part.cable("zinc", [(w + 0.2, low[0] + s * 0.07, low[1] - 0.05), (w + 0.12, s * (d + 0.1), low[1] - 0.35), (w + 0.1, s * (d + 0.08), 2), (w + 0.1, s * (d + 0.08), 0.2)], 0.04, 8, 4)
    part.beams("shingles", [((-w - 0.38, 0, ridge + 0.17), (w + 0.38, 0, ridge + 0.17), 0.3, 0.06)])

    # Chimney.
    part.box("stones", (2.3, 1.1, 6.95), (0.75, 0.75, 2.6), 0.02)
    part.box("concrete", (2.3, 1.1, 8.3), (0.95, 0.95, 0.14), 0.02)
    part.tube("iron", (2.3, 1.1, 8.3), (2.3, 1.1, 8.65), 0.15, 0.12, 14)

    # Windows, the front ones with shutters.
    f = d + 0.03
    for x in (-2.55, 2.55):
        window(part, (x, -f, 1.95), (0, -1, 0), 1.0, 1.35, (2, 2))
        part.beams("door", [((x + t * 0.8, -f - 0.02, 1.25), (x + t * 0.8, -f - 0.02, 2.65), 0.4, 0.05, Y) for t in (-1, 1)])
        part.beams("door", [((x + t * 0.8 - 0.17, -f - 0.055, 1.33 + i * 0.105), (x + t * 0.8 + 0.17, -f - 0.055, 1.33 + i * 0.105), 0.07, 0.015, (0, -1, 0.6)) for t in (-1, 1) for i in range(13)])
        window(part, (x * 0.85, f, 1.95), (0, 1, 0), 1.0, 1.3)
    for s in (-1, 1):
        for y in (-1.7, 1.7):
            window(part, (s * (w + 0.03), y, 1.95), (s, 0, 0), 1.0, 1.3)
        window(part, (s * (w + 0.03), 0, 4.75), (s, 0, 0), 0.95, 1.15)
    # Doors.
    for out_, x in ((-1, 0), (1, 0)):
        y = out_ * f
        part.beams("door", [((x + (i - 1.5) * 0.24, y, base), (x + (i - 1.5) * 0.24, y, 2.5), 0.232, 0.06, Y) for i in range(4)])
        part.beams("glass", [((x, y + out_ * 0.03, 1.75), (x, y + out_ * 0.03, 2.3), 0.55, 0.02, Y)])
        part.beams("white", [((x + s * 0.56, y + out_ * 0.03, base), (x + s * 0.56, y + out_ * 0.03, 2.66), 0.14, 0.09, Y) for s in (-1, 1)] + [((x - 0.7, y + out_ * 0.04, 2.6), (x + 0.7, y + out_ * 0.04, 2.6), 0.12, 0.16)])
        part.ball("iron", (x + 0.38, y + out_ * 0.07, 1.4), 0.04, 5, 8)

    # The porch, its steps to the left of the middle.
    edge = -d - 1.35
    deck = 0.42
    n = 34
    part.beams("planks", [((-w + (i + 0.5) * 2 * w / n, -d, deck), (-w + (i + 0.5) * 2 * w / n, edge, deck), 2 * w / n - 0.012, 0.05) for i in range(n)])
    part.beams("white", [((-w, edge + 0.03, deck - 0.12), (w, edge + 0.03, deck - 0.12), 0.05, 0.2), *[((s * (w - 0.03), -d, deck - 0.12), (s * (w - 0.03), edge, deck - 0.12), 0.05, 0.2) for s in (-1, 1)]])
    part.beams("wood", [((x, edge + 0.15, -0.1), (x, edge + 0.15, deck - 0.03), 0.16, 0.16) for x in (-3.8, -1.3, 1.3, 3.8)])
    posts = (-w + 0.1, -1.6, 1.0, w - 0.1)
    top = 2.72
    part.beams("white", [((x, edge + 0.12, deck), (x, edge + 0.12, top), 0.13, 0.13) for x in posts] + [((-w, edge + 0.12, top + 0.05), (w, edge + 0.12, top + 0.05), 0.13, 0.17)])
    part.beams("white", [((x + s * 0.02, edge + 0.12, top - 0.38), (x + s * 0.36, edge + 0.12, top), 0.06, 0.07, Y) for x in posts for s in (-1, 1) if abs(x + s * 0.3) < w])
    low, high = (edge - 0.2, top + 0.1), (-d, 3.32)
    part.beams("wood", [((0, *low), (0, *high), 2 * w + 0.3, 0.05, (0, -0.35, 1))])
    courses(part, "shingles", low, high, -w - 0.17, w + 0.17)
    rails, pickets = [], []
    for a, b in ((posts[1], posts[2]), (posts[2], posts[3])):
        rails += [((a, edge + 0.12, h), (b, edge + 0.12, h), 0.07, 0.06) for h in (deck + 0.15, deck + 0.85)]
        k = round((b - a) / 0.13)
        pickets += [((a + (b - a) * (i + 0.5) / k, edge + 0.12, deck + 0.15), (a + (b - a) * (i + 0.5) / k, edge + 0.12, deck + 0.85), 0.035, 0.035) for i in range(k)]
    for s in (-1, 1):
        x = s * (w - 0.1)
        rails += [((x, -d, h), (x, edge + 0.12, h), 0.07, 0.06) for h in (deck + 0.15, deck + 0.85)]
        pickets += [((x, -d - 0.12 - i * 0.13, deck + 0.15), (x, -d - 0.12 - i * 0.13, deck + 0.85), 0.035, 0.035) for i in range(9)]
    part.beams("white", rails + pickets)
    part.beams("planks", [((-3.5, edge - 0.15 - 0.27 * i, deck - 0.14 * (i + 1)), (-2.0, edge - 0.15 - 0.27 * i, deck - 0.14 * (i + 1)), 0.29, 0.05) for i in range(2)])
    part.beams("wood", [((x, edge, deck - 0.12), (x, edge - 0.6, -0.1), 0.06, 0.2) for x in (-3.4, -2.1)])
    lantern(part, 0.95, -f, 2.25, -1)
    # A bench by the door.
    part.beams("planks", [((1.6, -d - 0.25 - i * 0.12, 0.88), (3.3, -d - 0.25 - i * 0.12, 0.88), 0.11, 0.035) for i in range(4)] + [((1.6, -d - 0.14, 1.1 + i * 0.14), (3.3, -d - 0.14, 1.1 + i * 0.14), 0.11, 0.03, Y) for i in range(3)])
    part.beams("wood", [((x, -d - y, deck), (x, -d - y, 0.87 if y > 0.2 else 1.46), 0.06, 0.06) for x in (1.75, 3.15) for y in (0.17, 0.6)])
    return part


def tall_silo():
    """Concrete staves held by hoops, under a ribbed tin dome."""
    part = Part("tall-silo", PALETTE)
    part.vary = 0.16
    r, tall, staves = 2.2, 10.9, 28
    part.lathe("concrete", (0, 0, -0.1), Z, [(0, r + 0.18), (0.35, r + 0.18), (0.4, r + 0.1), (0.4, 0)], 36)
    part.lathe("concrete", (0, 0, 0), Z, [(0, r - 0.09), (tall, r - 0.09)], staves)
    items = []
    for i in range(staves):
        a = math.tau * i / staves
        out = Vector((math.cos(a), math.sin(a), 0))
        z, step = 0.2, 1.53
        if i % 2:
            items.append((out * (r - 0.06) + Vector((0, 0, z)), out * (r - 0.06) + Vector((0, 0, z + step / 2)), math.tau * r / staves - 0.008, 0.1, out))
            z += step / 2
        while z < tall - 0.05:
            top = min(z + step, tall)
            items.append((out * (r - 0.06) + Vector((0, 0, z + 0.008)), out * (r - 0.06) + Vector((0, 0, top)), math.tau * r / staves - 0.008, 0.1, out))
            z = top
    part.beams("concrete", items)
    z = 0.5
    while z < tall:
        part.ring("iron", (0, 0, z), Z, r + 0.02, 0.018, 48, 5)
        a = 2.2 + z * 1.7
        out, along = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
        part.beams("iron", [(out * (r + 0.04) - along * 0.11 + Vector((0, 0, z)), out * (r + 0.04) + along * 0.11 + Vector((0, 0, z)), 0.07, 0.06)])
        z += 0.45 + z * 0.035
    # The dome.
    rise = 1.75
    curve = [(rise * math.sin(t * math.pi / 2 / 8), (r + 0.1) * math.cos(t * math.pi / 2 / 8)) for t in range(8)]
    part.lathe("zinc", (0, 0, tall), Z, [(-0.12, r + 0.1), *curve, (rise, 0.2), (rise + 0.02, 0)], 40, smooth=60)
    ribs = []
    for i in range(20):
        a = math.tau * i / 20
        line = [Vector((c * math.cos(a), c * math.sin(a), tall + h + 0.01)) for h, c in [*curve, (rise, 0.2)]]
        ribs += [(p, q, 0.022) for p, q in zip(line, line[1:])]
    part.rods("zinc", ribs, 5)
    part.lathe("roof", (0, 0, tall + rise - 0.05), Z, [(0, 0.26), (0.3, 0.26), (0.32, 0.36), (0.5, 0.05), (0.5, 0)], 16)
    # The chute up its front, with hatches, and a ladder beside it.
    y = -r - 0.02
    part.hull("zinc", [(x, y + 0.1, z) for x in (-0.42, 0.42) for z in (1.9, tall + 0.35)] + [(x, y - 0.42, z) for x in (-0.3, 0.3) for z in (1.9, tall + 0.1)], 0.03)
    part.beams("roof", [((-0.4, y - 0.18, z), (0.4, y - 0.18, z), 0.56, 0.05) for z in (1.92, 4.2, 6.5, 8.8)])
    for z in (3.05, 5.35, 7.65):
        part.box("zinc", (0, y - 0.43, z), (0.44, 0.04, 0.6), 0.01)
        part.rods("iron", [((-0.12, y - 0.47, z - 0.1), (0.12, y - 0.47, z - 0.1), 0.014)], 6)
    side = [(math.cos(a) * (r + 0.2), math.sin(a) * (r + 0.2)) for a in (-1.12, -1.31)]
    rungs = [((*side[0], z), (*side[1], z), 0.014) for z in [0.6 + i * 0.3 for i in range(35)]]
    rails = [((*p, 0.3), (*p, tall + 0.6), 0.024) for p in side]
    ties = [((*p, z), (p[0] * 0.9, p[1] * 0.9, z), 0.016) for p in side for z in (1, 3.2, 5.4, 7.6, 9.8)]
    part.rods("iron", rungs + rails + ties, 6)
    # A filler pipe up the back, over the dome.
    part.cable("zinc", [(0.6, r + 0.25, 0.4), (0.6, r + 0.25, 4), (0.6, r + 0.25, tall - 0.4), (0.5, r - 0.1, tall + 1.0), (0.2, 0.9, tall + rise + 0.25), (0, 0.2, tall + rise + 0.2)], 0.1, 10, 5)
    part.rod("iron", (0.6, r + 0.25, 0.1), (0.6, r + 0.25, 0.5), 0.14)
    part.beams("iron", [((0.6, r - 0.05, z), (0.6, r + 0.28, z), 0.26, 0.05) for z in (2, 5, 8)])
    return part


BUILDS = {"barn": barn, "farmhouse": farmhouse, "tall-silo": tall_silo}


def main():
    folder, only = arguments(__doc__)
    for name, build in BUILDS.items():
        if only is None or name in only:
            reset()
            export(OUT / f"{name}.glb", [finish_tiled(build(), folder, occlusion=1.0)])


main()
