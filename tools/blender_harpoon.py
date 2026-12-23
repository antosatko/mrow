"""Builds assets/props/harpoon.glb from scratch: an old whaling harpoon gun
on a pedestal, rusted and chipped, as the Reefs put at the end of their
earth pier.

Four nodes, all at real size with the front toward -Y (the game's +Z is
behind the gun, -Z the way it fires):
- `base`: the stone plinth, the iron pedestal and the rope tub. Fixed.
- `mount`: the yoke that turns about the upright axis. Its origin is on that
  axis at the trunnions, `TRUNNION` metres up.
- `gun`: barrel, breech, sight and stock, tilting about the trunnions. Same
  origin as `mount`, so turning and tilting both act about it.
- `harpoon`: the iron loaded in the barrel, the same origin again. The game
  hides it while a shot is away and launches copies of it.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_harpoon.py -- <texture folder>
"""

import math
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
    "stone": Surface("granite", (0.33, 0.33, 0.31), 1.6, contrast=0.8, bump=1.5),
    "concrete": Surface("concrete", (0.36, 0.35, 0.33), 1.0, contrast=1.6, bump=1.6),
    # Old gunmetal green, mostly flaked off to rust.
    "paint": Surface("chipped", (0.11, 0.13, 0.11), 0.8, 0.0, 1.2, contrast=0.45, chips=0.12),
    "rust": Surface("rust", (0.2, 0.15, 0.11), 0.9, 0.3, contrast=0.45),
    "iron": Surface("steel", (0.12, 0.115, 0.11), 0.5, 0.6, 1.5, contrast=0.8),
    "brass": Surface("scratched", (0.38, 0.31, 0.2), 0.3, 0.8, 1.1, contrast=0.7),
    "timber": Surface("timber", (0.34, 0.27, 0.2), 0.6, contrast=1.4),
    "rope": Surface("canvas", (0.24, 0.2, 0.15), 0.1, contrast=1.4),
    "moss": Surface("grain", (0.25, 0.3, 0.13), 0.35, contrast=1.8, bump=2.5),
}


def around(count, start=0.0):
    return [start + math.tau * i / count for i in range(count)]


def polar(r, a, z):
    return Vector((r * math.cos(a), r * math.sin(a), z))


def base():
    part = Part("base", PALETTE)
    # A round plinth of dressed stone, two courses, the upper one stepped in.
    part.lathe("stone", (0, 0, 0), Z, [(0, 1.32), (0.3, 1.32), (0.3, 1.18), (0.52, 1.18), (0.52, 0)], 28, 0.02)
    part.lathe("concrete", (0, 0, 0.52), Z, [(0, 0.95), (0.06, 0.95), (0.06, 0)], 28)
    # Weed in the joints and round the foot.
    for a in around(9, 0.4):
        r = 1.3 + 0.03 * math.sin(a * 3)
        part.ball("moss", polar(r, a, 0.02), 0.09 + 0.05 * math.sin(a * 5) ** 2, 4, 8, 0.4)
    # The iron pedestal: a flared foot bolted down, a column, a bearing ring.
    part.lathe("paint", (0, 0, 0.58), Z, [(0, 0.62), (0.08, 0.6), (0.2, 0.32), (0.32, 0.24), (0.32, 0)], 24)
    part.bolts("rust", (0, 0, 0.66), Z, 0.5, 8, 0.035)
    part.lathe("rust", (0, 0, 0.88), Z, [(0, 0.2), (0.55, 0.17), (0.55, 0)], 20)
    for a in around(4, math.pi / 4):
        part.box("paint", polar(0.3, a, 0.86), (0.04, 0.34, 0.36), 0.008, (0, 0, a + math.pi / 2), 0.4)
    part.lathe("iron", (0, 0, 1.38), Z, [(0, 0.28), (0.08, 0.28), (0.08, 0)], 28)
    part.bolts("rust", (0, 0, 1.46), Z, 0.23, 10, 0.022)
    # The rope tub beside it, with the forerunner coiled in.
    tub = Vector((0.85, 0.55, 0.58))
    part.lathe("timber", tub, Z, [(0, 0.3), (0.42, 0.33), (0.42, 0.29), (0.05, 0.27), (0.05, 0)], 20)
    for z in (0.08, 0.34):
        part.ring("rust", tub + Vector((0, 0, z)), Z, 0.32 + z * 0.07, 0.014, 20, 4)
    for i in range(6):
        part.ring("rope", tub + Vector((0, 0, 0.28 + i * 0.022)), Z, 0.22 - i * 0.018, 0.022, 18, 5)
    # The line up out of the tub toward the gun, hanging slack.
    part.cable("rope", [tub + Vector((0.05, 0.0, 0.4)), tub + Vector((-0.1, -0.2, 0.62)), (0.42, -0.1, 1.2), (0.2, -0.55, 1.6)], 0.02)
    return part


def mount():
    """The yoke: a turntable and two cheeks holding the trunnions."""
    part = Part("mount", PALETTE)
    z0 = 1.46 - TRUNNION
    part.lathe("paint", (0, 0, z0), Z, [(0, 0.3), (0.06, 0.3), (0.1, 0.18), (0.1, 0)], 24)
    for s in (-1, 1):
        part.side("paint", [(-0.22, z0 + 0.08), (0.22, z0 + 0.08), (0.12, 0.1), (-0.1, 0.12)], s * 0.2, s * 0.25)
        part.lathe("rust", (s * 0.25, 0, 0), (s, 0, 0), [(0, 0.07), (0.05, 0.07), (0.05, 0)], 12)
    # The training handles out to each side, worn bright.
    for s in (-1, 1):
        part.rod("rust", (s * 0.25, 0.05, z0 + 0.12), (s * 0.62, 0.3, z0 + 0.2), 0.022, sides=8)
        part.rod("timber", (s * 0.6, 0.28, z0 + 0.2), (s * 0.74, 0.38, z0 + 0.22), 0.03, sides=8)
    return part


def gun():
    """The barrel with its breech, sight and shoulder stock; fires along -Y."""
    part = Part("gun", PALETTE)
    # The barrel: thick at the breech, a ring at the trunnions, a flared muzzle.
    profile = [(0, 0.0), (0.02, 0.15), (0.32, 0.155), (0.36, 0.17), (0.42, 0.17), (0.46, 0.14), (1.38, 0.115), (1.42, 0.135), (1.5, 0.135), (1.5, 0.07), (0.3, 0.07)]
    part.lathe("paint", (0, 0.45, 0), (0, -1, 0), profile, 24)
    part.ring("rust", (0, -0.62, 0), Y, 0.125, 0.018, 24, 6)
    part.ring("rust", (0, -0.98, 0), Y, 0.118, 0.016, 24, 6)
    # Trunnions.
    part.rod("iron", (-0.2, 0, 0), (0.2, 0, 0), 0.055, sides=12)
    # The breech cap and its lock.
    part.lathe("rust", (0, 0.45, 0), Y, [(0, 0.12), (0.06, 0.11), (0.1, 0.06), (0.1, 0)], 16)
    part.box("iron", (0, 0.42, 0.15), (0.08, 0.12, 0.06), 0.01)
    part.rod("iron", (0, 0.42, 0.18), (0.0, 0.56, 0.28), 0.012, sides=6)
    # The shoulder stock, a crooked timber bar behind and below.
    part.rod("rust", (0, 0.52, -0.02), (0, 0.85, -0.12), 0.03, sides=8)
    part.box("timber", (0, 1.02, -0.17), (0.07, 0.4, 0.1), 0.02, (0.25, 0, 0))
    # Iron sight on the barrel.
    part.box("brass", (0, -0.9, 0.13), (0.02, 0.03, 0.05), 0.004)
    part.box("brass", (0, 0.2, 0.17), (0.07, 0.02, 0.05), 0.004)
    return part


def harpoon():
    """The iron: shaft sticking from the muzzle, grenade head, folded barbs,
    and the shackle the line runs to. Along -Y from inside the barrel."""
    part = Part("harpoon", PALETTE)
    part.rod("rust", (0, 0.1, 0), (0, -1.9, 0), 0.032, sides=10)
    # The slide with the shackle, just ahead of the muzzle.
    part.box("iron", (0, -1.18, -0.04), (0.06, 0.24, 0.05), 0.008)
    part.ring("iron", (0, -1.22, -0.1), (1, 0, 0), 0.04, 0.01, 12, 4)
    # Four barbs lying back along the shaft.
    for a in around(4, math.pi / 4):
        way = Vector((math.cos(a), 0, math.sin(a)))
        root = Vector((0, -1.95, 0)) + way * 0.03
        part.hull("rust", [root, root + Vector((0, 0.02, 0)), root + way * 0.03 + Vector((0, 0.42, 0)), root + way * 0.06 + Vector((0, 0.44, 0)), root + way * 0.015 + Vector((0, 0.04, 0.0)) + Vector((0.008, 0, 0.008))], 0.004)
    # The grenade head and its point.
    part.lathe("iron", (0, -1.9, 0), (0, -1, 0), [(0, 0.04), (0.06, 0.085), (0.24, 0.07), (0.32, 0.03), (0.44, 0.0)], 16)
    part.ring("brass", (0, -2.02, 0), Y, 0.083, 0.008, 16, 4)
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
