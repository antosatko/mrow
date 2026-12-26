"""Builds assets/vehicles/<model>.glb and assets/props/semi-truck.glb from
scratch.

A player's vehicle has mesh 0, the body in car space (origin at the middle of
the collider, wheels at rest 0.5 m below it), and mesh 1, a wheel of radius 1
with its hub facing +X; `car/visual.rs` places both by the axle, wheel radius
and mounts in `vehicle.rs`, which the numbers in `VEHICLES` must match.
Material 0 is its paint and material 1 the same darkened, for enemies. The
semi truck is one mesh standing on the ground.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_vehicles.py -- <texture folder> [name,name,...]
"""

import json
import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_buggy import buggy  # noqa: E402
from blender_bodywork import Glasshouse, Shell, alloy, curve, disc, flare  # noqa: E402
from blender_kit import Part, arguments, export, finish_baked, reset, solid  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_wheels import dish, tyre  # noqa: E402

ASSETS = Path(__file__).resolve().parent.parent / "assets"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
ENEMY_TINT = [0.3, 0.28, 0.28, 1.0]
HUB = -0.5  # height of a resting wheel's centre in car space


def lacquer(tint, **options):
    """Car paint: glossy, with a few stone chips and road dirt."""
    return Surface("paint", tint, **{"tile": 1.8, "rough": 0.75, "chips": 0.1, "contrast": 0.3, "bump": 0.35, "wear": 0.25, "bare": (0.5, 0.48, 0.46), "grime": 0.45, "metallic": 0.0, **options})


PALETTE = {
    "paint": lacquer((0.6, 0.07, 0.05)),
    "second": lacquer((0.8, 0.79, 0.76)),
    "accent": lacquer((0.75, 0.1, 0.06)),
    "plastic": Surface("leather", (0.115, 0.115, 0.12), 0.35, 0.0, 1.1, contrast=0.5, bump=0.5, wear=0.3, bare=(0.3, 0.3, 0.3), bare_metal=0.0, grime=0.5),
    "dark": Surface("rubber", (0.045, 0.045, 0.048), 0.3, 0.0, 1.0, grime=0.3),
    "rubber": Surface("rubber", (0.11, 0.108, 0.105), 0.3, 0.0, 1.2, grime=0.8),
    "glass": Surface("steel", (0.06, 0.075, 0.085), 2.0, 0.0, 0.13, contrast=0.4, bump=0.05, grime=0.12),
    "lens": Surface("steel", (0.8, 0.82, 0.82), 0.6, 0.55, 0.3, contrast=0.4, bump=0.1, grime=0.15),
    "red": Surface("rubber", (0.55, 0.03, 0.03), 0.3, 0.0, 0.3, contrast=0.2, bump=0.1, grime=0.2),
    "amber": Surface("rubber", (0.85, 0.35, 0.04), 0.3, 0.0, 0.3, contrast=0.2, bump=0.1, grime=0.2),
    "chrome": Surface("steel", (0.78, 0.78, 0.79), 0.8, 1.0, 0.45, contrast=0.5, wear=0.2, bare=(0.45, 0.4, 0.36), bare_metal=0.6, grime=0.5),
    "alloy": Surface("steel", (0.62, 0.62, 0.63), 0.5, 0.85, 0.9, contrast=0.8, wear=0.3, bare=(0.8, 0.8, 0.8), grime=0.8),
    "steel": Surface("scratched", (0.5, 0.49, 0.48), 0.3, 0.95, 1.0, grime=0.6, across=True),
    "iron": Surface("steel", (0.17, 0.165, 0.16), 0.6, 0.6, 1.7, contrast=2.0, wear=0.5, bare=(0.38, 0.24, 0.16), bare_metal=0.2, grime=0.8),
    "plate": Surface("rubber", (0.78, 0.77, 0.7), 0.4, 0.0, 0.6, contrast=0.2, grime=0.3),
}


def mirrored(build):
    for side in (-1, 1):
        build(side)


def plate(part, y, z, facing):
    part.box("dark", (0, y, z), (0.44, 0.012, 0.13), 0.006)
    part.box("plate", (0, y + facing * 0.006, z), (0.42, 0.01, 0.11), 0.004)
    # Embossed figures.
    for i, wide in enumerate((0.03, 0.034, 0.012, 0.034, 0.03, 0.034)):
        part.box("dark", (-0.15 + i * 0.06, y + facing * 0.011, z), (wide, 0.004, 0.062), 0)
        part.box("plate", (-0.15 + i * 0.06, y + facing * 0.012, z + 0.006), (wide * 0.4, 0.004, 0.022), 0)


def wiper(part, a, b, pivot):
    part.rod("dark", pivot, Vector(a).lerp(Vector(b), 0.5), 0.006, sides=6)
    part.rod("dark", a, b, 0.005, sides=6)


def mirror(part, surface, side, x, y, z, big=1.0):
    part.hull(surface, [(side * (x + dx * big), y + dy * big, z + dz * big) for dx, dy, dz in ((0.03, 0.05, 0.015), (0.03, 0.05, 0.1), (0.17, 0.02, 0.0), (0.17, 0.02, 0.12), (0.03, -0.03, 0.0), (0.03, -0.03, 0.12), (0.18, -0.035, 0.0), (0.18, -0.035, 0.125))], 0.012)
    part.box("lens", (side * (x + 0.105 * big), y - 0.036 * big, z + 0.062 * big), (0.12 * big, 0.006, 0.09 * big), 0.003)
    part.rod(surface, (side * (x - 0.05), y + 0.02, z + 0.02), (side * (x + 0.05), y + 0.01, z + 0.04), 0.02, sides=8)


def handle(part, surface, side, x, y, z):
    part.box("dark", (side * x, y, z), (0.012, 0.15, 0.05), 0.005)
    part.box(surface, (side * (x + 0.01), y - 0.01, z + 0.008), (0.016, 0.12, 0.02), 0.005)


def stations(low, high, *extra, step=0.14):
    count = round((high - low) / step)
    found = {round(low + (high - low) * i / count, 3) for i in range(count + 1)}
    return sorted(found | {round(e, 3) for e in extra})


def hatchback():
    """A small hot hatch of the eighties."""
    part = Part("body", PALETTE)
    axle, radius = 1.16, 0.31
    arches = [disc(s * axle, HUB + 0.03, radius + 0.065, *sorted((t * 0.5, t * 1.1))) for s in (-1, 1) for t in (-1, 1)]
    top = curve([(-1.85, 0.13), (-1.72, 0.19), (0.9, 0.17), (1.55, 0.085), (1.74, 0.045), (1.8, 0.0)])
    width = curve([(-1.85, 0.74), (-1.74, 0.79), (-1.2, 0.815), (1.0, 0.815), (1.6, 0.785), (1.8, 0.74)])
    shell = Shell(part, "paint", stations(-1.85, 1.8, -1.74, 1.74), width, top, curve([(-1.85, -0.5), (-1.5, -0.62), (1.45, -0.62), (1.8, -0.55)]), -0.06, cuts=arches)
    house = Glasshouse(part, "paint", (0.98, -1.83, 0.785, 0.14, 0.15), (0.3, -1.4, 0.615, 0.69, 0.69), crown=0.032)
    # Windscreen, hatch glass and three side windows a flank.
    house.pane([(-0.67, 0.2), (0.67, 0.2), (0.535, 0.655), (-0.535, 0.655)], (0, -1, 0), 0.05)
    house.pane([(-0.62, 0.24), (0.62, 0.24), (0.51, 0.625), (-0.51, 0.625)], (0, 1, 0), 0.05)

    def flank(side):
        way = (-side, 0, 0)
        house.pane([(0.71, 0.215), (-0.4, 0.215), (-0.4, 0.63), (0.225, 0.63)], way, 0.04)
        house.pane([(-0.5, 0.215), (-1.36, 0.215), (-1.17, 0.63), (-0.5, 0.63)], way, 0.05)
        mirror(part, "plastic", side, 0.76, 0.66, 0.2, 0.9)
        handle(part, "plastic", side, 0.808, -0.3, 0.07)
        # Lamps: a square headlamp by the grille, an indicator round the corner.
        part.box("dark", (side * 0.565, 1.795, -0.09), (0.29, 0.05, 0.17), 0.01)
        part.box("chrome", (side * 0.565, 1.805, -0.09), (0.265, 0.05, 0.148), 0.012)
        part.box("lens", (side * 0.565, 1.822, -0.09), (0.245, 0.03, 0.13), 0.014, segments=3)
        part.rod("lens", (side * 0.565, 1.83, -0.09), (side * 0.565, 1.843, -0.09), 0.045, 0.03, sides=20)
        part.hull("amber", [(side * x, y, z) for z in (-0.16, -0.03) for x, y in ((0.715, 1.81), (0.715, 1.74), (0.765, 1.795), (0.798, 1.69), (0.765, 1.69))], 0.006)
        # Tail lamps in three colours.
        for z, tall, colour in ((0.08, 0.075, "amber"), (-0.01, 0.1, "red"), (-0.09, 0.05, "lens")):
            part.box(colour, (side * 0.64, -1.85, z), (0.24, 0.05, tall), 0.008)
        part.box("dark", (side * 0.64, -1.838, 0.0), (0.262, 0.045, 0.27), 0.01)
        # Sill skirt, mudflap and jacking seam.
        part.box("plastic", (side * 0.785, 0, -0.6), (0.06, 1.56, 0.09), 0.012)
        part.box("rubber", (side * 0.7, -1.58, -0.6), (0.2, 0.012, 0.2), 0.003)

    mirrored(flank)
    for s in (-1, 1):
        flare(part, "plastic", s * axle, HUB + 0.03, radius + 0.055, radius + 0.105, 0.76, 0.835)
    # Panel gaps: doors, bonnet, hatch and fuel flap.
    shell.both("dark", [(0.76, 0.15), (0.79, -0.1), (0.72, -0.53), (-0.42, -0.53), (-0.46, 0.17)])
    shell.both("plastic", [(1.52, -0.2), (0.795, -0.2)], width=0.055, thick=0.012)
    shell.both("plastic", [(0.775, -0.2), (-0.44, -0.2)], width=0.055, thick=0.012)
    shell.both("plastic", [(-0.46, -0.2), (-1.55, -0.2)], width=0.055, thick=0.012)
    shell.both("accent", [(0.775, -0.196), (-0.44, -0.196)], width=0.009, thick=0.0135)
    shell.line("dark", [(0, -1.08, 0.04), (0, -1.08, 0.13), (0, -1.21, 0.13), (0, -1.21, 0.04)], (-1, 0, 0), closed=True)
    shell.line("dark", [(-0.7, 1.72, 0), (-0.725, 1.0, 0), (0.725, 1.0, 0), (0.7, 1.72, 0)], (0, 0, -1), closed=True)
    for x in (-0.3, 0.3):
        shell.line("paint", [(x, 1.68, 0), (x * 1.25, 1.05, 0)], (0, 0, -1), width=0.02, thick=0.004)
    # Grille between the lamps, red-rimmed, with a badge.
    part.box("dark", (0, 1.795, -0.09), (0.84, 0.045, 0.17), 0.008)
    for i in range(6):
        part.box("plastic", (0, 1.818, -0.155 + i * 0.026), (0.82, 0.016, 0.01), 0.003)
    part.box("accent", (0, 1.823, -0.172), (0.84, 0.012, 0.008), 0.002)
    part.box("accent", (0, 1.823, -0.007), (0.84, 0.012, 0.008), 0.002)
    part.lathe("chrome", (0, 1.822, -0.09), Y, [(0, 0.045), (0.012, 0.045), (0.014, 0.036), (0.01, 0.034)], 24)
    part.box("chrome", (0.28, 1.83, -0.055), (0.09, 0.008, 0.03), 0.003)
    # Bumpers with a lower valance, and driving lamps.
    for y, out in ((1.79, 1), (-1.83, -1)):
        part.hull("plastic", [(sx * x, y + out * dy, z) for sx in (-1, 1) for x, dy, z in ((0.72, 0.09, -0.31), (0.72, 0.1, -0.21), (0.815, 0.0, -0.31), (0.82, 0.0, -0.21), (0.82, -0.26, -0.31), (0.825, -0.26, -0.21), (0.7, 0.05, -0.4), (0.79, -0.2, -0.4))], 0.018)
        part.box("accent", (0, y + out * 0.098, -0.245), (1.38, 0.006, 0.01), 0.001)
        part.hull("plastic", [(sx * x, y + out * dy, z) for sx in (-1, 1) for x, dy, z in ((0.7, 0.03, -0.4), (0.76, -0.16, -0.4), (0.66, 0.05, -0.58), (0.72, -0.16, -0.58))], 0.015)
    for x in (-0.45, 0.45):
        part.box("dark", (x, 1.84, -0.49), (0.22, 0.04, 0.1), 0.012)
        part.box("lens", (x, 1.855, -0.49), (0.19, 0.03, 0.075), 0.012)
    for i in range(4):
        part.box("dark", (0, 1.842, -0.53 + i * 0.028), (0.5, 0.02, 0.012), 0.002)
    plate(part, 1.893, -0.265, 1)
    plate(part, -1.872, 0.0, -1)
    # Hatch: spoiler, wiper, handle and badge; twin tailpipes.
    part.hull("plastic", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.6, -1.36, 0.705), (0.58, -1.36, 0.73), (0.57, -1.53, 0.71), (0.57, -1.53, 0.69), (0.6, -1.42, 0.67))], 0.01)
    wiper(part, (-0.32, -1.79, 0.29), (0.18, -1.79, 0.3), (0.02, -1.84, 0.2))
    part.box("chrome", (-0.4, -1.868, 0.13), (0.2, 0.008, 0.026), 0.003)
    for x in (-0.42, -0.34):
        part.tube("chrome", (x, -1.6, -0.6), (x, -1.93, -0.6), 0.03, 0.025, 18, 0.08)
    for x, lean in ((-0.38, 0.0), (0.2, 0.0)):
        wiper(part, (x - 0.24, 0.94, 0.215), (x + 0.28, 0.93, 0.225), (x + 0.25, 1.03, 0.19))
    part.lathe("dark", (0.0, 0.24, 0.715), (0, -0.75, 1), [(0, 0.012), (0.03, 0.008), (0.42, 0.003)], 8)
    part.box("dark", (0, 0, -0.57), (1.3, 2.9, 0.06), 0.02)
    return part, ("alloy", 5)


def rally():
    """A Group B rally car: box arches, a wing, a lamp pod and mud."""
    palette = dict(PALETTE)
    palette["paint"] = lacquer((0.8, 0.79, 0.76), chips=0.2, grime=0.75)
    palette["second"] = lacquer((0.04, 0.13, 0.42), chips=0.2, grime=0.75)
    palette["alloy"] = lacquer((0.8, 0.78, 0.7), chips=0.4, grime=1.0)
    part = Part("body", palette)
    axle, radius = 1.18, 0.32
    arches = [disc(s * axle, HUB + 0.03, radius + 0.07, *sorted((t * 0.5, t * 1.2))) for s in (-1, 1) for t in (-1, 1)]
    top = curve([(-2.05, 0.15), (-1.95, 0.2), (-1.2, 0.2), (0.9, 0.17), (1.75, 0.06), (1.95, 0.025), (2.02, -0.02)])
    width = curve([(-2.05, 0.77), (-1.95, 0.81), (-1.2, 0.83), (1.0, 0.83), (1.7, 0.8), (2.02, 0.75)])
    shell = Shell(part, "paint", stations(-2.05, 2.02, -1.95, 1.95), width, top, curve([(-2.05, -0.45), (-1.6, -0.6), (1.6, -0.6), (2.02, -0.52)]), -0.04, cuts=arches,
                  paint=lambda c: "second" if c.z < -0.05 and abs(c.x) > 0.6 else None)
    house = Glasshouse(part, "paint", (0.9, -1.62, 0.79, 0.15, 0.18), (0.2, -0.95, 0.61, 0.7, 0.69), crown=0.03)
    house.pane([(-0.67, 0.21), (0.67, 0.21), (0.53, 0.665), (-0.53, 0.665)], (0, -1, 0), 0.05)
    house.pane([(-0.58, 0.26), (0.58, 0.26), (0.48, 0.62), (-0.48, 0.62)], (0, 1, 0), 0.05)

    def flank(side):
        way = (-side, 0, 0)
        house.pane([(0.62, 0.22), (-0.42, 0.22), (-0.42, 0.635), (0.13, 0.635)], way, 0.04)
        house.pane([(-0.5, 0.22), (-1.24, 0.24), (-0.83, 0.635), (-0.5, 0.635)], way, 0.05)
        mirror(part, "second", side, 0.76, 0.58, 0.2, 0.85)
        handle(part, "dark", side, 0.825, -0.3, 0.07)
        # Box arches, sloped into the doors.
        for s in (-1, 1):
            c, r = s * axle, radius + 0.07
            arc = [math.radians(a) for a in range(0, 181, 9)]
            inner = [(c + r * math.cos(a), HUB + 0.03 + r * math.sin(a)) for a in arc]
            outer = [(c - 0.62, HUB - 0.03), (c - 0.56, -0.08), (c - 0.42, 0.045), (c + 0.42, 0.045), (c + 0.56, -0.08), (c + 0.62, HUB - 0.03), (c + r, HUB - 0.03)]
            part.side("second", inner + [(c - r, HUB - 0.03)] + outer, *sorted((side * 0.74, side * 0.915)), 0.022, 3)
            part.box("rubber", (side * 0.79, c - 0.45, -0.62), (0.24, 0.012, 0.3), 0.003)
        part.box("second", (side * 0.8, 0.0, -0.57), (0.12, 1.2, 0.1), 0.02)
        # Vents behind the front wheels and in the rear quarters.
        for i in range(4):
            part.box("dark", (side * 0.916, 0.72 - i * 0.03, -0.13 - i * 0.055), (0.006, 0.12, 0.022), 0.002)
        part.box("dark", (side * 0.565, 2.01, -0.12), (0.34, 0.05, 0.17), 0.012)
        for x in (0.485, 0.65):
            part.box("chrome", (side * x, 2.02, -0.12), (0.15, 0.05, 0.14), 0.01)
            part.box("lens", (side * x, 2.037, -0.12), (0.135, 0.03, 0.125), 0.014, segments=3)
        part.box("amber", (side * 0.755, 1.985, -0.12), (0.04, 0.05, 0.13), 0.008)
        for x, colour in ((0.42, "lens"), (0.52, "red"), (0.64, "red"), (0.735, "amber")):
            part.box(colour, (side * x, -2.05, 0.02), (0.1, 0.05, 0.13), 0.008)
        part.box("dark", (side * 0.58, -2.04, 0.02), (0.44, 0.04, 0.16), 0.01)
        # Door roundels with a start number.
        part.lathe("paint", (side * 0.81, 0.12, -0.17), (side, 0, 0), [(0, 0.2), (0.022, 0.2)], 36, 0.002)
        for dy, dz, wy, wz in ((-0.06, 0, 0.026, 0.2), (0.03, 0.087, 0.09, 0.026), (0.062, 0.045, 0.026, 0.1), (0.03, 0.0, 0.09, 0.026), (0.0, -0.045, 0.026, 0.1), (0.03, -0.087, 0.09, 0.026)):
            part.box("dark", (side * 0.834, 0.12 - side * dy, -0.17 + dz), (0.004, wy, wz), 0)
        # Wing struts and end plates.
        part.box("second", (side * 0.55, -1.9, 0.33), (0.03, 0.16, 0.3), 0.008, turn=(0.15, 0, 0))
        part.side("second", [(-1.78, 0.42), (-2.09, 0.46), (-2.09, 0.6), (-1.82, 0.53)], *sorted((side * 0.78, side * 0.8)), 0.006)
        part.tube("chrome", (side * 0.3, -1.7, -0.5), (side * 0.3, -2.1, -0.5), 0.042, 0.036, 18, 0.1)
        # Bonnet pins and bonnet vents.
        part.lathe("chrome", (side * 0.5, 1.72, shell.hit((side * 0.5, 1.72, 0), (0, 0, -1))[0].z), Z, [(0, 0.022), (0.006, 0.022), (0.008, 0.01), (0.022, 0.01)], 14)
        for i in range(5):
            at = shell.hit((side * 0.33, 1.22 + i * 0.05, 0), (0, 0, -1))[0]
            part.box("dark", at, (0.3, 0.026, 0.01), 0.002, turn=(0.35, 0, 0))

    mirrored(flank)
    # Livery: twin stripes along the flanks and over the bonnet and roof.
    shell.both("accent", [(1.98, 0.0), (-2.02, 0.0)], width=0.035, lift=0.0012)
    shell.both("second", [(1.98, 0.055), (-2.02, 0.075)], width=0.022, lift=0.0012)
    for x, colour, wide in ((-0.13, "second", 0.09), (0.0, "accent", 0.09), (0.13, "second", 0.09)):
        shell.line(colour, [(x, 1.98, 0), (x, 0.95, 0)], (0, 0, -1), width=wide, lift=0.0012)
        part.box(colour, (x, -0.36, 0.7265), (wide, 0.9, 0.012), 0)
    shell.both("dark", [(0.68, 0.16), (0.66, -0.52), (-0.42, -0.52), (-0.46, 0.18)])
    shell.line("dark", [(-0.7, 1.93, 0), (-0.73, 0.95, 0), (0.73, 0.95, 0), (0.7, 1.93, 0)], (0, 0, -1), closed=True)
    shell.line("dark", [(-0.68, -1.66, 0), (-0.68, -1.98, 0), (0.68, -1.98, 0), (0.68, -1.66, 0)], (0, 0, -1))
    # Nose: grille, bumper with intakes, and the lamp pod.
    part.box("dark", (0, 2.01, -0.12), (0.78, 0.045, 0.16), 0.008)
    for i in range(5):
        part.box("plastic", (0, 2.034, -0.175 + i * 0.028), (0.76, 0.014, 0.01), 0.003)
    part.hull("second", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.72, 2.1, -0.23), (0.7, 2.1, -0.4), (0.84, 1.9, -0.23), (0.84, 1.75, -0.23), (0.84, 1.75, -0.42), (0.66, 2.06, -0.58), (0.8, 1.75, -0.58))], 0.03)
    for x, wide in ((0, 0.52), (-0.52, 0.24), (0.52, 0.24)):
        part.box("dark", (x, 2.075, -0.42), (wide, 0.07, 0.15), 0.015)
        for i in range(3):
            part.box("iron", (x, 2.112, -0.46 + i * 0.04), (wide - 0.03, 0.008, 0.008), 0)
    part.box("steel", (0, 1.88, -0.6), (1.2, 0.5, 0.02), 0.005, turn=(-0.12, 0, 0))
    for x in (-0.42, -0.14, 0.14, 0.42):
        at = Vector((x, 2.0, 0.09))
        part.lathe("dark", at + Vector((0, -0.05, 0)), Y, [(-0.06, 0.03), (0.0, 0.085), (0.09, 0.105), (0.11, 0.108), (0.11, 0.098)], 26, smooth=40)
        part.lathe("chrome", at + Vector((0, 0.05, 0)), Y, [(0, 0.1), (0.008, 0.1)], 26)
        part.lathe("lens", at + Vector((0, 0.056, 0)), Y, [(0, 0.096), (0.012, 0.07), (0.017, 0)], 26, smooth=60)
        part.rod("dark", at + Vector((0, 0, -0.1)), at + Vector((0, 0, -0.16)), 0.014, sides=8)
    part.rod("dark", (-0.52, 1.97, -0.03), (0.52, 1.97, -0.03), 0.014, sides=8)
    # Roof scoop, aerials, wing and rear bumper.
    part.hull("dark", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.15, 0.17, 0.72), (0.15, 0.17, 0.725), (0.13, 0.16, 0.755), (0.12, 0.02, 0.755), (0.12, 0.02, 0.72))], 0.006)
    part.lathe("dark", (0.3, -0.82, 0.71), (0, -0.3, 1), [(0, 0.014), (0.03, 0.008), (0.5, 0.002)], 8)
    part.hull("paint", [(sx * 0.79, y, z) for sx in (-1, 1) for y, z in ((-1.79, 0.475), (-1.8, 0.495), (-1.95, 0.525), (-2.08, 0.575), (-2.085, 0.56), (-1.93, 0.495))], 0.006)
    part.hull("second", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.74, -2.1, -0.18), (0.74, -2.1, -0.36), (0.84, -1.9, -0.18), (0.84, -1.75, -0.18), (0.84, -1.75, -0.42), (0.72, -2.02, -0.46))], 0.03)
    part.box("dark", (0, -1.98, -0.48), (1.2, 0.2, 0.1), 0.02)
    plate(part, -2.07, 0.0 - 0.27, -1)
    wiper(part, (-0.5, 0.86, 0.23), (0.1, 0.87, 0.23), (0.05, 0.96, 0.2))
    part.ring("accent", (-0.3, 2.13, -0.5), X, 0.03, 0.01, 14, 6)
    part.box("dark", (0, 0, -0.55), (1.3, 3.1, 0.06), 0.02)
    return part, ("alloy", 8)


def truck():
    """A lifted pickup, with a bull bar, a light bar and a roll hoop."""
    palette = dict(PALETTE)
    palette["paint"] = lacquer((0.62, 0.4, 0.07), chips=0.35, wear=0.5, grime=0.9)
    palette["alloy"] = Surface("steel", (0.2, 0.2, 0.205), 0.5, 0.7, 1.1, wear=0.7, bare=(0.6, 0.6, 0.6), grime=0.8)
    part = Part("body", palette)
    axle, radius, half = 1.6, 0.38, 0.9
    arches = [disc(s * axle, HUB + 0.09, radius + 0.1, *sorted((t * 0.5, t * 1.2))) for s in (-1, 1) for t in (-1, 1)]
    top = curve([(-2.46, 0.4), (-0.7, 0.4), (0.95, 0.38), (2.1, 0.3), (2.32, 0.26), (2.38, 0.2)])
    width = curve([(-2.46, half - 0.01), (1.2, half), (2.1, half - 0.02), (2.38, half - 0.07)])
    bed = solid([(-0.8, -2.4), (0.8, -2.4), (0.8, -0.82), (-0.8, -0.82)], 2, -0.08, 1.0)
    shell = Shell(part, "paint", stations(-2.46, 2.38, -0.7, 0.95, 2.32), width, top, lambda y: -0.36, 0.06, crown=0.0 + 0.02, cuts=[*arches, bed])
    house = Glasshouse(part, "paint", (1.12, -0.74, 0.86, 0.36, 0.36), (0.52, -0.62, 0.69, 0.84, 0.84), crown=0.032)
    house.pane([(-0.75, 0.42), (0.75, 0.42), (0.61, 0.805), (-0.61, 0.805)], (0, -1, 0), 0.05)
    house.pane([(-0.62, 0.46), (0.62, 0.46), (0.56, 0.79), (-0.56, 0.79)], (0, 1, 0), 0.05)

    def flank(side):
        way = (-side, 0, 0)
        house.pane([(0.86, 0.42), (0.02, 0.42), (0.02, 0.79), (0.47, 0.79)], way, 0.04)
        house.pane([(-0.07, 0.42), (-0.6, 0.42), (-0.56, 0.79), (-0.07, 0.79)], way, 0.04)
        mirror(part, "plastic", side, 0.84, 0.86, 0.4, 1.15)
        handle(part, "chrome", side, half - 0.012, 0.12, 0.24)
        handle(part, "chrome", side, half - 0.012, -0.55, 0.24)
        # Lamps: twin round headlamps and upright tail lamps.
        part.box("dark", (side * 0.63, 2.365, 0.08), (0.36, 0.05, 0.19), 0.012)
        for x in (0.545, 0.715):
            part.lathe("chrome", (side * x, 2.37, 0.08), Y, [(0, 0.082), (0.028, 0.08), (0.03, 0.072)], 26, 0.002)
            part.lathe("lens", (side * x, 2.39, 0.08), Y, [(0, 0.072), (0.012, 0.05), (0.017, 0)], 24, smooth=60)
        part.box("amber", (side * 0.63, 2.37, -0.055), (0.34, 0.045, 0.045), 0.006)
        for z, tall, colour in ((0.23, 0.13, "red"), (0.12, 0.08, "amber"), (0.04, 0.07, "lens")):
            part.box(colour, (side * 0.835, -2.465, z), (0.09, 0.04, tall), 0.008)
        # Running board on brackets; bed rail cap; mudflaps.
        part.rod("iron", (side * 0.95, 0.92, -0.42), (side * 0.95, -0.92, -0.42), 0.042, sides=14)
        part.box("steel", (side * 0.95, 0.2, -0.375), (0.09, 0.7, 0.012), 0.003)
        for y in (-0.7, 0.0, 0.7):
            part.rod("iron", (side * 0.95, y, -0.42), (side * 0.6, y, -0.36), 0.022, sides=8)
        part.box("plastic", (side * 0.85, -1.62, 0.425), (0.11, 1.66, 0.035), 0.01)
        part.box("plastic", (side * 0.64, -axle, 0.02), (0.36, 1.0, 0.21), 0.03)
        part.box("rubber", (side * 0.92, -2.16, -0.5), (0.26, 0.014, 0.36), 0.003)
        # Leaf springs and lift blocks, coil-overs in front.
        for i in range(3):
            part.box("iron", (side * 0.55, -axle, -0.42 - i * 0.02), (0.07, 1.1 - i * 0.25, 0.014), 0.003)
        for y, lean in ((-axle + 0.2, 0.12), (axle - 0.2, -0.1)):
            part.rod("accent", (side * 0.56, y, -0.5), (side * 0.52, y + lean, -0.12), 0.032, sides=12)
            part.rod("chrome", (side * 0.565, y - lean * 0.2, -0.58), (side * 0.56, y, -0.5), 0.016, sides=10)
        # Roll hoop behind the cab, with stays into the bed.
        part.rod("iron", (side * 0.72, -0.9, 0.36), (side * 0.64, -0.92, 0.86), 0.036, sides=14)
        part.rod("iron", (side * 0.66, -0.92, 0.8), (side * 0.72, -1.75, 0.42), 0.03, sides=12)

    mirrored(flank)
    for s in (-1, 1):
        flare(part, "plastic", s * axle, HUB + 0.09, radius + 0.085, radius + 0.19, 0.82, 1.045, -4, 184, 0.02)
        part.rod("iron", (-0.8, s * axle, HUB), (0.8, s * axle, HUB), 0.055, sides=14)
        part.ball("iron", (0.14, s * axle, HUB), 0.15, 8, 16)
    # Chassis rails and driveline.
    for x in (-0.42, 0.42):
        part.box("iron", (x, 0, -0.38), (0.08, 4.5, 0.13), 0.01)
    part.rod("iron", (0.1, axle - 0.1, -0.46), (0.1, -axle + 0.1, -0.46), 0.04, sides=12)
    part.box("iron", (0, 0.6, -0.4), (0.4, 1.0, 0.14), 0.04)
    # Panel gaps: two doors a side, bonnet, tailgate, cab from bed.
    shell.both("dark", [(0.95, 0.36), (0.97, 0.05), (0.92, -0.28), (-0.02, -0.28), (-0.02, 0.38)])
    shell.both("dark", [(-0.02, -0.28), (-0.62, -0.28), (-0.68, 0.0), (-0.68, 0.38)])
    shell.both("dark", [(-0.79, 0.4), (-0.79, -0.33)], width=0.022)
    shell.both("plastic", [(1.02, 0.0), (-1.02, 0.0)], width=0.07, thick=0.014)
    shell.line("dark", [(-0.8, 2.28, 0), (-0.83, 1.14, 0), (0.83, 1.14, 0), (0.8, 2.28, 0)], (0, 0, -1), closed=True)
    part.hull("paint", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.36, 1.3, 0.38), (0.36, 1.3, 0.425), (0.32, 2.05, 0.325), (0.32, 2.05, 0.35), (0.4, 1.35, 0.37), (0.36, 2.1, 0.31))], 0.02)
    part.box("dark", (0, 1.285, 0.405), (0.56, 0.02, 0.022), 0.004)
    # Bed: ribbed floor, tailgate, spare wheel.
    part.box("plastic", (0, -1.61, -0.07), (1.58, 1.56, 0.02), 0)
    for i in range(11):
        part.box("plastic", (-0.7 + i * 0.14, -1.61, -0.055), (0.05, 1.54, 0.02), 0.006)
    part.box("paint", (0, -2.44, 0.165), (1.5, 0.05, 0.48), 0.016)
    part.box("paint", (0, -2.467, 0.17), (1.2, 0.014, 0.28), 0.012)
    part.box("dark", (0, -2.476, 0.34), (0.26, 0.012, 0.06), 0.006)
    part.box("chrome", (0, -2.482, 0.345), (0.18, 0.012, 0.022), 0.005)
    part.rod("iron", (-0.65, -0.92, 0.84), (0.65, -0.92, 0.84), 0.036, sides=14)
    # Light bar on the hoop.
    for i in range(4):
        x = -0.42 + i * 0.28
        part.lathe("dark", (x, -0.9, 0.955), Y, [(-0.05, 0.03), (0, 0.068), (0.05, 0.078), (0.06, 0.078)], 20, smooth=40)
        part.lathe("lens", (x, -0.842, 0.955), Y, [(0, 0.068), (0.008, 0.05), (0.012, 0)], 20, smooth=60)
    # Grille, steel bumpers, bull bar and winch.
    part.box("dark", (0, 2.365, 0.08), (0.86, 0.05, 0.2), 0.01)
    for i in range(5):
        part.box("chrome", (0, 2.392, 0.005 + i * 0.038), (0.84, 0.018, 0.013), 0.004)
    part.box("chrome", (0, 2.405, 0.08), (0.2, 0.014, 0.07), 0.01)
    part.hull("iron", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.62, 2.52, -0.1), (0.62, 2.52, -0.28), (0.98, 2.3, -0.1), (0.98, 2.3, -0.24), (0.92, 2.2, -0.1), (0.92, 2.2, -0.24), (0.55, 2.42, -0.36), (0.55, 2.2, -0.36))], 0.018)
    part.box("dark", (0, 2.52, -0.18), (0.5, 0.02, 0.11), 0.01)
    part.lathe("steel", (-0.18, 2.5, -0.18), X, [(0, 0.045), (0.36, 0.045)], 16)
    part.ring("accent", (0, 2.56, -0.18), X, 0.035, 0.012, 14, 6)
    for sx in (-1, 1):
        part.rod("iron", (sx * 0.4, 2.46, -0.12), (sx * 0.4, 2.47, 0.24), 0.03, sides=12)
        part.rod("iron", (sx * 0.4, 2.47, 0.24), (sx * 0.34, 2.45, 0.29), 0.03, sides=12)
        part.ring("accent", (sx * 0.72, 2.5, -0.26), X, 0.045, 0.014, 14, 6)
    part.rod("iron", (-0.35, 2.45, 0.29), (0.35, 2.45, 0.29), 0.03, sides=12)
    part.rod("iron", (-0.4, 2.47, 0.08), (0.4, 2.47, 0.08), 0.022, sides=12)
    part.box("chrome", (0, -2.5, -0.2), (1.7, 0.13, 0.15), 0.02)
    part.box("plastic", (0, -2.5, -0.12), (1.2, 0.12, 0.02), 0.004)
    part.rod("iron", (0, -2.5, -0.3), (0, -2.62, -0.3), 0.03, sides=10)
    part.ball("chrome", (0, -2.61, -0.25), 0.028)
    plate(part, -2.568, -0.2, -1)
    part.tube("chrome", (0.62, -2.2, -0.36), (0.68, -2.56, -0.38), 0.04, 0.034, 18, 0.1)
    # Snorkel up the windscreen pillar, wipers.
    part.cable("plastic", [(0.925, 1.25, 0.2), (0.945, 1.12, 0.32), (0.9, 0.98, 0.48), (0.78, 0.62, 0.8), (0.775, 0.58, 0.93)], 0.034, 10, 6)
    part.box("plastic", (0.775, 0.6, 0.96), (0.09, 0.12, 0.1), 0.02)
    for x in (-0.38, 0.3):
        wiper(part, (x - 0.3, 1.08, 0.43), (x + 0.28, 1.09, 0.43), (x + 0.25, 1.17, 0.4))
    return part, ("beadlock", 6)


def wheel(palette, radius, width, inward, look):
    """The wheel at its true size; `inward` moves the tyre toward the car."""
    part = Part("wheel", palette)
    kind, spokes = look
    rim = radius * (0.62 if kind == "alloy" else 0.55)
    rows, depth, blocks = (5, 0.007, 60) if kind == "alloy" and spokes == 5 else (4, 0.016, 34) if kind == "alloy" else (4, 0.03, 24)
    tyre(part, (0, 0, 0), 1, radius, width, rim, blocks, rows, depth)
    alloy(part, rim, width * 0.98, spokes, "alloy", "chrome" if kind == "alloy" else "iron")
    if kind == "beadlock":
        part.lathe("steel", (width * 0.44, 0, 0), X, [(0, rim * 1.1), (0.012, rim * 1.1), (0.014, rim * 0.95), (0, rim * 0.95), (0, rim * 1.1)], 40, 0.002)
        part.bolts("iron", (width * 0.44 + 0.012, 0, 0), X, rim * 1.02, 20, 0.01)
    part.shift = Matrix.Translation((-inward, 0, 0))
    return part


def semi_truck():
    """A long-nosed day cab, 6 m long, standing on the ground."""
    palette = dict(PALETTE)
    palette["paint"] = lacquer((0.07, 0.17, 0.33), tile=2.5, chips=0.25, wear=0.4, grime=0.8)
    part = Part("semi-truck", palette)
    front, drive, r = 2.05, (-1.35, -2.4), 0.5
    # Frame, tanks, fifth wheel.
    for x in (-0.43, 0.43):
        part.box("iron", (x, -0.3, 0.86), (0.09, 5.4, 0.26), 0.012)
    for y in (-2.95, -1.9, -0.8, 0.6, 2.4):
        part.box("iron", (0, y, 0.86), (0.8, 0.1, 0.2), 0.01)
    part.lathe("iron", (0, -1.85, 1.02), Z, [(0, 0.46), (0.07, 0.46), (0.08, 0.42)], 28, 0.005)
    part.hull("iron", [(sx * x, y, z) for sx in (-1, 1) for x, y in ((0.44, -1.9), (0.3, -2.4), (0.44, -1.6)) for z in (1.04, 1.09)], 0.01)
    cuts = [disc(front, r + 0.03, 0.62, *sorted((t * 0.72, t * 1.6))) for t in (-1, 1)]
    # Bonnet and wings, cab, sleeper-less back wall.
    top = curve([(0.95, 1.95), (2.5, 1.78), (2.82, 1.72), (2.9, 1.62)])
    nose = Shell(part, "paint", stations(0.95, 2.9, 2.82), curve([(0.95, 0.76), (2.6, 0.66), (2.9, 0.6)]), top, lambda y: 0.75, 1.3, crown=0.07, shoulder=0.16)
    for t in (-1, 1):
        lobe = [(1.25, 0.75), (1.28, 1.02), (1.55, 1.22), (1.95, 1.3), (2.4, 1.27), (2.75, 1.12), (2.88, 0.85), (2.88, 0.62), (1.25, 0.62)]
        bm = solid(lobe, 0, *sorted((t * 0.55, t * 1.2)))
        part._add(bm, "paint", 0.05, 4, 40, cuts=[disc(front, r + 0.03, 0.6, *sorted((t * 0.3, t * 1.6)))])
    cab = Shell(part, "paint", stations(-0.72, 0.98, step=0.2), lambda y: 1.03, lambda y: 1.98, lambda y: 0.72, 1.35, crown=0.0, shoulder=0.02, tuck=0.03)
    house = Glasshouse(part, "paint", (0.98, -0.72, 1.02, 1.95, 1.95), (0.68, -0.7, 0.94, 2.78, 2.86), crown=0.07, bevel=0.06)
    house.pane([(-0.9, 2.03), (-0.03, 2.03), (-0.03, 2.62), (-0.83, 2.62)], (0, -1, 0), 0.06, 0.025)
    house.pane([(0.9, 2.03), (0.03, 2.03), (0.03, 2.62), (0.83, 2.62)], (0, -1, 0), 0.06, 0.025)
    house.pane([(-0.6, 2.05), (0.6, 2.05), (0.6, 2.55), (-0.6, 2.55)], (0, 1, 0), 0.06, 0.025)
    # Sun visor, cab lamps, horns.
    part.hull("paint", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.97, 0.74, 2.74), (0.97, 0.76, 2.76), (0.93, 1.06, 2.58), (0.93, 1.06, 2.6))], 0.006)
    for x in (-0.7, -0.35, 0, 0.35, 0.7):
        part.hull("amber", [(x + dx, y, z) for dx in (-0.045, 0.045) for y, z in ((0.52, 2.86), (0.66, 2.84), (0.52, 2.93), (0.6, 2.92))], 0.01)
    for x in (-0.5, 0.5):
        part.lathe("chrome", (x, 0.45, 2.99), (0, 1, -0.03), [(-0.5, 0.025), (-0.45, 0.035), (0.0, 0.03), (0.12, 0.05), (0.18, 0.085), (0.18, 0.075), (0.05, 0.03)], 18, smooth=40)
        part.rod("chrome", (x, 0.1, 2.88), (x, 0.1, 2.98), 0.015, sides=8)

    def flank(side):
        house.pane([(0.66, 2.03), (-0.28, 2.03), (-0.28, 2.62), (0.52, 2.62)], (-side, 0, 0), 0.06, 0.025)
        handle(part, "chrome", side, 1.03, -0.2, 1.72)
        # Mirrors on tall brackets.
        part.cable("chrome", [(side * 1.03, 0.75, 2.6), (side * 1.24, 0.86, 2.62), (side * 1.26, 0.86, 2.3), (side * 1.24, 0.86, 1.9), (side * 1.03, 0.75, 1.88)], 0.012, 8, 5)
        part.box("chrome", (side * 1.25, 0.84, 2.3), (0.17, 0.06, 0.42), 0.02)
        part.box("lens", (side * 1.25, 0.806, 2.3), (0.145, 0.008, 0.38), 0.004)
        # Exhaust stacks with heat shields.
        part.lathe("chrome", (side * 0.95, -0.92, 1.0), Z, [(0, 0.06), (0.5, 0.06), (0.52, 0.105), (1.5, 0.105), (1.52, 0.065), (2.42, 0.065), (2.52, 0.065), (2.52, 0.058), (2.3, 0.058)], 24, smooth=40)
        for i in range(12):
            part.box("dark", (side * 1.05, -0.92, 1.62 + i * 0.07), (0.012, 0.09, 0.024), 0.003)
        part.rod("iron", (side * 0.95, -0.92, 2.3), (side * 0.9, -0.7, 2.3), 0.02, sides=8)
        # Fuel tank with straps and steps.
        part.lathe("chrome", (side * 0.86, -0.62, 0.74), Y, [(0, 0.24), (0.03, 0.3), (1.37, 0.3), (1.4, 0.24)], 32, smooth=40)
        for y in (-0.35, 0.15, 0.6):
            part.lathe("iron", (side * 0.86, y, 0.74), Y, [(0, 0.306), (0.05, 0.306)], 32)
        for z, x in ((0.55, 1.18), (0.95, 1.12)):
            part.box("steel", (side * x, 0.1, z), (0.16, 0.6, 0.03), 0.006)
        # Lamps in chrome pods, and wing-top markers.
        part.box("chrome", (side * 0.9, 2.86, 1.0), (0.4, 0.08, 0.22), 0.03, segments=3)
        for x in (0.81, 0.99):
            part.box("lens", (side * x, 2.9, 1.0), (0.155, 0.03, 0.15), 0.015)
        part.ball("amber", (side * 0.98, 2.45, 1.31), 0.045)
        part.box("red", (side * 0.55, -3.02, 0.86), (0.2, 0.04, 0.1), 0.01)
        part.box("rubber", (side * 0.95, -3.0, 0.5), (0.58, 0.014, 0.62), 0.004)
        # Quarter guards over the drive wheels.
        arc = [math.radians(a) for a in range(35, 150, 9)]
        for y in drive:
            outline = [(y + 0.6 * math.cos(a), r + 0.6 * math.sin(a)) for a in arc] + [(y + 0.585 * math.cos(a), r + 0.585 * math.sin(a)) for a in reversed(arc)]
            part.side("steel", outline, *sorted((side * 0.68, side * 1.24)), 0)
        tyre(part, (side * 1.0, front, r), side, r, 0.29, 0.29, 34, 4, 0.014)
        dish(part, (side * 1.0, front, r), side, 0.29, 0.29, "chrome", 10, "chrome", 0.1, 8)
        for y in drive:
            for x in (0.8, 1.11):
                tyre(part, (side * x, y, r), side, r, 0.27, 0.29, 34, 4, 0.016)
            dish(part, (side * 1.11, y, r), side, 0.29, 0.27, "chrome", 10, "chrome", 0.42, 8)

    mirrored(flank)
    for y in (front, *drive):
        part.rod("iron", (-1.0, y, r), (1.0, y, r), 0.075, sides=14)
    for y in drive:
        part.ball("iron", (0, y, r), 0.24, 8, 18)
    # Seams: doors, bonnet halves.
    cab.both("dark", [(0.88, 1.95), (0.88, 0.85), (-0.38, 0.85), (-0.38, 1.95)], width=0.012)
    cab.both("second", [(0.95, 1.36), (-0.7, 1.36)], width=0.07, lift=0.0015)
    nose.both("second", [(2.85, 1.36), (1.0, 1.36)], width=0.07, lift=0.0015)
    nose.line("dark", [(0, 2.85, 0), (0, 1.0, 0)], (0, 0, -1), width=0.012)
    for i in range(7):
        nose.both("dark", [(1.2 + i * 0.06, 1.5), (1.2 + i * 0.06, 1.68)], width=0.022, lift=0.001)
    # Grille and bumper.
    part.box("chrome", (0, 2.9, 1.2), (1.1, 0.07, 0.86), 0.05, segments=3)
    part.box("dark", (0, 2.925, 1.2), (0.96, 0.04, 0.72), 0.03)
    for i in range(15):
        part.box("chrome", (-0.42 + i * 0.06, 2.945, 1.2), (0.018, 0.025, 0.7), 0.004)
    part.hull("chrome", [(sx * x, y, z) for sx in (-1, 1) for x, y in ((0.95, 3.02), (1.2, 2.82), (1.2, 2.72), (0.95, 2.86)) for z in (0.36, 0.72)], 0.03)
    for x in (-0.55, 0.55):
        part.box("dark", (x, 3.018, 0.54), (0.24, 0.02, 0.12), 0.01)
        part.box("lens", (x, 3.026, 0.54), (0.2, 0.016, 0.085), 0.01)
    plate(part, 3.028, 0.54, 1)
    # Air lines to the trailer, deck plate, air tanks.
    part.box("steel", (0, -0.95, 1.03), (0.9, 0.5, 0.02), 0.004)
    for x, colour in ((-0.14, "red"), (0.0, "amber"), (0.14, "dark")):
        part.cable(colour, [(x, -0.74, 1.6), (x, -0.95, 1.5), (x * 1.3, -1.12, 1.2), (x, -1.3, 1.05), (x, -1.55, 1.06)], 0.014, 8, 6)
    for y in (0.75, 1.0):
        part.lathe("iron", (-0.35, y, 0.6), X, [(0, 0.07), (0.03, 0.1), (0.67, 0.1), (0.7, 0.07)], 16, smooth=50)
    part.box("iron", (0, 1.9, 0.95), (0.5, 1.6, 0.6), 0.08)
    return part


# name: (builder, wheel radius, tyre width, how far the tyre sits inside the
# wheel mount), the radius as in `vehicle.rs`.
VEHICLES = {
    "hatchback": (hatchback, 0.31, 0.2, 0.01),
    "rally": (rally, 0.32, 0.24, 0.075),
    "truck": (truck, 0.38, 0.28, 0.0),
    "buggy": (lambda: buggy(PALETTE, lacquer, HUB - 0.05), 0.4, 0.3, 0.0),
}


def enemy_paint(document):
    enemy = json.loads(json.dumps(document["materials"][0]))
    enemy["name"] = "enemy"
    enemy["pbrMetallicRoughness"]["baseColorFactor"] = ENEMY_TINT
    document["materials"] = document["materials"][:1] + [enemy]


def main():
    folder, only = arguments(__doc__)
    for name, (build, radius, width, inward) in VEHICLES.items():
        if only is None or name in only:
            reset()
            body, look = build()
            rim = wheel(body.palette, radius, width, inward, look)
            objects = finish_baked([body, rim], folder, 2048, 0.2)
            objects[1].data.transform(Matrix.Scale(1 / radius, 4) @ rim.shift)
            export(ASSETS / "vehicles" / f"{name}.glb", objects, enemy_paint)
    if only is None or "semi-truck" in only:
        reset()
        export(ASSETS / "props" / "semi-truck.glb", finish_baked([semi_truck()], folder, 2048, 0.3))


if __name__ == "__main__":
    main()
