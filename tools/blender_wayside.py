"""Builds what stands along the sea road over the Spires, in assets/props/
from scratch: lanterns, rune stones, cairns, a shrine and a boat drawn up on
the shore. Each is one mesh with its foot at the origin and the side it turns
to the road facing +X (`terrain/spires/wayside.rs` places them). All its
looks are in baked textures; the glass of a lantern is a material of its own,
the first, which the game lights up.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_wayside.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_surfaces as surfaces  # noqa: E402
from blender_kit import Part, arguments, export, finish_baked, reset, solid  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

ASSETS = Path(__file__).resolve().parent.parent / "assets"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)

PALETTE = {
    "iron": Surface("steel", (0.1, 0.11, 0.115), 0.6, 0.5, 1.7, contrast=1.3, wear=0.5, bare=(0.3, 0.25, 0.2)),
    "copper": Surface("rust", (0.24, 0.42, 0.37), 0.7, 0.3, 1.0, contrast=1.1, wear=0.7, bare=(0.45, 0.26, 0.14)),
    "timber": Surface("timber", (0.4, 0.37, 0.33), 0.9, contrast=1.4, bump=1.5, wear=0.4, bare=(0.56, 0.52, 0.46), bare_metal=0.0),
    "tarred": Surface("timber", (0.2, 0.15, 0.115), 0.9, contrast=1.4, bump=1.4, wear=0.5, bare=(0.42, 0.33, 0.25), bare_metal=0.0),
    "red": Surface("timber", (0.42, 0.13, 0.085), 0.9, contrast=1.2, bump=1.2, wear=0.9, bare=(0.46, 0.41, 0.35), bare_metal=0.0),
    "stone": Surface("concrete", (0.47, 0.48, 0.48), 1.1, contrast=1.8, bump=1.8, wear=0.3, bare=(0.62, 0.62, 0.6), bare_metal=0.0),
    "slate": Surface("concrete", (0.33, 0.36, 0.38), 0.9, contrast=1.9, bump=2.0, wear=0.4, bare=(0.52, 0.55, 0.56), bare_metal=0.0),
    "moss": Surface("grain", (0.25, 0.34, 0.12), 0.35, contrast=1.8, bump=2.5),
    "bone": Surface("concrete", (0.72, 0.67, 0.55), 0.5, rough=0.7, contrast=1.3, bump=1.0, grime=0.8),
    "rope": Surface("canvas", (0.55, 0.45, 0.3), 0.12, contrast=1.3),
    # What fills a carving: old red paint.
    "dark": Surface("grain", (0.62, 0.17, 0.09), 0.5, contrast=1.0, grime=0.05),
}
GLASS = Surface("concrete", (1.0, 0.66, 0.3), 0.5, rough=0.5, contrast=0.7, bump=0.5)

# The strokes of runes in a box 1 high, from the left edge.
RUNES = {
    "f": [(0, 0, 0, 1), (0, 0.5, 0.42, 0.78), (0, 0.74, 0.42, 1.02)],
    "u": [(0, 0, 0, 1), (0, 1, 0.45, 0.68), (0.45, 0.68, 0.45, 0)],
    "a": [(0, 0, 0, 1), (0, 1, 0.42, 0.76), (0, 0.72, 0.42, 0.48)],
    "r": [(0, 0, 0, 1), (0, 1, 0.4, 0.76), (0.4, 0.76, 0, 0.52), (0, 0.52, 0.42, 0)],
    "w": [(0, 0, 0, 1), (0, 1, 0.38, 0.78), (0.38, 0.78, 0, 0.56)],
    "h": [(0, 0, 0, 1), (0.45, 0, 0.45, 1), (0, 0.66, 0.45, 0.38)],
    "n": [(0.2, 0, 0.2, 1), (0, 0.64, 0.42, 0.4)],
    "i": [(0, 0, 0, 1)],
    "s": [(0.36, 1, 0, 0.7), (0, 0.7, 0.36, 0.38), (0.36, 0.38, 0, 0)],
    "t": [(0.24, 0, 0.24, 1), (0.24, 1, 0, 0.72), (0.24, 1, 0.48, 0.72)],
    "e": [(0, 0, 0, 1), (0.48, 0, 0.48, 1), (0, 1, 0.24, 0.74), (0.24, 0.74, 0.48, 1)],
    "m": [(0, 0, 0, 1), (0.5, 0, 0.5, 1), (0, 1, 0.5, 0.6), (0.5, 1, 0, 0.6)],
    "l": [(0, 0, 0, 1), (0, 1, 0.38, 0.74)],
    "k": [(0, 0, 0, 1), (0, 0.45, 0.4, 0.85)],
    "g": [(0, 0, 0.5, 1), (0.5, 0, 0, 1)],
    "o": [(0, 0, 0.38, 0.5), (0.45, 0, 0.07, 0.5), (0.38, 0.5, 0.22, 0.95), (0.07, 0.5, 0.22, 0.95)],
}


def boulder(part, surface, centre, size, turn=0.0):
    """A rounded stone of the given half sizes."""
    rnd = part.random
    points = []
    for i in range(26):
        z = 1 - 2 * (i + 0.5) / 26
        a = i * 2.39996
        r = math.sqrt(1 - z * z)
        out = Vector((r * math.cos(a), r * math.sin(a), z)) * rnd.uniform(0.86, 1.08)
        points.append(Vector(centre) + Matrix.Rotation(turn, 3, "Z") @ Vector((out.x * size[0], out.y * size[1], out.z * size[2])))
    part.hull(surface, points, min(size) * 0.22)


def footing(part, radius, count, size=0.17):
    """Stones packed round the foot of a post."""
    rnd = part.random
    for i in range(count):
        a = math.tau * (i + rnd.uniform(-0.2, 0.2)) / count
        s = size * rnd.uniform(0.75, 1.25)
        boulder(part, rnd.choice(("stone", "slate")), (radius * math.cos(a), radius * math.sin(a), s * 0.35), (s * 1.15, s * 0.9, s * 0.72), a)
    part.ball("moss", (radius * 0.75, -radius * 0.5, 0.0), 0.15, 5, 9, 0.5)


def dragon(part, surface, points, thick):
    """A carved beam along `points` ending in a dragon's head, which looks
    along X."""
    points = [Vector(p) for p in points]
    for i, (a, b) in enumerate(zip(points, points[1:])):
        w = thick * (1 - 0.45 * i / (len(points) - 1))
        n = thick * (1 - 0.45 * (i + 1) / (len(points) - 1))
        side = Vector(Y)
        up = (b - a).normalized().cross(side)
        ends = []
        for p, r in ((a, w), (b, n)):
            ends += [p + side * r * 0.5 * s + up * r * 0.62 * t for s in (-1, 1) for t in (-1, 1)]
        part.hull(surface, ends, thick * 0.12)
    tip = points[-1]
    s = thick * 1.15
    at = lambda x, y, z: tip + Vector((x * s, y * s, z * s))
    part.hull(surface, [at(x, y, z) for x, y, z in ((-0.5, -0.36, -0.3), (-0.5, 0.36, -0.3), (-0.4, -0.34, 0.5), (-0.4, 0.34, 0.5), (0.5, -0.32, 0.42), (0.5, 0.32, 0.42), (1.35, -0.15, 0.12), (1.35, 0.15, 0.12), (1.3, -0.12, 0.34), (1.3, 0.12, 0.34), (0.3, -0.3, 0.0), (0.3, 0.3, 0.0))], s * 0.08)
    part.hull(surface, [at(x, y, z) for x, y, z in ((-0.3, -0.24, -0.3), (-0.3, 0.24, -0.3), (0.1, -0.24, 0.0), (0.1, 0.24, 0.0), (1.1, -0.1, -0.22), (1.1, 0.1, -0.22), (1.0, -0.1, -0.36), (1.0, 0.1, -0.36))], s * 0.06)
    for y in (-1, 1):
        part.hull(surface, [at(-0.45, y * 0.3, 0.3), at(-0.1, y * 0.34, 0.45), at(-0.2, y * 0.2, 0.5), at(-1.15, y * 0.42, 0.85)], s * 0.03)
        part.ball("iron", at(0.3, y * 0.29, 0.3), 0.1 * s, 4, 7)


def tooth(part, surface, root, way, long, thick, curl=(0, 0, 0)):
    """A fang from `root` along `way`, bending toward `curl`."""
    root, way, curl = Vector(root), Vector(way).normalized(), Vector(curl)
    count, sides = 7, 9
    rows, side = [], way.orthogonal().normalized()
    for i in range(count):
        t = i / (count - 1)
        at = root + way * long * t + curl * long * t * t * 0.6
        along = (way + curl * 1.2 * t).normalized()
        side = (side - along * side.dot(along)).normalized()
        up = along.cross(side)
        r = thick * (1 - t) ** 0.7 + 0.004
        rows.append([at + (side * math.cos(math.tau * k / sides) + up * math.sin(math.tau * k / sides)) * r for k in range(sides)])
    skin(part, surface, rows)


def skin(part, surface, rows, smooth=50):
    """A closed tube through rings of points."""
    bm = bmesh.new()
    rings = [[bm.verts.new(p) for p in row] for row in rows]
    n = len(rows[0])
    for a, b in zip(rings, rings[1:]):
        for k in range(n):
            bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1])
    part._add(bm, surface, smooth=smooth)


def lantern(part, glass, foot, radius, tall, sides=6):
    """A glazed iron lantern with a copper roof; the glass goes to `glass`."""
    foot = Vector(foot)
    ring = lambda r, z: [foot + Vector((r * math.cos(math.tau * i / sides), r * math.sin(math.tau * i / sides), z)) for i in range(sides)]
    part.lathe("iron", foot, Z, [(0, radius * 0.7), (0.02, radius * 1.12), (0.05, radius * 1.12), (0.06, radius * 0.9)], sides * 2)
    glass.hull("glass", ring(radius * 0.8, 0.05) + ring(radius * 0.92, tall * 0.5) + ring(radius * 0.8, tall), 0.0)
    low, mid, top = ring(radius * 0.88, 0.05), ring(radius * 1.0, tall * 0.5), ring(radius * 0.88, tall)
    bars = [(low[i], mid[i], radius * 0.05) for i in range(sides)] + [(mid[i], top[i], radius * 0.05) for i in range(sides)]
    bars += [(mid[i], mid[(i + 1) % sides], radius * 0.035) for i in range(sides)]
    part.rods("iron", bars, 6)
    part.lathe("copper", foot + Vector((0, 0, tall - 0.01)), Z, [(0, radius * 0.9), (0, radius * 1.45), (radius * 0.12, radius * 1.42), (radius * 0.5, radius * 0.85), (radius * 1.0, radius * 0.42), (radius * 1.15, radius * 0.46), (radius * 1.3, radius * 0.3), (radius * 1.7, 0.0)], sides * 2, 0.0, 30)
    return foot + Vector((0, 0, tall + radius * 1.6))


def sea_lantern():
    part, glass = Part("sea-lantern", PALETTE), Part("glass", {"glass": GLASS})
    lean = lambda z: (-0.02 * z, 0, z)
    part.hull("timber", [(x * w + lean(z)[0], y * w, z) for z, w in ((-0.5, 0.115), (1.2, 0.1), (3.02, 0.075)) for x in (-1, 1) for y in (-1, 1)], 0.018)
    part.lathe("iron", (-0.02, 0, 0.95), Z, [(0, 0.14), (0.0, 0.155), (0.06, 0.155), (0.06, 0.14)], 4)
    # The arm, its brace and its carved end.
    dragon(part, "timber", [(-0.5, 0, 2.86), (-0.05, 0, 2.94), (0.5, 0, 3.0), (0.74, 0, 3.07), (0.88, 0, 3.22), (0.9, 0, 3.4)], 0.135)
    part.beams("timber", [((-0.04, 0, 2.2), (0.36, 0, 2.93), 0.07, 0.075, X)])
    part.ring("rope", (-0.05, 0, 2.94), (1, 0, 0.1), 0.105, 0.018, 16, 6)
    part.ring("rope", (-0.01, 0, 2.94), (1, 0, 0.1), 0.105, 0.018, 16, 6)
    part.ring("rope", (-0.055, 0, 2.8), Z, 0.115, 0.016, 16, 6)
    hook = lantern(part, glass, (0.62, 0, 2.31), 0.15, 0.33)
    for i in range(3):
        z = 2.99 - i * 0.045
        part.ring("iron", (0.62, 0, z - 0.03), X if i % 2 else Y, 0.022, 0.006, 10, 5)
    part.rod("iron", hook - Vector((0, 0, 0.03)), (0.62, 0, 2.88), 0.008, sides=6)
    footing(part, 0.3, 7)
    footing(part, 0.2, 3, 0.14)
    return part, glass, 512


def parapet_lantern():
    part, glass = Part("parapet-lantern", PALETTE), Part("glass", {"glass": GLASS})
    part.box("stone", (0, 0, 0.12), (0.5, 0.5, 0.26), 0.03, taper=0.88)
    part.box("stone", (0, 0, 0.29), (0.34, 0.34, 0.12), 0.025, taper=0.9)
    top = lantern(part, glass, (0, 0, 0.34), 0.16, 0.42)
    part.ring("iron", top + Vector((0, 0, 0.01)), X, 0.035, 0.009, 12, 6)
    for i in range(4):
        a = math.tau * (i + 0.5) / 4
        d = Vector((math.cos(a), math.sin(a), 0))
        part.cable("iron", [d * 0.2 + Vector((0, 0, 0.22)), d * 0.235 + Vector((0, 0, 0.36)), d * 0.185 + Vector((0, 0, 0.46))], 0.012, 6, 4)
    part.ball("moss", (0.17, 0.16, 0.21), 0.07, 4, 8, 0.4)
    return part, glass, 512


def stroke(face, a, b, width):
    """A cut into the plane x = `face` along a line from `a` to `b`."""
    a, b = Vector(a), Vector(b)
    along = (b - a).normalized() * width * 0.35
    side = Vector((-along.y, along.x)).normalized() * width / 2
    a, b = a - along, b + along
    return solid([tuple(p) for p in (a + side, b + side, b - side, a - side)], 0, face - 0.016, face + 0.05)


def rune_stone(name, words, half, tall, lean, serpent):
    """A raised stone carved on its face, runes in a band round its edge."""

    def build():
        part = Part(name, PALETTE)
        rnd = part.random
        face = 0.15
        count = 22
        ragged = [rnd.uniform(0.93, 1.05) for _ in range(count)]

        def edge(t):
            """The outline, from the left foot over the top to the right."""
            a = math.pi * (1 - t)
            c, s = math.cos(a), math.sin(a)
            y = half * (1 if c > 0 else -1) * abs(c) ** 0.55
            return Vector((y * (1.0 + 0.12 * s), tall * s**0.62 + lean * s * y))

        rim = [edge(i / (count - 1)) * ragged[i] for i in range(count)]
        rim = [Vector((rim[0].x, -0.55))] + rim + [Vector((rim[-1].x, -0.55))]
        middle = Vector((0, tall * 0.42))
        bm = bmesh.new()
        rings = []
        for x, inset in ((-0.19, 0.8), (-0.13, 0.97), (0.02, 1.02), (0.1, 0.99), (face, 0.93)):
            wobble = 0 if x == face else 0.018
            rings.append([bm.verts.new((x + rnd.uniform(-wobble, wobble), *(middle + (p - middle) * inset * rnd.uniform(0.99, 1.01)))) for p in rim])
        for a, b in zip(rings, rings[1:]):
            for i in range(len(rim)):
                j = (i + 1) % len(rim)
                bm.faces.new((a[i], a[j], b[j], b[i]))
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
        # The band: two lines round the face, runes between them.
        cuts = []
        line = lambda t, inset: middle + (edge(t) - middle) * inset
        ts = [0.07 + 0.86 * i / 26 for i in range(27)]
        for inset in (0.84, 0.62):
            points = [line(t, inset) for t in ts]
            cuts += [stroke(face, a, b, 0.017) for a, b in zip(points, points[1:])]
        spots = [0.09 + 0.82 * (i + 0.2) / len(words) for i in range(len(words))]
        for t, letter in zip(spots, words):
            if letter == " ":
                continue
            foot, head = line(t, 0.65), line(t, 0.81)
            up = head - foot
            on = (line(t + 0.01, 0.65) - foot).normalized() * up.length * 0.8
            put = lambda x, y: foot + on * x + up * y
            cuts += [stroke(face, put(x0, y0), put(x1, y1), 0.015) for x0, y0, x1, y1 in RUNES[letter]]
        cuts += [stroke(face, a, b, 0.02) for a, b in serpent(middle, half, tall)]
        part._add(bm, "stone", 0, smooth=38, cuts=cuts)
        for i in range(5):
            a = rnd.uniform(0, math.tau)
            boulder(part, "slate", (0.3 * math.cos(a), half * 1.0 * math.sin(a), 0.03), (0.16, 0.14, 0.1), a)
        part.ball("moss", (0.14, -half * 0.75, -0.02), 0.17, 5, 10, 0.55)
        part.ball("moss", (-0.03, half * 0.1, tall * 0.965), 0.11, 5, 10, 0.4)
        return part, None, 1024

    return build


def ship(middle, half, tall):
    """A longship under sail."""
    w, y0, z0 = half * 0.42, middle.x, middle.y - 0.12
    keel = [Vector((y0 + w * x, z0 + 0.34 * abs(x) ** 3.2)) for x in [i / 5 - 1 for i in range(11)]]
    deck = [p + Vector((0, 0.1)) for p in keel[1:-1]]
    lines = list(zip(keel, keel[1:])) + list(zip(deck, deck[1:]))
    mast, top = Vector((y0, z0 + 0.1)), Vector((y0, z0 + 0.62))
    sail = [Vector((y0 - w * 0.6, z0 + 0.55)), Vector((y0 + w * 0.6, z0 + 0.55)), Vector((y0 + w * 0.7, z0 + 0.22)), Vector((y0 - w * 0.7, z0 + 0.22))]
    return lines + [(mast, top)] + list(zip(sail, sail[1:] + sail[:1]))


def knot(middle, half, tall):
    """A serpent wound into a figure of eight."""
    n = 40
    at = lambda i, r: middle + Vector((half * 0.36 * r * math.sin(math.tau * 2 * i / n), tall * 0.24 * r * math.sin(math.tau * i / n)))
    return [(at(i, r), at(i + 1, r)) for r in (1.0, 0.8) for i in range(n)]


def sun(middle, half, tall):
    """A sun wheel."""
    n, r = 20, half * 0.42
    at = lambda i, r: middle + Vector((r * math.cos(math.tau * i / n), r * math.sin(math.tau * i / n)))
    lines = [(at(i, k * r), at(i + 1, k * r)) for k in (1.0, 0.36) for i in range(n)]
    return lines + [(at(i * 2.5, r * 0.36), at(i * 2.5 + 1.6, r)) for i in range(8)]


def swallow(middle, half, tall):
    """A serpent coiled below, its jaws open round a little ship."""
    y, z = middle.x, middle.y
    lines = []
    def path(points):
        lines.extend(zip(points, points[1:]))
    for off in (0.0, 0.055):
        w = half * 0.46 - off * 0.6
        path([Vector((y + w * math.cos(a) * (1 - 0.05 * a), z - tall * 0.07 - tall * 0.135 * math.sin(a) * (1 - 0.05 * a) + (0.03 * a))) for a in [0.32 * i for i in range(30)]])
    for s in (-1, 1):
        jaw = [Vector((y + s * half * f, z + tall * g)) for f, g in ((0.1, 0.09), (0.3, 0.13), (0.4, 0.22), (0.3, 0.3))]
        path(jaw)
        for a, b in zip(jaw[1:], jaw[2:]):
            m = (a + b) / 2
            lines.append((m, m + Vector((-s * half * 0.12, tall * 0.012))))
    keel = [Vector((y + half * 0.15 * f, z + tall * 0.2 + 0.05 * abs(f) ** 3)) for f in (-1, -0.6, 0, 0.6, 1)]
    path(keel)
    lines.append((keel[2], keel[2] + Vector((0, 0.16))))
    return lines


def cairn(name, count, wide, fang=False):
    """Stones piled up by those who came by, one of them round a `fang` that
    washed ashore."""

    def build():
        part = Part(name, PALETTE)
        rnd = part.random
        z, r = 0.0, wide
        while r > 0.16:
            ring = max(1, round(math.tau * r * 0.72 / 0.3)) if r > 0.24 else 1
            thick = 0.1 + 0.05 * r
            for i in range(ring):
                a = math.tau * (i + rnd.uniform(-0.25, 0.25)) / ring + z * 5
                out = 0 if ring == 1 else r * 0.7
                size = (rnd.uniform(0.17, 0.24), rnd.uniform(0.15, 0.21), thick * rnd.uniform(0.85, 1.2))
                boulder(part, rnd.choice(("stone", "stone", "slate")), (out * math.cos(a), out * math.sin(a), z + thick * 0.8), size, a)
            if ring > 3:
                boulder(part, "slate", (0, 0, z + thick * 0.8), (r * 0.6, r * 0.6, thick), 0)
            z += thick * 1.5
            r -= wide / count
        if fang:
            tooth(part, "bone", (0.05, 0.0, z - 0.12), (0.35, 0.1, 1.0), 1.05, 0.13, (-0.5, 0, 0.2))
        else:
            boulder(part, "slate", (0.01, 0.0, z + 0.2), (0.09, 0.13, 0.27), 0.4)
        part.ball("moss", (wide * 0.72, 0.1, 0.2), 0.13, 5, 9, 0.5)
        part.ball("moss", (-wide * 0.3, wide * 0.62, 0.18), 0.12, 5, 9, 0.5)
        return part, None, 512

    return build


def roof(part, foot, ridge, half_y, x0, x1, courses):
    """A steep shingled roof, its ridge along X, falling to both sides."""
    for side in (-1, 1):
        for i in range(courses):
            t0, t1 = i / courses, (i + 1.25) / courses
            put = lambda t, lift: Vector((0, side * half_y * (1 - t), foot + (ridge - foot) * t + lift))
            n = max(3, round((x1 - x0) / 0.11))
            wide = (x1 - x0) / n
            up = Vector((0, side * (ridge - foot), half_y)).normalized()
            part.beams("tarred", [(put(t0, 0.02) + Vector((x0 + wide * (k + 0.5), 0, 0)), put(min(t1, 1.02), 0) + Vector((x0 + wide * (k + 0.5), 0, 0)), wide * 0.93, 0.024, up) for k in range(n)])


def way_shrine():
    part, glass = Part("way-shrine", PALETTE), Part("glass", {"glass": GLASS})
    part.vary = 0.1
    part.box("stone", (0, 0, 0.02), (1.15, 1.3, 0.5), 0.05, taper=0.92)
    part.box("slate", (0, 0, 0.36), (0.85, 1.0, 0.2), 0.035, taper=0.94)
    # Four posts, plank walls and an open front.
    for x in (-0.3, 0.3):
        for y in (-0.38, 0.38):
            part.rod("tarred", (x, y, 0.42), (x, y, 1.72), 0.06, 0.05, 10)
            part.lathe("tarred", (x, y, 1.6), Z, [(0, 0.05), (0.04, 0.085), (0.1, 0.085), (0.13, 0.05)], 10)
    part.beams("red", [((-0.3, -0.33 + i * 0.11, 0.5), (-0.3, -0.33 + i * 0.11, 1.7), 0.1, 0.035, X) for i in range(7)])
    for y in (-0.38, 0.38):
        part.beams("red", [((-0.24 + i * 0.12, y, 0.5), (-0.24 + i * 0.12, y, 1.7), 0.11, 0.035, Y) for i in range(5)])
    part.box("tarred", (0, 0, 0.88), (0.74, 0.86, 0.07), 0.012)
    for z in (0.5, 1.7):
        part.beams("tarred", [((s * 0.3, -0.46, z), (s * 0.3, 0.46, z), 0.09, 0.09) for s in (-1, 1)] + [((-0.38, s * 0.38, z + 0.02), (0.38, s * 0.38, z + 0.02), 0.08, 0.08) for s in (-1, 1)])
    # An arch over the opening.
    arch = [Vector((0.32, 0.33 * math.cos(math.pi * i / 10), 1.38 + 0.26 * math.sin(math.pi * i / 10))) for i in range(11)]
    part.beams("tarred", [(a, b, 0.05, 0.075, X) for a, b in zip(arch, arch[1:])])
    lantern(part, glass, (0.08, 0, 0.915), 0.15, 0.36)
    # The lower roof, and a smaller one riding on it.
    roof(part, 1.44, 2.5, 0.62, -0.56, 0.56, 8)
    part.hull("red", [(x, y, z) for x in (-0.4, -0.36) for y, z in ((-0.42, 1.74), (0.42, 1.74), (0, 2.47))], 0)
    part.hull("red", [(x, y, z) for x in (0.36, 0.4) for y, z in ((-0.42, 1.74), (0.42, 1.74), (0, 2.47))], 0)
    part.box("red", (0, 0, 2.34), (0.42, 0.42, 0.6), 0.01)
    roof(part, 2.39, 3.05, 0.34, -0.32, 0.32, 5)
    part.hull("red", [(x, y, z) for x in (-0.22, 0.22) for y, z in ((-0.21, 2.62), (0.21, 2.62), (0, 3.02))], 0)
    # Boards along the roofs' edges, crossed under each dragon.
    for x, y, foot, ridge, wide in ((0.56, 0.63, 1.43, 2.5, 0.12), (0.32, 0.35, 2.38, 3.05, 0.085)):
        part.beams("tarred", [((e * (x + s * 0.004), s * y, foot), (e * (x + s * 0.004), -s * wide * 0.5, ridge + wide * 0.5 * (ridge - foot) / y), wide, 0.035, X) for e in (-1, 1) for s in (-1, 1)])
    for x, ridge, thick in ((0.5, 2.52, 0.1), (0.28, 3.07, 0.075)):
        part.beams("tarred", [((-x, 0, ridge), (x, 0, ridge), thick, thick)])
        before = len(part.pieces)
        dragon(part, "tarred", [(x - 0.04, 0, ridge), (x + 0.12, 0, ridge + 0.05), (x + 0.2, 0, ridge + 0.17), (x + 0.22, 0, ridge + 0.3)], thick)
        dragon(part, "tarred", [(x - 0.04, 0, ridge), (x + 0.12, 0, ridge + 0.05), (x + 0.2, 0, ridge + 0.17), (x + 0.22, 0, ridge + 0.3)], thick)
        # The second pair looks the other way.
        fresh = part.pieces[before:]
        for piece in fresh[len(fresh) // 2 :]:
            piece.data.transform(Matrix.Rotation(math.pi, 4, "Z"))
    # What travellers leave.
    part.lathe("copper", (0.5, 0.3, 0.27), Z, [(0, 0.05), (0.02, 0.1), (0.07, 0.13), (0.07, 0.11), (0.03, 0.05)], 14)
    boulder(part, "slate", (0.5, -0.3, 0.3), (0.09, 0.08, 0.05))
    boulder(part, "stone", (0.5, -0.31, 0.37), (0.06, 0.05, 0.035))
    part.ball("moss", (-0.35, 0.45, 0.24), 0.17, 5, 10, 0.4)
    part.ball("moss", (0.4, -0.52, 0.2), 0.14, 5, 10, 0.4)
    return part, glass, 1024


def rowboat(bitten=False):
    """A clinker-built boat, drawn up and leaning on its side. Something has
    `bitten` a piece out of one."""
    part = Part("rowboat-1" if bitten else "rowboat", PALETTE)
    part.vary = 0.12
    length, beam, strakes, cuts = 2.45, 0.78, 6, 36 if bitten else 18

    def shell(t, k):
        """A point on the hull: `t` from stern to bow, `k` from keel to rail."""
        x = 2 * t - 1
        full = (1 - abs(x) ** 2.4) ** 0.75
        turn = k * 1.25
        y = beam * full * math.sin(turn) ** 0.85 if k > 0 else 0.0
        rise = 0.55 * abs(x) ** 3
        rail = 0.56 + 0.42 * abs(x) ** 2.6
        return Vector((x * length * (0.86 + 0.14 * k), y, rise * (1 - k) + rail * k ** 1.5))

    def whole(*points):
        """Whether a plank there is still there: the edge has a row of teeth."""
        if not bitten:
            return True
        away = sum(points, Vector()) / len(points) - Vector((0.95, 0.62, 0.55))
        turn = math.atan2(away.z, away.x)
        return away.length > 0.78 + 0.09 * abs(math.sin(turn * 4.5))

    solids = []
    for side in (-1, 1):
        for s in range(strakes):
            k0, k1 = s / strakes, min((s + 1.18) / strakes, 1.0)
            for c in range(cuts):
                t0, t1 = 0.004 + 0.992 * c / cuts, 0.004 + 0.992 * (c + 1) / cuts
                quad = []
                for t, k in ((t0, k0), (t1, k0), (t1, k1), (t0, k1)):
                    p = shell(t, k)
                    # Each plank laps over the one below.
                    out = Vector((0, side, -0.4)) * (0.024 if k == k0 else 0.004)
                    quad.append(Vector((p.x, p.y * side, p.z)) + out)
                if not whole(*quad):
                    continue
                back = Vector((0, -side, 0.35)).normalized() * 0.022
                points = quad + [p + back for p in quad]
                wide = (quad[3] - quad[0]).length
                faces = [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (3, 2, 6, 7)]
                if side < 0:
                    faces = [f[::-1] for f in faces]
                along = lambda p: p.x
                uvs = []
                for f in faces:
                    uvs += [((i % 4 in (2, 3)) * wide + (i > 3) * 0.02, along(points[i])) for i in f]
                solids.append((points, faces, uvs))
    part._batch("tarred", solids, True)
    for side in (-1, 1):
        rail = [shell(0.004 + 0.992 * i / cuts, 1.0) for i in range(cuts + 1)]
        rail = [Vector((p.x, p.y * side, p.z)) for p in rail]
        part.beams("red", [(a, b, 0.055, 0.05) for a, b in zip(rail, rail[1:]) if whole(a, b)])
    # Keel, stems, ribs and thwarts.
    keel = [shell(0.004 + 0.992 * i / cuts, 0.0) - Vector((0, 0, 0.03)) for i in range(cuts + 1)]
    part.beams("tarred", [(a, b, 0.055, 0.08) for a, b in zip(keel, keel[1:])])
    for end, way in ((0.004, -1), (0.996, 1)):
        head = Vector((shell(end, 1.0).x, 0, shell(end, 1.0).z))
        rise = [shell(end, k / 5) for k in range(5)]
        stem = [Vector((p.x, 0, p.z - 0.02)) for p in rise] + [head + Vector((way * 0.05, 0, 0.2)), head + Vector((way * -0.02, 0, 0.34))]
        part.beams("tarred", [(a, b, 0.065, 0.085, X) for a, b in zip(stem, stem[1:])])
    for t in (0.2, 0.32, 0.44, 0.56, 0.68, 0.8):
        rib = [shell(t, k / 6) for k in range(7)]
        inner = lambda p, s: Vector((p.x, p.y * s * 0.955, p.z + 0.035))
        part.beams("timber", [(inner(a, s), inner(b, s), 0.05, 0.035) for s in (-1, 1) for a, b in zip(rib, rib[1:]) if whole(inner(a, s), inner(b, s))])
    for t in (0.3, 0.5, 0.7):
        p = shell(t, 0.78)
        planks = [Vector((p.x, p.y * 0.96 * (i / 4 - 1), p.z)) for i in range(9)]
        planks = [(a, b, 0.22, 0.035) for a, b in zip(planks, planks[1:]) if whole(a, b)] if bitten else [(planks[0], planks[-1], 0.22, 0.035)]
        part.beams("timber", planks)
    # Oars laid along the thwarts, and a coil of rope.
    for y, turn in ((-0.12, -0.04),) if bitten else ((0.2, 0.05), (-0.12, -0.04)):
        a, b = Vector((-1.5, y, 0.5)), Vector((1.35, y + turn, 0.49))
        part.rod("timber", a, b, 0.022, 0.026, 8)
        part.box("timber", a - Vector((0.28, 0, 0)), (0.6, 0.13, 0.022), 0.008)
    for i in range(4):
        part.ring("rope", (1.35, 0.05, 0.27 + i * 0.03), Z, 0.15 - i * 0.012, 0.018, 18, 6)
    for piece in part.pieces:
        piece.data.transform(Matrix.Translation((0, 0, 0.0)) @ Matrix.Rotation(math.radians(13), 4, "X"))
    boulder(part, "stone", (0.4, -0.75, 0.05), (0.2, 0.16, 0.13))
    boulder(part, "slate", (-0.7, -0.72, 0.04), (0.17, 0.15, 0.11))
    return part, None, 1024


PROPS = {
    "sea-lantern": sea_lantern,
    "parapet-lantern": parapet_lantern,
    "rune-stone": rune_stone("rune-stone", "far wel um mist ok haf", 0.62, 2.15, 0.05, ship),
    "rune-stone-1": rune_stone("rune-stone-1", "hrafn reist runar at sul", 0.52, 2.5, -0.08, knot),
    "rune-stone-2": rune_stone("rune-stone-2", "sol lisi um weg", 0.7, 1.75, 0.03, sun),
    "rune-stone-3": rune_stone("rune-stone-3", "hafgufa wakir", 0.64, 2.3, 0.06, swallow),
    "cairn": cairn("cairn", 6, 0.62),
    "cairn-1": cairn("cairn-1", 4, 0.5),
    "cairn-2": cairn("cairn-2", 5, 0.56, True),
    "way-shrine": way_shrine,
    "rowboat": rowboat,
    "rowboat-1": lambda: rowboat(True),
}


def glazed(body, glass, folder):
    """`body` and its glass as one object, the glass its first material."""
    pane = glass.join()
    pane.data.materials[0] = surfaces._standard("glass", *surfaces.images(GLASS, folder, 128))
    # One map each, under one name, survives the join.
    for obj in (pane, body):
        obj.data.uv_layers[0].name = "UVMap"
        obj.data.uv_layers.active_index = 0
    name = body.data.name
    bpy.ops.object.select_all(action="DESELECT")
    pane.select_set(True)
    body.select_set(True)
    bpy.context.view_layer.objects.active = pane
    bpy.ops.object.join()
    pane.name = pane.data.name = name
    return pane


def build_all(props, doc):
    folder, only = arguments(doc)
    for name, build in props.items():
        if only is None or name in only:
            reset()
            part, glass, size = build()
            obj = finish_baked([part], folder, size, 0.2)[0]
            if glass:
                obj = glazed(obj, glass, folder)
            assert not obj.data.color_attributes, "no vertex colours"
            export(ASSETS / "props" / f"{name}.glb", [obj])


if __name__ == "__main__":
    build_all(PROPS, __doc__)
