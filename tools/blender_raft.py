"""Builds the boat President Masaryk carries on her stern and sends out, and what it can be fitted with, each a file of its own under assets/ships/ so that anything can carry them.

- raft.glb: node "raft", the boat, floating at height 0, its middle at the
  origin. `BOW` and `STERN` are where a fitting stands.
- raft-gun.glb: node "raft-mg", a machine gun's stand with its foot at the
  origin, turns about its upright axis; "raft-gun" under it tilts about X at
  `TRUNNION`, its muzzle `MUZZLE` ahead.
- mine.glb: node "mine", its sinker standing on the origin.

Bow to +Y (the game's -Z). `gameplay/ships/raft.rs` holds the same measures.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_raft.py -- <texture folder>
"""

import math
import sys
from pathlib import Path

import bmesh
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import arguments, reset  # noqa: E402
from blender_masaryk import coil, new  # noqa: E402
from blender_monitor import mine  # noqa: E402
from blender_ships import SHIPS, X, Y, Z, Fleet  # noqa: E402

LONG = 5.4
HALF = LONG / 2
# Height of the waterline over the ship's, where the boat rests on her, and
# of the floor inside, which must stay over the water.
AFLOAT, FLOOR = 1.4, 1.52
BOW, STERN = Vector((0, 1.45, FLOOR + 0.03 - AFLOAT)), Vector((0, -1.95, FLOOR + 0.03 - AFLOAT))
TRUNNION, MUZZLE = Vector((0, 0, 0.78)), 0.92


def boat(part):
    """The clinker hull, with a floor, thwarts, ribs, oars and an engine under its box.
    Heights in here are those on the ship; `build` lowers them."""
    strakes = 6
    bm, rows = bmesh.new(), []
    count = 24
    for i in range(count + 1):
        t = i / count
        half = 0.61 * min(1, math.sin(min(t / 0.45, 1) * math.pi / 2) ** 0.75 + 0.02) * (1 - 0.22 * max(0, t - 0.5) * 2)
        gunwale, keel = 1.76 - 0.09 * math.sin(math.pi * t) + 0.13 * (1 - t) ** 3, 1.24 + 0.36 * (1 - t) ** 6

        def at(share):
            a = math.pi / 2 * share
            return math.sin(a) ** 0.75 * half, keel + (gunwale - keel) * (1 - math.cos(a))

        # Each plank laps over the one below it.
        lap = 0.016 * min(1, t * 6)
        outer = [(0, keel)]
        for k in range(strakes):
            (x0, z0), (x1, z1) = at(k / strakes), at((k + 1) / strakes)
            outer += [(x0 + lap, z0 - lap * 0.4), (x1, z1)]
        inner = [(max(x - 0.028, 0.002), max(z, keel + 0.03)) for x, z in (at(1 - k / 8) for k in range(8))] + [(0, keel + 0.03)]
        inner[0] = (inner[0][0], gunwale)
        right = outer + inner
        ring = right + [(-x, z) for x, z in reversed(right[1:-1])]
        rows.append([bm.verts.new((x, HALF - LONG * t, z)) for x, z in ring])
    n = len(rows[0])
    for a, b in zip(rows, rows[1:]):
        for k in range(n):
            bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    part._add(bm, "varnish", smooth=25)
    part.hull("varnish", [(x, v, z) for v in (0.03 - HALF, -0.03 - HALF) for x, z in ((-0.47, 1.77), (0.47, 1.77), (-0.4, 1.42), (0.4, 1.42), (-0.12, 1.24), (0.12, 1.24))], 0.008)

    def edge(t):
        half = 0.61 * min(1, math.sin(min(t / 0.45, 1) * math.pi / 2) ** 0.75 + 0.02) * (1 - 0.22 * max(0, t - 0.5) * 2)
        return half, HALF - LONG * t, 1.765 - 0.09 * math.sin(math.pi * t) + 0.13 * (1 - t) ** 3

    spots = [edge(i / 16) for i in range(17)]
    for s in (-1, 1):
        line = [Vector((s * x, v, z)) for x, v, z in spots]
        part.rods("planks", [(a, b, 0.028) for a, b in zip(line, line[1:])], 6)
        for t in (0.42, 0.66):
            x, v, z = edge(t)
            part.rods("dark", [(Vector((s * x, v + e * 0.035, z)), Vector((s * x, v + e * 0.05, z + 0.1)), 0.009) for e in (-1, 1)], 6)
        part.rods("planks", [((s * 0.36, 0.75, 1.67), (s * 0.4, -2.1, 1.67), 0.02)], 8)
        part.beams("planks", [((s * 0.4, -1.75, 1.67), (s * 0.4, -2.35, 1.67), 0.11, 0.016)])
    # Ribs, thwarts, bottom boards and the painter.
    for i in range(3, 15):
        x, v, z = edge(i / 16)
        for s in (-1, 1):
            part.cable("planks", [(s * (x - 0.035), v, z - 0.03), (s * (x - 0.05), v, 1.6), (s * x * 0.8, v, FLOOR)], 0.011, 5, 3)
    for t in (0.36, 0.52, 0.76):
        x, v, _ = edge(t)
        part.beams("planks", [((-x + 0.03, v, 1.635), (x - 0.03, v, 1.635), 0.18, 0.028)])
    # Boards across the whole breadth, where the hull is deep enough.
    outline = [(edge(i / 24)[0] * 0.84 - 0.02, edge(i / 24)[1]) for i in range(5, 24)]
    for k in range(-4, 5):
        a, b = k * 0.125 - 0.06, k * 0.125 + 0.06
        inside = [v for x, v in outline if x > max(abs(a), abs(b)) * 0.97]
        if inside:
            part.box("planks", ((a + b) / 2, (max(inside) + min(inside)) / 2, FLOOR), (0.12, max(inside) - min(inside), 0.022), 0.003)
    part.hull("varnish", [(x * s, v, FLOOR - 0.02 - e) for x, v in outline for s in (-1, 1) for e in (0, 0.02)], 0)
    coil(part, Vector((0, 2.05, 1.53)), 0.1, 3)
    # The engine's box and exhaust, the rudder and its tiller.
    part.box("varnish", (0, -0.75, 1.62), (0.5, 0.7, 0.24), 0.02)
    part.beams("planks", [((-0.27, -0.75 + v, 1.75), (0.27, -0.75 + v, 1.75), 0.17, 0.02) for v in (-0.27, -0.09, 0.09, 0.27)])
    part.cable("dark", [(0.2, -0.95, 1.55), (0.38, -1.3, 1.62), (0.38, -2.6, 1.62), (0.38, -2.8, 1.6)], 0.025, 8, 4)
    part.hull("varnish", [(x, y, z) for x in (-0.018, 0.018) for y, z in ((-2.74, 1.86), (-2.86, 1.86), (-2.74, 1.1), (-3.02, 1.12), (-3.0, 1.4))], 0.006)
    part.rod("planks", (0, -2.8, 1.84), (0, -2.15, 1.98), 0.02, 0.014, 8)
    # A pad at each end for whatever is fitted, over the floor.
    for spot in (BOW, STERN):
        part.beams("varnish", [((x, spot.y - 0.24, spot.z + AFLOAT - 0.012), (x, spot.y + 0.24, spot.z + AFLOAT - 0.012), 0.12, 0.024) for x in (-0.18, -0.06, 0.06, 0.18)])


def mount():
    part = new("raft-mg")
    part.lathe("dark", (0, 0, 0), Z, [(0, 0.16), (0.03, 0.16), (0.05, 0.05), (0.66, 0.04), (0.68, 0.06), (0.72, 0.06), (0.72, 0)], 16)
    part.beams("dark", [((s * 0.075, 0, 0.7), (s * 0.075, 0, 0.82), 0.05, 0.016, X) for s in (-1, 1)] + [((-0.08, 0, 0.7), (0.08, 0, 0.7), 0.05, 0.03)])
    return part


def gun():
    """A water-cooled vz. 24 behind a small shield."""
    part = new("raft-gun")
    part.box("dark", (0, -0.12, 0), (0.1, 0.42, 0.15), 0.012)
    part.lathe("trim", (0, 0.08, 0), Y, [(0, 0.055), (0.02, 0.062), (0.6, 0.062), (0.63, 0.035), (0.7, 0.03), (0.72, 0.045), (0.84, 0.04), (0.84, 0.014), (0.75, 0.014)], 16)
    for s in (-1, 1):
        part.hull("grey", [(s * x, y, z) for y in (0.1, 0.112) for x, z in ((0.075, -0.2), (0.34, -0.14), (0.34, 0.2), (0.24, 0.3), (0.075, 0.3))], 0.003)
        part.rods("wood", [((s * 0.07, -0.42, -0.05), (s * 0.07, -0.42, 0.08), 0.017)], 8)
        part.rods("dark", [((0, -0.33, 0), (s * 0.07, -0.42, 0.01), 0.012)], 6)
    part.beams("grey", [((-0.08, 0.106, 0.24), (0.08, 0.106, 0.24), 0.012, 0.12), ((-0.08, 0.106, -0.15), (0.08, 0.106, -0.15), 0.012, 0.1)])
    part.box("trim", (0.16, -0.08, -0.03), (0.2, 0.22, 0.2), 0.01)
    part.rods("brass", [((0.06 + i * 0.016, -0.13, 0.055 - i * 0.004), (0.06 + i * 0.016, -0.03, 0.055 - i * 0.004), 0.007) for i in range(6)], 6)
    part.rods("dark", [((0, 0.02, 0.07), (0, 0.02, 0.15), 0.008), ((0, 0.75, 0.05), (0, 0.75, 0.12), 0.006)], 6)
    return part


def build(folder):
    fleet = Fleet(folder)
    hull = new("raft")
    boat(hull)
    for piece in hull.pieces:
        piece.data.transform(Matrix.Translation((0, 0, -AFLOAT)))
    hull, = fleet.meshes([hull], 1024)
    fleet.node("raft", hull)
    fleet.write(SHIPS / "raft.glb")

    reset()
    fleet = Fleet(folder)
    stand, barrel = fleet.meshes([mount(), gun()], 1024)
    stand = fleet.node("raft-mg", stand)
    fleet.node("raft-gun", barrel, TRUNNION, 0, stand)
    fleet.write(SHIPS / "raft-gun.glb")

    reset()
    fleet = Fleet(folder)
    egg, = fleet.meshes([mine()], 1024)
    fleet.node("mine", egg, scale=0.72)
    fleet.write(SHIPS / "mine.glb")


if __name__ == "__main__":
    where, _ = arguments(__doc__)
    reset()
    build(where)
