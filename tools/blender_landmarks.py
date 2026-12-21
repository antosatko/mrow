"""Builds the landmarks of assets/props/ from scratch: the forest lodge, the
radio mast, the hunting stand and the fire lookout. One mesh each, standing on
the origin, its front facing -Y (the game's +Z).

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_landmarks.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_tiled, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)

PALETTE = {
    "logs": Surface("timber", (0.47, 0.33, 0.21), 1.3, contrast=1.2),
    "wood": Surface("timber", None, 1.3),
    "planks": Surface("timber", (0.46, 0.36, 0.26), 1.1, contrast=1.1),
    "trim": Surface("timber", (0.27, 0.19, 0.13), 1.0),
    "shingles": Surface("timber", (0.33, 0.3, 0.26), 0.9, contrast=1.3),
    "bark": Surface("bark", None, 0.6),
    "cut": Surface("timber", (0.72, 0.58, 0.4), 0.7, contrast=0.7),
    "stones": Surface("stones", (0.45, 0.43, 0.4), 1.6, contrast=1.3, bump=1.6, across=False),
    "concrete": Surface("concrete", (0.55, 0.53, 0.49), 1.5, contrast=1.3),
    "iron": Surface("steel", (0.2, 0.195, 0.19), 0.6, 0.6, 1.7, contrast=2.0),
    "zinc": Surface("steel", (0.6, 0.61, 0.62), 0.9, 0.55, 1.6, contrast=2.0),
    "roof": Surface("rust", None, 2.6, 0.3, 1.0),
    "red": Surface("paint", (0.62, 0.12, 0.08), 1.5, 0.0, 1.5, contrast=0.8, chips=0.25),
    "white": Surface("paint", (0.78, 0.77, 0.74), 1.5, 0.0, 1.5, contrast=0.8, chips=0.25),
    "glass": Surface("steel", (0.09, 0.12, 0.14), 1.0, 0.0, 0.14, bump=0.1),
    "lamp": Surface("rubber", (0.7, 0.05, 0.03), 0.3, 0.0, 0.3, contrast=0.2, bump=0.2),
    "cable": Surface("rubber", (0.06, 0.06, 0.06), 0.3),
}


def window(part, centre, out, wide, tall, panes=(2, 2)):
    """A framed window of dark glass, facing `out` (along X or Y)."""
    centre, out = Vector(centre), Vector(out)
    side, up = out.cross(Vector(Z)), Vector(Z)
    put = lambda s, h, d=0.0: centre + side * s + up * h + out * d
    w, h = wide / 2, tall / 2
    part.beams("glass", [(put(0, -h), put(0, h), wide, 0.02, out)])
    part.beams("trim", [
        (put(-w - 0.05, -h - 0.1, 0.03), put(-w - 0.05, h + 0.1, 0.03), 0.11, 0.09, out),
        (put(w + 0.05, -h - 0.1, 0.03), put(w + 0.05, h + 0.1, 0.03), 0.11, 0.09, out),
        (put(-w - 0.12, h + 0.05, 0.035), put(w + 0.12, h + 0.05, 0.035), 0.12, 0.1, out),
        (put(-w - 0.16, -h - 0.05, 0.06), put(w + 0.16, -h - 0.05, 0.06), 0.09, 0.16, out),
    ])
    bars = [(put(-w + wide * i / panes[0], -h, 0.015), put(-w + wide * i / panes[0], h, 0.015), 0.035, 0.03, out) for i in range(1, panes[0])]
    bars += [(put(-w, -h + tall * i / panes[1], 0.015), put(w, -h + tall * i / panes[1], 0.015), 0.035, 0.03, out) for i in range(1, panes[1])]
    part.beams("trim", bars)


def courses(part, surface, low, high, x0, x1, row=0.3, wide=0.24, thick=0.035):
    """Shingles laid in overlapping rows between two eave points (y, z),
    from `low` up to `high`."""
    rnd = part.random
    low, high = Vector((0, *low)), Vector((0, *high))
    slope = high - low
    along = slope.normalized()
    up = Vector(X).cross(along)
    up = up if up.z > 0 else -up
    rows = max(round(slope.length / row), 1)
    step = slope.length / rows
    count = round((x1 - x0) / wide)
    each = (x1 - x0) / count
    items = []
    for i in range(rows):
        for k in range(-1, count):
            a = max(x0 + (k + 0.5 * (i % 2)) * each, x0)
            b = min(x0 + (k + 1 + 0.5 * (i % 2)) * each, x1)
            if b - a < 0.03:
                continue
            start = low + along * (i * step - rnd.uniform(0, 0.03)) + up * (thick * 1.1 + rnd.uniform(0, 0.008))
            end = low + along * ((i + 1.25) * step) + up * thick * 0.2
            middle = Vector(((a + b) / 2, 0, 0))
            items.append((start + middle, end + middle, b - a - 0.008, thick, up))
    part.beams(surface, items)


def lodge():
    part = Part("lodge", PALETTE)
    part.vary = 0.22
    rnd = part.random
    half, front, back, base, thick = 3.55, -1.75, 3.1, 0.45, 0.27
    ridge, wall = (0.68, 5.75), base + 10 * thick * 0.93
    lay = thick * 0.93
    part.box("stones", (0, (front + back) / 2, base / 2 - 0.05), (2 * half + 0.15, back - front + 0.15, base + 0.1), 0.02)

    # Log walls: `gaps` are openings (from, to, low, high) along the wall.
    def log_wall(start, end, gaps, rows, lift):
        start, end = Vector(start), Vector(end)
        along = (end - start).normalized()
        length = (end - start).length
        logs = []
        for i in range(rows):
            z = base + thick / 2 + (i + lift) * lay
            spans = [(-0.28 - rnd.uniform(0, 0.08), length + 0.28 + rnd.uniform(0, 0.08))]
            for a, b, low, high in gaps:
                if low < z < high:
                    spans = [s for x, y in spans for s in ((x, min(y, a)), (max(x, b), y)) if s[1] - s[0] > 0.05]
            for a, b in spans:
                r = thick / 2 * rnd.uniform(0.98, 1.08)
                logs.append((start + along * a + Vector((0, 0, z)), start + along * b + Vector((0, 0, z)), r, r * rnd.uniform(0.94, 1.0)))
        part.rods("logs", logs, 9)

    door = (2.9, 3.95, 0, 2.62)
    log_wall((-half, front, 0), (half, front, 0), [door, (0.85, 2.05, 1.25, 2.4), (4.95, 6.15, 1.25, 2.4)], 10, 0)
    log_wall((-half, back, 0), (half, back, 0), [(1.4, 2.6, 1.25, 2.4), (4.5, 5.7, 1.25, 2.4)], 10, 0)
    for s in (-1, 1):
        log_wall((s * half, front, 0), (s * half, back, 0), [(1.2, 2.3, 1.25, 2.4)] if s < 0 else [], 10, 0.5)
    # Chinking behind the logs, so no gap shows through.
    inner = 0.05
    for y in (front, back):
        part.box("trim", (0, y, (base + wall) / 2), (2 * half, inner, wall - base), 0)
    for s in (-1, 1):
        part.box("trim", (s * half, (front + back) / 2, (base + wall) / 2 + 0.05), (inner, back - front, wall - base), 0)
        window(part, (s * 2.1 , front - 0.07, 1.83), (0, -1, 0), 1.1, 1.05)
        window(part, (s * 1.55 , back + 0.07, 1.83), (0, 1, 0), 1.1, 1.05)
        # Shutters.
        for t in (-1, 1):
            x = s * 2.1 + t * 0.86
            part.beams("planks", [((x - 0.1, front - 0.16, 1.25), (x - 0.1, front - 0.16, 2.4), 0.19, 0.03, Y), ((x + 0.1, front - 0.16, 1.25), (x + 0.1, front - 0.16, 2.4), 0.19, 0.03, Y)])
            part.beams("trim", [((x - 0.19, front - 0.185, z), (x + 0.19, front - 0.185, z), 0.09, 0.025, Y) for z in (1.45, 2.2)])
    window(part, (-half - 0.07, 0.0, 1.83), (-1, 0, 0), 1.0, 1.05)
    # The door, of boards on iron hinges.
    dx = -half + 3.425
    part.beams("planks", [((dx - 0.4 + i * 0.2, front - 0.06, base), (dx - 0.4 + i * 0.2, front - 0.06, 2.55), 0.192, 0.05, Y) for i in range(5)])
    part.beams("trim", [((dx + s * 0.57, front - 0.06, base), (dx + s * 0.57, front - 0.06, 2.72), 0.14, 0.3, Y) for s in (-1, 1)] + [((dx - 0.66, front - 0.06, 2.66), (dx + 0.66, front - 0.06, 2.66), 0.16, 0.32, Y)])
    part.beams("iron", [((dx - 0.48, front - 0.095, z), (dx + 0.18, front - 0.095, z), 0.055, 0.012, Y) for z in (0.8, 2.2)])
    part.ring("iron", (dx + 0.36, front - 0.12, 1.45), Y, 0.055, 0.01, 14, 6)
    part.box("iron", (dx + 0.36, front - 0.095, 1.45), (0.06, 0.015, 0.16), 0.004)

    # Gables: upright boards to the roof line, with a small window each.
    def under(y):
        if y < ridge[0]:
            return ridge[1] + (y - ridge[0]) * (ridge[1] - wall) / (ridge[0] - front) - 0.05
        return ridge[1] - (y - ridge[0]) * (ridge[1] - wall) / (back - ridge[0]) - 0.05

    for s in (-1, 1):
        boards, y = [], front + 0.1
        while y < back:
            boards.append(((s * (half + 0.03), y, wall - 0.12), (s * (half + 0.03), y, max(under(y) - 0.03, wall)), 0.192, 0.04, X))
            y += 0.2
        part.beams("planks", boards)
        window(part, (s * (half + 0.06), ridge[0] - (0.0 if s < 0 else 0.9), 4.05), (s, 0, 0), 0.7, 0.75)
        part.beams("logs", [((s * (half + 0.05), front - 0.1, wall - 0.05), (s * (half + 0.05), back + 0.1, wall - 0.05), 0.14, 0.2)])

    # Roof: rafters, shingles, bargeboards and ridge. The porch runs on from
    # the front slope, flatter.
    ends = 4.12
    eave_f, eave_p = (front - 0.02, wall + 0.12), (-3.78, 2.62)
    eave_b = (back + 0.55, wall + 0.12 - 0.55 * (ridge[1] - wall) / (back - ridge[0]))
    top = (ridge[0], ridge[1] + 0.12)
    for low, high in ((eave_p, eave_f), (eave_f, top), (eave_b, top)):
        a, b = Vector((0, *low)), Vector((0, *high))
        part.beams("planks", [((x, *low), (x, *high), 2 * ends / 12, 0.05) for x in [-ends + (i + 0.5) * 2 * ends / 12 for i in range(12)]])
        part.beams("wood", [(Vector((x, 0, -0.1)) + a, Vector((x, 0, -0.1)) + b, 0.09, 0.14) for x in [-3.9 + i * 0.78 for i in range(11)]])
        part.beams("trim", [(Vector((s * (ends + 0.02), 0, -0.02)) + a, Vector((s * (ends + 0.02), 0, -0.02)) + b, 0.05, 0.24) for s in (-1, 1)])
        courses(part, "shingles", low, high, -ends - 0.03, ends + 0.03)
    part.rods("logs", [((-ends - 0.06, top[0], top[1] + 0.05), (ends + 0.06, top[0], top[1] + 0.05), 0.12)], 9)

    # Porch: deck, posts with braces, rails and steps.
    deck = 0.4
    part.beams("planks", [((-3.95 + i * 0.2, -3.6, deck), (-3.95 + i * 0.2, front - 0.1, deck), 0.19, 0.05) for i in range(40)])
    part.beams("wood", [((-4.0, -3.55, deck - 0.12), (4.0, -3.55, deck - 0.12), 0.1, 0.18), ((-3.98, -3.55, deck - 0.12), (-3.98, front, deck - 0.12), 0.1, 0.18), ((3.98, -3.55, deck - 0.12), (3.98, front, deck - 0.12), 0.1, 0.18)])
    posts = (-3.8, -1.25, 1.05, 3.8)
    part.rods("logs", [((x, -3.45, -0.05), (x, -3.45, 2.62), 0.1, 0.09) for x in posts] + [((-4.1, -3.45, 2.6), (4.1, -3.45, 2.6), 0.11)], 9)
    part.rods("logs", [((x, -3.45, 2.1), (x + s * 0.45, -3.45, 2.55), 0.05) for x in posts for s in (-1, 1) if abs(x + s * 0.45) < 4], 7)
    for a, b in ((posts[0], posts[1]), (posts[2], posts[3])):
        part.rods("logs", [((a, -3.45, 1.28), (b, -3.45, 1.28), 0.05), ((a, -3.45, 0.62), (b, -3.45, 0.62), 0.045)], 7)
        n = 9
        part.rods("logs", [((a + (b - a) * (i + 1) / (n + 1), -3.45, 0.62), (a + (b - a) * (i + 1) / (n + 1), -3.45, 1.28), 0.028) for i in range(n)], 6)
    for x in (-3.8, 3.8):
        part.rods("logs", [((x, -3.45, 1.28), (x, front, 1.28), 0.05), ((x, -3.45, 0.62), (x, front, 0.62), 0.045)] + [((x, -3.45 + 0.21 * (i + 1), 0.62), (x, -3.45 + 0.21 * (i + 1), 1.28), 0.028) for i in range(7)], 6)
    part.beams("planks", [((-1.1, -3.72 - i * 0.03, 0.24 - i * 0.02), (0.9, -3.72 - i * 0.03, 0.24 - i * 0.02), 0.26, 0.05) for i in range(1)])
    part.beams("wood", [((-1.1, -3.8, 0.06), (0.9, -3.8, 0.06), 0.2, 0.12)])
    # A bench, and firewood stacked by the wall.
    part.beams("planks", [((1.35, y, 0.86), (2.95, y, 0.86), 0.17, 0.045) for y in (front - 0.32, front - 0.5)])
    part.beams("wood", [((x, front - 0.41, deck), (x, front - 0.41, 0.84), 0.3, 0.07, X) for x in (1.5, 2.8)])
    split = []
    for row in range(7):
        for i in range(9 - row % 2):
            y = -0.2 + i * 0.165 + 0.08 * (row % 2)
            split.append(((half + 0.2, y, 0.09 + row * 0.145), (half + 0.62 + rnd.uniform(-0.04, 0.04), y, 0.09 + row * 0.145), rnd.uniform(0.066, 0.082)))
    part.rods("bark", split, 7)
    part.rods("cut", [(b, Vector(b) + Vector((0.004, 0, 0)), r * 0.93) for a, b, r in split], 7)

    # Stone chimney up the +X end.
    cx, cy = half + 0.42, 2.0
    part.box("stones", (cx, cy, 1.35), (0.8, 1.45, 2.9), 0.04)
    part.hull("stones", [(cx + x, cy + y, z) for x in (-0.4, 0.4) for y, z in ((-0.72, 2.78), (0.72, 2.78), (-0.42, 3.4), (0.42, 3.4))], 0.03)
    part.box("stones", (cx, cy, 5.1), (0.76, 0.84, 3.6), 0.03)
    part.box("concrete", (cx, cy, 6.94), (0.96, 1.04, 0.12), 0.02)
    part.lathe("stones", (cx, cy, 6.98), Z, [(0, 0.17), (0.38, 0.14), (0.38, 0.1), (0.1, 0.1)], 14, smooth=40)
    return part


def lattice(part, half, levels, surface_at, leg=0.09, brace=0.035, sides=4):
    """A braced square tower: `half(z)` gives its half width at a height."""
    corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    at = lambda c, z: Vector((c[0] * half(z), c[1] * half(z), z))
    for low, high in zip(levels, levels[1:]):
        surface = surface_at(low)
        part.beams(surface, [(at(c, low), at(c, high), leg, leg) for c in corners])
        items = []
        for i in range(sides):
            a, b = corners[i], corners[(i + 1) % 4]
            items += [(at(a, low), at(b, high), brace), (at(b, low), at(a, high), brace), (at(a, high), at(b, high), brace)]
        part.rods(surface, items, 6)
    return at


def radio_mast():
    part = Part("radio-mast", PALETTE)
    part.vary = 0.06
    top = 20.4
    half = lambda z: 0.42 + 2.75 * (1 - z / top) ** 1.25
    levels = [0.25, 2.9, 5.4, 7.7, 9.8, 11.7, 13.4, 14.9, 16.3, 17.6, 18.8, 19.7, top]
    at = lattice(part, half, levels, lambda z: "red" if int(z // 3.9) % 2 == 0 else "white", 0.13, 0.036)
    # Secondary bracing in the tall lower bays.
    for low, high in zip(levels[:4], levels[1:5]):
        mid = (low + high) / 2
        for i in range(4):
            a, b = [(-1, -1), (1, -1), (1, 1), (-1, 1)][i], [(1, -1), (1, 1), (-1, 1), (-1, -1)][i]
            part.rods("red" if int(low // 3.9) % 2 == 0 else "white", [(at(a, mid), at(b, mid), 0.025)], 5)
    for c in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        x, y, _ = at(c, 0.25)
        part.box("concrete", (x, y, 0.12), (0.95, 0.95, 0.42), 0.04)
        part.box("zinc", (x, y, 0.35), (0.42, 0.42, 0.04), 0.006)
        part.bolts("iron", (x, y, 0.37), Z, 0.25, 4, 0.03, math.pi / 4)
    # Ladder and cable tray up one face, inside.
    rungs, z = [], 0.5
    while z < top - 0.3:
        y = -half(z) + 0.18
        rungs.append(((-0.2, y, z), (0.2, y, z), 0.014))
        z += 0.33
    for x in (-0.2, 0.2):
        for low, high in zip(levels, levels[1:]):
            rungs.append(((x, -half(low) + 0.18, low), (x, -half(high) + 0.18, high), 0.024))
    part.rods("zinc", rungs, 5)
    part.rods("cable", [((x, half(low) - 0.12, low), (x, half(high) - 0.12, high), 0.026) for x in (-0.12, -0.05, 0.02, 0.09) for low, high in zip(levels, levels[1:])], 6)
    # Two platforms with rails.
    for z, r in ((11.7, 1.5), (18.8, 1.15)):
        part.beams("zinc", [((-r, -r + 2 * r * (i + 0.5) / 12, z + 0.05), (r, -r + 2 * r * (i + 0.5) / 12, z + 0.05), 2 * r / 12 * 0.6, 0.04) for i in range(12)])
        corners = [(-r, -r), (r, -r), (r, r), (-r, r)]
        rail = []
        for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
            rail += [((ax, ay, z + h), (bx, by, z + h), 0.022) for h in (0.08, 0.6, 1.1)]
            rail += [((ax + (bx - ax) * t, ay + (by - ay) * t, z), (ax + (bx - ax) * t, ay + (by - ay) * t, z + 1.1), 0.02) for t in (0, 0.5)]
        part.rods("zinc", rail, 6)
    # Sector antennas in threes on outriggers, round the head.
    for z, reach, tall in ((19.6, 1.25, 1.9), (16.6, 1.35, 1.5)):
        for i in range(3):
            a = math.tau * i / 3 + 0.5
            out, side = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
            core = Vector((0, 0, z))
            part.rods("zinc", [(core + out * 0.3 + Vector((0, 0, h)), core + out * reach + Vector((0, 0, h)), 0.03) for h in (-0.35, 0.35)], 6)
            part.rods("zinc", [(core + out * reach - side * 0.8 + Vector((0, 0, h)), core + out * reach + side * 0.8 + Vector((0, 0, h)), 0.03) for h in (-0.35, 0.35)], 6)
            for t in (-0.7, 0.0, 0.7):
                foot = core + out * (reach + 0.06) + side * t
                part.rods("zinc", [(foot - Vector((0, 0, tall / 2)), foot + Vector((0, 0, tall / 2)), 0.032)], 7)
                panel = foot + out * 0.13
                part.box("white", panel, (0.13, 0.27, tall * 0.94), 0.03, turn=(0, 0, a))
                part.box("zinc", foot - out * 0.09 - Vector((0, 0, 0.3)), (0.12, 0.2, 0.34), 0.012, turn=(0, 0, a))
                part.cable("cable", [panel - Vector((0, 0, tall * 0.47)), panel - Vector((0, 0, tall * 0.47 + 0.12)) - out * 0.08, foot - out * 0.1 - Vector((0, 0, 0.47))], 0.012, 5, 4)
    # Microwave dishes.
    for z, a, r in ((13.2, 0.9, 0.62), (14.6, 3.7, 0.45), (9.4, 5.2, 0.75)):
        out = Vector((math.cos(a), math.sin(a), 0))
        reach = half(z) * 1.15
        part.rods("zinc", [(Vector((0, 0, z)) + out * reach * 0.6, Vector((0, 0, z)) + out * (reach + 0.35), 0.045)], 7)
        part.lathe("white", Vector((0, 0, z)) + out * (reach + 0.28), out, [(0, 0.1), (0.05, r * 0.55), (0.16, r), (0.42, r), (0.42, r * 0.96), (0.46, r * 0.5), (0.47, 0)], 28, 0.004)
    # Whips and the beacon.
    part.lathe("white", (0.3, 0.3, top), Z, [(0, 0.035), (2.6, 0.02), (2.62, 0)], 8)
    part.lathe("zinc", (-0.3, -0.3, top), Z, [(0, 0.025), (1.8, 0.012)], 7)
    part.lathe("zinc", (0, 0, top), Z, [(0, 0.06), (2.9, 0.04), (3.1, 0.12), (3.14, 0.12)], 10)
    part.lathe("lamp", (0, 0, top + 3.14), Z, [(0, 0.11), (0.22, 0.11), (0.32, 0.06), (0.34, 0)], 14)
    part.box("zinc", (0, 0, top), (0.9, 0.9, 0.05), 0.006)
    # Equipment cabinets on a slab between the legs.
    part.box("concrete", (0.2, 0.5, 0.1), (2.6, 1.5, 0.3), 0.03)
    for x, wide, tall in ((-0.45, 0.85, 1.75), (0.45, 0.75, 1.55), (1.15, 0.5, 1.1)):
        part.box("zinc", (x, 0.6, 0.25 + tall / 2), (wide, 0.75, tall), 0.02)
        part.box("white", (x, 0.215, 0.25 + tall / 2), (wide - 0.1, 0.03, tall - 0.12), 0.008)
        part.box("iron", (x + wide * 0.33, 0.19, 0.25 + tall * 0.5), (0.03, 0.03, 0.16), 0.006)
        for i in range(5):
            part.box("iron", (x, 0.198, 0.42 + i * 0.045), (wide * 0.5, 0.012, 0.014), 0)
    return part


def ladder(part, foot, head, wide=0.42, step=0.29):
    foot, head = Vector(foot), Vector(head)
    along = head - foot
    side = along.cross(Vector(Z)).normalized() * wide / 2
    count = int(along.length / step)
    part.rods("logs", [(foot + s * side, head + s * side, 0.035) for s in (-1, 1)], 7)
    part.rods("wood", [(foot - side * 1.08 + along * (i + 0.7) / count, foot + side * 1.08 + along * (i + 0.7) / count, 0.022) for i in range(count)], 6)


def hunting_stand():
    """A box on stilts, its shooting windows to the front and sides and its
    ladder behind."""
    part = Part("hunting-stand", PALETTE)
    part.vary = 0.2
    floor, r = 2.35, 0.62
    corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    foot = lambda c, z: Vector((c[0] * (0.84 - 0.22 * z / floor), c[1] * (0.84 - 0.22 * z / floor), z))
    part.rods("bark", [(foot(c, 0) - Vector((0, 0, 0.05)), foot(c, floor), 0.075, 0.06) for c in corners], 8)
    braces = []
    for i in range(4):
        a, b = corners[i], corners[(i + 1) % 4]
        braces.append((foot(a, 1.15), foot(b, 1.15), 0.035))
        if i != 2:
            braces += [(foot(a, 0.15), foot(b, 1.1), 0.032), (foot(b, 1.2), foot(a, floor - 0.1), 0.032)]
    part.rods("bark", braces, 6)
    part.rods("logs", [((-0.78, y, floor - 0.02), (0.78, y, floor - 0.02), 0.06) for y in (-0.55, 0.55)], 7)
    part.beams("planks", [((-0.72 + i * 0.18, -0.72, floor + 0.06), (-0.72 + i * 0.18, 0.85, floor + 0.06), 0.172, 0.035) for i in range(9)])
    head_f, head_b = 4.35, 4.05
    part.beams("wood", [((x, y, floor + 0.06), (x, y, z), 0.08, 0.08) for x in (-r, r) for y, z in ((-r, head_f), (r, head_b))])
    # Boarded sides: a sill, an opening, and a strip under the roof.
    for low, high in ((floor + 0.08, 3.28), (3.92, 0)):
        n = 7
        wide = 2 * r / n
        for i in range(n):
            t = -r + (i + 0.5) * wide
            slope = head_f + (head_b - head_f) * (t + r) / (2 * r)
            part.beams("planks", [((t, -r - 0.03, low), (t, -r - 0.03, high or head_f), wide * 0.96, 0.024, Y)])
            part.beams("planks", [((s * (r + 0.03), t, low), (s * (r + 0.03), t, high or slope), wide * 0.96, 0.024, X) for s in (-1, 1)])
    # Behind, a doorway beside a full-height strip of boards.
    part.beams("planks", [((-r + (i + 0.5) * 0.177, r + 0.03, floor + 0.08), (-r + (i + 0.5) * 0.177, r + 0.03, head_b), 0.17, 0.024, Y) for i in range(3)])
    part.beams("wood", [((-r - 0.05, -r - 0.07, 3.3), (r + 0.05, -r - 0.07, 3.3), 0.13, 0.035)] + [((s * (r + 0.07), -r, 3.3), (s * (r + 0.07), r, 3.3), 0.13, 0.035) for s in (-1, 1)])
    # Felted board roof, sloping back.
    part.beams("wood", [((x, -0.86, head_f + 0.12), (x, 0.88, head_b - 0.03), 0.06, 0.08) for x in (-0.6, 0.0, 0.6)])
    courses(part, "shingles", (0.92, head_b + 0.02), (-0.9, head_f + 0.19), -0.84, 0.84, 0.23, 0.19, 0.022)
    part.beams("planks", [((-0.5, 0.1, floor + 0.5), (0.5, 0.1, floor + 0.5), 0.28, 0.035)])
    ladder(part, (0.28, 0.94, 0), (0.28, 0.72, floor + 1.0))
    return part


def lookout():
    """A fire lookout: a glazed cabin with a gallery on a braced timber
    tower."""
    part = Part("lookout", PALETTE)
    part.vary = 0.18
    floor = 8.2
    half = lambda z: 2.1 - 0.62 * z / floor
    corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    at = lambda c, z: Vector((c[0] * half(z), c[1] * half(z), z))
    for c in corners:
        part.box("concrete", (*at(c, 0).xy, 0.08), (0.55, 0.55, 0.36), 0.03)
    levels = [0.2, 3.0, 5.7, floor]
    part.beams("wood", [(at(c, 0.2), at(c, floor), 0.24, 0.24) for c in corners])
    for low, high in zip(levels, levels[1:]):
        items = []
        for i in range(4):
            a, b = corners[i], corners[(i + 1) % 4]
            out = (at(a, low) + at(b, low)).normalized()
            out = Vector((round(out.x), round(out.y), 0)) * 0.1
            items += [(at(a, low + 0.1) + out, at(b, high - 0.1) + out, 0.15, 0.06, out), (at(b, low + 0.1) + out * 1.6, at(a, high - 0.1) + out * 1.6, 0.15, 0.06, out)]
            items.append((at(a, high) + out * 0.4, at(b, high) + out * 0.4, 0.2, 0.12, out))
        part.beams("wood", items)
        bolts = [at(c, z) for c in corners for z in (low + 0.12, high - 0.12)]
        part.rods("iron", [(p + Vector((0, -0.2, 0)), p + Vector((0, 0.2, 0)), 0.022) for p in bolts], 6)
    # Flights of ladder between landings, inside the frame.
    for i, (low, high) in enumerate(zip(levels, levels[1:])):
        x = -0.55 if i % 2 else 0.55
        ladder(part, (x, 0.75, low), (x, -0.35, high + (0.0 if i < 2 else 0.1)), 0.5)
        if i < 2:
            part.beams("planks", [((-half(high), -1.2 + k * 0.2, high + 0.08), (half(high), -1.2 + k * 0.2, high + 0.08), 0.19, 0.045) for k in range(4)])
    # Gallery on brackets, with its rail.
    g = 2.22
    part.beams("wood", [((-g, y, floor + 0.02), (g, y, floor + 0.02), 0.14, 0.2) for y in (-1.45, -0.5, 0.5, 1.45)])
    part.beams("wood", [(at(c, floor - 1.1), Vector((c[0] * 2.05, c[1] * 1.45, floor - 0.05)), 0.12, 0.12) for c in corners])
    part.beams("planks", [((-g + (i + 0.5) * 2 * g / 22, -g, floor + 0.15), (-g + (i + 0.5) * 2 * g / 22, g, floor + 0.15), 2 * g / 22 * 0.95, 0.05) for i in range(22)])
    rail, bars = [], []
    ring = [(-g, -g), (g, -g), (g, g), (-g, g)]
    for (ax, ay), (bx, by) in zip(ring, ring[1:] + ring[:1]):
        p = lambda t, z: Vector(((ax + (bx - ax) * t) * 0.975, (ay + (by - ay) * t) * 0.975, floor + z))
        rail += [(p(0, 1.15), p(1, 1.15), 0.12, 0.05), (p(0, 0.65), p(1, 0.65), 0.09, 0.035), (p(0, 0.32), p(1, 0.32), 0.09, 0.035)]
        rail += [(p(t, 0.1), p(t, 1.15), 0.09, 0.09) for t in (0, 0.25, 0.5, 0.75)]
    part.beams("wood", rail)
    # Cabin: boards to the sills, windows all round, a door behind.
    c, sill, head = 1.35, floor + 1.05, floor + 2.25
    part.beams("wood", [((x, y, floor + 0.15), (x, y, head + 0.2), 0.13, 0.13) for x in (-c, c) for y in (-c, c)])
    for i in range(14):
        t = -c + (i + 0.5) * 2 * c / 14
        wide = 2 * c / 14 * 0.96
        part.beams("planks", [((t, s * (c + 0.03), floor + 0.17), (t, s * (c + 0.03), sill), wide, 0.03, Y) for s in (-1, 1)])
        part.beams("planks", [((s * (c + 0.03), t, floor + 0.17), (s * (c + 0.03), t, sill), wide, 0.03, X) for s in (-1, 1)])
    for out in ((0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 1, 0)):
        window(part, Vector(out) * (c + 0.02) + Vector((0, 0, (sill + head) / 2 + 0.03)), out, 2 * c - 0.2, head - sill - 0.12, (4, 2))
    part.beams("planks", [((-0.36 + i * 0.18, c + 0.08, floor + 0.17), (-0.36 + i * 0.18, c + 0.08, head), 0.175, 0.035, Y) for i in range(5)])
    part.beams("trim", [((s * 0.5, c + 0.09, floor + 0.17), (s * 0.5, c + 0.09, head + 0.05), 0.1, 0.07, Y) for s in (-1, 1)])
    part.beams("wood", [((-c - 0.1, s * c, head + 0.18), (c + 0.1, s * c, head + 0.18), 0.14, 0.16) for s in (-1, 1)] + [((s * c, -c, head + 0.18), (s * c, c, head + 0.18), 0.14, 0.16) for s in (-1, 1)])
    # Hipped tin roof with rolled seams, a flue and a lightning rod.
    e, low, peak = 2.12, head + 0.16, 12.0 - 0.75
    part.hull("planks", [(x, y, low) for x in (-e, e) for y in (-e, e)] + [(x, y, low + 0.06) for x in (-e, e) for y in (-e, e)], 0)
    part.hull("roof", [(x * 1.02, y * 1.02, low + 0.06) for x in (-e, e) for y in (-e, e)] + [(0, 0, peak)], 0.008)
    tip = Vector((0, 0, peak))
    part.rods("roof", [((a * e * 1.02, b * e * 1.02, low + 0.08), tip, 0.04) for a, b in corners], 6)
    seams = []
    for i in range(1, 8):
        t = -1 + i / 4
        for a, b in ((t, -1), (t, 1), (-1, t), (1, t)):
            start = Vector((a * e, b * e, low + 0.07))
            # Up the slope until the hip.
            reach = 1 - abs(t)
            end = Vector((a * e if abs(b) == 1 and abs(a) != 1 else a * e * (1 - reach), b * e if abs(a) == 1 and abs(b) != 1 else b * e * (1 - reach), low + 0.07 + (peak - low) * reach))
            if reach > 0.02:
                seams.append((start, end, 0.018))
    part.rods("roof", seams, 5)
    part.rods("iron", [(tip - Vector((0, 0, 0.1)), tip + Vector((0, 0, 0.75)), 0.018, 0.006)], 6)
    part.lathe("zinc", (0.95, 0.75, low + 0.3), Z, [(0, 0.09), (1.05, 0.09), (1.05, 0.15), (1.2, 0.03), (1.2, 0)], 12)
    return part


BUILDS = {"lodge": lodge, "radio-mast": radio_mast, "hunting-stand": hunting_stand, "lookout": lookout}


def main():
    folder, only = arguments(__doc__)
    for name, build in BUILDS.items():
        if only is None or name in only:
            reset()
            export(OUT / f"{name}.glb", [finish_tiled(build(), folder)])


main()
