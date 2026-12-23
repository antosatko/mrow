"""Builds the pier on the Spires' shore in assets/props/ from scratch, in two
halves so that the outer one can be lost: `pier.glb` runs from the shore,
`pier-head.glb` goes on from its end and widens to a landing place. Both run
along +X with the deck's top at height 0 and start at the origin; the car
drives on boxes that `terrain/fixtures/pier.rs` lays to the same measures.
Textures repeat, with no vertex colours; the glass of the head's lantern is
its first material.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_pier.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_surfaces as surfaces  # noqa: E402
from blender_kit import Part, arguments, export, reset  # noqa: E402
from blender_wayside import ASSETS, GLASS, PALETTE, X, Y, Z, dragon, lantern  # noqa: E402

# The measures `pier.rs` shares: length of a half, half the deck's width, and
# where the landing place starts and half its width.
LONG, HALF, HEAD, WIDE = 40.0, 3.3, 27.0, 8.0
# How deep the piles go under the deck.
SHALLOW, DEEP = 16.0, 32.0


def deck(part, x0, x1, half):
    """Planks across, on beams along, with kerbs."""
    rnd = part.random
    planks, x = [], x0
    while x < x1 - 0.05:
        wide = min(rnd.uniform(0.24, 0.34), x1 - x)
        over = [half + rnd.uniform(0.0, 0.14) for _ in range(2)]
        lift = rnd.uniform(-0.012, 0.006)
        planks.append(((x + wide / 2, -over[0], -0.045 + lift), (x + wide / 2, over[1], -0.045 + lift), wide - 0.018, 0.08))
        x += wide
    part.beams("timber", planks)
    count = 2 * round(half / 1.6) + 1
    for i in range(count):
        y = (half - 0.35) * (2 * i / (count - 1) - 1)
        part.beams("tarred", [((x0, y, -0.24), (x1, y, -0.24), 0.2, 0.3)])


def kerb(part, a, b):
    """A low beam along an edge, on blocks."""
    a, b = Vector(a), Vector(b)
    count = max(2, round((b - a).length / 3))
    part.beams("tarred", [(a + Vector((0, 0, 0.2)), b + Vector((0, 0, 0.2)), 0.2, 0.18)])
    part.beams("tarred", [(a.lerp(b, (i + 0.5) / count) + Vector((-0.2, 0, 0.055)), a.lerp(b, (i + 0.5) / count) + Vector((0.2, 0, 0.055)), 0.18, 0.12) for i in range(count)])


def bent(part, x, half, deep, tall=()):
    """A row of piles across the pier, its cap and braces. `tall` ones stand
    over the deck, with rope round them."""
    rnd = part.random
    count = 2 * round(half / 3.3) + 1 if half > 4 else 2
    rows = [(half - 0.1) * (2 * i / (count - 1) - 1) for i in range(count)]
    rods = []
    for y in rows:
        side = 1 if y > 0 else -1
        edge = abs(y) > half - 0.3
        top = 1.15 if edge and side in tall else -0.5
        at = y + side * 0.33 if edge else y
        rods.append(((x, at + side * 0.6 * edge, -deep), (x + rnd.uniform(-0.03, 0.03), at, top), 0.23, 0.19))
        if top > 0:
            part.lathe("copper", (x, at, top - 0.03), Z, [(0, 0.2), (0.05, 0.215), (0.12, 0.12), (0.16, 0)], 10)
            for i in range(4):
                part.ring("rope", (x, at, 0.42 + i * 0.055), Z, 0.215, 0.03, 14, 6)
        # Weed and shells about the waterline, 2.6 m down.
        part.lathe("moss", (x, at + side * 0.045 * edge, -3.3), Z, [(0, 0.23), (0.05, 0.262), (0.8, 0.255), (1.05, 0.2)], 10)
    part.rods("tarred", rods, 10)
    part.beams("tarred", [((x, -half - 0.45, -0.53), (x, half + 0.45, -0.53), 0.26, 0.28)])
    for a, b in zip(rows, rows[1:]):
        part.beams("tarred", [((x + 0.24, a, -0.7), (x + 0.24, b, -3.6), 0.2, 0.07, X), ((x - 0.24, b, -0.7), (x - 0.24, a, -3.6), 0.2, 0.07, X)])


def near_half():
    part = Part("pier", PALETTE)
    part.vary = 0.0
    # It starts in the bank.
    deck(part, -4.0, LONG, HALF)
    for s in (-1, 1):
        kerb(part, (-1.0, s * (HALF - 0.12), 0), (LONG - 0.1, s * (HALF - 0.12), 0))
    for i in range(8):
        x = 2.5 + i * 5.0
        bent(part, x, HALF, SHALLOW + 8 * (i > 3), (1, -1) if i % 2 == 0 else ())
    return part, None


def crane(part, x, y):
    """A hand-turned crane with a barrel on its hook."""
    part.lathe("stone", (x, y, -0.02), Z, [(0, 0.75), (0.3, 0.7), (0.34, 0.6)], 12, 0.02)
    part.rod("tarred", (x, y, 0.3), (x, y, 4.3), 0.2, 0.15, 12)
    way = Vector((0.35, 1 if y > 0 else -1, 0)).normalized()
    at = Vector((x, y, 0))
    tip = at + way * 3.4 + Vector((0, 0, 5.0))
    part.beams("tarred", [(at + Vector((0, 0, 2.0)), tip, 0.2, 0.24), (at + Vector((0, 0, 4.1)), tip, 0.1, 0.12)])
    for z in (1.95, 4.1):
        part.lathe("iron", (x, y, z), Z, [(0, 0.2), (0, 0.235), (0.14, 0.235), (0.14, 0.2)], 12)
    part.rod("iron", at - way * 0.3 + Vector((0, 0, 1.2)), at - way * 0.55 + Vector((0, 0, 1.2)), 0.16, sides=12)
    part.cable("rope", [at + Vector((0, 0, 1.25)) - way * 0.4, at + Vector((0, 0, 4.35)) - way * 0.1, tip + Vector((0, 0, 0.1))], 0.025, 6, 5)
    hook = tip - Vector((0, 0, 3.0))
    part.rod("rope", tip, hook, 0.022, sides=6)
    part.lathe("timber", hook - Vector((0, 0, 0.95)), Z, [(0, 0.27), (0.2, 0.33), (0.45, 0.35), (0.7, 0.33), (0.9, 0.27)], 14)
    for z in (0.14, 0.34, 0.6, 0.78):
        part.lathe("iron", hook - Vector((0, 0, 0.95 - z)), Z, [(0, 0.3), (0, 0.352), (0.05, 0.355), (0.05, 0.3)], 14)


def far_half():
    part, glass = Part("pier-head", PALETTE), Part("glass", {"glass": GLASS})
    deck(part, 0.0, HEAD, HALF)
    deck(part, HEAD, LONG, WIDE)
    for s in (-1, 1):
        kerb(part, (0.1, s * (HALF - 0.12), 0), (HEAD, s * (HALF - 0.12), 0))
        kerb(part, (HEAD + 0.12, s * WIDE, 0), (LONG - 0.2, s * WIDE, 0))
        for y in (HALF + 0.4, WIDE - 0.2):
            part.box("tarred", (HEAD + 0.12, s * y, 0.12), (0.2, 0.5, 0.24), 0.01)
    part.beams("tarred", [((LONG - 0.12, -WIDE, 0.2), (LONG - 0.12, WIDE, 0.2), 0.2, 0.18)])
    for i in range(6):
        bent(part, 0.0 + i * 5.0 + 2.5, HALF, DEEP, (1, -1) if i % 2 == 0 else ()) if i < 5 else None
    for x in (HEAD + 0.6, HEAD + 6.5, LONG - 0.6):
        bent(part, x, WIDE, DEEP, (1, -1))
    # Two serpents' heads look out to sea from the corners.
    for s in (-1, 1):
        x, y = LONG - 0.5, s * (WIDE + 0.32)
        dragon(part, "tarred", [(x, y, 1.0), (x + 0.12, y, 1.7), (x + 0.3, y, 2.3), (x + 0.32, y, 2.8), (x + 0.45, y, 3.15)], 0.4)
    crane(part, LONG - 5.0, WIDE - 1.6)
    # The lamp at the end, and what waits to be loaded.
    x, y = LONG - 1.2, -WIDE + 1.4
    part.rod("tarred", (x, y, -0.1), (x, y, 3.6), 0.13, 0.1, 10)
    lantern(part, glass, (x, y, 3.6), 0.27, 0.6)
    for cx, cy, cz, size, turn in ((LONG - 3.2, -WIDE + 1.3, 0, 1.0, 0.1), (LONG - 4.5, -WIDE + 1.4, 0, 1.1, -0.15), (LONG - 3.8, -WIDE + 1.3, 1.03, 0.8, 0.4)):
        part.box("timber", (cx, cy, cz + size / 2), (size, size, size), 0.02, (0, 0, turn))
        for z in (0.12, 0.88):
            part.box("tarred", (cx, cy, cz + size * z), (size * 1.04, size * 1.04, size * 0.12), 0.01, (0, 0, turn))
    for i in range(5):
        part.ring("rope", (LONG - 1.6, 3.2, 0.03 + i * 0.05), Z, 0.42 - 0.02 * i, 0.032, 22, 6)
    return part, glass


def finish(part, glass, folder):
    """One object with a repeating material for each surface, the glass's
    first."""
    parts = [glass, part] if glass else [part]
    objects = []
    for each in parts:
        obj = each.join()
        used = {face.material_index for face in obj.data.polygons}
        for index, name in enumerate(each.names):
            if index in used:
                look = surfaces.images(each.palette[name], folder, 128 if each is glass else 512)
                obj.data.materials[index] = surfaces._standard(name, *look)
        obj.data.attributes.remove(obj.data.attributes["level"])
        objects.append(obj)
    first = objects[0]
    if glass:
        import bpy

        bpy.ops.object.select_all(action="DESELECT")
        for obj in objects:
            obj.select_set(True)
        bpy.context.view_layer.objects.active = first
        bpy.ops.object.join()
    first.name = first.data.name = part.name
    assert not first.data.color_attributes, "no vertex colours"
    return first


PROPS = {"pier": near_half, "pier-head": far_half}


def main():
    folder, only = arguments(__doc__)
    for name, build in PROPS.items():
        if only is None or name in only:
            reset()
            export(ASSETS / "props" / f"{name}.glb", [finish(*build(), folder)])


if __name__ == "__main__":
    main()
