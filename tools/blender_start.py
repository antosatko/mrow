"""Builds assets/worlds/start.glb, the camp a new game starts beside, from
scratch: an open shed with a workbench, a fire with log seats, a signpost and
a gateway with a paw on its board.

The car starts at the origin facing +Y (the game's -Z), so a lane 6 m wide
stays free along Y. Everything stands within 20 m of the origin, where the
ground is flat. Solid parts are nodes without a mesh that carry Avian
colliders as Skein components.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_start.py -- <texture folder>
"""

import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_timber import courses  # noqa: E402
from blender_wheels import tyre  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "worlds" / "start.glb"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)

PALETTE = {
    "timber": Surface("timber", (0.42, 0.33, 0.25), 1.2, contrast=1.3, bump=1.3),
    "planks": Surface("timber", (0.52, 0.43, 0.33), 1.1, contrast=1.2, bump=1.2),
    "shingles": Surface("timber", (0.3, 0.27, 0.25), 0.8, contrast=1.5, bump=1.4),
    "logs": Surface("bark", (0.36, 0.3, 0.24), 0.9, contrast=1.3, bump=1.6),
    "heart": Surface("timber", (0.66, 0.53, 0.37), 0.6, contrast=1.3),
    "stones": Surface("concrete", (0.44, 0.44, 0.43), 1.0, contrast=1.7, bump=1.8),
    "ash": Surface("grain", (0.13, 0.12, 0.12), 0.5, contrast=1.6, bump=2.0),
    "iron": Surface("steel", (0.24, 0.235, 0.23), 0.6, 0.6, 1.6, contrast=1.6),
    "red": Surface("paint", (0.58, 0.12, 0.07), 1.2, rough=1.3, chips=0.35, contrast=0.7),
    "cream": Surface("paint", (0.84, 0.78, 0.63), 1.2, rough=1.3, chips=0.35, contrast=0.7),
    "blue": Surface("paint", (0.12, 0.27, 0.38), 1.2, rough=1.3, chips=0.35, contrast=0.7),
    "rubber": Surface("rubber", (0.1, 0.095, 0.09), 0.4, 0.0, 1.2),
}

# (centre, size, turn about the up axis) of each solid part.
SOLID = []


def block(centre, size, turn=0.0):
    SOLID.append((Vector(centre), Vector(size), turn))


def post(part, x, y, tall, thick=0.18):
    part.beams("timber", [((x, y, -0.3), (x, y, tall), thick, thick)])
    part.box("stones", (x, y, 0.02), (thick + 0.16, thick + 0.16, 0.14), 0.03)
    block((x, y, tall / 2), (thick, thick, tall))


def shed(part):
    """Open towards the car, its back wall and one side boarded."""
    left, right, back, front = -3.1, 3.1, -13.6, -8.6
    low, high = 2.5, 3.3  # the eaves at the back and in front
    height = lambda y: low + (high - low) * (y - back) / (front - back)
    for x in (left, 0.0, right):
        post(part, x, back, height(back))
        if x:
            post(part, x, front, height(front))
    part.beams("timber", [((left - 0.4, y, height(y) + 0.08), (right + 0.4, y, height(y) + 0.08), 0.12, 0.2) for y in (back, front)])
    part.beams("timber", [((x, back - 0.4, height(back - 0.4) + 0.24), (x, front + 0.55, height(front + 0.55) + 0.24), 0.08, 0.14) for x in [left - 0.25 + i * 0.84 for i in range(9)]])
    for x, s in ((left, 1), (right, -1)):
        part.beams("timber", [((x, front, height(front) - 0.75), (x + s * 0.75, front, height(front) + 0.02), 0.1, 0.1, Y)])
    courses(part, "shingles", (back - 0.5, height(back - 0.5) + 0.33), (front + 0.6, height(front + 0.6) + 0.33), left - 0.5, right + 0.5, 0.34, 0.26)
    part.beams("planks", [((left - 0.5, (back + front) / 2 + 0.05, (low + high) / 2 + 0.325), (right + 0.5, (back + front) / 2 + 0.05, (low + high) / 2 + 0.325), front - back + 1.05, 0.03, (0, -(high - low) / (front - back), 1))])
    # Boards.
    rnd = part.random
    count = 28
    wide = (right - left) / count
    part.beams("planks", [((left + wide * (i + 0.5), back - 0.1, 0.04), (left + wide * (i + 0.5), back - 0.1, height(back) + rnd.uniform(-0.02, 0.03)), wide - 0.012, 0.03, Y) for i in range(count)])
    count = 22
    deep = (front - back) / count
    part.beams("planks", [((left - 0.1, back + deep * (i + 0.5), 0.04), (left - 0.1, back + deep * (i + 0.5), height(back + deep * (i + 0.5)) + 0.05), deep - 0.012, 0.03, X) for i in range(count)])
    part.beams("timber", [((left, back - 0.04, z), (right, back - 0.04, z), 0.08, 0.1, Z) for z in (0.5, 1.6)])
    block((0, back - 0.1, low / 2), (right - left, 0.1, low))
    block((left - 0.1, (back + front) / 2, low / 2), (0.1, front - back, low))
    # A workbench along the back, a vice on it and shelves above.
    y = back + 0.5
    part.beams("planks", [((-2.8, y - 0.24 + i * 0.16, 0.92), (0.3, y - 0.24 + i * 0.16, 0.92), 0.15, 0.06) for i in range(4)])
    part.beams("timber", [((x, y + d, 0), (x, y + d, 0.89), 0.1, 0.1) for x in (-2.65, -1.25, 0.15) for d in (-0.24, 0.24)] + [((-2.65, y, 0.25), (0.15, y, 0.25), 0.5, 0.04)])
    block((-1.25, y, 0.47), (3.1, 0.66, 0.95))
    part.box("blue", (-0.1, y + 0.22, 1.03), (0.16, 0.24, 0.16), 0.02)
    part.box("blue", (-0.1, y + 0.4, 1.05), (0.18, 0.06, 0.13), 0.012)
    part.rods("iron", [((-0.1, y + 0.4, 1.0), (-0.1, y + 0.56, 1.0), 0.016), ((-0.24, y + 0.55, 1.0), (0.04, y + 0.55, 1.0), 0.01)], 8)
    part.box("red", (-2.2, y, 1.06), (0.55, 0.28, 0.22), 0.015)
    part.box("red", (-2.2, y, 1.2), (0.5, 0.24, 0.08), 0.015)
    part.rods("iron", [((-2.33, y, 1.28), (-2.07, y, 1.28), 0.012)], 8)
    part.beams("planks", [((-2.8, back + 0.12, 1.75), (0.3, back + 0.12, 1.75), 0.26, 0.035)])
    for x, surface, tall in ((-2.6, "cream", 0.2), (-2.35, "blue", 0.16), (-2.05, "red", 0.22), (-1.4, "iron", 0.18), (-1.1, "cream", 0.17), (-0.3, "red", 0.19), (0.0, "blue", 0.21)):
        part.lathe(surface, (x, back + 0.12, 1.77), Z, [(0, 0.075), (tall, 0.075), (tall, 0.066), (tall + 0.012, 0.066), (tall + 0.012, 0)], 14)
    # Tools hung on the wall.
    for i, long in enumerate((0.3, 0.26, 0.22, 0.34, 0.2)):
        x = -2.5 + i * 0.32
        part.beams("iron", [((x, back - 0.06, 1.55), (x, back - 0.06, 1.55 - long), 0.03, 0.012, Y), ((x - 0.045, back - 0.055, 1.55 - long), (x + 0.045, back - 0.055, 1.55 - long), 0.05, 0.016, Y)])
    # Tyres in the corner: a stack, and one leaning on it.
    for i in range(3):
        before = len(part.pieces)
        tyre(part, (0, 0, 0), 1, 0.36, 0.24, 0.21, 24, 3, 0.014)
        turn = Matrix.Translation((2.45 + 0.03 * i, back + 0.65, 0.12 + 0.24 * i)) @ Matrix.Rotation(math.pi / 2, 4, "Y")
        for piece in part.pieces[before:]:
            piece.data.transform(turn)
    before = len(part.pieces)
    tyre(part, (0, 0, 0), 1, 0.36, 0.24, 0.21, 24, 3, 0.014)
    for piece in part.pieces[before:]:
        piece.data.transform(Matrix.Translation((2.4, back + 1.25, 0.36)) @ Matrix.Rotation(math.pi / 2, 4, "Z") @ Matrix.Rotation(-0.3, 4, "Y"))
    block((2.45, back + 0.8, 0.38), (0.75, 1.1, 0.76))
    # Firewood outside the boarded side.
    for row in range(5):
        for i in range(14 - row % 2):
            y = back + 0.5 + (i + 0.5 * (row % 2)) * 0.2
            r = rnd.uniform(0.085, 0.1)
            part.rods("logs", [((left - 0.72, y, 0.12 + row * 0.17), (left - 0.22, y, 0.12 + row * 0.17), r)], 7)
            part.rods("heart", [((left - 0.726, y, 0.12 + row * 0.17), (left - 0.72, y, 0.12 + row * 0.17), r * 0.86)], 7)
    block((left - 0.47, back + 1.9, 0.45), (0.5, 2.85, 0.9))


def fire(part, x, y):
    rnd = part.random
    part.lathe("ash", (x, y, -0.05), Z, [(0, 0.62), (0.09, 0.58), (0.13, 0.3), (0.14, 0)], 18, smooth=60)
    for i in range(11):
        a = math.tau * (i + rnd.uniform(-0.15, 0.15)) / 11
        s = rnd.uniform(0.13, 0.19)
        points = []
        for k in range(18):
            z = 1 - 2 * (k + 0.5) / 18
            b = k * 2.39996
            r = math.sqrt(1 - z * z)
            points.append((x + 0.68 * math.cos(a) + s * r * math.cos(b) * rnd.uniform(0.9, 1.1), y + 0.68 * math.sin(a) + s * r * math.sin(b) * rnd.uniform(0.9, 1.1), 0.08 + s * 0.8 * z))
        part.hull("stones", points, 0.025)
    for i in range(5):
        a = math.tau * i / 5 + 0.3
        part.rods("logs", [((x + 0.42 * math.cos(a), y + 0.42 * math.sin(a), 0.08), (x + 0.03 * math.cos(a), y + 0.03 * math.sin(a), 0.5), 0.05, 0.035)], 7)
    # A pot on a tripod.
    top = Vector((x, y, 1.45))
    part.rods("iron", [((x + 0.8 * math.cos(a), y + 0.8 * math.sin(a), 0), top + Vector((-0.06 * math.cos(a), -0.06 * math.sin(a), 0.08)), 0.018) for a in (0.5, 2.6, 4.7)], 6)
    part.rods("iron", [(top, top - Vector((0, 0, 0.45)), 0.007)], 5)
    part.lathe("iron", (x, y, 0.72), Z, [(0, 0), (0, 0.1), (0.04, 0.16), (0.16, 0.18), (0.22, 0.165), (0.23, 0.18), (0.23, 0.15), (0.06, 0.13), (0.06, 0)], 20)
    part.ring("iron", (x, y, 1.0), Y, 0.13, 0.006, 20, 5)
    # Logs to sit on, flattened on top.
    for a, long in ((0.2, 1.9), (2.2, 1.7), (4.1, 1.8)):
        at = Vector((x + 1.95 * math.cos(a), y + 1.95 * math.sin(a), 0.2))
        along = Vector((-math.sin(a), math.cos(a), 0))
        part.rod("logs", at - along * long / 2, at + along * long / 2, 0.23, 0.21, 12)
        part.rods("heart", [(at + along * s * long / 2, at + along * s * (long / 2 + 0.006), 0.19) for s in (-1, 1)], 12)
        part.beams("heart", [(at - along * (long / 2 - 0.02) + Vector((0, 0, 0.2)), at + along * (long / 2 - 0.02) + Vector((0, 0, 0.2)), 0.25, 0.03)])
        block(at, (0.42, long, 0.42), a)
    block((x, y, 0.2), (1.5, 1.5, 0.4))


def paw(part, centre, size, surface):
    """A cat's paw print facing both ways along Y."""
    centre = Vector(centre)
    for s in (-1, 1):
        at = lambda u, v: centre + Vector((u * size * -s, s * 0.05, v * size))
        lie = lambda u, v, wide, tall, turn=0.0: (at(u, v), wide * size, tall * size, turn)
        for middle, wide, tall, turn in (lie(0, -0.16, 0.27, 0.21), lie(-0.33, 0.1, 0.1, 0.14, 0.5), lie(-0.125, 0.27, 0.105, 0.155, 0.12), lie(0.125, 0.27, 0.105, 0.155, -0.12), lie(0.33, 0.1, 0.1, 0.14, -0.5)):
            part.lathe(surface, (0, 0, 0), (0, s, 0), [(0, 1), (0.03, 1), (0.036, 0.94), (0.036, 0)], 24)
            shape = Matrix.Translation(middle) @ Matrix.Rotation(turn * s, 4, "Y") @ Matrix.Diagonal((wide, 1, tall, 1))
            part.pieces[-1].data.transform(shape)


def gateway(part, y):
    half, tall = 3.9, 4.6
    for x in (-half, half):
        part.rod("logs", (x, y, -0.4), (x, y, tall), 0.19, 0.16, 12)
        part.lathe("heart", (x, y, tall), Z, [(0, 0.15), (0.03, 0.12), (0.035, 0)], 12)
        for i in range(8):
            a = math.tau * i / 8
            part.ball("stones", (x + 0.34 * math.cos(a), y + 0.34 * math.sin(a), 0.03), 0.16, 4, 7, 0.75)
        s = math.copysign(1, x)
        part.rods("logs", [((x, y, tall - 1.15), (x - s * 0.95, y, tall - 0.25), 0.075)], 8)
        block((x, y, tall / 2), (0.38, 0.38, tall))
    part.rod("logs", (-half - 0.55, y, tall - 0.18), (half + 0.55, y, tall - 0.18), 0.15, 0.14, 12)
    # The board, hung on chains.
    part.beams("planks", [((-1.15, y, z), (1.15, y, z), 0.3, 0.07, Y) for z in (3.25, 3.56, 3.87)])
    part.beams("timber", [((x, y, 3.08), (x, y, 4.04), 0.1, 0.11, Y) for x in (-1.0, 1.0)])
    part.rods("iron", [((x, y, 4.0), (x, y, 4.3), 0.014) for x in (-1.0, 1.0)], 6)
    paw(part, (0, y, 3.54), 0.95, "cream")


def signpost(part, x, y):
    part.rod("timber", (x, y, -0.4), (x, y, 2.75), 0.075, 0.065, 9)
    part.lathe("red", (x, y, 2.73), Z, [(0, 0.09), (0.06, 0.07), (0.12, 0)], 9)
    for z, turn, surface, long in ((2.45, 0.5, "red", 0.95), (2.17, 2.4, "blue", 0.85), (1.89, -0.7, "cream", 0.9)):
        # Boards with a pointed end.
        shape = [(-0.12, -0.1), (long - 0.13, -0.1), (long, 0), (long - 0.13, 0.1), (-0.12, 0.1)]
        part.side(surface, shape, 0.07, 0.1, 0.004)
        part.pieces[-1].data.transform(Matrix.Translation((x, y, z)) @ Matrix.Rotation(turn, 4, "Z"))
    block((x, y, 1.3), (0.16, 0.16, 2.6))


def barrel(part, x, y, surface):
    part.lathe(surface, (x, y, 0), Z, [(0, 0.28), (0.02, 0.29), (0.28, 0.285), (0.3, 0.3), (0.32, 0.285), (0.57, 0.285), (0.59, 0.3), (0.61, 0.285), (0.87, 0.29), (0.89, 0.28), (0.89, 0.262), (0.87, 0.262), (0.87, 0)], 24, smooth=30)
    block((x, y, 0.44), (0.52, 0.52, 0.88))


def with_colliders(document):
    """Adds a node for each solid part, in the game's axes."""
    scene = document["scenes"][0]["nodes"]
    for index, (centre, size, turn) in enumerate(SOLID):
        scene.append(len(document["nodes"]))
        document["nodes"].append({
            "name": f"solid-{index}",
            "translation": [round(v, 4) for v in (centre.x, centre.z, -centre.y)],
            "rotation": [0, round(math.sin(turn / 2), 6), 0, round(math.cos(turn / 2), 6)],
            "extras": {"skein": [
                {"avian3d::dynamics::rigid_body::RigidBody": "Static"},
                {"avian3d::collision::collider::constructor::ColliderConstructor": {"Cuboid": {"x_length": round(size.x, 4), "y_length": round(size.z, 4), "z_length": round(size.y, 4)}}},
            ]},
        })


def main():
    folder, _ = arguments(__doc__)
    reset()
    part = Part("camp", PALETTE)
    part.vary = 0.2
    shed(part)
    fire(part, 8.5, 1.5)
    gateway(part, 17.0)
    signpost(part, -4.8, 6.5)
    barrel(part, 3.75, -9.0, "blue")
    barrel(part, 4.35, -9.35, "red")
    export(OUT, [finish_tiled(part, folder, 512, 0.6)], with_colliders)


main()
