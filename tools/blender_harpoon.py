"""Builds assets/props/harpoon.glb from scratch: an old whaling harpoon gun
on a pedestal, rusted and chipped, as the Reefs put at the end of their
earth pier.

Four nodes, all at real size. The gun fires along Blender's -Y, which is the
game's +Z:
- `base`: the stone plinth, the iron pedestal and the line's tub. Fixed.
- `mount`: the fork that turns about the upright axis. Its origin is on that
  axis at the trunnions, `TRUNNION` metres up.
- `gun`: barrel, breech, sights, tiller and line pan, tilting about the trunnions. Same
  origin as `mount`, so turning and tilting both act about it.
- `harpoon`: the iron loaded in the barrel, the same origin again. The game
  hides it while a shot is away and launches copies of it.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_harpoon.py -- <texture folder>
"""

import math
import random
import sys
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
Y, Z = (0, 1, 0), (0, 0, 1)
TRUNNION = 1.72

PALETTE = {
    "stone": Surface("granite", (0.33, 0.32, 0.3), 1.2, contrast=0.55, bump=1.2),
    "concrete": Surface("concrete", (0.36, 0.35, 0.33), 1.0, contrast=1.6, bump=1.6),
    # Old gunmetal green, mostly flaked off to rust.
    "paint": Surface("chipped", (0.11, 0.13, 0.11), 0.8, 0.0, 1.2, contrast=0.45, chips=0.12),
    "rust": Surface("rust", (0.2, 0.15, 0.11), 0.9, 0.3, contrast=0.45),
    "iron": Surface("steel", (0.2, 0.19, 0.18), 0.5, 0.6, 1.5, contrast=0.8),
    "brass": Surface("scratched", (0.38, 0.31, 0.2), 0.3, 0.8, 1.1, contrast=0.7),
    "timber": Surface("timber", (0.34, 0.27, 0.2), 0.6, contrast=1.4),
    "rope": Surface("canvas", (0.24, 0.2, 0.15), 0.1, contrast=1.4),
    "moss": Surface("grain", (0.25, 0.3, 0.13), 0.35, contrast=1.8, bump=2.5),
}


def around(count, start=0.0):
    return [start + math.tau * i / count for i in range(count)]


def polar(r, a, z):
    return Vector((r * math.cos(a), r * math.sin(a), z))


def block(part, low, high, inner, outer, a0, a1, chance):
    """One dressed stone of a round course."""
    points = []
    for z in (low, high):
        for a in (a0, (a0 + a1) / 2, a1):
            points.append(polar(outer + chance.uniform(-0.012, 0.012), a, z))
        for a in (a0, a1):
            points.append(polar(inner, a, z))
    part.hull("stone", points, 0.014)


def base():
    part = Part("base", PALETTE)
    chance = random.Random(7)
    # A round plinth of dressed stones, two courses with open joints, the
    # upper one stepped in, round a core of old concrete.
    part.lathe("concrete", (0, 0, 0), Z, [(0, 1.27), (0.29, 1.27), (0.29, 1.13), (0.505, 1.13), (0.53, 1.0), (0.53, 0)], 32)
    for low, high, outer, count, start in ((0.0, 0.298, 1.32, 13, 0.0), (0.302, 0.52, 1.18, 11, 0.2)):
        step = math.tau / count
        for a in around(count, start):
            block(part, low, high + chance.uniform(-0.008, 0.004), outer - 0.24, outer, a + 0.007, a + step - 0.007, chance)
    # Weed low in the joints.
    for a in around(13):
        part.ball("moss", polar(1.305, a + 0.02, 0.03), chance.uniform(0.03, 0.07), 4, 7, 0.5)
    # The iron pedestal: a bolted foot plate, a waisted column with ribs
    # that run into it, and the bearing ring.
    part.lathe("rust", (0, 0, 0.53), Z, [(0, 0.5), (0.035, 0.5), (0.035, 0)], 28, 0.006)
    part.bolts("iron", (0, 0, 0.565), Z, 0.43, 8, 0.03, math.pi / 8)
    column = [(0, 0.34), (0.04, 0.33), (0.12, 0.235), (0.24, 0.185), (0.5, 0.17), (0.62, 0.185), (0.68, 0.23), (0.7, 0.23), (0.7, 0)]
    part.lathe("paint", (0, 0, 0.56), Z, column, 28)
    for a in around(8):
        across = Vector((-math.sin(a), math.cos(a), 0)) * 0.014
        outline = [polar(0.12, a, 0.56), polar(0.45, a, 0.56), polar(0.45, a, 0.6), polar(0.2, a, 0.86), polar(0.12, a, 0.88)]
        part.hull("paint", [p + across * s for p in outline for s in (-1, 1)], 0.004)
    part.lathe("iron", (0, 0, 1.24), Z, [(0, 0.27), (0.06, 0.27), (0.06, 0)], 32, 0.006)
    part.bolts("rust", (0, 0, 1.24), (0, 0, -1), 0.25, 10, 0.016)
    # A tub with the rest of the line. It runs out to a few turns round the
    # column, made fast there.
    tub = polar(0.85, 0.65, 0.53)
    part.lathe("timber", tub, Z, [(0, 0.24), (0.36, 0.28), (0.36, 0.25), (0.05, 0.215), (0.05, 0)], 18)
    for z in (0.07, 0.28):
        part.ring("rust", tub + Vector((0, 0, z)), Z, 0.243 + z * 0.11, 0.011, 20, 4)
    for r, z in ((0.225, 0.2), (0.18, 0.205), (0.135, 0.2), (0.215, 0.24), (0.165, 0.245), (0.12, 0.235)):
        part.ring("rope", tub + Vector((0.01 * math.sin(r * 90), 0.01 * math.cos(r * 70), z)), Z, r, 0.021, 18, 6)
    for i in range(4):
        part.ring("rope", (0, 0, 0.98 + i * 0.036), Z, 0.193, 0.019, 22, 6)
    out = polar(0.2, 0.2, 1.08)
    part.cable("rope", [tub + polar(0.2, 2.4, 0.24), tub + polar(0.24, 3.0, 0.38), tub + polar(0.38, 3.4, 0.36), polar(0.36, 0.45, 0.93), out], 0.019)
    return part


def arc(radius, start, end, count):
    return [(radius * math.cos(start + (end - start) * i / count), radius * math.sin(start + (end - start) * i / count)) for i in range(count + 1)]


def mount():
    """The fork: a turntable and two arms holding the trunnions, with the
    handwheel that tilts the gun."""
    part = Part("mount", PALETTE)
    z0 = 1.3 - TRUNNION
    part.lathe("paint", (0, 0, z0), Z, [(0, 0.26), (0.045, 0.26), (0.045, 0)], 32, 0.008)
    outline = [(-0.17, z0 + 0.02), (0.17, z0 + 0.02), (0.15, z0 + 0.1), (0.1, -0.12), *arc(0.115, 0.0, math.pi, 10), (-0.1, -0.12), (-0.15, z0 + 0.1)]
    for s in (-1, 1):
        part.side("paint", outline, *sorted((s * 0.195, s * 0.25)), bevel=0.01)
        # A rib up the outside, the bearing cap and its bolts.
        part.hull("paint", [(s * x, y, z) for x, z in ((0.24, z0 + 0.03), (0.32, z0 + 0.03), (0.27, -0.14), (0.24, -0.14)) for y in (-0.018, 0.018)], 0.005)
        part.lathe("rust", (s * 0.245, 0, 0), (s, 0, 0), [(0, 0.095), (0.022, 0.095), (0.022, 0)], 20, 0.005)
        part.bolts("iron", (s * 0.267, 0, 0), (s, 0, 0), 0.074, 6, 0.011)
        part.lathe("brass", (s * 0.265, 0, 0), (s, 0, 0), [(0, 0.045), (0.025, 0.04), (0.035, 0.025), (0.035, 0)], 16)
    # The handwheel, on the right of who stands at the breech.
    hub = Vector((-0.4, 0.16, z0 + 0.17))
    part.rod("iron", (-0.2, 0.1, z0 + 0.17), hub + Vector((0.13, 0, 0)), 0.018, sides=10)
    part.rod("iron", hub + Vector((0.14, 0, 0)), hub - Vector((0.03, 0, 0)), 0.024, sides=10)
    part.ring("rust", hub, (1, 0, 0), 0.13, 0.013, 24, 6)
    for a in around(4, 0.5):
        part.rod("rust", hub, hub + Vector((0, 0.13 * math.cos(a), 0.13 * math.sin(a))), 0.009, sides=6)
    knob = hub + Vector((-0.01, 0.13 * math.cos(1.3), 0.13 * math.sin(1.3)))
    part.rod("timber", knob, knob - Vector((0.09, 0, 0)), 0.017, sides=10, bevel=0.004)
    return part


def gun():
    """The barrel with its breech, sights, recoil cylinder, line pan and the
    tiller it is aimed by; fires along -Y."""
    part = Part("gun", PALETTE)
    ahead = (0, -1, 0)
    # Stout at the breech, stepped down to a slim chase and a swelled muzzle,
    # and bored out for the shaft.
    profile = [
        (0, 0.0), (0, 0.13), (0.03, 0.15), (0.3, 0.155), (0.34, 0.165), (0.52, 0.165), (0.56, 0.145), (0.8, 0.13), (0.82, 0.112),
        (1.32, 0.092), (1.4, 0.105), (1.46, 0.125), (1.5, 0.122), (1.5, 0.062), (0.9, 0.055), (0.9, 0),
    ]
    part.lathe("paint", (0, 0.45, 0), ahead, profile, 32)
    for y, r, wide in ((0.28, 0.157, 0.05), (-0.36, 0.13, 0.05), (-0.74, 0.11, 0.045)):
        part.lathe("rust", (0, y, 0), ahead, [(0, r - 0.01), (0, r + 0.012), (wide, r + 0.012), (wide, r - 0.01)], 32, 0.004)
    part.rod("iron", (-0.21, 0, 0), (0.21, 0, 0), 0.06, sides=20)
    # The breech: a screwed plug with its lever, and the lock on top.
    part.lathe("iron", (0, 0.44, 0), Y, [(0, 0.12), (0.05, 0.12), (0.06, 0.1), (0.11, 0.095), (0.13, 0.06), (0.13, 0)], 24, 0.004)
    part.bolts("rust", (0, 0.49, 0), Y, 0.108, 8, 0.012)
    part.box("rust", (0, 0.36, 0.165), (0.07, 0.16, 0.05), 0.01)
    part.side("iron", [(0.4, 0.17), (0.45, 0.17), (0.5, 0.235), (0.485, 0.25), (0.43, 0.215)], -0.013, 0.013, 0.004)
    part.rod("brass", (0, 0.3, 0.18), (0, 0.3, 0.215), 0.016, sides=10)
    part.rod("iron", (0.0, 0.56, 0), (0.17, 0.57, 0.05), 0.013, sides=8)
    part.ball("iron", (0.18, 0.57, 0.053), 0.024, 6, 10)
    # The tiller: an iron bar curving back and down to a timber grip, with
    # the trigger in its guard.
    part.cable("iron", [(0, 0.55, 0), (0, 0.68, 0.0), (0, 0.84, -0.03), (0, 0.98, -0.1), (0, 1.06, -0.18)], 0.026, 10)
    part.rod("timber", (0, 1.035, -0.155), (0, 1.16, -0.3), 0.033, 0.039, sides=14, bevel=0.006)
    part.rod("brass", (0, 1.155, -0.295), (0, 1.17, -0.312), 0.041, sides=14, bevel=0.004)
    part.ring("rust", (0, 0.94, -0.15), (1, 0, 0), 0.05, 0.007, 16, 5)
    part.rod("iron", (0, 0.95, -0.09), (0, 0.935, -0.155), 0.007, sides=6)
    # Sights: a notched leaf behind and a bead on a post before.
    part.box("brass", (0, 0.12, 0.175), (0.05, 0.03, 0.03), 0.004)
    for s in (-1, 1):
        part.box("brass", (s * 0.015, 0.12, 0.205), (0.016, 0.01, 0.045), 0.002)
    part.rod("brass", (0, -0.97, 0.1), (0, -0.97, 0.185), 0.008, 0.006, sides=8)
    part.ball("brass", (0, -0.97, 0.19), 0.013, 5, 8)
    # The recoil cylinder slung under the barrel.
    part.lathe("rust", (0, -0.14, -0.2), ahead, [(0, 0), (0, 0.045), (0.02, 0.055), (0.4, 0.055), (0.42, 0.045), (0.42, 0.022), (0.53, 0.022), (0.53, 0)], 20)
    for y in (-0.2, -0.5):
        part.box("paint", (0, y, -0.14), (0.05, 0.05, 0.1), 0.006)
    # The pan under the muzzle, with the first of the line coiled in it.
    pan = Vector((0, -0.84, -0.3))
    part.lathe("rust", pan, Z, [(0, 0.15), (0.05, 0.18), (0.05, 0.168), (0.012, 0.14), (0.012, 0)], 24)
    for s in (-1, 1):
        part.rod("iron", pan + Vector((s * 0.172, 0, 0.04)), (s * 0.085, -0.84, -0.03), 0.01, sides=8)
    for r, z in ((0.125, 0.032), (0.085, 0.032), (0.13, 0.064), (0.09, 0.066), (0.05, 0.05), (0.115, 0.096)):
        part.ring("rope", pan + Vector((0.006 * math.sin(r * 80), 0, z)), Z, r, 0.017, 20, 6)
    return part


def harpoon():
    """The iron: a shaft in the barrel, the shackle its line runs from, four
    flukes tied back and the grenade head. Its point is 2.34 m ahead."""
    part = Part("harpoon", PALETTE)
    part.rod("iron", (0, 0.0, 0), (0, -1.86, 0), 0.034, sides=14)
    # The collar and shackle just ahead of the muzzle, and the line down to
    # the pan.
    part.lathe("rust", (0, -1.12, 0), (0, -1, 0), [(0, 0.03), (0, 0.05), (0.09, 0.05), (0.09, 0.03)], 16, 0.004)
    part.ring("iron", (0, -1.165, -0.075), (1, 0, 0), 0.034, 0.009, 14, 6)
    part.cable("rope", [(0, -1.165, -0.105), (0.015, -1.13, -0.17), (0.02, -1.03, -0.2), (0.05, -0.95, -0.205)], 0.016)
    # The head: a hinge block, flukes folded back on it and lashed down.
    part.lathe("rust", (0, -1.8, 0), (0, -1, 0), [(0, 0.03), (0.03, 0.058), (0.14, 0.062), (0.16, 0.05), (0.16, 0)], 16)
    for a in around(4, math.pi / 4):
        way = Vector((math.cos(a), 0, math.sin(a)))
        side = Vector((-math.sin(a), 0, math.cos(a)))
        points = []
        # Distance back, inner and outer radius, half width.
        for y, inner, outer, wide in ((-1.93, 0.04, 0.072, 0.014), (-1.85, 0.045, 0.082, 0.017), (-1.52, 0.055, 0.075, 0.03), (-1.44, 0.068, 0.074, 0.01)):
            points += [Vector((0, y, 0)) + way * r + side * w for r in (inner, outer) for w in (-wide, wide)]
        part.hull("iron", points, 0.004)
        part.rod("brass", Vector((0, -1.9, 0)) + way * 0.06 - side * 0.024, Vector((0, -1.9, 0)) + way * 0.06 + side * 0.024, 0.01, sides=8)
    for i in range(3):
        part.ring("rope", (0, -1.6 - i * 0.02, 0), Y, 0.083, 0.009, 18, 5)
    part.lathe("rust", (0, -1.95, 0), (0, -1, 0), [(0, 0.05), (0.02, 0.068), (0.16, 0.066), (0.25, 0.048), (0.33, 0.022), (0.39, 0)], 20)
    part.ring("brass", (0, -2.0, 0), Y, 0.067, 0.007, 20, 5)
    return part


def name_nodes(document):
    """Names each node after its mesh, without the order prefix."""
    for node in document["nodes"]:
        node["name"] = document["meshes"][node["mesh"]]["name"]


def main():
    folder, _ = arguments(__doc__)
    reset()
    objects = [finish_tiled(base(), folder, 512, 0.6, 0.0)]
    for build in (mount, gun, harpoon):
        obj = finish_tiled(build(), folder, 512, 0.3, None)
        obj.location = (0, 0, TRUNNION)
        objects.append(obj)
    export(OUT / "harpoon.glb", objects, name_nodes)


if __name__ == "__main__":
    main()
