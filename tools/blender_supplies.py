"""Builds the upgrade crates (assets/props/) and what the car drops and lobs
(assets/weapons/) from scratch.

Mesh 0 of each file has the baked looks; mesh 1, where there is one, is drawn
with the game's own glowing material. The crates only differ in looks. They and
the mine have their middle at the origin, a crate reaching 0.45 m and the mine 0.1 m below it. The
shells fly towards +Y, which is the game's -Z, at the size `streak` in
`weapons/projectile.rs` gives.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_supplies.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_baked, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

ASSETS = Path(__file__).resolve().parent.parent / "assets"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def painted(tint, **options):
    return Surface("paint", tint, **{"tile": 0.7, "rough": 1.3, "chips": 0.35, "contrast": 0.6, "wear": 0.8, "bare": (0.5, 0.49, 0.47), "grime": 0.6, **options})


PALETTE = {
    "gunmetal": Surface("steel", (0.3, 0.305, 0.315), 0.35, 0.8, 1.35, wear=0.9, bare=(0.68, 0.68, 0.69), grime=0.4),
    "steel": Surface("scratched", (0.62, 0.63, 0.65), 0.3, 1.0, 0.9, wear=0.3, bare=(0.85, 0.85, 0.85), grime=0.5, across=True),
    "brass": Surface("scratched", (0.83, 0.64, 0.3), 0.15, 1.0, 0.8, grime=0.6, across=True),
    "slate": painted((0.2, 0.22, 0.25)),
    "olive": painted((0.3, 0.33, 0.2)),
    "yellow": painted((0.8, 0.57, 0.1)),
    "red": painted((0.58, 0.1, 0.07)),
    "black": Surface("rubber", (0.09, 0.09, 0.095), 0.15, 0.0, 0.9, wear=0.4, bare=(0.3, 0.3, 0.3), bare_metal=0.0, grime=0.3),
    "wood": Surface("timber", (0.62, 0.47, 0.3), 0.3, 0.0, 1.0, grime=0.7),
    "board": Surface("timber", (0.5, 0.37, 0.24), 0.3, 0.0, 1.0, grime=0.8),
    "alloy": Surface("scratched", (0.74, 0.75, 0.77), 0.2, 1.0, 1.1, grime=0.5),
    "blue": painted((0.12, 0.26, 0.38)),
    "white": painted((0.8, 0.79, 0.75)),
    "dark": Surface("rubber", (0.02, 0.02, 0.02), 0.2, grime=0.0),
}


def parts(*names):
    return [Part(name, PALETTE) for name in names]


def upgrade_crate():
    """A hard case in two halves, light shining from the gap between them and
    from an arrow on each side."""
    case, light = parts("case", "light")
    h, gap = 0.45, 0.055
    case.box("black", (0, 0, 0), (0.78, 0.78, 0.8), 0.01)
    for s in (-1, 1):
        mid, tall = s * (h + gap) / 2, h - gap
        case.box("slate", (0, 0, mid), (0.84, 0.84, tall), 0.035, segments=3)
        # Lips either side of the gap.
        case.box("gunmetal", (0, 0, s * (gap + 0.02)), (0.88, 0.88, 0.04), 0.008)
    # Corner posts, with caps at the eight corners.
    for x in (-1, 1):
        for y in (-1, 1):
            case.box("gunmetal", (x * 0.405, y * 0.405, 0), (0.085, 0.085, 0.8), 0.012)
            for z in (-1, 1):
                case.box("steel", (x * 0.4, y * 0.4, z * 0.4), (0.12, 0.12, 0.12), 0.022, segments=3)
    for out, side in ((Vector(X), Vector(Y)), (Vector(Y), Vector(X)), (-Vector(X), Vector(Y)), (-Vector(Y), Vector(X))):
        up = Vector(Z)
        put = lambda s, z, d: out * d + side * s + up * z
        size = lambda along, tall, deep: tuple(abs(out[i]) * deep + abs(side[i]) * along + up[i] * tall for i in range(3))
        # Pressed ribs, latches over the gap, a handle below.
        for s in (-0.27, 0.27):
            case.box("slate", put(s, 0.27, 0.425), size(0.05, 0.2, 0.03), 0.008)
            case.box("slate", put(s, -0.27, 0.425), size(0.05, 0.2, 0.03), 0.008)
        for s in (-0.17, 0.17):
            case.box("steel", put(s, 0.0, 0.446), size(0.07, 0.17, 0.022), 0.005)
            case.box("yellow", put(s, 0.055, 0.46), size(0.05, 0.05, 0.016), 0.004)
            case.rods("steel", [(put(s - 0.045, -0.06, 0.452), put(s + 0.045, -0.06, 0.452), 0.011)], 8)
        case.cable("black", [put(-0.11, -0.2, 0.425), put(-0.1, -0.24, 0.47), put(0.1, -0.24, 0.47), put(0.11, -0.2, 0.425)], 0.013, 8, 4)
        case.box("gunmetal", put(0, 0.255, 0.424), size(0.3, 0.27, 0.012), 0.004)
        # Two chevrons pointing up.
        for z in (0.2, 0.28):
            light.beams("dark", [(put(-0.085, z - 0.03, 0.434), put(0.006, z + 0.045, 0.434), 0.034, 0.014, out), (put(0.085, z - 0.03, 0.434), put(-0.006, z + 0.045, 0.434), 0.034, 0.014, out)])
    light.box("dark", (0, 0, 0), (0.83, 0.83, 2 * gap - 0.004), 0)
    # The lid: a cross of ribs round a hatch.
    case.box("gunmetal", (0, 0, 0.452), (0.5, 0.5, 0.016), 0.005)
    case.box("yellow", (0, 0, 0.46), (0.36, 0.36, 0.012), 0.004)
    case.bolts("steel", (0, 0, 0.458), Z, 0.3, 4, 0.02, math.pi / 4)
    for s in (-1, 1):
        case.box("slate", (s * 0.3, 0, 0.452), (0.05, 0.5, 0.02), 0.006)
    light.beams("dark", [((-0.09, -0.04, 0.468), (0.006, 0.05, 0.468), 0.04, 0.012), ((0.09, -0.04, 0.468), (-0.006, 0.05, 0.468), 0.04, 0.012)])
    return [case, light]


SIDES = ((Vector(X), Vector(Y)), (Vector(Y), Vector(X)), (-Vector(X), Vector(Y)), (-Vector(Y), Vector(X)))


def on(out, side):
    """Placing on the side of a box facing `out`: a point so far along `side`,
    up and out, and a size likewise."""
    up = Vector(Z)
    put = lambda s, z, d: out * d + side * s + up * z
    size = lambda along, tall, deep: tuple(abs(out[i]) * deep + abs(side[i]) * along + up[i] * tall for i in range(3))
    return put, size


def chevron(light, put, out, s, z, d, wide=0.085):
    """An arrowhead pointing up on a side."""
    for e in (-1, 1):
        light.beams("dark", [(put(s + e * wide, z - wide * 0.45, d), put(s - e * 0.006, z + wide * 0.45, d), 0.034, 0.014, out)])


def wooden_crate():
    """Boards nailed on a frame, light shining out between them."""
    case, light = parts("case", "light")
    light.box("dark", (0, 0, 0), (0.74, 0.74, 0.76), 0)
    for x in (-1, 1):
        for y in (-1, 1):
            case.box("wood", (x * 0.375, y * 0.375, 0), (0.09, 0.09, 0.86), 0.008)
    for i, (out, side) in enumerate(SIDES):
        put, size = on(out, side)
        for k in range(4):
            tall = 0.165 - 0.012 * ((k + i) % 2)
            case.box("board" if (k + i) % 3 else "wood", put(0, -0.312 + k * 0.208, 0.395), size(0.8, tall, 0.03), 0.005)
        for s in (-0.36, 0.36):
            case.box("wood", put(s, 0, 0.422), size(0.09, 0.88, 0.026), 0.006)
            for z in (-0.312, -0.104, 0.104, 0.312):
                case.rods("steel", [(put(s, z, 0.43), put(s, z, 0.439), 0.011)], 8)
        turn = 1 if i % 2 else -1
        case.beams("wood", [(put(-0.3 * turn, -0.38, 0.421), put(0.3 * turn, 0.38, 0.421), 0.085, 0.024, out)])
        case.box("gunmetal", put(0, 0.27, 0.434), size(0.86, 0.045, 0.006), 0.002)
        case.box("gunmetal", put(0, -0.27, 0.434), size(0.86, 0.045, 0.006), 0.002)
    for s in (-1, 1):
        for k in range(4):
            case.box("board" if k % 2 else "wood", (-0.318 + k * 0.212, 0, s * 0.405), (0.195, 0.86, 0.03), 0.005)
        for y in (-0.3, 0.3):
            case.box("wood", (0, y, s * 0.432), (0.86, 0.09, 0.026), 0.006)
    for x in (-1, 1):
        for y in (-1, 1):
            for z in (-1, 1):
                case.box("steel", (x * 0.405, y * 0.405, z * 0.41), (0.075, 0.075, 0.075), 0.006)
    return [case, light]


def ammo_box():
    """A long steel ammunition box, light under its lid and in its stencils."""
    case, light = parts("case", "light")
    case.box("olive", (0, 0, -0.1), (0.62, 0.86, 0.56), 0.03, segments=3)
    light.box("dark", (0, 0, 0.2), (0.6, 0.84, 0.05), 0)
    case.box("olive", (0, 0, 0.3), (0.66, 0.9, 0.16), 0.03, segments=3)
    case.box("gunmetal", (0, 0, 0.235), (0.68, 0.92, 0.025), 0.006)
    case.box("gunmetal", (0, 0, 0.165), (0.65, 0.89, 0.025), 0.006)
    for out, side, half, reach in ((SIDES[0][0], SIDES[0][1], 0.43, 0.31), (SIDES[2][0], SIDES[2][1], 0.43, 0.31), (SIDES[1][0], SIDES[1][1], 0.31, 0.43), (SIDES[3][0], SIDES[3][1], 0.31, 0.43)):
        put, size = on(out, side)
        long = half > 0.4
        case.box("olive", put(0, -0.33, reach + 0.004), size(2 * half - 0.1, 0.04, 0.02), 0.006)
        if long:
            for s in (-0.26, 0.26):
                case.box("steel", put(s, 0.19, reach + 0.035), size(0.08, 0.2, 0.018), 0.005)
                case.rods("steel", [(put(s - 0.055, 0.1, reach + 0.035), put(s + 0.055, 0.1, reach + 0.035), 0.013)], 8)
            for s in (-0.37, 0.37):
                case.box("olive", put(s, -0.1, reach + 0.004), size(0.035, 0.42, 0.02), 0.006)
            case.box("yellow", put(0, -0.24, reach), size(0.6, 0.05, 0.006), 0.001)
            chevron(light, put, out, 0, -0.06, reach + 0.004, 0.11)
            chevron(light, put, out, 0, 0.03, reach + 0.004, 0.11)
        else:
            for s in (-0.13, 0.13):
                case.box("gunmetal", put(s, 0.03, reach + 0.012), size(0.05, 0.08, 0.03), 0.006)
            case.cable("black", [put(-0.13, 0.03, reach + 0.025), put(-0.11, -0.08, reach + 0.035), put(0.11, -0.08, reach + 0.035), put(0.13, 0.03, reach + 0.025)], 0.016, 8, 5)
    for x in (-0.2, 0.2):
        case.box("olive", (x, 0, 0.385), (0.05, 0.74, 0.02), 0.007)
        for y in (-0.36, 0.36):
            case.box("gunmetal", (x, y, -0.405), (0.12, 0.1, 0.05), 0.008)
    case.rod("steel", (0, -0.16, 0.415), (0, 0.16, 0.415), 0.014)
    for y in (-0.16, 0.16):
        case.box("steel", (0, y, 0.395), (0.04, 0.03, 0.055), 0.005)
    return [case, light]


def flight_case():
    """A road case of blue panels in alloy edging with balls at its corners."""
    case, light = parts("case", "light")
    case.box("blue", (0, 0, 0), (0.8, 0.8, 0.8), 0.012)
    a = 0.4
    for u in (-a, a):
        for v in (-a, a):
            case.box("alloy", (u, v, 0), (0.06, 0.06, 0.78), 0.012)
            case.box("alloy", (u, 0, v), (0.06, 0.78, 0.06), 0.012)
            case.box("alloy", (0, u, v), (0.78, 0.06, 0.06), 0.012)
            for w in (-a, a):
                case.ball("steel", (u, v, w), 0.062, 8, 14)
    for out, side in SIDES:
        put, size = on(out, side)
        light.box("dark", put(0, 0.12, 0.4), size(0.72, 0.022, 0.014), 0)
        for z in (0.088, 0.152):
            case.box("alloy", put(0, z, 0.402), size(0.74, 0.036, 0.022), 0.005)
        for s in (-0.24, 0.24):
            case.box("steel", put(s, 0.12, 0.412), size(0.12, 0.13, 0.014), 0.008)
            case.lathe("gunmetal", put(s, 0.12, 0.416), out, [(0, 0.036), (0.012, 0.034), (0.014, 0.0)], 16)
            case.box("steel", put(s, 0.12, 0.433), size(0.055, 0.014, 0.012), 0.003)
        # A sunk dish with a sprung handle.
        case.box("gunmetal", put(0, -0.12, 0.402), size(0.24, 0.16, 0.012), 0.004)
        case.rod("black", put(-0.085, -0.12, 0.424), put(0.085, -0.12, 0.424), 0.015)
        for s in (-0.085, 0.085):
            case.box("steel", put(s, -0.12, 0.414), size(0.02, 0.05, 0.03), 0.004)
        chevron(light, put, out, 0, 0.25, 0.402, 0.07)
        chevron(light, put, out, 0, -0.29, 0.402, 0.07)
    case.box("white", (0, 0, 0.402), (0.36, 0.26, 0.008), 0.002)
    for e in (-1, 1):
        light.beams("dark", [((e * 0.09, -0.04, 0.41), (-e * 0.006, 0.05, 0.41), 0.04, 0.012)])
    return [case, light]


def canister():
    """A round supply drum in a cage, a ring of light at each end."""
    case, light = parts("case", "light")
    case.lathe("red", (0, 0, -0.36), Z, [(0, 0), (0, 0.3), (0.02, 0.33), (0.2, 0.33), (0.215, 0.345), (0.23, 0.33), (0.49, 0.33), (0.505, 0.345), (0.52, 0.33), (0.7, 0.33), (0.72, 0.3), (0.72, 0)], 40, 0.003)
    case.lathe("white", (0, 0, -0.09), Z, [(0, 0.329), (0.001, 0.334), (0.179, 0.334), (0.18, 0.329)], 40)
    for s in (-1, 1):
        axis = (0, 0, s)
        light.lathe("dark", (0, 0, s * 0.33), axis, [(0, 0.32), (0, 0.35), (0.025, 0.35), (0.025, 0.32)], 40)
        case.lathe("gunmetal", (0, 0, s * 0.355), axis, [(0, 0), (0, 0.37), (0.06, 0.37), (0.075, 0.355), (0.075, 0.27), (0.045, 0.26), (0.045, 0)], 40, 0.004)
        case.bolts("steel", (0, 0, s * 0.43), axis, 0.31, 12, 0.016)
    for i in range(4):
        a = math.tau * (i + 0.5) / 4
        c, d = math.cos(a), math.sin(a)
        case.rod("steel", (0.375 * c, 0.375 * d, -0.42), (0.375 * c, 0.375 * d, 0.42), 0.022, sides=12)
        for z in (-0.39, 0.39):
            case.box("gunmetal", (0.365 * c, 0.365 * d, z), (0.09, 0.08, 0.06), 0.01, turn=(0, 0, a))
    for out, side in SIDES:
        put, size = on(out, side)
        chevron(light, put, out, 0, -0.03, 0.331)
        chevron(light, put, out, 0, 0.05, 0.331)
    # The valve wheel in its lid.
    case.lathe("steel", (0, 0, 0.39), Z, [(0, 0.05), (0.03, 0.04), (0.05, 0.03), (0.05, 0)], 16)
    case.ring("yellow", (0, 0, 0.43), Z, 0.15, 0.016, 28, 8)
    for i in range(3):
        a = math.tau * i / 3
        case.rod("yellow", (0, 0, 0.43), (0.15 * math.cos(a), 0.15 * math.sin(a), 0.43), 0.011, sides=8)
    return [case, light]


def mine():
    """A flat pot of a mine, as wait in the rack on the car's tail."""
    body, lamp = parts("body", "lamp")
    low = -0.1
    body.lathe("slate", (0, 0, low), Z, [(0, 0.25), (0.02, 0.285), (0.075, 0.3), (0.1, 0.29), (0.13, 0.21), (0.14, 0.2), (0.14, 0)], 36, 0.004)
    body.lathe("gunmetal", (0, 0, low + 0.045), Z, [(0, 0.29), (0.005, 0.312), (0.03, 0.312), (0.035, 0.29)], 36)
    body.lathe("yellow", (0, 0, low + 0.108), Z, [(0, 0.268), (0.012, 0.257), (0.022, 0.228), (0.012, 0.222), (0, 0.26)], 36)
    body.bolts("steel", (0, 0, low + 0.14), Z, 0.165, 8, 0.013)
    body.lathe("gunmetal", (0, 0, low + 0.135), Z, [(0, 0.12), (0.025, 0.115), (0.03, 0.09), (0.02, 0.085), (0.02, 0)], 28, 0.002)
    # Feelers, and the feet it lands on.
    for i in range(4):
        a = math.tau * (i + 0.5) / 4
        c, s = math.cos(a), math.sin(a)
        body.rod("steel", (0.2 * c, 0.2 * s, low + 0.13), (0.27 * c, 0.27 * s, low + 0.235), 0.008, 0.005, sides=8)
        body.ball("red", (0.27 * c, 0.27 * s, low + 0.238), 0.014, 5, 8)
        body.box("gunmetal", (0.305 * c, 0.305 * s, low + 0.025), (0.09, 0.07, 0.05), 0.01, turn=(0, 0, a))
    body.cable("black", [(0.1, 0.02, low + 0.15), (0.15, 0.05, low + 0.18), (0.2, 0.03, low + 0.135)], 0.007, 6, 4)
    lamp.lathe("dark", (0, 0, low + 0.15), Z, [(0, 0.08), (0.02, 0.078), (0.045, 0.058), (0.06, 0.028), (0.064, 0)], 24)
    lamp.lathe("dark", (0, 0, low + 0.078), Z, [(0, 0.29), (0.004, 0.3035), (0.014, 0.302), (0.018, 0.285)], 36)
    return [body, lamp]


def mortar_shell():
    """0.6 m long and 0.13 m in radius, nose first."""
    (shell,) = parts("shell")
    shell.lathe("olive", (0, -0.12, 0), Y, [(0, 0.045), (0.05, 0.085), (0.12, 0.122), (0.18, 0.13), (0.22, 0.129), (0.28, 0.112), (0.33, 0.084), (0.355, 0.066), (0.355, 0)], 28, smooth=50)
    shell.lathe("yellow", (0, 0.075, 0), Y, [(0, 0.1295), (0.002, 0.1325), (0.025, 0.131), (0.027, 0.126)], 28)
    shell.lathe("steel", (0, 0.03, 0), Y, [(0, 0.128), (0.004, 0.1335), (0.02, 0.1335), (0.024, 0.128)], 28)
    # The fuze.
    shell.lathe("brass", (0, 0.23, 0), Y, [(0, 0.066), (0.014, 0.064), (0.02, 0.05), (0.05, 0.034), (0.064, 0.018), (0.07, 0)], 20)
    # Tail boom and fins.
    shell.lathe("gunmetal", (0, -0.3, 0), Y, [(0, 0.03), (0.01, 0.036), (0.15, 0.036), (0.2, 0.05)], 16)
    for i in range(8):
        a = math.tau * i / 8
        c, s = math.cos(a), math.sin(a)
        shell.beams("gunmetal", [((0.074 * c, -0.3, 0.074 * s), (0.074 * c, -0.19, 0.074 * s), 0.085, 0.007, (-s, 0, c))])
        for y in (-0.16, -0.135):
            shell.rods("dark", [((0.03 * c, y, 0.03 * s), (0.0375 * c, y, 0.0375 * s), 0.007)], 6)
    shell.lathe("gunmetal", (0, -0.3, 0), Y, [(0, 0.112), (0.045, 0.112), (0.045, 0.118), (0, 0.118), (0, 0.112)], 24)
    return [shell]


def bomblet():
    """0.2 m long, 0.12 m in radius."""
    (body,) = parts("bomblet")
    body.lathe("olive", (0, -0.075, 0), Y, [(0, 0), (0, 0.06), (0.02, 0.1), (0.05, 0.12), (0.1, 0.12), (0.13, 0.1), (0.15, 0.06), (0.15, 0)], 20, smooth=50)
    body.lathe("red", (0, -0.012, 0), Y, [(0, 0.119), (0.002, 0.123), (0.022, 0.123), (0.024, 0.119)], 20)
    body.lathe("brass", (0, 0.07, 0), Y, [(0, 0.045), (0.012, 0.04), (0.024, 0.022), (0.03, 0)], 14)
    for i in range(4):
        a = math.tau * (i + 0.5) / 4
        c, s = math.cos(a), math.sin(a)
        body.beams("gunmetal", [((0.075 * c, -0.1, 0.075 * s), (0.075 * c, -0.045, 0.075 * s), 0.07, 0.008, (-s, 0, c))])
    return [body]


# name: (folder, builder, texture size)
MODELS = {
    "upgrade-crate": ("props", upgrade_crate, 1024),
    "upgrade-crate-1": ("props", wooden_crate, 1024),
    "upgrade-crate-2": ("props", ammo_box, 1024),
    "upgrade-crate-3": ("props", flight_case, 1024),
    "upgrade-crate-4": ("props", canister, 1024),
    "mine": ("weapons", mine, 512),
    "mortar-shell": ("weapons", mortar_shell, 512),
    "bomblet": ("weapons", bomblet, 256),
}


def main():
    folder, only = arguments(__doc__)
    for name, (place, build, size) in MODELS.items():
        if only is None or name in only:
            reset()
            export(ASSETS / place / f"{name}.glb", finish_baked(build(), folder, size, 0.06))


main()
