"""The surfaces and shared fittings of the places beside roads
(`blender_places.py`): cladding, windows, digits, coolers and lights."""

import math

from mathutils import Vector

from blender_surfaces import Surface

X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def painted(tint, **options):
    return Surface("paint", tint, **{"tile": 2.4, "rough": 1.5, "chips": 0.16, "contrast": 0.7, **options})


BLUE, RED, YELLOW = (0.13, 0.27, 0.42), (0.5, 0.11, 0.08), (0.8, 0.56, 0.1)
PALETTE = {
    "wall": painted((0.6, 0.62, 0.63)),
    "band": painted(BLUE),
    "white": painted((0.78, 0.77, 0.73)),
    "grey": painted((0.42, 0.43, 0.44)),
    "red": painted(RED),
    "yellow": painted(YELLOW),
    "blue": painted(BLUE),
    "roof": Surface("steel", (0.36, 0.37, 0.39), 1.6, 0.4, 1.7, contrast=2.0),
    "zinc": Surface("steel", (0.6, 0.61, 0.62), 1.2, 0.55, 1.6, contrast=2.0),
    "iron": Surface("steel", (0.2, 0.195, 0.19), 0.6, 0.6, 1.7, contrast=2.0),
    "concrete": Surface("concrete", (0.55, 0.53, 0.49), 1.8, contrast=1.3),
    "plaster": Surface("concrete", (0.76, 0.74, 0.69), 2.2, contrast=0.7),
    "black": Surface("rubber", (0.07, 0.07, 0.07), 0.5, 0.0, 1.0),
    "glass": Surface("steel", (0.09, 0.12, 0.14), 1.6, 0.0, 0.14, bump=0.1),
    "lamp": Surface("rubber", (0.88, 0.86, 0.76), 0.3, 0.0, 0.4, contrast=0.2, bump=0.2),
    "timber": Surface("timber", (0.74, 0.72, 0.67), 1.4, contrast=0.8),
    "trim": Surface("timber", (0.4, 0.12, 0.09), 1.2, contrast=1.0),
    "wood": Surface("timber", (0.42, 0.3, 0.2), 1.3, contrast=1.1),
    "planks": Surface("timber", (0.5, 0.39, 0.27), 1.1, contrast=1.1),
    "shingles": Surface("timber", (0.42, 0.17, 0.12), 0.9, contrast=1.3),
    "tiles": Surface("timber", (0.25, 0.24, 0.24), 0.9, contrast=1.3),
}

SEGMENTS = {"0": "abcdef", "1": "bc", "2": "abged", "3": "abgcd", "4": "fgbc", "5": "afgcd", "6": "afgedc", "7": "abc", "8": "abcdefg", "9": "abcdfg"}


def digits(part, surface, text, centre, right, size):
    """Digits `size` tall on a plane whose reading direction is `right`,
    standing just proud of `centre`."""
    centre, right = Vector(centre), Vector(right)
    out = right.cross(Vector(Z))
    wide, step = size * 0.5, size * 0.78
    at = {"a": ((0, 1), (1, 1)), "b": ((1, 1), (1, 0.5)), "c": ((1, 0.5), (1, 0)), "d": ((0, 0), (1, 0)), "e": ((0, 0), (0, 0.5)), "f": ((0, 0.5), (0, 1)), "g": ((0, 0.5), (1, 0.5))}
    items = []
    x = -step * (len(text) - 1) / 2
    for char in text:
        if char == ".":
            part.beams(surface, [(centre + right * (x - step * 0.5) + Vector((0, 0, -size * 0.5)), centre + right * (x - step * 0.5) + Vector((0, 0, -size * 0.36)), size * 0.14, 0.02, out)])
            continue
        for segment in SEGMENTS[char]:
            (x0, z0), (x1, z1) = at[segment]
            a = centre + right * (x + (x0 - 0.5) * wide) + Vector((0, 0, (z0 - 0.5) * size))
            b = centre + right * (x + (x1 - 0.5) * wide) + Vector((0, 0, (z1 - 0.5) * size))
            grow = (b - a).normalized() * size * 0.06
            items.append((a - grow, b + grow, size * 0.13, 0.02, out))
        x += step
    part.beams(surface, items)


def clad(part, surface, a, b, low, high, out, sheet=1.0, ribs=3):
    """Ribbed metal sheets on a wall from `a` to `b` (x, y), facing `out`,
    in tiers no taller than 4 m."""
    a, b, out = Vector((*a, 0)), Vector((*b, 0)), Vector(out)
    count = max(round((b - a).length / sheet), 1)
    along = (b - a) / count
    tiers = max(math.ceil((high - low) / 4), 1)
    tall = (high - low) / tiers
    sheets, raised = [], []
    for i in range(count):
        for t in range(tiers):
            z0, z1 = Vector((0, 0, low + t * tall)), Vector((0, 0, low + (t + 1) * tall))
            at = a + along * (i + 0.5)
            sheets.append((at + z0, at + z1, along.length, 0.04, out))
            for r in range(ribs):
                at = a + along * (i + (r + 0.5) / ribs) + out * 0.035
                raised.append((at + z0, at + z1, along.length / ribs * 0.42, 0.04, out))
    part.beams(surface, sheets)
    part.beams(surface, raised)


def pane(part, centre, out, wide, tall, columns, rows=1, frame="grey"):
    """A metal-framed window, facing `out`."""
    centre, out = Vector(centre), Vector(out)
    side = out.cross(Vector(Z))
    put = lambda s, h, d=0.0: centre + side * s + Vector((0, 0, h)) + out * d
    w, h = wide / 2, tall / 2
    part.beams("glass", [(put(-w + (i + 0.5) * wide / columns, -h), put(-w + (i + 0.5) * wide / columns, h), wide / columns, 0.03, out) for i in range(columns)])
    bars = [(put(-w + wide * i / columns, -h, 0.02), put(-w + wide * i / columns, h, 0.02), 0.06, 0.08, out) for i in range(columns + 1)]
    bars += [(put(-w - 0.03, -h + tall * i / rows, 0.02), put(w + 0.03, -h + tall * i / rows, 0.02), 0.06, 0.085, out) for i in range(rows + 1)]
    part.beams(frame, bars)


def cooler(part, x, y, z, big=1.0):
    """A roof-top air conditioner."""
    s = big
    part.box("zinc", (x, y, z + 0.5 * s), (1.6 * s, 1.1 * s, 0.85 * s), 0.02)
    part.beams("iron", [((x + a * 0.6 * s, y - 0.55 * s, z + 0.04), (x + a * 0.6 * s, y + 0.55 * s, z + 0.04), 0.1, 0.09) for a in (-1, 1)])
    part.beams("grey", [((x - 0.7 * s, y - 0.56 * s, z + (0.2 + i * 0.09) * s), (x + 0.7 * s, y - 0.56 * s, z + (0.2 + i * 0.09) * s), 0.05, 0.015, (0, -1, 0.6)) for i in range(8)])
    part.lathe("grey", (x, y, z + 0.92 * s), Z, [(0, 0.4 * s), (0.1 * s, 0.4 * s), (0.1 * s, 0.36 * s), (0.02 * s, 0.35 * s), (0.02 * s, 0)], 20)
    part.beams("iron", [((x - 0.38 * s, y, z + 1.0 * s), (x + 0.38 * s, y, z + 1.0 * s), 0.02, 0.02), ((x, y - 0.38 * s, z + 1.0 * s), (x, y + 0.38 * s, z + 1.0 * s), 0.02, 0.02)])


def bollard(part, x, y, tall=1.0):
    part.lathe("yellow", (x, y, -0.05), Z, [(0, 0.11), (tall, 0.11), (tall + 0.05, 0.07), (tall + 0.06, 0)], 14, smooth=50)
    for z in (0.45, 0.72):
        part.lathe("black", (x, y, z * tall), Z, [(0, 0.113), (0.12, 0.113)], 14)


def floodlight(part, x, y, z, out):
    part.beams("iron", [((x, y, z), (x, y + out * 0.3, z + 0.1), 0.05, 0.05)])
    part.box("iron", (x, y + out * 0.38, z + 0.08), (0.36, 0.2, 0.16), 0.015, turn=(out * 0.5, 0, 0))
    part.box("lamp", (x, y + out * 0.42, z + 0.0), (0.3, 0.15, 0.03), 0, turn=(out * 0.5, 0, 0))
