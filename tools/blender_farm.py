"""Builds the farm machines and buildings of assets/props/ from scratch: one
mesh each, standing on the origin.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_farm.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_baked, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_wheels import dish, lugged, tyre  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def painted(tint, **options):
    """Old machine paint, scratched to the metal and rusty at the edges."""
    return Surface("paint", tint, **{"tile": 1.6, "rough": 1.5, "chips": 0.3, "contrast": 0.7, "wear": 0.8, "bare": (0.42, 0.25, 0.15), "bare_metal": 0.2, "grime": 0.9, **options})


PALETTE = {
    "zinc": Surface("steel", (0.63, 0.64, 0.64), 1.2, 0.55, 1.5, contrast=1.6),
    "zinc-dull": Surface("steel", (0.52, 0.53, 0.53), 1.0, 0.5, 1.7, contrast=2.0),
    "zinc-worn": Surface("rust", None, 2.2, 0.3, 1.0),
    "roof": Surface("rust", None, 3.0, 0.3, 1.0),
    "iron": Surface("steel", (0.24, 0.235, 0.23), 0.6, 0.6, 1.7, contrast=2.0, wear=0.6, bare=(0.4, 0.24, 0.15), bare_metal=0.2, grime=0.7),
    "steel": Surface("scratched", (0.62, 0.62, 0.62), 0.4, 0.95, 0.9, across=True),
    "concrete": Surface("concrete", (0.55, 0.53, 0.49), 1.5, contrast=1.3),
    "green": painted((0.13, 0.3, 0.15)),
    "green-dark": painted((0.1, 0.23, 0.12)),
    "red": painted((0.5, 0.1, 0.07)),
    "orange": painted((0.68, 0.23, 0.08), rough=1.1),
    "rubber": Surface("rubber", (0.12, 0.115, 0.11), 0.4, 0.0, 1.2, grime=1.0),
    "rim": painted((0.72, 0.68, 0.55)),
    "grain": Surface("grain", (0.76, 0.58, 0.3), 0.8, contrast=1.4, bump=1.5, grime=0.0),
    "lamp": Surface("rubber", (0.6, 0.06, 0.04), 0.3, 0.0, 0.35, contrast=0.2, bump=0.2, grime=0.3),
    "glass": Surface("steel", (0.75, 0.75, 0.7), 0.5, 0.3, 0.3, bump=0.1, grime=0.3),
    "water": Surface("steel", (0.1, 0.13, 0.1), 3.0, 0.0, 0.12, bump=0.2),
    "yellow": painted((0.8, 0.58, 0.1)),
    "dark": Surface("rubber", (0.05, 0.05, 0.05), 0.3, 0.0, 1.0),
    "wood": Surface("timber", None, 1.3, wear=0.3, bare=(0.55, 0.48, 0.4), bare_metal=0.0),
    "planks": Surface("timber", (0.5, 0.4, 0.3), 1.1, contrast=1.1, wear=0.3, bare=(0.6, 0.5, 0.4), bare_metal=0.0),
    "straw": Surface("straw", (0.76, 0.62, 0.34), 0.7, contrast=1.8, bump=2.0, grime=0.25),
    "twine": Surface("canvas", (0.3, 0.42, 0.55), 0.1),
    "leather": Surface("leather", (0.14, 0.12, 0.11), 0.4, 0.0, 1.0, wear=0.3, bare=(0.4, 0.33, 0.27), bare_metal=0.0),
    "canvas": Surface("canvas", (0.72, 0.68, 0.58), 0.3, bump=1.5),
    "stripe": Surface("canvas", (0.2, 0.36, 0.24), 0.3, bump=1.5),
    "apple": Surface("leather", (0.62, 0.1, 0.07), 0.3, 0.0, 0.6, contrast=0.6, bump=0.3),
    "pumpkin": Surface("leather", (0.8, 0.36, 0.06), 0.4, 0.0, 0.7, contrast=0.6, bump=0.4),
    "leaf": Surface("leather", (0.25, 0.42, 0.12), 0.2, 0.0, 0.9, contrast=1.2),
}


def silo():
    part = Part("silo", PALETTE)
    part.vary = 0.08
    radius, foot, tiers, tier, sides = 2.15, 0.3, 7, 0.88, 32
    part.lathe("concrete", (0, 0, 0), Z, [(0, radius + 0.15), (foot, radius + 0.15)], sides, 0.03)
    # Corrugated tiers, each bolted to the next under a hoop.
    for i in range(tiers):
        low = foot + i * tier
        wave = []
        for rib in range(5):
            at = rib * tier / 5
            wave += [(at, radius - 0.025), (at + tier / 10, radius + 0.02)]
        wave.append((tier, radius - 0.025))
        part.lathe(("zinc-worn", "zinc-worn", "zinc-dull", "zinc")[min(i, 2 + i % 2)], (0, 0, low), Z, wave, sides, smooth=50)
        part.lathe("zinc-dull", (0, 0, low + tier - 0.03), Z, [(0, radius + 0.03), (0.06, radius + 0.03)], sides)
    top = foot + tiers * tier
    # Upright stiffeners.
    for i in range(12):
        a = math.tau * (i + 0.5) / 12
        part.box("zinc-dull", ((radius + 0.04) * math.cos(a), (radius + 0.04) * math.sin(a), foot + tiers * tier / 2), (0.05, 0.1, tiers * tier), 0, turn=(0, 0, a))
    # Conical roof with standing seams, a collar and a vent cap.
    eave, peak, collar = radius + 0.16, 1.35, 0.42
    part.lathe("roof", (0, 0, top - 0.04), Z, [(0, eave - 0.06), (0, eave), (0.05, eave), (peak, collar)], sides, smooth=20)
    for i in range(16):
        a = math.tau * i / 16
        part.rod("roof", (eave * math.cos(a), eave * math.sin(a), top + 0.03), (collar * math.cos(a), collar * math.sin(a), top + peak - 0.02), 0.028, sides=5)
    part.lathe("zinc-dull", (0, 0, top + peak - 0.1), Z, [(0, collar), (0.24, collar), (0.24, collar + 0.1), (0.29, collar + 0.1), (0.5, 0.08), (0.5, 0)], 20, smooth=30)
    # Ladder and safety hoops, up the +X side and on to the roof.
    lx = radius + 0.2
    for y in (-0.22, 0.22):
        part.rod("iron", (lx, y, 0.35), (lx, y, top + 0.35), 0.024, sides=6)
        part.rod("iron", (lx, y, top + 0.35), (collar + 0.1, y, top + peak + 0.1), 0.022, sides=6)
    for i in range(20):
        z = 0.6 + i * 0.31
        part.rod("iron", (lx, -0.22, z), (lx, 0.22, z), 0.014, sides=5)
    for i in range(5):
        z = 2.5 + i * 0.95
        part.cable("iron", [(lx, -0.24, z), (lx + 0.35, -0.33, z), (lx + 0.62, 0, z), (lx + 0.35, 0.33, z), (lx, 0.24, z)], 0.018, 5, 2)
    for y, x in ((-0.33, 0.35), (0.0, 0.62), (0.33, 0.35)):
        part.rod("iron", (lx + x, y, 2.5), (lx + x, y, 6.3), 0.014, sides=5)
    # Door, with a frame, hinges and a wheel lock, on the -Y side.
    front = -(radius + 0.03)
    part.box("iron", (0, front, 1.35), (1.0, 0.14, 1.7), 0.015)
    part.box("zinc", (0, front - 0.06, 1.35), (0.84, 0.08, 1.54), 0.02)
    for z in (0.85, 1.85):
        part.box("iron", (-0.36, front - 0.11, z), (0.22, 0.03, 0.09), 0.006)
    part.ring("red", (0.12, front - 0.17, 1.35), (0, 1, 0), 0.15, 0.018, 16, 6)
    part.rod("iron", (0.12, front, 1.35), (0.12, front - 0.18, 1.35), 0.025, sides=8)
    # Filling pipe up the back, and the unloading auger with its motor.
    py = radius + 0.18
    part.cable("zinc", [(0.5, py, 0.9), (0.5, py, 3.5), (0.5, py, top - 0.2), (0.42, py - 0.45, top + 0.6), (0.18, 0.4, top + peak + 0.2)], 0.09, 10, 4)
    for z in (1.5, 3.3, 5.1):
        part.box("iron", (0.5, py - 0.06, z), (0.26, 0.2, 0.06), 0.008)
    part.lathe("zinc-dull", (0.5, py, 0.75), Z, [(0, 0.12), (0.18, 0.12)], 12, 0.01)
    part.rod("zinc-dull", (-1.2, -1.6, 0.42), (-1.6, -1.95, 0.55), 0.13, sides=12)
    part.box("red", (-1.68, -2.0, 0.52), (0.32, 0.32, 0.38), 0.03, turn=(0, 0, 0.9))
    return part


def trailer():
    """Built with the drawbar along +Y, then turned to run along X."""
    part = Part("trailer", PALETTE)
    back, front, half, floor, top = -2.75, 1.25, 1.2, 1.2, 2.55
    # Tub: floor, sides, and headboard, open above the grain.
    part.box("green-dark", (0, (back + front) / 2, floor), (2 * half, front - back, 0.1), 0.015)
    for side in (-1, 1):
        part.box("green", (side * half, (back + front) / 2, (floor + top) / 2), (0.05, front - back, top - floor), 0.01)
        for z in (floor + 0.06, floor + 0.68, top):
            part.box("green", (side * (half + 0.045), (back + front) / 2, z), (0.1, front - back + 0.08, 0.11), 0.014)
        for i in range(7):
            y = back + 0.06 + i * (front - back - 0.12) / 6
            part.box("green", (side * (half + 0.05), y, (floor + top) / 2), (0.08, 0.1, top - floor), 0.012)
        for y in (back - 0.02,):
            part.box("lamp", (side * 0.95, y - 0.1, floor - 0.12), (0.24, 0.05, 0.11), 0.01)
        for y in (-1.9, -0.3):
            part.box("yellow", (side * (half + 0.1), y, floor + 0.06), (0.012, 0.14, 0.06), 0)
    for y, out in ((back, -1), (front, 1)):
        part.box("green", (0, y, (floor + top) / 2), (2 * half, 0.05, top - floor), 0.01)
        for z in (floor + 0.06, floor + 0.68, top):
            part.box("green", (0, y + out * 0.045, z), (2 * half + 0.18, 0.09, 0.11), 0.014)
        for x in (-0.6, 0, 0.6):
            part.box("green", (x, y + out * 0.045, (floor + top) / 2), (0.1, 0.07, top - floor), 0.012)
    # Tailgate hinges and latches.
    for x in (-0.95, 0.95):
        part.rod("iron", (x - 0.1, back - 0.11, top + 0.05), (x + 0.1, back - 0.11, top + 0.05), 0.035, sides=8)
        part.box("iron", (x, back - 0.1, floor + 0.12), (0.07, 0.05, 0.3), 0.008)
    # A heap of grain.
    part.hull("grain", [(x, y, 2.38) for x in (-1.17, 1.17) for y in (back + 0.04, front - 0.04)]
              + [(x, y, 2.6) for x in (-0.7, 0.7) for y in (back + 0.7, front - 0.7)]
              + [(0.1, -1.4, 2.8), (-0.1, -0.1, 2.77)], 0.12)
    # Chassis, tipping ram and drawbar.
    for side in (-1, 1):
        part.box("red", (0.42 * side, -0.75, 0.98), (0.11, 3.9, 0.2), 0.015)
        part.side("red", [(1.1, 0.9), (1.1, 1.07), (2.55, 0.72), (2.55, 0.6)], *sorted((0.36 * side, 0.46 * side)), 0.012)
    for y in (-2.6, -1.0, 0.2, 1.15):
        part.box("red", (0, y, 0.98), (0.84, 0.12, 0.16), 0.012)
    part.box("red", (0, 2.02, 0.76), (0.86, 0.1, 0.14), 0.012)
    for side in (-1, 1):
        part.rod("red", (0.4 * side, 2.0, 0.76), (0.04 * side, 2.62, 0.63), 0.055, sides=8)
    part.ring("iron", (0, 2.72, 0.63), Z, 0.075, 0.028, 16, 8)
    part.lathe("iron", (0, 0.55, 0.85), (0, -0.25, 1), [(0, 0.1), (0.2, 0.1), (0.2, 0.075), (0.36, 0.075)], 14)
    # Jack stand and hoses.
    part.rod("red", (0.32, 2.05, 0.95), (0.32, 2.05, 0.45), 0.05, sides=10)
    part.rod("iron", (0.32, 2.05, 0.5), (0.32, 2.05, 0.03), 0.034, sides=10)
    part.lathe("iron", (0.32, 2.05, 0), Z, [(0, 0.13), (0.03, 0.13)], 12)
    part.cable("rubber", [(-0.1, 1.2, 1.0), (-0.12, 1.7, 0.98), (-0.05, 2.2, 0.8), (-0.02, 2.55, 0.85)], 0.018, 6, 4)
    # Tandem axles on a rocking beam, with mudguards.
    for side in (-1, 1):
        part.side("iron", [(-1.95, 0.5), (-1.95, 0.64), (-1.3, 0.86), (-1.1, 0.86), (-0.45, 0.64), (-0.45, 0.5)], *sorted((0.55 * side, 0.66 * side)), 0.012)
        for y in (-1.82, -0.58):
            lugged(part, (1.0 * side, y, 0.56), side, 0.56, 0.42, 0.3)
            dish(part, (1.0 * side, y, 0.56), side, 0.3, 0.42, "rim")
    for y in (-1.82, -0.58):
        part.rod("iron", (-0.9, y, 0.56), (0.9, y, 0.56), 0.06, sides=10)
    return part


def bale(part, centre, size, turn=0.0):
    """A straw bale with its two strings."""
    part.box("straw", centre, size, 0.05, turn=(0, 0, turn), segments=3)
    long = max(range(2), key=lambda i: size[i])
    for at in (-0.24, 0.24):
        loop = list(size)
        loop[long] = 0.018
        loop = [v if i == long else v + 0.012 for i, v in enumerate(loop)]
        shift = Vector((0, 0, 0))
        shift[long] = at * size[long]
        shift.rotate(Matrix.Rotation(turn, 3, "Z"))
        part.box("twine", Vector(centre) + shift, loop, 0.04, turn=(0, 0, turn))


def hay_wagon():
    part = Part("hay-wagon", PALETTE)
    part.vary = 0.18
    back, front, half, floor = -2.3, 1.1, 1.05, 1.02
    part.beams("planks", [((-half + 0.1 + i * 0.211, back, floor), (-half + 0.1 + i * 0.211, front, floor), 0.198, 0.05) for i in range(10)])
    part.beams("wood", [((-half, y, floor - 0.08), (half, y, floor - 0.08), 0.1, 0.11) for y in (back + 0.12, -1.3, -0.4, 0.4, front - 0.12)])
    part.beams("wood", [((x, back, floor - 0.2), (x, front, floor - 0.2), 0.11, 0.14) for x in (-0.45, 0.45)])
    # Slatted sides on stakes, a hay rack at each end.
    for side in (-1, 1):
        x = side * half
        part.beams("wood", [((x, y, floor - 0.12), (x + side * 0.05, y, floor + 0.78), 0.09, 0.07, X) for y in (back + 0.06, -1.45, -0.6, 0.25, front - 0.06)])
        part.beams("planks", [((x - side * 0.05, back, floor + 0.14 + i * 0.21), (x - side * 0.05, front, floor + 0.14 + i * 0.21), 0.15, 0.028, X) for i in range(4)])
        for y in (back + 0.06, -0.6, front - 0.06):
            part.box("iron", (x + side * 0.05, y, floor + 0.0), (0.025, 0.13, 0.05), 0.004)
    for y in (back, front):
        part.beams("wood", [((x, y, floor - 0.1), (x, y, floor + 1.35), 0.08, 0.08) for x in (-0.95, 0.95)])
        part.beams("planks", [((-1.0, y, floor + 0.16 + i * 0.24), (1.0, y, floor + 0.16 + i * 0.24), 0.13, 0.03, Y) for i in range(5)])
    # Bales, stacked like bricks.
    rows = part.random
    for layer, (count, z) in enumerate(((3, floor + 0.27), (3, floor + 0.75), (2, floor + 1.22), (1, floor + 1.69))):
        for i in range(count):
            for x in ((-0.5, 0.5) if layer < 3 else (0.05,)):
                y = -0.6 + (i - (count - 1) / 2) * 1.08
                size = (0.96, 1.03, 0.47) if layer % 2 else (0.97, 1.04, 0.47)
                bale(part, (x + rows.uniform(-0.03, 0.03), y + rows.uniform(-0.03, 0.03), z), size, rows.uniform(-0.05, 0.05))
    # Running gear and drawbar.
    for y in (-1.65, 0.55):
        part.beams("iron", [((-0.85, y, 0.5), (0.85, y, 0.5), 0.09, 0.09)])
        for x in (-0.45, 0.45):
            part.beams("iron", [((x, y - 0.35, floor - 0.27), (x, y, 0.55), 0.07, 0.03), ((x, y + 0.35, floor - 0.27), (x, y, 0.55), 0.07, 0.03)])
        for side in (-1, 1):
            at = (0.98 * side, y, 0.42)
            tyre(part, at, side, 0.42, 0.24, 0.23, blocks=28)
            dish(part, at, side, 0.23, 0.24, "red", bolts=6)
    part.rods("iron", [((-0.4, 0.6, 0.5), (0, 1.75, 0.5), 0.035), ((0.4, 0.6, 0.5), (0, 1.75, 0.5), 0.035), ((0, 1.7, 0.5), (0, 2.2, 0.46), 0.04)])
    part.ring("iron", (0, 2.25, 0.46), Z, 0.05, 0.02, 14, 8)
    return part


def tractor():
    """A row-crop tractor of the fifties, its nose along +Y."""
    part = Part("tractor", PALETTE)
    # Bonnet: a rounded shell over the engine, with a louvred grille.
    shell = [(-0.27, 1.08), (-0.29, 1.3), (-0.24, 1.44), (-0.12, 1.5), (0.12, 1.5), (0.24, 1.44), (0.29, 1.3), (0.27, 1.08)]
    part.hull("orange", [(x * k, y, z - drop) for x, z in shell for y, k, drop in ((-0.12, 1.0, 0.0), (1.2, 0.93, 0.05), (1.4, 0.8, 0.1))], 0.03)
    part.box("orange", (0, 1.3, 0.93), (0.48, 0.2, 0.75), 0.05, taper=0.95, segments=3)
    for i in range(9):
        part.box("dark", (0, 1.4, 0.66 + i * 0.065), (0.34, 0.03, 0.03), 0.004)
    part.box("steel", (0, 1.412, 0.92), (0.03, 0.02, 0.62), 0.005)
    part.box("yellow", (0, 1.425, 1.28), (0.2, 0.02, 0.06), 0.006)
    for side in (-1, 1):
        for i in range(6):
            part.box("dark", (side * 0.281, 0.15 + i * 0.13, 1.23), (0.02, 0.08, 0.1), 0.004)
        part.lathe("steel", (side * 0.4, 1.02, 1.2), Y, [(-0.1, 0.03), (-0.07, 0.07), (0, 0.095), (0.02, 0.1), (0.025, 0.09)], 20, 0.004)
        part.lathe("glass", (side * 0.4, 1.035, 1.2), Y, [(0, 0.09), (0.018, 0.06), (0.024, 0)], 18)
        part.rod("iron", (side * 0.25, 1.0, 1.12), (side * 0.4, 1.0, 1.14), 0.018)
    # Engine, sump, gearbox and rear axle in one spine.
    part.box("iron", (0, 0.5, 0.86), (0.34, 1.35, 0.45), 0.03)
    part.box("iron", (0, 0.55, 0.6), (0.28, 1.0, 0.16), 0.04)
    part.box("orange", (0, -0.55, 0.85), (0.44, 1.0, 0.5), 0.06, segments=3)
    part.lathe("orange", (-0.72, -0.85, 0.78), X, [(0, 0.1), (0.3, 0.13), (0.45, 0.24), (0.99, 0.24), (1.14, 0.13), (1.44, 0.1)], 20, 0.01)
    for i in range(4):
        y = 0.2 + i * 0.22
        part.rod("iron", (0.15, y, 1.0), (0.24, y, 0.98), 0.035)
        part.rod("steel", (-0.15, y, 0.97), (-0.21, y, 1.03), 0.018, sides=8)
        part.cable("dark", [(-0.2, y, 1.03), (-0.25, y - 0.05, 1.02), (-0.24, 0.6, 0.85)], 0.009, 6, 4)
    part.rod("iron", (0.25, 0.12, 0.97), (0.25, 0.95, 0.97), 0.045)
    part.lathe("steel", (-0.24, 0.62, 0.68), Z, [(0, 0.05), (0.2, 0.05), (0.22, 0.03)], 14, 0.005)
    part.lathe("iron", (0.2, 0.0, 0.72), Y, [(0, 0.06), (0.24, 0.06)], 14, 0.01)
    part.lathe("dark", (0, 1.18, 0.95), Y, [(0, 0.05), (0.03, 0.05)], 12)
    part.lathe("iron", (0.0, 1.14, 0.95), Y, [(0, 0.2), (0.012, 0.2)], 20)
    # Exhaust with a rain cap, and the air stack.
    part.lathe("zinc-worn", (0.13, 0.62, 1.4), Z, [(0, 0.03), (0.2, 0.03), (0.22, 0.06), (0.62, 0.06), (0.64, 0.032), (1.1, 0.032), (1.1, 0.026), (1.0, 0.026)], 18, smooth=40)
    part.box("iron", (0.13, 0.615, 2.508), (0.075, 0.08, 0.008), 0.002, turn=(0.2, 0, 0))
    part.lathe("iron", (-0.13, 0.85, 1.4), Z, [(0, 0.03), (0.28, 0.03), (0.3, 0.075), (0.38, 0.075), (0.42, 0.03), (0.42, 0)], 16, 0.004)
    # Fuel tank cap, dash, steering column and wheel.
    part.lathe("steel", (0, 0.25, 1.49), Z, [(0, 0.05), (0.03, 0.05), (0.04, 0.03)], 14, 0.003)
    part.box("iron", (0, -0.16, 1.3), (0.44, 0.08, 0.34), 0.03)
    for x in (-0.12, 0.0, 0.12):
        part.lathe("glass", (x, -0.198, 1.36), (0, -1, 0), [(0, 0.04), (0.012, 0.04), (0.014, 0.03)], 14)
    centre, axis = Vector((0, -0.62, 1.62)), Vector((0, -0.55, 0.83)).normalized()
    part.rod("iron", (0, -0.12, 1.22), centre, 0.02)
    part.ring("dark", centre, axis, 0.21, 0.016, 28, 8)
    across = axis.cross(Vector(X)).normalized()
    for i in range(3):
        a = math.tau * i / 3 + 0.5
        part.rod("iron", centre, centre + 0.21 * (math.cos(a) * Vector(X) + math.sin(a) * across), 0.009, sides=8)
    part.lathe("dark", centre, axis, [(-0.02, 0.035), (0.015, 0.035), (0.025, 0.02)], 14)
    # Seat pan on its spring, levers, pedals and platform.
    part.hull("leather", [(x, y, z) for x in (-0.23, 0.23) for y, z in ((-1.35, 1.24), (-0.95, 1.22), (-1.35, 1.32), (-0.98, 1.29))], 0.035)
    part.hull("leather", [(x * k, y, z) for x in (-0.22, 0.22) for y, z, k in ((-1.33, 1.28, 1), (-1.4, 1.28, 1), (-1.42, 1.58, 0.8), (-1.47, 1.57, 0.8))], 0.03)
    part.cable("iron", [(0, -1.15, 1.22), (0, -1.28, 1.12), (0, -1.05, 1.06), (0, -0.9, 1.08)], 0.025, 8, 5)
    part.box("iron", (0, -0.62, 0.62), (1.0, 0.55, 0.025), 0.006)
    for x, lean in ((-0.17, 0.1), (0.17, -0.06)):
        part.rod("iron", (x, -0.52, 1.05), (x + lean, -0.68, 1.42), 0.01)
        part.ball("dark", (x + lean, -0.68, 1.43), 0.025)
    for x in (-0.3, 0.3):
        part.box("iron", (x, -0.33, 0.78), (0.09, 0.02, 0.12), 0.006, turn=(0.5, 0, 0))
    # Clamshell mudguards.
    for side in (-1, 1):
        arc = [math.radians(d) for d in range(35, 176, 14)]
        outline = [(-0.85 + 0.83 * math.cos(a), 0.78 + 0.83 * math.sin(a)) for a in arc]
        outline += [(-0.85 + 0.81 * math.cos(a), 0.78 + 0.81 * math.sin(a)) for a in reversed(arc)]
        part.side("orange", outline, *sorted((side * 0.52, side * 0.98)), 0.004)
        part.side("orange", [(-0.85 + 0.82 * math.cos(a), 0.78 + 0.82 * math.sin(a)) for a in arc], *sorted((side * 0.5, side * 0.53)), 0.004)
        part.box("lamp", (side * 0.75, -1.66, 1.02), (0.1, 0.04, 0.06), 0.008)
        at = (side * 0.84, -0.85, 0.78)
        lugged(part, at, side, 0.78, 0.36, 0.48, 18)
        dish(part, at, side, 0.48, 0.36, "rim", bolts=8, holes=6)
        # Narrow front wheels on a swept axle.
        at = (side * 0.62, 1.08, 0.36)
        tyre(part, at, side, 0.36, 0.17, 0.2, blocks=24, rows=3)
        dish(part, at, side, 0.2, 0.17, "rim", bolts=5)
        part.rod("iron", (side * 0.1, 1.08, 0.56), (side * 0.54, 1.08, 0.46), 0.04)
        part.rod("iron", (side * 0.52, 1.08, 0.3), (side * 0.52, 1.08, 0.58), 0.032)
        part.rod("iron", (side * 0.5, 1.0, 0.5), (side * 0.12, 0.1, 0.62), 0.016)
    # Drawbar and three-point arms.
    part.box("iron", (0, -1.42, 0.5), (0.09, 0.6, 0.03), 0.006)
    for x in (-0.3, 0.3):
        part.rod("iron", (x, -1.05, 0.62), (x * 1.2, -1.68, 0.52), 0.022)
    return part


def windmill():
    """A wind pump on a lattice tower over a stock tank, facing -Y."""
    part = Part("windmill", PALETTE)
    part.vary = 0.12
    top, foot, neck = 6.9, 1.12, 0.16

    def leg(sx, sy, z):
        half = foot + (neck - foot) * z / top
        return Vector((sx * half, sy * half, z))

    corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    part.beams("zinc-dull", [(leg(*c, 0), leg(*c, top), 0.075, 0.075) for c in corners])
    levels = [0.15, 1.5, 2.75, 3.9, 4.9, 5.8, 6.5]
    bars, braces = [], []
    for low, high in zip(levels, levels[1:]):
        for i in range(4):
            a, b = corners[i], corners[(i + 1) % 4]
            bars.append((leg(*a, high), leg(*b, high), 0.05, 0.02))
            braces += [(leg(*a, low), leg(*b, high), 0.012), (leg(*b, low), leg(*a, high), 0.012)]
    part.beams("zinc-dull", bars)
    part.rods("iron", braces, 5)
    for c in corners:
        part.box("concrete", (*leg(*c, 0).xy, 0.06), (0.36, 0.36, 0.2), 0.02)
    # Ladder up one leg, and a platform.
    rungs = [(leg(1, 1, 0.5 + i * 0.32) + Vector((0.02, -0.02, 0)), leg(1, 1, 0.5 + i * 0.32) + Vector((0.2, -0.24, 0)), 0.01) for i in range(18)]
    part.rods("iron", rungs, 5)
    part.beams("wood", [((-0.55, y, 6.25), (0.55, y, 6.25), 0.15, 0.035) for y in (-0.42, -0.25, 0.25, 0.42)])
    # Pump rod and the pump at its foot.
    part.rods("wood", [((0, 0, 1.2), (0, 0, top), 0.025)], 6)
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.16), (0.05, 0.16), (0.06, 0.07), (0.95, 0.07), (0.97, 0.1), (1.12, 0.1), (1.16, 0.04), (1.2, 0.04)], 16, 0.004)
    part.cable("iron", [(0, 0, 0.85), (0, -0.4, 0.88), (0, -0.62, 0.84), (0, -0.7, 0.7)], 0.035, 8, 5)
    # Stock tank round the foot.
    part.lathe("zinc-worn", (0, 0, 0), Z, [(0.02, 1.64), (0.18, 1.66), (0.2, 1.64), (0.36, 1.66), (0.38, 1.64), (0.55, 1.66), (0.58, 1.69), (0.6, 1.66), (0.58, 1.62), (0.05, 1.6)], 40, smooth=30)
    part.lathe("water", (0, 0, 0.0), Z, [(0.0, 1.62), (0.46, 1.62)], 40)
    # Gearbox, rotor and tail.
    hub = Vector((0, -0.42, top + 0.42))
    part.lathe("iron", (0, 0, top - 0.1), Z, [(0, 0.09), (0.3, 0.09), (0.32, 0.16), (0.42, 0.16)], 16, 0.01)
    part.hull("zinc", [(x, y, top + z) for x in (-0.13, 0.13) for y, z in ((-0.3, 0.26), (0.3, 0.26), (-0.28, 0.5), (0.18, 0.56), (0.32, 0.45))], 0.03)
    part.rod("iron", (0, -0.2, hub.z), hub - Vector((0, 0.1, 0)), 0.04)
    part.lathe("iron", hub + Vector((0, 0.06, 0)), (0, -1, 0), [(0, 0.12), (0.1, 0.12), (0.14, 0.06), (0.14, 0)], 16, 0.006)
    radius, blades = 1.6, 18
    for r in (0.72, 1.32):
        part.ring("iron", hub, Y, r, 0.014, 36, 5)
    spokes = []
    for i in range(6):
        a = math.tau * i / 6 + 0.1
        out = Vector((math.cos(a), 0, math.sin(a)))
        spokes += [(hub, hub + out * 1.45, 0.013), (hub + Vector((0, -0.12, 0)), hub + out * 1.32, 0.008)]
    part.rods("iron", spokes, 5)
    solids = []
    for i in range(blades):
        a = math.tau * i / blades
        out, round_ = Vector((math.cos(a), 0, math.sin(a))), Vector((-math.sin(a), 0, math.cos(a)))
        points, faces, uvs = [], [], []
        # Each blade curls across its width and is pitched to the wind.
        for r, wide in ((0.55, 0.2), (1.05, 0.33), (radius, 0.47)):
            for t in (-0.5, -0.17, 0.17, 0.5):
                points.append(hub + out * r + round_ * wide * t * 0.86 + Vector((0, wide * (0.5 * t + 0.28 * (0.25 - t * t)), 0)))
        for row in range(2):
            for k in range(3):
                f = [row * 4 + k, row * 4 + k + 1, row * 4 + k + 5, row * 4 + k + 4]
                flat = [((j % 4) * 0.13, (j // 4) * 0.5) for j in f]
                faces += [f[::-1], [j + 12 for j in f]]
                uvs += flat[::-1] + flat
        points += [p + Vector((0, 0.008, 0)) for p in points]
        solids.append((points, faces, uvs))
    part._batch("zinc", solids, True)
    part.beams("zinc-dull", [((0, 0.25, hub.z), (0, 1.0, hub.z + 0.02), 0.05, 0.05)])
    part.side("zinc-worn", [(0.85, hub.z - 0.2), (1.72, hub.z - 0.42), (1.62, hub.z), (1.72, hub.z + 0.42), (0.85, hub.z + 0.2)], -0.008, 0.008, 0)
    return part


def farm_stand():
    """A roadside stall, its counter facing -Y."""
    part = Part("farm-stand", PALETTE)
    part.vary = 0.2
    rnd = part.random
    part.beams("wood", [((x, y, 0), (x, y, 2.35 if y < 0 else 2.0), 0.1, 0.1) for x in (-1.22, 1.22) for y in (-0.55, 0.95)])
    part.beams("wood", [((-1.3, -0.55, 2.35), (1.3, -0.55, 2.35), 0.08, 0.12), ((-1.3, 0.95, 2.0), (1.3, 0.95, 2.0), 0.08, 0.12)])
    part.beams("wood", [((x, -1.12, 2.62), (x, 1.12, 2.04), 0.07, 0.1) for x in (-1.22, -0.4, 0.4, 1.22)])
    part.beams("wood", [((s * 1.22, -0.55, 1.95), (s * 0.85, -0.55, 2.3), 0.06, 0.06) for s in (-1, 1)])
    # Corrugated roof sheets.
    slope = Vector((0, 2.28, -0.59)).normalized()
    up = slope.cross(Vector((-1, 0, 0)))
    solids = []
    ribs = 72
    for face in (0.0, 0.012):
        points = [Vector((-1.36 + 2.72 * i / ribs, -1.14, 2.69)) + up * (0.018 * math.sin(i * math.pi / 2) + face) + slope * t for t in (0, 2.36) for i in range(ribs + 1)]
        faces, uvs = [], []
        for i in range(ribs):
            f = [i, i + 1, i + ribs + 2, i + ribs + 1]
            f = f if face else f[::-1]
            faces.append(f)
            uvs += [((j % (ribs + 1)) * 0.045, 2.36 * (j // (ribs + 1))) for j in f]
        solids.append((points, faces, uvs))
    part._batch("roof", solids, True)
    # Back and half-side boarding, floor, counter.
    part.beams("planks", [((-1.17 + i * 0.18, 0.98, 0.05), (-1.17 + i * 0.18, 0.98, 1.98), 0.172, 0.025, Y) for i in range(14)])
    for s in (-1, 1):
        part.beams("planks", [((s * 1.25, -0.5 + i * 0.18, 0.05), (s * 1.25, -0.5 + i * 0.18, 1.0), 0.172, 0.025, X) for i in range(9)])
    part.beams("planks", [((-1.2, -0.45 + i * 0.2, 0.03), (1.2, -0.45 + i * 0.2, 0.03), 0.19, 0.04) for i in range(8)])
    part.beams("planks", [((-1.17 + i * 0.18, -0.6, 0.05), (-1.17 + i * 0.18, -0.6, 0.92), 0.172, 0.025, Y) for i in range(14)])
    part.beams("wood", [((-1.32, y, 0.96), (1.32, y, 0.96), 0.17, 0.045) for y in (-0.72, -0.545, -0.37)])
    # Valance under the eave, in stripes.
    for i in range(17):
        x = -1.28 + i * 0.16
        part.hull("canvas" if i % 2 else "stripe", [(x + dx, -1.13 + dy, z) for dy in (0, 0.012) for dx, z in ((-0.08, 2.6), (0.08, 2.6), (-0.08, 2.4), (0.08, 2.4), (-0.045, 2.35), (0.045, 2.35))], 0)

    def crate(x, y, z, fill, size, turn=0.0, tilt=0.0):
        frame = Matrix.Translation((x, y, z)) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Rotation(tilt, 4, "X")
        put = lambda *p: frame @ Vector(p)
        out, side = frame.to_3x3() @ Vector(Y), frame.to_3x3() @ Vector(X)
        slats = [(put(-0.27, s * 0.18, h), put(0.27, s * 0.18, h), 0.07, 0.014, out) for s in (-1, 1) for h in (0.045, 0.13)]
        slats += [(put(s * 0.265, -0.18, h), put(s * 0.265, 0.18, h), 0.07, 0.014, side) for s in (-1, 1) for h in (0.045, 0.13)]
        slats.append((put(-0.27, 0, 0.012), put(0.27, 0, 0.012), 0.36, 0.012, frame.to_3x3() @ Vector(Z)))
        part.beams("planks", slats)
        nx, ny = max(int(0.5 / (2 * size)), 1), max(int(0.33 / (2 * size)), 1)
        for i in range(nx):
            for j in range(ny):
                at = put((i + 0.5) / nx * 0.5 - 0.25, (j + 0.5) / ny * 0.33 - 0.165, 0.1 + size * 0.5 + rnd.uniform(0, 0.02))
                part.ball(fill, at, size * rnd.uniform(0.9, 1.05), 5, 8, 0.85)

    # Goods on the counter, on shelves behind, and on the ground in front.
    for x, fill, size in ((-0.95, "apple", 0.045), (-0.36, "leaf", 0.075), (0.36, "pumpkin", 0.05), (0.95, "apple", 0.045)):
        crate(x, -0.52, 0.99, fill, size, rnd.uniform(-0.08, 0.08), 0.18)
    for z in (0.75, 1.3):
        part.beams("wood", [((-1.15, 0.78, z), (1.15, 0.78, z), 0.36, 0.035)])
        for i in range(4):
            crate(-0.87 + i * 0.58, 0.77, z + 0.02, rnd.choice(("apple", "leaf", "pumpkin")), rnd.choice((0.05, 0.075)))
    for x, y, size in ((-1.0, -0.86, 0.19), (-0.62, -0.92, 0.15), (0.7, -0.88, 0.17), (1.08, -0.86, 0.13)):
        part.ball("pumpkin", (x, y, size * 0.78), size, 7, 14, 0.78)
        part.rod("leaf", (x, y, size * 1.45), (x + 0.02, y, size * 1.45 + 0.07), 0.016, 0.01, sides=6)
    part.beams("planks", [((-0.5, -0.64, 0.45), (0.5, -0.64, 0.45), 0.3, 0.03, Y)])
    part.lathe("steel", (0.0, -0.45, 0.985), Z, [(0, 0.09), (0.02, 0.09), (0.05, 0.05), (0.12, 0.05), (0.13, 0.12), (0.15, 0.13)], 16, 0.003)
    return part


# name: (builder, turn about the up axis, baked texture size or None to tile)
PROPS = {
    "silo": (silo, 0, None),
    "trailer": (trailer, -math.pi / 2, 2048),
    "hay-wagon": (hay_wagon, -math.pi / 2, None),
    "tractor": (tractor, -math.pi / 2, 2048),
    "windmill": (windmill, 0, None),
    "farm-stand": (farm_stand, 0, None),
}


def main():
    folder, only = arguments(__doc__)
    for name, (build, turn, size) in PROPS.items():
        if only is None or name in only:
            reset()
            part = build()
            if size:
                obj = finish_baked([part], folder, size, 0.25)[0]
            else:
                obj = finish_tiled(part, folder)
            obj.data.transform(Matrix.Rotation(turn, 4, "Z"))
            export(OUT / f"{name}.glb", [obj])


main()
