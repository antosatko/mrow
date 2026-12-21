"""Builds assets/weapons/<kind>.glb, the turret models, from scratch.

Each file holds one mesh per moving part in the order `weapons/model/files.rs`
lists them. "base" is in the turret's frame; the others are in the gun's
frame, whose pivot and muzzles `gun_frame` in `weapons/model.rs` gives. Parts named "hot", "bank" and "coils" are drawn with
the game's glowing material.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_guns.py -- <texture folder> [kind,kind,...]
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_baked, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "weapons"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
GLOWING = ("hot", "bank", "coils")


def painted(tint, **options):
    return Surface("paint", tint, **{"tile": 0.7, "rough": 1.5, "chips": 0.35, "contrast": 0.6, "wear": 0.75, "bare": (0.45, 0.44, 0.42), "grime": 0.75, "metallic": 0.0, **options})


PALETTE = {
    "gunmetal": Surface("steel", (0.3, 0.305, 0.315), 0.35, 0.8, 1.35, wear=0.9, bare=(0.68, 0.68, 0.69), grime=0.4),
    "worn": Surface("scratched", (0.5, 0.5, 0.5), 0.2, 0.95, 1.1, wear=0.5, bare=(0.7, 0.7, 0.7), grime=0.8, across=True),
    "black": Surface("rubber", (0.09, 0.09, 0.095), 0.15, 0.0, 0.9, wear=0.4, bare=(0.3, 0.3, 0.3), grime=0.3),
    "bore": Surface("rubber", (0.015, 0.015, 0.015), 0.2, grime=0.0),
    "steel": Surface("scratched", (0.66, 0.67, 0.69), 0.3, 1.0, 0.8, wear=0.3, bare=(0.85, 0.85, 0.85), grime=0.5, across=True),
    "olive": painted((0.33, 0.35, 0.22)),
    "olive-dark": painted((0.25, 0.27, 0.17)),
    "canvas": Surface("canvas", (0.52, 0.46, 0.33), 0.12, 0.0, 1.0, bump=1.5, grime=0.7),
    "wood": Surface("walnut", None, 0.4, 0.0, 0.75, wear=0.35, bare=(0.6, 0.42, 0.26), bare_metal=0.0, grime=0.5, across=True),
    "brass": Surface("scratched", (0.83, 0.64, 0.3), 0.1, 1.0, 0.8, grime=0.6, across=True),
    "copper": Surface("scratched", (0.76, 0.42, 0.25), 0.1, 1.0, 0.9, grime=0.6, across=True),
    "red": Surface("rubber", (0.6, 0.09, 0.07), 0.2, 0.0, 0.7, contrast=0.5, grime=0.4),
    "yellow": painted((0.8, 0.58, 0.1), chips=0.8),
    "white": painted((0.78, 0.77, 0.72), chips=0.9),
    "navy": painted((0.2, 0.23, 0.28), rough=1.2, chips=0.25, bare=(0.6, 0.62, 0.65)),
    "glass": Surface("steel", (0.05, 0.1, 0.13), 0.5, 0.0, 0.15, grime=0.2, bump=0.1),
}


def race(part, radius, surface="gunmetal", bolts=12):
    """The turntable every gun stands on."""
    part.lathe(surface, (0, 0, 0), Z, [(0, radius), (0.022, radius), (0.03, radius * 0.93), (0.05, radius * 0.9), (0.06, radius * 0.86)], 36, 0.003)
    part.bolts("worn", (0, 0, 0.03), Z, radius * 0.955, bolts, 0.009)


def machine_gun():
    base, gun = Part("base", PALETTE), Part("gun", PALETTE)
    barrels, hot = Part("barrels", PALETTE), Part("hot", PALETTE)
    race(base, 0.3)
    base.lathe("olive", (0, 0, 0.055), Z, [(0, 0.17), (0.02, 0.17), (0.05, 0.1), (0.09, 0.08)], 24, 0.004)
    # The pintle, up between the guns to their axle.
    base.side("olive", [(-0.1, 0.1), (0.1, 0.1), (0.05, 0.3), (0.035, 0.345), (-0.035, 0.345), (-0.05, 0.3)], -0.032, 0.032, 0.006)
    for turn in range(3):
        a = math.tau * (turn / 3 + 0.25)
        base.rod("olive-dark", (0.24 * math.cos(a), 0.24 * math.sin(a), 0.05), (0.07 * math.cos(a), 0.07 * math.sin(a), 0.14), 0.014)

    gun.rod("worn", (-0.21, 0, 0), (0.21, 0, 0), 0.02, sides=16)
    gun.box("olive", (0, 0.0, -0.062), (0.38, 0.2, 0.022), 0.005)
    gun.box("olive", (0, -0.2, -0.055), (0.36, 0.05, 0.03), 0.005)
    for side in (-1, 1):
        x = 0.13 * side
        near, far = x - 0.052, x + 0.052
        # Receiver, its raised feed cover, and the back plate.
        gun.side("gunmetal", [(-0.31, -0.04), (0.17, -0.04), (0.225, -0.015), (0.225, 0.07), (-0.31, 0.07)], near, far, 0.005)
        gun.side("gunmetal", [(-0.2, 0.068), (0.13, 0.068), (0.105, 0.102), (-0.1, 0.108), (-0.2, 0.09)], x - 0.043, x + 0.043, 0.006)
        gun.box("black", (x, -0.318, 0.015), (0.112, 0.018, 0.12), 0.004)
        for z in (-0.02, 0.05):
            gun.bolts("worn", (x, -0.327, z), (0, -1, 0), 0.036, 2, 0.007)
        # Hinge, latch, rear sight and front sight post.
        gun.rod("worn", (x - 0.047, 0.135, 0.077), (x + 0.047, 0.135, 0.077), 0.009)
        gun.box("worn", (x, -0.205, 0.082), (0.03, 0.02, 0.016), 0.003)
        gun.box("black", (x, -0.15, 0.125), (0.05, 0.008, 0.045), 0.002)
        gun.box("black", (x, 0.19, 0.092), (0.008, 0.02, 0.05), 0.002)
        # Spade grips.
        for h in (-1, 1):
            gun.rod("wood", (x + 0.034 * h, -0.4, -0.03), (x + 0.034 * h, -0.4, 0.065), 0.014, sides=12, bevel=0.004)
            gun.rod("gunmetal", (x + 0.034 * h, -0.32, -0.03), (x + 0.034 * h, -0.408, -0.035), 0.009)
            gun.rod("gunmetal", (x + 0.034 * h, -0.32, 0.066), (x + 0.034 * h, -0.408, 0.07), 0.009)
        # Charging handle, on the outside.
        gun.box("black", (x + 0.055 * side, -0.12, 0.035), (0.008, 0.2, 0.014), 0.002)
        gun.rod("worn", (x + 0.05 * side, -0.05, 0.035), (x + 0.1 * side, -0.05, 0.035), 0.009)
        # Ammunition can on its tray, with the belt climbing to the feed.
        can = 0.285 * side
        gun.box("gunmetal", (0.255 * side, 0.0, -0.075), (0.17, 0.2, 0.012), 0.003)
        gun.box("olive", (can, 0.0, 0.0), (0.095, 0.25, 0.135), 0.008)
        gun.box("olive-dark", (can, 0.0, 0.073), (0.102, 0.257, 0.018), 0.005)
        gun.box("yellow", (can + 0.0485 * side, 0.0, 0.015), (0.002, 0.15, 0.02), 0)
        for y in (-0.06, 0.06):
            gun.box("olive-dark", (can + 0.048 * side, y, -0.035), (0.004, 0.012, 0.05), 0.001)
        gun.rod("worn", (can, -0.05, 0.1), (can, 0.05, 0.1), 0.006)
        for y in (-0.05, 0.05):
            gun.rod("worn", (can, y, 0.08), (can, y, 0.1), 0.005)
        for link in range(7):
            t = link / 6
            bx = can - side * (0.01 + t * 0.095)
            bz = 0.078 + 0.035 * math.sin(math.pi * (0.15 + 0.72 * t))
            gun.lathe("brass", (bx, 0.005, bz), Y, [(0, 0.0085), (0.062, 0.0085), (0.07, 0.005)], 8)
            gun.lathe("copper", (bx, 0.075, bz), Y, [(0, 0.005), (0.018, 0.004), (0.03, 0)], 8)
            gun.box("black", (bx, 0.03, bz), (0.0155, 0.012, 0.019), 0)

        # Cooling jacket: rings and slats with the hot barrel showing through.
        at = 0.03
        barrels.lathe("gunmetal", (x, 0.2, at), Y, [(0, 0.045), (0.05, 0.045), (0.06, 0.038), (0.075, 0.038)], 20, 0.002)
        for r in range(6):
            barrels.lathe("gunmetal", (x, 0.31 + r * 0.075, at), Y, [(0, 0.0385), (0.024, 0.0385), (0.024, 0.029), (0, 0.029), (0, 0.0385)], 20)
        for s in range(8):
            a = math.tau * (s + 0.5) / 8
            barrels.box("gunmetal", (x + 0.0345 * math.cos(a), 0.49, at + 0.0345 * math.sin(a)), (0.007, 0.46, 0.012), 0, turn=(0, -a, 0))
        barrels.lathe("gunmetal", (x, 0.71, at), Y, [(0, 0.041), (0.03, 0.041), (0.045, 0.028)], 20, 0.002)
        # Flared, slotted muzzle.
        barrels.lathe("gunmetal", (x, 1.14, at), Y, [(0, 0.026), (0.02, 0.03), (0.075, 0.036), (0.11, 0.036), (0.11, 0.021), (0.04, 0.016)], 20, 0.0015)
        for s in range(6):
            a = math.tau * s / 6
            barrels.box("bore", (x + 0.034 * math.cos(a), 1.2, at + 0.034 * math.sin(a)), (0.007, 0.05, 0.008), 0, turn=(0, -a, 0))
        hot.lathe("steel", (x, 0.2, at), Y, [(0, 0.022), (0.95, 0.02)], 16)
    return [base, gun, barrels, hot]


def cannon():
    base, gun, barrel = Part("base", PALETTE), Part("gun", PALETTE), Part("barrel", PALETTE)
    race(base, 0.46, bolts=18)

    def plan(points, z):
        return [(s * x, y, z) for x, y in points for s in (-1, 1)]

    # Turret shell: undercut below, long sloping cheeks above.
    low = [(0.2, 0.4), (0.33, 0.26), (0.34, -0.38), (0.26, -0.45)]
    mid = [(0.2, 0.5), (0.43, 0.26), (0.44, -0.42), (0.34, -0.5)]
    top = [(0.17, 0.22), (0.3, 0.13), (0.33, -0.36), (0.27, -0.42)]
    base.hull("olive", plan(low, 0.06) + plan(mid, 0.17) + plan(top, 0.345), 0.01)
    # Bustle and its basket of stowage.
    base.hull("olive", plan([(0.33, -0.4), (0.31, -0.62)], 0.13) + plan([(0.29, -0.36), (0.27, -0.6)], 0.325), 0.01)
    for z in (0.14, 0.22, 0.3):
        base.cable("olive-dark", [(-0.29, -0.5, z), (-0.32, -0.76, z), (-0.29, -0.79, z), (0.29, -0.79, z), (0.32, -0.76, z), (0.29, -0.5, z)], 0.009, 6, 3)
    for x in (-0.3, -0.15, 0, 0.15, 0.3):
        base.rod("olive-dark", (x, -0.785, 0.135), (x, -0.785, 0.305), 0.008, sides=6)
    base.box("olive-dark", (0, -0.7, 0.13), (0.6, 0.17, 0.012), 0)
    base.lathe("canvas", (-0.27, -0.7, 0.215), X, [(0, 0.05), (0.02, 0.072), (0.32, 0.072), (0.34, 0.05)], 14, 0.006)
    for x in (-0.2, 0.0):
        base.ring("wood", (x, -0.7, 0.215), X, 0.072, 0.006, 14, 6)
    base.box("olive-dark", (0.185, -0.7, 0.205), (0.17, 0.13, 0.13), 0.008)
    # Cheek armour blocks.
    for side in (-1, 1):
        for row in range(3):
            y = 0.13 - row * 0.165
            base.box("olive-dark", (0.41 * side, y, 0.225), (0.05, 0.148, 0.105), 0.007, turn=(0, -0.6 * side, 0))
        # Smoke launchers.
        for tube in range(3):
            a = 0.35 + tube * 0.28
            start = (side * (0.36 + tube * 0.012), 0.27 - tube * 0.045, 0.265)
            way = (side * math.sin(a), math.cos(a), 0.45)
            end = tuple(s + w * 0.1 for s, w in zip(start, way))
            base.tube("gunmetal", start, end, 0.024, 0.018, 12, 0.03)
        for y in (0.17, -0.3):
            base.ring("worn", (0.25 * side, y, 0.35), (1, 0.4 * side, 0), 0.022, 0.006, 12, 6)
    # Commander's cupola: periscopes round a domed hatch.
    cx, cy = 0.15, -0.16
    base.lathe("olive", (cx, cy, 0.335), Z, [(0, 0.135), (0.03, 0.135), (0.055, 0.115), (0.075, 0.115)], 28, 0.004)
    base.lathe("olive", (cx, cy, 0.41), Z, [(0, 0.098), (0.012, 0.098), (0.03, 0.06), (0.034, 0)], 24, 0.003)
    for i in range(7):
        a = math.tau * i / 7 + math.pi / 2
        px, py = cx + 0.122 * math.cos(a), cy + 0.122 * math.sin(a)
        base.box("olive-dark", (px, py, 0.388), (0.034, 0.046, 0.034), 0.004, turn=(0, 0, a))
        base.box("glass", (px + 0.0175 * math.cos(a), py + 0.0175 * math.sin(a), 0.39), (0.004, 0.034, 0.018), 0, turn=(0, 0, a))
    base.rod("worn", (cx - 0.03, cy - 0.04, 0.445), (cx + 0.03, cy - 0.04, 0.445), 0.006)
    # Loader's hatch, sight housing, vents, aerial.
    base.lathe("olive", (-0.15, -0.14, 0.335), Z, [(0, 0.105), (0.025, 0.105), (0.03, 0.09), (0.036, 0.09)], 24, 0.004)
    base.box("worn", (-0.15, -0.245, 0.362), (0.09, 0.02, 0.018), 0.003)
    base.box("olive", (-0.19, 0.07, 0.36), (0.11, 0.13, 0.09), 0.01, taper=0.9)
    base.box("glass", (-0.19, 0.136, 0.365), (0.075, 0.006, 0.05), 0)
    for i in range(5):
        base.box("black", (0, -0.29 - i * 0.026, 0.346), (0.13, 0.012, 0.012), 0)
    base.lathe("black", (-0.27, -0.42, 0.33), Z, [(0, 0.022), (0.03, 0.022), (0.05, 0.01), (0.09, 0.008), (0.62, 0.003)], 10)

    # Mantlet, with the coaxial gun beside the barrel.
    gun.hull("olive", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.17, 0.0, -0.13), (0.19, 0.0, 0.12), (0.17, 0.09, -0.11), (0.19, 0.1, 0.09), (0.1, 0.19, -0.075), (0.1, 0.19, 0.075))], 0.012)
    gun.lathe("olive-dark", (0, 0.15, 0), Y, [(0, 0.098), (0.06, 0.095), (0.075, 0.08)], 24, 0.004)
    gun.tube("gunmetal", (0.14, 0.08, 0.02), (0.14, 0.24, 0.02), 0.016, 0.009, 10, 0.03)
    gun.bolts("worn", (-0.14, 0.125, 0.02), (-0.4, 1, 0), 0.025, 3, 0.008)

    # Barrel: sleeve, clamps, bore evacuator and a two-baffle brake.
    barrel.lathe("olive", (0, 0.05, 0), Y, [(0, 0.068), (0.62, 0.064), (0.63, 0.055)], 24, 0.002)
    for y in (0.3, 0.48, 0.64):
        barrel.lathe("gunmetal", (0, y, 0), Y, [(0, 0.071), (0.022, 0.071)], 24, 0.003)
    barrel.lathe("gunmetal", (0, 0.6, 0), Y, [(0, 0.053), (1.12, 0.045)], 24)
    barrel.lathe("olive", (0, 0.92, 0), Y, [(0, 0.052), (0.05, 0.085), (0.26, 0.085), (0.31, 0.052)], 24, 0.005)
    barrel.lathe("gunmetal", (0, 1.67, 0), Y, [(0, 0.05), (0.02, 0.064), (0.05, 0.064)], 24, 0.004)
    for y in (1.755, 1.855):
        barrel.side("gunmetal", [(y - 0.012, -0.05), (y + 0.02, -0.068), (y + 0.03, -0.068), (y + 0.03, 0.068), (y + 0.02, 0.068), (y - 0.012, 0.05)], -0.105, 0.105, 0.006)
    for z in (-0.054, 0.054):
        barrel.box("gunmetal", (0, 1.82, z), (0.11, 0.22, 0.024), 0.005)
    barrel.lathe("gunmetal", (0, 1.88, 0), Y, [(0, 0.06), (0.07, 0.06), (0.07, 0.036), (0.02, 0.036)], 24, 0.003)
    barrel.rod("bore", (0, 1.7, 0), (0, 1.902, 0), 0.034, sides=16)
    return [base, gun, barrel]


def scattergun():
    base, gun, pump = Part("base", PALETTE), Part("gun", PALETTE), Part("pump", PALETTE)
    race(base, 0.22, bolts=10)
    base.lathe("gunmetal", (0, 0, 0.055), Z, [(0, 0.12), (0.015, 0.12), (0.04, 0.055), (0.12, 0.045)], 20, 0.003)
    # A forked yoke round the receiver.
    base.box("gunmetal", (0, 0, 0.185), (0.22, 0.09, 0.026), 0.006)
    for side in (-1, 1):
        base.side("gunmetal", [(-0.045, 0.175), (0.045, 0.175), (0.03, 0.33), (0.015, 0.352), (-0.015, 0.352), (-0.03, 0.33)], side * 0.09, side * 0.108, 0.004)
        base.lathe("worn", (side * 0.106, 0, 0.32), (side, 0, 0), [(0, 0.024), (0.014, 0.024), (0.018, 0.016)], 6, 0.002)

    gun.rod("worn", (-0.092, 0, 0), (0.092, 0, 0), 0.015)
    # Receiver, ejection port, trigger and guard.
    gun.side("gunmetal", [(-0.2, -0.055), (0.16, -0.072), (0.165, 0.085), (-0.09, 0.09), (-0.165, 0.06), (-0.2, 0.015)], -0.042, 0.042, 0.009, 3)
    gun.box("bore", (0.042, 0.055, 0.045), (0.003, 0.12, 0.034), 0)
    gun.box("steel", (0.041, 0.04, 0.045), (0.006, 0.085, 0.024), 0.002)
    gun.cable("gunmetal", [(0, 0.03, -0.065), (0, 0.02, -0.115), (0, -0.05, -0.12), (0, -0.1, -0.06)], 0.007, 6, 4)
    gun.cable("worn", [(0, -0.03, -0.06), (0, -0.025, -0.085), (0, -0.012, -0.102)], 0.006, 6, 3)
    # Walnut stock with a wrist and a rubber pad.
    gun.side("wood", [(-0.18, 0.02), (-0.19, -0.052), (-0.27, -0.085), (-0.33, -0.075), (-0.6, -0.165), (-0.6, 0.0), (-0.32, 0.005)], -0.029, 0.029, 0.017, 4)
    gun.side("black", [(-0.6, -0.168), (-0.625, -0.17), (-0.63, 0.0), (-0.6, 0.002)], -0.031, 0.031, 0.007)
    # Barrel with a ventilated rib and a bead; magazine tube and cap.
    gun.lathe("gunmetal", (0, 0.14, 0.05), Y, [(0, 0.046), (0.05, 0.043), (0.12, 0.036), (0.76, 0.033), (0.765, 0.039), (0.84, 0.039), (0.84, 0.028), (0.7, 0.028)], 24)
    gun.rod("bore", (0, 0.7, 0.05), (0, 0.86, 0.05), 0.029, sides=16)
    gun.box("gunmetal", (0, 0.55, 0.097), (0.012, 0.8, 0.007), 0.0015)
    for i in range(9):
        gun.box("gunmetal", (0, 0.19 + i * 0.09, 0.086), (0.008, 0.02, 0.02), 0)
    gun.lathe("brass", (0, 0.94, 0.098), Z, [(0, 0.005), (0.008, 0.005), (0.012, 0)], 8)
    gun.lathe("gunmetal", (0, 0.14, -0.04), Y, [(0, 0.028), (0.63, 0.028)], 20)
    gun.lathe("gunmetal", (0, 0.76, -0.04), Y, [(0, 0.034), (0.045, 0.034), (0.06, 0.022)], 20, 0.003)
    gun.box("gunmetal", (0, 0.73, 0.005), (0.026, 0.03, 0.075), 0.005)
    # Shells in a side saddle.
    gun.box("black", (-0.047, 0.0, 0.004), (0.01, 0.27, 0.075), 0.003)
    for slot in range(6):
        y = -0.105 + slot * 0.042
        gun.lathe("brass", (-0.066, y, -0.052), Z, [(0, 0.0185), (0.005, 0.0185), (0.005, 0.0165), (0.026, 0.0165)], 14)
        gun.lathe("red", (-0.066, y, -0.026), Z, [(0, 0.016), (0.074, 0.016), (0.08, 0.011)], 14)
        gun.box("black", (-0.066, y, 0.008), (0.036, 0.039, 0.02), 0.003)

    # Forend, turned with grip grooves, on its action bars.
    rib = [(0, 0.044), (0.012, 0.052)]
    for i in range(9):
        y = 0.022 + i * 0.024
        rib += [(y, 0.054), (y + 0.012, 0.054), (y + 0.015, 0.047), (y + 0.021, 0.047)]
    rib += [(0.245, 0.053), (0.26, 0.042)]
    pump.lathe("wood", (0, 0.37, -0.04), Y, rib, 20, smooth=30)
    for side in (-1, 1):
        pump.box("steel", (0.032 * side, 0.27, -0.045), (0.006, 0.24, 0.014), 0.001)
    return [base, gun, pump]


def railgun():
    base, gun = Part("base", PALETTE), Part("gun", PALETTE)
    bank, coils = Part("bank", PALETTE), Part("coils", PALETTE)
    race(base, 0.36, "navy", 16)
    # Power housing behind, with cooling fins at its sides.
    base.hull("navy", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.25, -0.12, 0.055), (0.25, -0.48, 0.055), (0.27, -0.14, 0.14), (0.27, -0.5, 0.14), (0.21, -0.17, 0.27), (0.21, -0.46, 0.27))], 0.012)
    for side in (-1, 1):
        for i in range(7):
            base.box("gunmetal", (0.268 * side, -0.19 - i * 0.042, 0.14), (0.05, 0.014, 0.12), 0.003)
        base.box("yellow", (0.13 * side, -0.491, 0.115), (0.09, 0.004, 0.022), 0, turn=(-0.12, 0, 0))
        # Trunnion arms.
        base.side("navy", [(-0.14, 0.055), (0.12, 0.055), (0.0, 0.33), (-0.05, 0.36), (-0.1, 0.33)], side * 0.165, side * 0.2, 0.007)
        base.lathe("steel", (side * 0.196, -0.05, 0.3), (side, 0, 0), [(0, 0.045), (0.016, 0.045), (0.024, 0.032)], 20, 0.002)
        base.bolts("gunmetal", (side * 0.217, -0.05, 0.3), (side, 0, 0), 0.022, 5, 0.006)
    # Capacitor cans in clamps; their glowing windings are the bank.
    for x in (-0.14, 0.0, 0.14):
        at = (x, -0.32, 0.265)
        base.lathe("gunmetal", at, Z, [(0, 0.06), (0.03, 0.06), (0.034, 0.05)], 20, 0.003)
        base.lathe("gunmetal", (x, -0.32, 0.43), Z, [(0, 0.056), (0.022, 0.056), (0.034, 0.03), (0.034, 0.014), (0.055, 0.014)], 20, 0.003)
        for i in range(4):
            a = math.tau * (i + 0.5) / 4
            base.rod("steel", (x + 0.054 * math.cos(a), -0.32 + 0.054 * math.sin(a), 0.29), (x + 0.054 * math.cos(a), -0.32 + 0.054 * math.sin(a), 0.44), 0.005, sides=6)
        bank.lathe("steel", (x, -0.32, 0.294), Z, [(0, 0.044), (0.14, 0.044)], 20)
    base.cable("copper", [(-0.14, -0.32, 0.485), (-0.07, -0.32, 0.51), (0, -0.32, 0.485), (0.07, -0.32, 0.51), (0.14, -0.32, 0.485)], 0.007, 6, 4)

    # Breech in the gun's frame, with power leads into its back.
    gun.hull("navy", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.1, -0.27, -0.09), (0.1, -0.27, 0.08), (0.15, -0.18, -0.12), (0.15, -0.18, 0.11), (0.15, 0.03, -0.12), (0.15, 0.03, 0.11), (0.11, 0.13, -0.09), (0.11, 0.13, 0.09))], 0.012)
    gun.box("navy", (0, -0.08, 0.125), (0.14, 0.24, 0.04), 0.01, taper=0.85)
    gun.box("glass", (0, -0.202, 0.128), (0.08, 0.006, 0.022), 0)
    for side in (-1, 1):
        for i in range(4):
            gun.box("black", (0.149 * side, -0.14 + i * 0.045, 0.02), (0.006, 0.02, 0.09), 0)
        gun.cable("black", [(0.06 * side, -0.26, 0.0), (0.07 * side, -0.33, -0.02), (0.13 * side, -0.3, -0.09), (0.12 * side, -0.2, -0.11)], 0.016, 8, 5)
        # Rails: thick at the breech, chamfered at the muzzle.
        gun.side("steel", [(0.05, -0.075), (0.6, -0.075), (1.75, -0.052), (1.87, -0.03), (1.87, 0.03), (1.75, 0.052), (0.6, 0.075), (0.05, 0.075)], side * 0.034, side * 0.072, 0.005)
        gun.box("copper", (0.0325 * side, 0.95, 0), (0.005, 1.78, 0.035), 0)
        # Backing spars.
        gun.box("navy", (0.085 * side, 0.55, 0), (0.024, 0.9, 0.05), 0.005)
    # Insulating clamps, and the coils between them.
    for i in range(5):
        y = 0.3 + i * 0.33
        size = 0.125 - i * 0.008
        for z in (-1, 1):
            gun.box("gunmetal", (0, y, z * (size - 0.012)), (0.2 - i * 0.008, 0.05, 0.03), 0.006)
        for x in (-1, 1):
            gun.box("gunmetal", (x * (size - 0.012), y, 0), (0.03, 0.05, 0.2 - i * 0.008), 0.006)
        for d in (-0.045, 0.045):
            coils.ring("steel", (0, y + d, 0), Y, size - 0.006, 0.013, 28, 8)
    # Keel under the rails.
    gun.box("navy", (0, 0.9, -0.118), (0.04, 1.36, 0.022), 0.005)
    for x in (-1, 1):
        gun.hull("gunmetal", [(x * a, y, z) for a in (0.03, 0.085) for y, z in ((1.78, -0.06), (1.9, -0.035), (1.78, 0.06), (1.9, 0.035))], 0.006)
    return [base, gun, bank, coils]


def mortar():
    base, gun, tube = Part("base", PALETTE), Part("gun", PALETTE), Part("tube", PALETTE)
    race(base, 0.34)
    base.lathe("olive", (0, 0, 0.055), Z, [(0, 0.29), (0.02, 0.29), (0.032, 0.26)], 8, 0.005)
    for i in range(8):
        a = math.tau * i / 8
        base.box("olive-dark", (0.185 * math.cos(a), 0.185 * math.sin(a), 0.094), (0.15, 0.022, 0.018), 0.004, turn=(0, 0, a))
    # Socket for the breech ball.
    base.lathe("gunmetal", (0, -0.15, 0.08), Z, [(0, 0.12), (0.02, 0.12), (0.06, 0.1), (0.06, 0.084), (0.03, 0.07)], 24, 0.004)
    # Ready shells in a rack on the right.
    base.box("olive-dark", (0.235, -0.07, 0.125), (0.12, 0.35, 0.03), 0.006)
    base.box("olive-dark", (0.235, -0.07, 0.235), (0.1, 0.35, 0.014), 0.004)
    for y in (-0.235, 0.095):
        base.box("olive-dark", (0.235, y, 0.18), (0.1, 0.014, 0.12), 0.004)
    for i in range(3):
        at = (0.235, -0.175 + i * 0.105, 0.14)
        base.lathe("olive", at, Z, [(0, 0.016), (0.06, 0.018), (0.09, 0.04), (0.17, 0.043), (0.235, 0.024)], 18)
        base.lathe("yellow", (at[0], at[1], at[2] + 0.13), Z, [(0, 0.0435), (0.014, 0.0435)], 18)
        base.lathe("brass", (at[0], at[1], at[2] + 0.235), Z, [(0, 0.022), (0.03, 0.013), (0.04, 0)], 14)

    # The bipod rides with the tube, which the game holds at 1.4 rad: these
    # turn a point of the base's frame into the gun's.
    lift = 1.4

    def ground(x, y, z):
        y, z = y + 0.15, z - 0.14
        return (x, y * math.cos(lift) + z * math.sin(lift), -y * math.sin(lift) + z * math.cos(lift))

    gun.lathe("gunmetal", (0, 0.52, 0), Y, [(0, 0.1), (0.055, 0.1), (0.055, 0.083), (0, 0.083), (0, 0.1)], 24)
    gun.box("gunmetal", (0, 0.547, -0.115), (0.09, 0.05, 0.05), 0.006)
    gun.rod("worn", (-0.1, 0.547, -0.13), (0.1, 0.547, -0.13), 0.014)
    gun.lathe("black", (-0.1, 0.547, -0.13), (-1, 0, 0), [(0, 0.03), (0.02, 0.03)], 12, 0.004)
    for side in (-1, 1):
        foot = ground(0.17 * side, 0.2, 0.09)
        top = (0.05 * side, 0.547, -0.13)
        middle = tuple(t + (f - t) * 0.5 for t, f in zip(top, foot))
        gun.rod("olive", top, middle, 0.019, sides=12, bevel=0.003)
        gun.rod("steel", middle, foot, 0.012, sides=10)
        gun.lathe("gunmetal", foot, tuple(f - t for f, t in zip(foot, top)), [(-0.02, 0.022), (0.01, 0.03), (0.018, 0.02)], 12)
    brace = [tuple(t + (f - t) * 0.6 for t, f in zip((0.05 * s, 0.547, -0.13), ground(0.17 * s, 0.2, 0.09))) for s in (-1, 1)]
    gun.rod("gunmetal", *brace, 0.007, sides=6)
    # Sight on the left of the collar.
    gun.box("black", (-0.12, 0.545, 0.02), (0.05, 0.04, 0.03), 0.004)
    gun.tube("gunmetal", (-0.15, 0.5, 0.03), (-0.15, 0.64, 0.03), 0.02, 0.015, 12, 0.02)

    tube.lathe("gunmetal", (0, -0.075, 0), Y, [(0, 0.03), (0.02, 0.062), (0.06, 0.08), (0.1, 0.08), (0.13, 0.088), (0.17, 0.088)], 24, 0.003)
    tube.lathe("olive", (0, 0.08, 0), Y, [(0, 0.075), (0.88, 0.075)], 28)
    for i in range(7):
        tube.lathe("olive-dark", (0, 0.13 + i * 0.045, 0), Y, [(0, 0.087), (0.018, 0.087)], 28, 0.003)
    for y in (0.68, 0.72):
        tube.lathe("white", (0, y, 0), Y, [(0, 0.0757), (0.014, 0.0757)], 28)
    # Flared muzzle, bored.
    tube.lathe("gunmetal", (0, 0.86, 0), Y, [(0, 0.077), (0.03, 0.092), (0.1, 0.098), (0.12, 0.094), (0.12, 0.064), (0.0, 0.06)], 28, 0.003)
    tube.rod("bore", (0, 0.8, 0), (0, 0.9, 0), 0.061, sides=20)
    return [base, gun, tube]


GUNS = {
    "machine-gun": machine_gun,
    "cannon": cannon,
    "scattergun": scattergun,
    "railgun": railgun,
    "mortar": mortar,
}


def main():
    folder, only = arguments(__doc__)
    for kind, build in GUNS.items():
        if only is None or kind in only:
            reset()
            parts = build()
            # The game paints the glowing parts; the rest share one texture.
            baked = finish_baked([p for p in parts if p.name not in GLOWING], folder)
            glowing = [p.join() for p in parts if p.name in GLOWING]
            for obj in glowing:
                obj.data.materials.clear()
            export(OUT / f"{kind}.glb", baked + glowing)


main()
