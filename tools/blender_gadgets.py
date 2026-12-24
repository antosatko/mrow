"""Builds assets/utilities/<key>.glb, the utilities on the car, from scratch.

Each file holds one mesh per moving or glowing part in the order
`utilities/model/files.rs` lists them, each in its own frame, which that file
places on the car. Hood gadgets stand on the origin; tail gadgets have the
car's tail face at y = 0 and reach back from it. The float ring, the suction
skirt and the ram plate are sized for the hatchback (`HALF`) and stretched to
other cars. Parts named in `GLOWING` are drawn with the game's glowing
materials.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_gadgets.py -- <texture folder> [key,key,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_baked, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "utilities"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
HALF = (0.85, 1.9)  # half width and half length of the hatchback's body
GLOWING = ("lens", "cells", "lamp", "orb", "lamps")


def painted(tint, **options):
    return Surface("paint", tint, **{"tile": 0.7, "rough": 1.4, "chips": 0.35, "contrast": 0.6, "wear": 0.7, "bare": (0.45, 0.44, 0.42), "grime": 0.7, **options})


PALETTE = {
    "gunmetal": Surface("steel", (0.3, 0.305, 0.315), 0.35, 0.8, 1.35, wear=0.9, bare=(0.68, 0.68, 0.69), grime=0.4),
    "steel": Surface("scratched", (0.66, 0.67, 0.69), 0.3, 1.0, 0.8, wear=0.3, bare=(0.85, 0.85, 0.85), grime=0.5, across=True),
    "scorched": Surface("scratched", (0.42, 0.35, 0.33), 0.2, 0.9, 1.1, grime=1.0, across=True),
    "brass": Surface("scratched", (0.83, 0.64, 0.3), 0.15, 1.0, 0.8, grime=0.6, across=True),
    "copper": Surface("scratched", (0.76, 0.42, 0.25), 0.1, 1.0, 0.9, grime=0.6, across=True),
    "verdigris": painted((0.2, 0.42, 0.35), chips=0.6, wear=0.9, bare=(0.6, 0.34, 0.2), grime=1.0),
    "black": Surface("rubber", (0.09, 0.09, 0.095), 0.15, 0.0, 0.9, wear=0.4, bare=(0.3, 0.3, 0.3), bare_metal=0.0, grime=0.3),
    "dark": Surface("rubber", (0.02, 0.02, 0.02), 0.2, grime=0.0),
    "orange": Surface("leather", (0.82, 0.27, 0.06), 0.35, 0.0, 0.8, contrast=0.5, bump=0.5, grime=0.5),
    "band": Surface("leather", (0.8, 0.79, 0.74), 0.35, 0.0, 0.9, contrast=0.5, bump=0.5, grime=0.7),
    "rope": Surface("canvas", (0.68, 0.62, 0.48), 0.06, bump=1.5),
    "olive": painted((0.33, 0.35, 0.22)),
    "yellow": painted((0.8, 0.57, 0.1)),
    "red": painted((0.58, 0.1, 0.07)),
    "white": painted((0.76, 0.75, 0.71)),
    "blue": painted((0.12, 0.24, 0.36)),
    "slate": painted((0.2, 0.22, 0.25), rough=1.2),
    "china": Surface("leather", (0.88, 0.85, 0.78), 0.8, 0.0, 0.35, contrast=0.2, bump=0.1, grime=0.35),
    "glaze": Surface("leather", (0.62, 0.06, 0.05), 0.8, 0.0, 0.35, contrast=0.2, bump=0.1, grime=0.3),
    "ink": Surface("rubber", (0.03, 0.03, 0.03), 0.3, 0.0, 0.4, bump=0.1, grime=0.0),
    "gold": Surface("scratched", (0.9, 0.66, 0.24), 0.3, 1.0, 0.6, bump=0.5, grime=0.4, across=True),
    "canvas": Surface("canvas", (0.72, 0.2, 0.1), 0.25, 0.0, 1.0, bump=1.2, grime=0.4),
    "canvas-pale": Surface("canvas", (0.78, 0.74, 0.64), 0.25, 0.0, 1.0, bump=1.2, grime=0.4),
}


def parts(*names):
    return [Part(name, PALETTE) for name in names]


def float_ring():
    """A life ring drawn out to the car's outline, with grab lines."""
    (ring,) = parts("ring")
    tube, corner = 0.19, 0.55
    w, l = HALF[0] + 0.2, HALF[1] + 0.2
    path = []
    for cx, cy, start in ((w - corner, l - corner, 0), (-w + corner, l - corner, 1), (-w + corner, -l + corner, 2), (w - corner, -l + corner, 3)):
        for i in range(9):
            a = (start + i / 8) * math.pi / 2
            path.append(Vector((cx + corner * math.cos(a), cy + corner * math.sin(a), 0)))
    # Evenly spaced points round it.
    loop = path + path[:1]
    lengths = [0]
    for a, b in zip(loop, loop[1:]):
        lengths.append(lengths[-1] + (b - a).length)

    def at(share):
        far = (share % 1) * lengths[-1]
        i = max(k for k in range(len(path)) if lengths[k] <= far)
        return loop[i].lerp(loop[i + 1], (far - lengths[i]) / (lengths[i + 1] - lengths[i]))

    def sweep(surface, start, end, radius, steps):
        ring.cable(surface, [at(start + (end - start) * i / steps) for i in range(steps + 1)], radius, 18, 2)

    bands = 8
    for i in range(bands):
        middle = (i + 0.5) / bands
        sweep("orange", middle - 0.5 / bands, middle + 0.5 / bands, tube, 8)
        sweep("band", middle - 0.024, middle + 0.024, tube + 0.007, 3)
        for s in (-1, 1):
            sweep("rope", middle + s * 0.02 - 0.002, middle + s * 0.02 + 0.002, tube + 0.016, 1)
        a, b = middle + 0.024, middle + 1 / bands - 0.024
        line = []
        for k in range(7):
            p = at(a + (b - a) * k / 6)
            ahead = at(a + (b - a) * k / 6 + 0.001) - p
            out = ahead.cross(Vector(Z)).normalized()
            sag = math.sin(math.pi * k / 6)
            line.append(p + out * (tube + 0.012 + 0.015 * sag) + Vector((0, 0, 0.05 - 0.1 * sag)))
        ring.cable("rope", line, 0.012, 6, 3)
    # Its valve.
    p = at(0.25 + 0.03)
    ring.lathe("black", p + Vector((0, 0, tube - 0.01)), Z, [(0, 0.03), (0.02, 0.03), (0.025, 0.018), (0.05, 0.018), (0.05, 0)], 12)
    return [ring]


def suction():
    skirt, duct, fan = parts("skirt", "duct", "fan")
    w, l = HALF[0] * 0.85, HALF[1] * 0.65
    skirt.box("gunmetal", (0, 0, -0.03), (2 * w, 2 * l, 0.05), 0.012)
    for s in (-1, 1):
        skirt.box("black", (s * (w - 0.02), 0, -0.11), (0.035, 2 * l, 0.14), 0.006)
        skirt.box("black", (0, s * (l - 0.02), -0.11), (2 * w, 0.035, 0.14), 0.006)
        skirt.box("yellow", (s * w, 0, -0.03), (0.02, 2 * l - 0.1, 0.03), 0.004)
    r = 0.33
    duct.lathe("slate", (0, 0, -0.07), Z, [(0, r + 0.07), (0.12, r + 0.06), (0.17, r + 0.05), (0.2, r + 0.025), (0.19, r), (0.06, r - 0.01), (0, r - 0.01), (0, r + 0.07)], 40, smooth=50)
    duct.lathe("dark", (0, 0, -0.06), Z, [(0, r + 0.02), (0.03, r + 0.02), (0.03, 0)], 32)
    for radius in (0.09, 0.17, 0.25):
        duct.ring("steel", (0, 0, 0.125), Z, radius, 0.005, 32, 6)
    duct.rods("steel", [((0.04 * math.cos(a), 0.04 * math.sin(a), 0.125), ((r + 0.02) * math.cos(a), (r + 0.02) * math.sin(a), 0.12), 0.005) for a in (math.tau * i / 8 for i in range(8))], 6)
    duct.lathe("yellow", (0, 0, 0.115), Z, [(0, 0.045), (0.015, 0.045), (0.022, 0.03), (0.022, 0)], 20)
    duct.bolts("steel", (0, 0, 0.045), Z, r + 0.066, 10, 0.009)
    duct.cable("black", [(r, -0.1, 0.0), (r + 0.12, -0.2, 0.05), (r + 0.1, -0.42, 0.12)], 0.02, 8, 4)
    fan.lathe("steel", (0, 0, 0), Z, [(0, 0.08), (0.05, 0.075), (0.07, 0.04), (0.075, 0)], 24)
    for i in range(9):
        a = math.tau * i / 9
        out, along = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
        fan.hull("gunmetal", [out * d + along * (t * b) + Vector((0, 0, 0.03 + t * lift + h)) for d, b, lift in ((0.06, 0.035, 0.03), (r - 0.02, 0.075, 0.018)) for t in (-1, 1) for h in (0, 0.006)], 0)
    return [skirt, duct, fan]


def shield():
    """The right side's emitter, on the plane x = 0 of the car's flank."""
    emitter, lens = parts("emitter", "lens")
    emitter.lathe("slate", (-0.05, 0, 0), X, [(0, 0.17), (0.07, 0.17), (0.09, 0.155), (0.1, 0.135), (0.085, 0.11), (0.085, 0)], 32, 0.003, smooth=50)
    emitter.bolts("steel", (0.03, 0, 0), X, 0.153, 8, 0.009)
    for i in range(4):
        a = math.tau * (i + 0.5) / 4
        out = Vector((0, math.cos(a), math.sin(a)))
        emitter.cable("steel", [out * 0.14 + Vector((0.03, 0, 0)), out * 0.13 + Vector((0.09, 0, 0)), out * 0.07 + Vector((0.14, 0, 0))], 0.012, 8, 4)
    emitter.ring("copper", (0.145, 0, 0), X, 0.065, 0.012, 24, 8)
    emitter.box("slate", (-0.01, -0.27, -0.02), (0.08, 0.24, 0.13), 0.012)
    emitter.box("yellow", (0.032, -0.27, 0.01), (0.004, 0.18, 0.025), 0)
    emitter.cable("black", [(0.0, -0.38, 0), (0.02, -0.46, -0.03), (-0.04, -0.52, -0.05)], 0.016, 8, 4)
    lens.ball("dark", (0.045, 0, 0), 0.1, 8, 20)
    return [emitter, lens]


def battery():
    """The right side's pack, against the plane x = 0 of the car's flank."""
    pack, cells = parts("pack", "cells")
    for z in (-0.13, 0.13):
        pack.box("gunmetal", (0.08, 0, z), (0.18, 1.14, 0.03), 0.006)
    for y in (-0.56, -0.19, 0.19, 0.56):
        pack.box("gunmetal", (0.08, y, 0), (0.18, 0.03, 0.26), 0.006)
        pack.bolts("steel", (0.171, y, 0.13), X, 0.0, 1, 0.009)
    pack.box("dark", (0.01, 0, 0), (0.03, 1.1, 0.25), 0)
    for i in range(3):
        y = (i - 1) * 0.375
        for s in (-1, 1):
            pack.lathe("slate", (0.085, y + s * 0.162, 0), (0, -s, 0), [(0, 0.1), (0.05, 0.1), (0.055, 0.085), (0.055, 0)], 24)
        for a in (0.6, 2.5, 4.2, 5.7):
            pack.rods("steel", [((0.085 + 0.094 * math.cos(a), y - 0.12, 0.094 * math.sin(a)), (0.085 + 0.094 * math.cos(a), y + 0.12, 0.094 * math.sin(a)), 0.006)], 6)
        cells.lathe("dark", (0.085, y - 0.11, 0), Y, [(0, 0.075), (0.22, 0.075)], 20)
    pack.cable("copper", [(0.14, -0.5, 0.14), (0.14, -0.4, 0.19), (0.14, 0, 0.17), (0.14, 0.4, 0.19), (0.14, 0.5, 0.14)], 0.011, 8, 5)
    pack.cable("red", [(0.09, -0.45, 0.14), (0.09, -0.3, 0.2), (0.09, 0.05, 0.18), (0.09, 0.35, 0.2), (0.09, 0.45, 0.14)], 0.011, 8, 5)
    pack.box("yellow", (0.172, 0.37, -0.13), (0.004, 0.2, 0.02), 0)
    return [pack, cells]


def gyro():
    stand, gimbal = parts("stand", "gimbal")
    stand.lathe("slate", (0, 0, -0.06), Z, [(0, 0.2), (0.08, 0.19), (0.1, 0.15), (0.12, 0.06), (0.13, 0.05)], 32, 0.004)
    stand.bolts("steel", (0, 0, 0.02), Z, 0.172, 8, 0.009)
    # The gimbal turns about a point 0.36 up.
    for s in (-1, 1):
        stand.cable("gunmetal", [(0, 0, 0.05), (s * 0.18, 0, 0.09), (s * 0.31, 0, 0.21), (s * 0.335, 0, 0.36)], 0.022, 10, 5)
    stand.ring("steel", (0, 0, 0.36), Y, 0.31, 0.016, 48, 10)
    turn = Matrix.Rotation(0.5, 3, "Y")
    axis = turn @ Vector(Z)
    gimbal.ring("brass", (0, 0, 0), Y, 0.265, 0.014, 40, 10)
    gimbal.ring("brass", (0, 0, 0), turn @ Vector(X), 0.225, 0.013, 40, 10)
    gimbal.lathe("steel", -axis * 0.03, axis, [(0, 0.16), (0, 0.19), (0.06, 0.19), (0.06, 0.16), (0.045, 0.155), (0.045, 0.05), (0.09, 0.035), (0.09, 0)], 40, 0.003)
    gimbal.lathe("steel", axis * 0.03, -axis, [(0, 0.16), (0.045, 0.155), (0.045, 0.05), (0.09, 0.035), (0.09, 0)], 40)
    gimbal.rod("brass", -axis * 0.225, axis * 0.225, 0.012)
    gimbal.rods("steel", [((0, 0, s * 0.255), (0, 0, s * 0.31), 0.014) for s in (-1, 1)], 10)
    return [stand, gimbal]


def point_defense():
    base, head, lamp = parts("base", "head", "lamp")
    base.lathe("slate", (0, 0, -0.06), Z, [(0, 0.2), (0.09, 0.19), (0.11, 0.15), (0.16, 0.14), (0.16, 0)], 32, 0.004)
    base.bolts("steel", (0, 0, 0.03), Z, 0.172, 8, 0.009)
    # The head turns on a point 0.1 up.
    head.lathe("gunmetal", (0, 0, 0), Z, [(0, 0.13), (0.03, 0.13), (0.03, 0)], 28)
    for s in (-1, 1):
        head.side("white", [(-0.13, 0.03), (0.1, 0.03), (0.13, 0.12), (0.08, 0.22), (-0.09, 0.22), (-0.14, 0.12)], s * 0.12, s * 0.155, 0.006)
    head.rod("gunmetal", (-0.12, 0, 0.13), (0.12, 0, 0.13), 0.045)
    head.box("gunmetal", (0, -0.03, 0.13), (0.16, 0.2, 0.12), 0.012)
    head.lathe("olive", (0, -0.12, 0.04), (0, -0.2, -0.1), [(-0.06, 0.07), (0.05, 0.075), (0.07, 0.06), (0.07, 0)], 20)
    for i in range(6):
        a = math.tau * i / 6
        dx, dz = 0.026 * math.cos(a), 0.13 + 0.026 * math.sin(a)
        head.tube("gunmetal", (dx, 0.05, dz), (dx, 0.42, dz), 0.0105, 0.007, 8)
    for y in (0.16, 0.38):
        head.lathe("steel", (0, y, 0.13), Y, [(0, 0.044), (0.018, 0.044)], 20, 0.002)
    # The radar's dome.
    head.lathe("white", (0, -0.01, 0.2), Z, [(0, 0.095), (0.12, 0.095), (0.16, 0.082), (0.19, 0.055), (0.205, 0)], 28, smooth=70)
    head.ring("gunmetal", (0, -0.01, 0.215), Z, 0.096, 0.008, 28, 6)
    head.lathe("dark", (0.0, 0.082, 0.28), Y, [(0, 0.035), (0.018, 0.033), (0.018, 0)], 16)
    lamp.lathe("dark", (0, 0, 0), Z, [(0, 0.028), (0.03, 0.028), (0.045, 0.016), (0.05, 0)], 14)
    return [base, head, lamp]


def springs():
    """The right side's shock, centred on the wheel mount's height."""
    (spring,) = parts("spring")
    turns, steps, r, tall = 5, 14, 0.09, 0.4
    spring.cable("yellow", [(r * math.cos(math.tau * i / steps), r * math.sin(math.tau * i / steps), -tall / 2 + tall * i / (turns * steps)) for i in range(turns * steps + 1)], 0.014, 8, 1)
    spring.rod("steel", (0, 0, -0.25), (0, 0, 0.22), 0.02)
    spring.rod("gunmetal", (0, 0, -0.26), (0, 0, 0.02), 0.045)
    for z in (-0.225, 0.2):
        spring.lathe("gunmetal", (0, 0, z), Z, [(0, 0.115), (0.02, 0.115), (0.025, 0.06), (0.025, 0)], 28, 0.002)
    for z in (-0.28, 0.26):
        spring.lathe("steel", (-0.03, 0, z), X, [(0, 0.035), (0.06, 0.035)], 16, 0.003)
        spring.box("gunmetal", (-0.07, 0, z), (0.12, 0.1, 0.05), 0.006)
    return [spring]


def ram_plate():
    """A plough on the plane y = 0 of the nose, its tip pointing ahead."""
    (plate,) = parts("plate")
    w = HALF[0] + 0.08
    # Rows up the blade: height, and how far ahead of the wing's root it is.
    rows = [(-0.36, 0.13), (-0.26, 0.06), (-0.1, 0.0), (0.06, 0.02), (0.18, 0.08)]
    for s in (-1, 1):
        for (z0, f0), (z1, f1) in zip(rows, rows[1:]):
            points = []
            for z, f in ((z0, f0), (z1, f1)):
                for thick in (0, -0.035):
                    points += [(0, 0.46 + f + thick, z), (s * w, 0.1 + f * 0.7 + thick, z)]
            plate.hull("gunmetal", points, 0.004)
        root, tip = Vector((s * w, 0.21, -0.36)), Vector((0, 0.6, -0.36))
        along = (tip - root).normalized()
        out = Vector((0, 1, 0)) - along * along.y
        plate.beams("steel", [(root, tip, 0.05, 0.05, (out.x, out.y, 0.4))])
        for i in range(5):
            at = root.lerp(tip, 0.12 + i * 0.19)
            plate.lathe("steel", at + Vector((0, -0.055, 0.1)), out, [(0, 0.017), (0.02, 0.015), (0.025, 0)], 8)
        # Hazard stripes along the top.
        for i in range(6):
            t, u = i / 6 + 0.01, i / 6 + 0.075
            a, b = Vector((s * w, 0.158, 0.17)), Vector((0, 0.518, 0.17))
            p, q = a.lerp(b, t), a.lerp(b, u)
            plate.hull("yellow", [v + Vector((0, d, h)) + (b - a) * lean for v in (p, q) for d, h, lean in ((0.0, 0, 0.04), (0.012, 0, 0.04), (-0.04, -0.09, 0), (-0.026, -0.09, 0))], 0)
        plate.beams("gunmetal", [((s * 0.45, -0.1, z), (s * 0.45, 0.32, z + 0.02), 0.07, 0.07) for z in (-0.22, 0.02)])
        plate.beams("gunmetal", [((s * 0.45, -0.02, -0.2), (s * 0.45, 0.3, 0.02), 0.05, 0.05)])
        plate.box("slate", (s * 0.45, -0.02, -0.1), (0.16, 0.05, 0.36), 0.01)
    plate.beams("steel", [((0, 0.615, -0.36), (0, 0.555, 0.2), 0.09, 0.05, Y)])
    return [plate]


def pulse():
    coil, orb = parts("coil", "orb")
    coil.lathe("slate", (0, 0, -0.06), Z, [(0, 0.15), (0.09, 0.145), (0.11, 0.12), (0.11, 0)], 28, 0.004)
    coil.bolts("steel", (0, 0, 0.03), Z, 0.131, 6, 0.008)
    coil.lathe("black", (0, 0, 0.03), Z, [(0, 0.055), (0.3, 0.045), (0.3, 0)], 20)
    for i in range(12):
        coil.ring("copper", (0, 0, 0.065 + i * 0.019), Z, 0.064 - i * 0.0008, 0.0095, 24, 8)
    for i in range(3):
        coil.lathe("china", (0, 0, 0.295 + i * 0.022), Z, [(0, 0.04), (0.006, 0.07), (0.014, 0.066), (0.02, 0.04)], 24, smooth=60)
    for i in range(3):
        a = math.tau * i / 3
        out = Vector((math.cos(a), math.sin(a), 0))
        coil.cable("steel", [out * 0.13 + Vector((0, 0, 0.04)), out * 0.155 + Vector((0, 0, 0.2)), out * 0.15 + Vector((0, 0, 0.36)), out * 0.115 + Vector((0, 0, 0.47))], 0.011, 8, 4)
    coil.lathe("steel", (0, 0, 0.355), Z, [(0, 0.05), (0.02, 0.055), (0.025, 0)], 20)
    orb.ball("dark", (0, 0, 0.46), 0.09, 10, 22)
    return [coil, orb]


def lucky_cat():
    """Faces the driver, waving with its left paw; the paw hangs from its
    shoulder at the origin."""
    cat, paw = parts("cat", "paw")
    # Modelled facing -Y.
    cat.lathe("glaze", (0, 0.02, -0.06), Z, [(0, 0.25), (0.07, 0.25), (0.09, 0.225), (0.09, 0)], 36, 0.006)
    cat.ring("gold", (0, 0.02, 0.012), Z, 0.247, 0.008, 40, 6)
    cat.lathe("china", (0, 0.02, 0.02), Z, [(0, 0.17), (0.05, 0.2), (0.14, 0.2), (0.25, 0.165), (0.33, 0.125), (0.38, 0.1), (0.38, 0)], 32, smooth=80)
    head = 0.53
    cat.lathe("china", (0, 0, head - 0.15), Z, [(0, 0), (0.015, 0.07), (0.06, 0.145), (0.13, 0.178), (0.19, 0.17), (0.25, 0.125), (0.285, 0.06), (0.295, 0)], 32, smooth=80)
    cat.ring("glaze", (0, 0.0, 0.4), Z, 0.12, 0.022, 32, 8)
    cat.ball("gold", (0, -0.14, 0.375), 0.038, 8, 14)
    cat.rods("ink", [((-0.022, -0.172, 0.365), (0.022, -0.172, 0.365), 0.004)], 6)
    for s in (-1, 1):
        cat.hull("china", [(s * 0.045, 0.0, head + 0.11), (s * 0.155, 0.0, head + 0.065), (s * 0.1, 0.05, head + 0.09), (s * 0.095, -0.045, head + 0.09), (s * 0.135, 0.0, head + 0.215)], 0.012)
        cat.hull("glaze", [(s * 0.07, -0.028, head + 0.115), (s * 0.135, -0.022, head + 0.09), (s * 0.128, -0.012, head + 0.185), (s * 0.1, -0.052, head + 0.1)], 0.004)
        # Happy closed eyes, whiskers, feet.
        cat.cable("ink", [(s * 0.035, -0.17, head + 0.02), (s * 0.06, -0.166, head + 0.042), (s * 0.088, -0.153, head + 0.02)], 0.0065, 6, 5)
        for i in range(3):
            cat.rods("ink", [((s * 0.09, -0.152, head - 0.035 + i * 0.013), (s * 0.18, -0.13, head - 0.055 + i * 0.03), 0.0025)], 5)
        cat.ball("glaze", (s * 0.105, -0.142, head - 0.02), 0.016, 5, 10)
        cat.ball("china", (s * 0.11, -0.16, 0.06), 0.062, 7, 14, 0.75)
        cat.rods("ink", [((s * 0.11 + t * 0.02, -0.219, 0.045), (s * 0.11 + t * 0.02, -0.21, 0.08), 0.003) for t in (-1, 1)], 5)
        cat.cable("ink", [(0, -0.178, head - 0.03), (s * 0.018, -0.176, head - 0.045), (s * 0.038, -0.171, head - 0.032)], 0.0045, 6, 4)
    cat.ball("glaze", (0, -0.177, head - 0.012), 0.013, 5, 10)
    # The gold coin, held by its right paw.
    cat.lathe("gold", (0.03, -0.2, 0.2), (0, -1, 0), [(0, 0.1), (0.02, 0.1), (0.022, 0.085), (0.016, 0.08), (0.016, 0)], 32, 0.002)
    cat.lathe("gold", (0.03, -0.2, 0.2), Z, [(-0.045, 0.028), (0.045, 0.028)], 4)
    cat.cable("china", [(-0.13, -0.08, 0.31), (-0.15, -0.16, 0.25), (-0.08, -0.215, 0.22), (-0.045, -0.225, 0.215)], 0.042, 12, 5)
    cat.ball("china", (-0.05, -0.222, 0.215), 0.05, 7, 14)
    cat.cable("china", [(0, 0.19, 0.08), (0.12, 0.25, 0.1), (0.17, 0.2, 0.2), (0.13, 0.18, 0.27)], 0.03, 10, 5)
    paw.lathe("china", (0, 0, -0.03), Z, [(0, 0), (0.01, 0.035), (0.04, 0.052), (0.2, 0.046), (0.24, 0.05)], 20, smooth=80)
    paw.ring("glaze", (0, 0, 0.205), Z, 0.046, 0.009, 20, 6)
    paw.ball("china", (0, 0, 0.27), 0.062, 9, 18)
    paw.ball("glaze", (0, -0.05, 0.262), 0.02, 5, 10)
    for t in (-1, 0, 1):
        paw.ball("glaze", (t * 0.026, -0.048, 0.297 - abs(t) * 0.007), 0.0105, 5, 8)
    return [cat, paw]


def transmitter():
    """A field radio pieced together from three masts: a case with dials and
    a handset, a whip antenna on springs, and a lamp that is lit while a call
    can be made. It faces the driver."""
    case, lamp = parts("case", "lamp")
    case.box("black", (0, 0, 0.0), (0.44, 0.3, 0.1), 0.012)
    case.box("olive", (0, 0, 0.17), (0.4, 0.24, 0.26), 0.014)
    # Modelled facing -Y: the panel, its dials and grille.
    case.box("slate", (0, -0.122, 0.17), (0.35, 0.012, 0.21), 0.004)
    for x, z, r in ((-0.11, 0.225, 0.034), (-0.03, 0.225, 0.022), (-0.03, 0.17, 0.022)):
        case.lathe("black", (x, -0.126, z), (0, -1, 0), [(0, r), (0.018, r * 0.9), (0.022, 0)], 20, 0.001)
        case.rods("white", [((x, -0.149, z), (x + r * 0.5, -0.149, z + r * 0.6), 0.0025)], 5)
    case.lathe("china", (0.095, -0.126, 0.2), (0, -1, 0), [(0, 0.05), (0.006, 0.05), (0.006, 0)], 28)
    case.ring("steel", (0.095, -0.131, 0.2), (0, -1, 0), 0.052, 0.006, 28, 6)
    case.rods("ink", [((0.095, -0.135, 0.18), (0.118, -0.135, 0.232), 0.0025)], 5)
    for i in range(5):
        case.box("dark", (-0.1, -0.13, 0.095 + i * 0.016), (0.11, 0.006, 0.006), 0.001)
    # Pieces of other colours: it was three things once.
    case.box("red", (0.212, 0.02, 0.17), (0.03, 0.16, 0.17), 0.006)
    case.bolts("steel", (0.228, 0.02, 0.17), X, 0.06, 4, 0.007)
    case.box("yellow", (-0.05, 0.03, 0.312), (0.2, 0.13, 0.035), 0.006)
    # Straps, and the handset on its curled lead.
    for x in (-0.15, 0.15):
        case.box("rope", (x, 0, 0.172), (0.026, 0.252, 0.268), 0.004)
    case.cable("black", [(-0.235, -0.1, 0.26), (-0.25, 0, 0.275), (-0.235, 0.1, 0.26)], 0.02, 10, 6)
    for y in (-0.1, 0.1):
        case.ball("black", (-0.235, y, 0.25), 0.034, 7, 14)
    case.cable("ink", [(-0.235, -0.1, 0.23), (-0.26, -0.13, 0.12), (-0.2, -0.17, 0.08), (-0.14, -0.125, 0.08)], 0.007, 6, 6)
    # The whip antenna, and a dipole of tubes off the mast.
    case.lathe("gunmetal", (0.13, 0.05, 0.29), Z, [(0, 0.035), (0.03, 0.03), (0.04, 0.014), (0.05, 0)], 20)
    for i in range(7):
        case.ring("steel", (0.13, 0.05, 0.335 + i * 0.011), Z, 0.017, 0.005, 16, 6)
    case.cable("gunmetal", [(0.13, 0.05, 0.4), (0.13, 0.06, 0.72), (0.13, 0.09, 1.02), (0.13, 0.14, 1.3)], 0.006, 8, 8)
    case.ball("steel", (0.13, 0.14, 1.3), 0.013, 6, 10)
    case.rod("steel", (-0.05, 0.05, 0.32), (-0.05, 0.05, 0.6), 0.009)
    for z, half in ((0.5, 0.15), (0.55, 0.12), (0.6, 0.09)):
        case.rod("copper", (-0.05 - half, 0.05, z), (-0.05 + half, 0.05, z), 0.006)
    lamp.lathe("dark", (0.03, -0.03, 0.33), Z, [(0, 0.026), (0.022, 0.026), (0.036, 0.016), (0.042, 0)], 16)
    return [case, lamp]


def drowned_lamp():
    """The signal lamp of the river monitor that found home: a drum on a fork,
    green with the sea, slats before the glass. It looks ahead."""
    case, lens = parts("case", "lens")
    ahead = (0, 1, 0)
    case.lathe("gunmetal", (0, 0, 0), Z, [(0, 0.15), (0.03, 0.15), (0.045, 0.06), (0.08, 0.05), (0.08, 0)], 28, 0.003)
    for s in (-1, 1):
        case.box("brass", (s * 0.215, 0, 0.2), (0.022, 0.05, 0.28), 0.005)
        case.lathe("verdigris", (s * 0.19, 0, 0.29), (s, 0, 0), [(0, 0.03), (0.05, 0.03), (0.055, 0)], 16, 0.002)
    case.box("brass", (0, 0, 0.075), (0.45, 0.05, 0.022), 0.005)
    case.lathe("verdigris", (0, -0.17, 0.29), ahead, [(0, 0), (0.0, 0.09), (0.05, 0.16), (0.1, 0.175), (0.3, 0.175), (0.3, 0.155), (0.24, 0.15)], 36, 0.003)
    for y in (-0.06, 0.12):
        case.ring("brass", (0, y, 0.29), ahead, 0.176, 0.009, 36, 6)
    for i in range(5):
        z = -0.1 + i * 0.05
        case.box("gunmetal", (0, 0.118, 0.29 + z), (2 * math.sqrt(0.15 ** 2 - z * z), 0.03, 0.006), 0.001, (0.5, 0, 0))
    case.lathe("verdigris", (0, -0.03, 0.46), Z, [(0, 0.05), (0.05, 0.045), (0.055, 0.065), (0.075, 0.05), (0.08, 0)], 18, 0.002)
    case.cable("rope", [(-0.2, -0.05, 0.32), (-0.24, -0.12, 0.16), (-0.15, -0.17, 0.03), (0.02, -0.15, 0.015)], 0.012, 8, 6)
    lens.lathe("china", (0, 0.05, 0.29), ahead, [(0, 0.15), (0.02, 0.14), (0.045, 0.09), (0.052, 0)], 32, smooth=80)
    return case, lens


def repair_kit():
    """An engineer's chest on the tail with a folded arm, a gas bottle and a
    lamp that burns while it works."""
    chest, lamp = parts("chest", "lamp")
    chest.box("gunmetal", (0, -0.03, 0.08), (0.7, 0.06, 0.3), 0.01)
    chest.bolts("steel", (0, -0.06, 0.08), (0, -1, 0), 0.14, 4, 0.012, 0.78)
    chest.box("olive", (0.04, -0.2, 0.08), (0.52, 0.28, 0.28), 0.018)
    for z in (0.02, 0.12):
        chest.box("slate", (0.04, -0.343, z), (0.47, 0.012, 0.08), 0.004)
        chest.box("steel", (0.04, -0.356, z), (0.14, 0.016, 0.018), 0.004)
    # Bands as on the wagon it comes from.
    for k in range(5):
        chest.box("yellow", (-0.16 + 0.1 * k, -0.343, 0.196), (0.055, 0.01, 0.035), 0.002, (0, 0.5, 0))
    chest.lathe("blue", (-0.31, -0.17, -0.08), Z, [(0, 0.04), (0.01, 0.062), (0.3, 0.062), (0.36, 0.025), (0.4, 0.022), (0.4, 0.035), (0.43, 0.035), (0.43, 0)], 18)
    chest.ring("steel", (-0.31, -0.17, 0.12), Z, 0.064, 0.007, 20, 6)
    chest.cable("red", [(-0.31, -0.17, 0.34), (-0.24, -0.2, 0.42), (-0.12, -0.2, 0.34), (0.0, -0.2, 0.28)], 0.012, 8, 6)
    # The arm: two links and a torch.
    chest.lathe("gunmetal", (0.2, -0.2, 0.22), Z, [(0, 0.07), (0.04, 0.065), (0.05, 0.04), (0.08, 0.035), (0.08, 0)], 20)
    elbow, wrist = (0.24, -0.24, 0.62), (-0.05, -0.24, 0.52)
    chest.rods("yellow", [((0.2, -0.2, 0.3), elbow, 0.026), (elbow, wrist, 0.022)], 10)
    chest.rod("steel", (0.24, -0.215, 0.34), (0.255, -0.24, 0.52), 0.012)
    for at, r in (((0.2, -0.2, 0.31), 0.042), (elbow, 0.04), (wrist, 0.034)):
        chest.ball("gunmetal", at, r, 8, 14)
    chest.rod("brass", wrist, (-0.13, -0.24, 0.42), 0.014)
    lamp.ball("dark", (-0.142, -0.24, 0.405), 0.022, 6, 10)
    return [chest, lamp]


def propeller():
    """An outboard drive; the blades turn 0.36 behind the tail face."""
    drive, blades = parts("drive", "blades")
    drive.box("gunmetal", (0, -0.03, 0.05), (0.34, 0.07, 0.36), 0.012)
    drive.bolts("steel", (0, -0.065, 0.05), (0, -1, 0), 0.15, 6, 0.012, 0.52)
    drive.hull("blue", [(s * x, -y, z) for s in (-1, 1) for x, y, z in ((0.1, 0.05, 0.2), (0.1, 0.05, -0.02), (0.075, 0.24, 0.17), (0.07, 0.24, 0.0), (0.05, 0.2, 0.23))], 0.025)
    drive.hull("blue", [(s * x, -y, z) for s in (-1, 1) for x, y, z in ((0.03, 0.09, 0.02), (0.03, 0.25, 0.02), (0.022, 0.1, -0.34), (0.022, 0.2, -0.34), (0.01, 0.08, -0.18), (0.006, 0.27, -0.12))], 0.008)
    drive.lathe("blue", (0, -0.02, 0), (0, -1, 0), [(0, 0.03), (0.03, 0.06), (0.1, 0.075), (0.28, 0.07), (0.3, 0.055), (0.3, 0)], 24, smooth=60)
    drive.box("white", (0, -0.15, 0.115), (0.205, 0.12, 0.022), 0.004, turn=(0, 0, 0))
    for s in (-1, 1):
        drive.cable("black", [(s * 0.06, -0.16, 0.2), (s * 0.1, -0.12, 0.27), (s * 0.13, 0.03, 0.24)], 0.014, 8, 4)
    # A guard round the blades.
    drive.ring("steel", (0, -0.36, 0), Y, 0.46, 0.014, 48, 8)
    drive.ring("steel", (0, -0.27, 0), Y, 0.46, 0.01, 48, 8)
    for i in range(4):
        a = math.tau * (i + 0.5) / 4
        out = Vector((math.cos(a), 0, math.sin(a)))
        drive.rods("steel", [(out * 0.06 + Vector((0, -0.22, 0)), out * 0.46 + Vector((0, -0.27, 0)), 0.01), (out * 0.46 + Vector((0, -0.27, 0)), out * 0.46 + Vector((0, -0.36, 0)), 0.01)], 8)
    blades.lathe("brass", (0, 0.05, 0), (0, -1, 0), [(0, 0.062), (0.1, 0.058), (0.15, 0.035), (0.165, 0)], 24, smooth=60)
    for i in range(3):
        turn = Matrix.Rotation(math.tau * i / 3, 3, "Y")
        # Sections from root to tip: distance, half width, sweep, twist.
        shape = [(0.04, 0.045, 0.0, 1.0), (0.14, 0.1, 0.01, 0.8), (0.25, 0.125, 0.03, 0.6), (0.34, 0.1, 0.055, 0.48), (0.405, 0.035, 0.075, 0.42)]
        for one, two in zip(shape, shape[1:]):
            points = []
            for far, half, sweep, twist in (one, two):
                across = Vector((math.cos(twist), math.sin(twist), 0))
                normal = Vector((-math.sin(twist), math.cos(twist), 0))
                points += [turn @ (Vector((0, 0, far)) + across * (sweep + t * half) + normal * h) for t, h in ((-1, 0), (-0.3, 0.007), (0.4, 0.007), (1, 0), (0.4, -0.004), (-0.3, -0.004))]
            blades.hull("brass", points, 0)
    return [drive, blades]


def rocket(length, radius, tint):
    """A motor lying along Y, its middle at the origin, firing towards -Y."""
    (body,) = parts("rocket")
    r, h = radius, length / 2
    body.lathe(tint, (0, -h, 0), Y, [(0, r * 0.94), (0.02, r), (length * 0.82, r), (length * 0.93, r * 0.8), (length * 0.99, r * 0.4), (length, 0)], 32, smooth=50)
    for share in (0.04, 0.3, 0.62):
        body.lathe("gunmetal", (0, -h + length * share, 0), Y, [(0, r * 1.0), (0.004, r * 1.05), (0.04, r * 1.05), (0.044, r * 1.0)], 32)
    body.lathe("yellow", (0, -h + length * 0.45, 0), Y, [(0, r * 1.004), (0.035, r * 1.004)], 32)
    # The bell, open at its end.
    body.lathe("scorched", (0, -h + 0.03, 0), (0, -1, 0), [(0, r * 0.55), (0.04, r * 0.55), (0.09, r * 0.85), (0.2, r * 1.12), (0.2, r * 1.05), (0.09, r * 0.75), (0.05, r * 0.4), (0.05, 0)], 32, smooth=60)
    for i in range(2):
        body.ring("steel", (0, -h - 0.05 - i * 0.045, 0), Y, r * (0.86 + i * 0.13), 0.007, 32, 6)
    for s in (-1, 1):
        body.cable("copper", [(s * r * 0.7, -h + length * 0.55, r * 0.78), (s * r * 0.75, -h + length * 0.3, r * 0.8), (s * r * 0.72, -h + 0.06, r * 0.8), (s * r * 0.5, -h - 0.03, r * 0.5)], 0.011, 8, 4)
    body.box("slate", (0, -h + length * 0.45, r * 1.02), (r * 0.6, length * 0.16, r * 0.22), 0.006)
    # Saddles it is strapped down by.
    for share in (0.16, 0.5):
        body.box("gunmetal", (0, -h + length * share, -r * 0.95), (r * 1.7, 0.05, r * 0.45), 0.006)
    return [body]


def mines():
    rack, lamps = parts("rack", "lamps")
    rack.side("olive", [(0.2, 0.0), (-0.3, 0.0), (-0.32, 0.03), (-0.26, 0.29), (-0.2, 0.32), (0.2, 0.32)], -0.52, 0.52, 0.012)
    tilt = Vector((0, -0.975, 0.22)).normalized()
    for i in range(3):
        at = Vector(((i - 1) * 0.33, -0.27, 0.155))
        rack.lathe("gunmetal", at, tilt, [(0, 0.15), (0.05, 0.15), (0.06, 0.14), (0.06, 0.125), (0.03, 0.12), (0.03, 0)], 28, 0.002)
        # The mine waiting in its tube.
        rack.lathe("slate", at + tilt * 0.028, tilt, [(0, 0.115), (0.03, 0.112), (0.05, 0.08), (0.052, 0)], 28)
        rack.bolts("steel", at + tilt * 0.055, tilt, 0.09, 6, 0.012)
        lamps.lathe("dark", at + tilt * 0.075, tilt, [(0, 0.045), (0.015, 0.042), (0.025, 0.025), (0.028, 0)], 18)
    for x in (-0.44, 0.44):
        rack.box("yellow", (x, -0.02, 0.322), (0.1, 0.36, 0.006), 0)
    for x in (-0.165, 0.165):
        rack.box("gunmetal", (x, -0.05, 0.325), (0.04, 0.4, 0.02), 0.004)
    rack.cable("steel", [(-0.12, -0.05, 0.325), (-0.1, -0.05, 0.38), (0.1, -0.05, 0.38), (0.12, -0.05, 0.325)], 0.011, 8, 4)
    rack.cable("black", [(0.52, 0.05, 0.12), (0.58, 0.08, 0.1), (0.56, 0.2, 0.05)], 0.016, 8, 4)
    return [rack, lamps]


def glider():
    """The folded case on the tail, and each wing with its root at the
    origin."""
    case, left, right = parts("case", "left", "right")
    case.box("slate", (0, -0.1, 0.13), (0.56, 0.42, 0.24), 0.03, taper=0.92)
    case.lathe("canvas", (-0.36, -0.12, 0.31), X, [(0, 0), (0.005, 0.055), (0.03, 0.075), (0.69, 0.075), (0.715, 0.055), (0.72, 0)], 20, smooth=60)
    for x in (-0.2, 0.2):
        case.ring("black", (x, -0.12, 0.31), X, 0.077, 0.009, 24, 6)
        case.box("gunmetal", (x, -0.12, 0.25), (0.06, 0.2, 0.05), 0.006)
    case.box("yellow", (0, -0.312, 0.13), (0.3, 0.005, 0.03), 0)
    case.bolts("steel", (0, -0.31, 0.13), (0, -1, 0), 0.22, 4, 0.012, 0.35)
    for part, s in ((left, -1), (right, 1)):
        span = 2.7
        root, tip = (0.6, -0.55), (0.3, -0.35)  # leading and trailing edge
        ribs = 7

        def at(t, chord, lift=0.0):
            front = root[0] + (tip[0] - root[0]) * t
            back = root[1] + (tip[1] - root[1]) * t
            camber = 0.1 * math.sin(math.pi * min(chord * 1.15, 1)) * (1 - 0.4 * t)
            return Vector((s * span * t, front + (back - front) * chord, camber + lift))

        for i in range(ribs):
            t, u = i / ribs, (i + 1) / ribs
            sag = 0.012
            for k in range(6):
                c, e = k / 6, (k + 1) / 6
                skin = "canvas-pale" if i in (2, 5) else "canvas"
                for a, b in ((t, (t + u) / 2), ((t + u) / 2, u)):
                    drop = lambda v: -sag if abs(v - (t + u) / 2) < 1e-6 else 0
                    part.hull(skin, [at(v, d, drop(v) + h) for v in (a, b) for d in (c, e) for h in (0, 0.006)], 0)
        for i in range(ribs + 1):
            part.cable("steel", [at(i / ribs, k / 6, -0.008) for k in range(7)], 0.011, 6, 2)
        part.rods("steel", [(at(0, 0), at(1, 0), 0.024, 0.018), (at(0, 0.55, -0.03), at(1, 0.55, -0.03), 0.02, 0.014)], 10)
        part.cable("rope", [at(k / 7, 1) for k in range(8)], 0.006, 5, 2)
        part.rods("gunmetal", [(at(0.45, 0, 0), Vector((0, 0.25, -0.62)), 0.013), (at(0.45, 0.55, -0.03), Vector((0, -0.05, -0.62)), 0.013), (Vector((0, 0.3, 0.0)), Vector((0, 0.25, -0.62)), 0.018), (Vector((0, 0.0, 0.0)), Vector((0, -0.05, -0.62)), 0.018)], 8)
    return [case, left, right]


GADGETS = {
    "float-ring": float_ring,
    "suction": suction,
    "shield": shield,
    "battery": battery,
    "gyro": gyro,
    "point-defense": point_defense,
    "springs": springs,
    "ram-plate": ram_plate,
    "pulse": pulse,
    "lucky-cat": lucky_cat,
    "transmitter": transmitter,
    "drowned-lamp": drowned_lamp,


    "repair-kit": repair_kit,
    "propeller": propeller,
    "rocket-boost": lambda: rocket(1.1, 0.19, "white"),
    "rocket-burst": lambda: rocket(0.6, 0.105, "red"),
    "mines": mines,
    "glider": glider,
}


def main():
    folder, only = arguments(__doc__)
    for key, build in GADGETS.items():
        if only is None or key in only:
            reset()
            built = build()
            finish_baked([p for p in built if p.name not in GLOWING], folder, 1024 if key in ("float-ring", "glider") else 512, 0.08)
            # The game paints the glowing parts.
            for part in built:
                if part.name in GLOWING:
                    part.join().data.materials.clear()
            export(OUT / f"{key}.glb", [part.pieces[0] for part in built])


main()
