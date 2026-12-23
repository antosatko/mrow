"""Builds what hints at the thing in the deep off the Spires, in assets/props/
from scratch: small pillars with a serpent wound round them, and the stone
jaws behind a waterfall. As in `blender_wayside.py`, whose tools these use:
foot at the origin, +X to who looks, all looks in baked textures.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_serpent.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part  # noqa: E402
from blender_wayside import PALETTE, Z, boulder, build_all, skin, tooth  # noqa: E402


def body(part, surface, path, radii, sides=9, spines=None):
    """A serpent's body through `path`, `radii` thick, a ridge down its back:
    the side away from the upright axis."""
    rows = []
    for i, p in enumerate(path):
        along = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        out = Vector((p.x, p.y, 0)).normalized()
        out = (out - along * out.dot(along)).normalized()
        up = along.cross(out)
        ring = []
        for k in range(sides):
            a = math.tau * k / sides
            r = radii[i] * (1.16 if k == 0 else 1.0)
            ring.append(p + (out * math.cos(a) + up * math.sin(a)) * r)
        rows.append(ring)
        if spines and i % 2 and 2 < i < len(path) - 3:
            r = radii[i]
            base = p + out * r * 0.95
            part.hull(spines, [base + along * r * 0.55, base - along * r * 0.55, base + up * r * 0.18, base - up * r * 0.18, base + out * r * 0.75 - along * r * 0.6], 0)
    skin(part, surface, rows, 60)


def head(part, surface, at, s):
    """A serpent's head looking along X, jaws a little open."""
    put = lambda x, y, z: at + Vector((x, y, z)) * s
    both = lambda points: [put(x, y * k, z) for x, y, z in points for k in (-1, 1)]
    part.hull(surface, both(((-0.7, 0.4, -0.25), (-0.6, 0.42, 0.42), (0.1, 0.62, 0.05), (0.15, 0.5, 0.5), (0.9, 0.4, 0.08), (0.95, 0.3, 0.38), (1.6, 0.2, 0.1), (1.55, 0.16, 0.28))), s * 0.06)
    part.hull(surface, both(((-0.55, 0.36, -0.3), (0.0, 0.5, -0.12), (0.0, 0.42, -0.36), (0.8, 0.3, -0.3), (0.8, 0.26, -0.48), (1.35, 0.14, -0.42), (1.3, 0.1, -0.54))), s * 0.05)
    for k in (-1, 1):
        part.hull(surface, [put(0.0, k * 0.42, 0.42), put(0.65, k * 0.36, 0.4), put(0.3, k * 0.56, 0.44), put(-0.35, k * 0.5, 0.78)], s * 0.03)
        tooth(part, "bone", put(1.38, k * 0.13, 0.12), (0.1, 0, -1), 0.36 * s, 0.06 * s, (-0.4, 0, 0))
        tooth(part, "bone", put(1.0, k * 0.27, 0.1), (0.1, 0, -1), 0.22 * s, 0.05 * s, (-0.4, 0, 0))
        tooth(part, "bone", put(1.2, k * 0.12, -0.42), (0.1, 0, 1), 0.24 * s, 0.05 * s, (-0.4, 0, 0))


def pillar(name, tall, turns, broken):
    """A small round pillar with a serpent wound up it."""

    def build():
        part = Part(name, PALETTE)
        rnd = part.random
        part.box("stone", (0, 0, 0.02), (0.62, 0.62, 0.34), 0.03, taper=0.94)
        part.box("stone", (0, 0, 0.24), (0.48, 0.48, 0.12), 0.025, taper=0.9)
        shaft = [(0, 0.17), (0.05, 0.19), (0.1, 0.165), (tall * 0.55, 0.155), (tall - 0.3, 0.14)]
        if broken:
            part.lathe("stone", (0, 0, 0.28), Z, shaft, 14, 0.012)
            part.hull("stone", [(0.13 * math.cos(a), 0.13 * math.sin(a), tall - 0.05 + rnd.uniform(0, 0.16)) for a in [0.7 * i for i in range(9)]] + [(0.135 * math.cos(a), 0.135 * math.sin(a), tall - 0.1) for a in [0.7 * i for i in range(9)]], 0.01)
        else:
            part.lathe("stone", (0, 0, 0.28), Z, shaft + [(tall - 0.27, 0.19), (tall - 0.2, 0.2), (tall - 0.16, 0.12), (tall - 0.1, 0.0)], 14, 0.012)
        steps = int(turns * 16)
        path, radii = [], []
        for i in range(steps + 1):
            t = i / steps
            a = math.tau * turns * (t - 1)
            out = 0.215 + 0.09 * (1 - t) ** 3
            path.append(Vector((out * math.cos(a), out * math.sin(a), 0.36 + (tall - 0.42) * t**0.95)))
            radii.append(0.02 + 0.058 * min(1, t * 2.6) * (1.0 if t < 0.8 else 1.08))
        if broken:
            radii[-1] *= 0.8
        else:
            # It leaves the pillar and looks out over the road.
            top = path[-1]
            for x, z in ((0.035, 0.09), (0.06, 0.19), (0.05, 0.3), (0.09, 0.39)):
                path.append(top + Vector((x, 0.03, z)))
                radii.append(0.062)
            head(part, "slate", path[-1] + Vector((0.05, 0, 0.03)), 0.15)
        body(part, "slate", path, radii, spines="slate")
        for i in range(4):
            a = rnd.uniform(0, math.tau)
            boulder(part, "stone", (0.36 * math.cos(a), 0.36 * math.sin(a), 0.0), (0.12, 0.1, 0.07), a)
        part.ball("moss", (0.2, 0.18, 0.2), 0.1, 5, 9, 0.4)
        part.ball("moss", (-0.22, -0.1, 0.24), 0.12, 5, 9, 0.4)
        if broken:
            part.ball("moss", (0, 0.02, tall + 0.02), 0.12, 5, 9, 0.45)
        return part, None, 1024

    return build


def jaws():
    """Jaws hewn into the back of a cave, as if a giant thing yawned out of
    the cliff. Water level is at the origin."""
    part = Part("sea-jaws", PALETTE)
    rnd = part.random
    for ring, (x, wide, tall, long, count) in enumerate(((0.0, 4.5, 4.7, 2.7, 9), (-2.3, 3.6, 3.7, 1.6, 9))):
        for way in (1, -1):
            # Gums: a rough band of stone, half an ellipse above and below.
            middle = 3.6
            put = lambda a, k=1.0, dx=0.0: Vector((x + dx - 1.1 * abs(math.cos(a)) ** 2, wide * k * math.cos(a), middle + way * (0.5 + (tall - 0.5) * k * math.sin(a))))
            angles = [math.pi * i / 18 for i in range(19)]
            rows = []
            for a in angles:
                r = (0.62 if ring == 0 else 0.45) * rnd.uniform(0.85, 1.15) * (0.55 + 0.45 * math.sin(a))
                out = (put(a, 1.1) - put(a, 0.9)).normalized()
                rows.append([put(a, 1.05) + (out * math.cos(b) + Vector((1, 0, 0)) * math.sin(b)) * r for b in [math.tau * k / 8 for k in range(8)]])
            skin(part, "slate", rows, 35)
            for i in range(count):
                a = math.pi * (i + 0.5) / count
                size = long * (0.62 + 0.38 * abs(math.cos(a)) if i % 2 else 1.0) * rnd.uniform(0.85, 1.08) * (0.55 + 0.45 * math.sin(a))
                root = put(a, 1.0)
                inward = (Vector((x + 0.7, 0, middle)) - root).normalized()
                inward = (inward + Vector((0.25, 0, -way * 0.75))).normalized()
                tooth(part, "stone", root - inward * 0.25, inward, size, 0.17 * size + 0.1, (-0.35, 0, 0))
    # A brow and nostrils over the upper jaw.
    for k in (-1, 1):
        part.hull("slate", [(0.1, k * 0.5, 8.7), (0.9, k * 0.7, 8.75), (0.8, k * 1.5, 8.6), (0.0, k * 2.6, 8.2), (-0.6, k * 1.4, 9.5), (-0.6, k * 0.4, 9.3)], 0.08)
    part.ball("moss", (0.3, -3.2, 6.9), 0.6, 5, 10, 0.4)
    part.ball("moss", (0.2, 2.2, 8.3), 0.5, 5, 10, 0.4)
    return part, None, 1024


PROPS = {
    "serpent-pillar": pillar("serpent-pillar", 1.75, 3.0, False),
    "serpent-pillar-1": pillar("serpent-pillar-1", 1.25, 2.25, True),
    "sea-jaws": jaws,
}

if __name__ == "__main__":
    build_all(PROPS, __doc__)
