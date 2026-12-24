"""Builds the ramp truck's ramp and trailer, and the parts of a race's gates,
in assets/props/ from scratch.

`ramp-truck` is one mesh in the frame of `ramp_trucks.rs`: the ramp's foot at
the origin, its lip along +Y (the game's -Z). The car drives on the collider
that file works out, so `RAMP`, `CURVE`, `DECK`, `TRAILER` and `WIDTH` must
keep the values there. The cab is `semi-truck.glb` (`blender_vehicles.py`).

`race-gate` holds, in the order `race/gates.rs` lists them: a post and its
light, a span of the beam and its light, and a stretch of the finish's
banner. A post stands on the origin with the course towards +X. The spans and
the banner are `SPAN` long, their middle at x = 0, at the height they hang.
The lights are drawn with the game's own materials.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_stunts.py -- <texture folder> [name,name,...]
"""

import math
import sys
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, arguments, export, finish_baked, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_wheels import dish, tyre  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def painted(tint, **options):
    return Surface("paint", tint, **{"tile": 1.4, "rough": 1.4, "chips": 0.35, "contrast": 0.7, "wear": 0.8, "bare": (0.42, 0.25, 0.15), "bare_metal": 0.2, "grime": 0.8, **options})


PALETTE = {
    "yellow": painted((0.86, 0.58, 0.07)),
    "white": painted((0.8, 0.79, 0.75)),
    "red": painted((0.58, 0.09, 0.06)),
    "chassis": painted((0.15, 0.17, 0.2)),
    "orange": painted((0.8, 0.31, 0.05)),
    "iron": Surface("steel", (0.24, 0.235, 0.23), 0.6, 0.6, 1.6, contrast=1.6, wear=0.6, bare=(0.4, 0.24, 0.15), bare_metal=0.2, grime=0.7),
    "steel": Surface("scratched", (0.55, 0.56, 0.57), 0.5, 0.95, 1.0, across=True),
    "alloy": Surface("scratched", (0.72, 0.73, 0.74), 0.4, 0.95, 0.9, grime=0.5, across=True),
    "planks": Surface("timber", (0.4, 0.31, 0.23), 1.1, contrast=1.3, wear=0.3, bare=(0.55, 0.46, 0.36), bare_metal=0.0),
    "rubber": Surface("rubber", (0.1, 0.095, 0.09), 0.4, 0.0, 1.2, grime=1.0),
    "black": Surface("rubber", (0.045, 0.045, 0.045), 0.3, 0.0, 1.1, grime=0.6),
    "dark": Surface("rubber", (0.03, 0.03, 0.03), 0.3, 0.0, 1.0),
    "lamp": Surface("rubber", (0.6, 0.06, 0.04), 0.3, 0.0, 0.35, contrast=0.2, bump=0.2, grime=0.3),
    "cloth-white": Surface("canvas", (0.88, 0.87, 0.84), 0.3, bump=1.2, grime=0.3),
    "cloth-black": Surface("canvas", (0.05, 0.05, 0.055), 0.3, bump=1.2, grime=0.2),
    "sack": Surface("canvas", (0.5, 0.44, 0.31), 0.25, bump=1.5, grime=0.9),
}

RAMP = (16.0, 4.4)  # length and lip height
CURVE = 2.6
DECK = 1.3
TRAILER = (10.0, 21.0)
WIDTH = 2.6


def top(y):
    return RAMP[1] * math.expm1(CURVE * y / RAMP[0]) / math.expm1(CURVE)


def ramp(part):
    half, long = WIDTH / 2, RAMP[0]
    steps = 40
    ys = [long * i / steps for i in range(steps + 1)]
    normal = lambda y: Vector((0, top(y - 0.05) - top(y + 0.05), 0.1)).normalized()
    on = lambda x, y, d=0.0: Vector((x, y, top(y))) + normal(y) * d
    under = lambda y, deep: (y, max(top(y) - deep, -0.05))
    # The plate the car drives on.
    part.side("yellow", [(y, top(y)) for y in ys] + [under(y, 0.07) for y in reversed(ys)], -half, half, 0)
    # Its edges, striped.
    stripe = 0.42
    count = round(long / stripe)
    for s in (-1, 1):
        x0, x1 = sorted((s * (half - 0.02), s * (half + 0.006)))
        for i in range(count):
            a, b = long * i / count, long * (i + 1) / count
            lean = 0.14
            surface = "black" if i % 2 else "yellow"
            outline = [(a, top(a) - 0.004), (b, top(b) - 0.004), under(min(b + lean, long), 0.22), under(min(a + lean, long), 0.22)]
            if outline[0][1] - outline[3][1] > 0.02:
                part.side(surface, outline, x0, x1, 0)
    # Cleats for grip and arrows up the middle, painted on.
    part.beams("steel", [(on(-half + 0.08, y, 0.004), on(half - 0.08, y, 0.004), 0.045, 0.012, normal(y)) for y in [0.35 + 0.5 * i for i in range(32)]])
    for y in (3.3, 6.3, 9.3, 12.3):
        for s in (-1, 1):
            part.beams("white", [(on(s * 0.75, y - 0.1, 0.004), on(-s * 0.04, y + 0.7, 0.004), 0.2, 0.012, normal(y + 0.3))])
    # Bearers under the plate.
    for x in (-half + 0.12, 0.0, half - 0.12):
        start = [y for y in ys if top(y) > 0.3]
        part.side("chassis", [(y, top(y) - 0.06) for y in start] + [under(y, 0.24) for y in reversed(start)], x - 0.05, x + 0.05, 0)
    # Frames from the ground, or the deck, up to them.
    frames = [4.0, 5.2, 6.4, 7.6, 8.8, 9.8, 11.0, 12.2, 13.4, 14.6, 15.8]
    floor = lambda y: 0.0 if y < TRAILER[0] else DECK
    uprights, braces = [], []
    for y in frames:
        for x in (-half + 0.12, half - 0.12):
            if top(y) - 0.2 > floor(y) + 0.1:
                uprights.append(((x, y, floor(y)), (x, y, top(y) - 0.2), 0.1, 0.1))
        if top(y) - floor(y) > 0.7:
            a, b = floor(y) + 0.1, top(y) - 0.32
            braces += [((-half + 0.12, y, a), (half - 0.12, y, b), 0.06, 0.04, Y), ((half - 0.12, y + 0.05, a), (-half + 0.12, y + 0.05, b), 0.06, 0.04, Y)]
    for a, b in zip(frames, frames[1:]):
        if floor(a) == floor(b) and top(a) - floor(a) > 0.55:
            braces += [((x, a, floor(a) + 0.06), (x, b, top(b) - 0.25), 0.07, 0.05, X) for x in (-half + 0.12, half - 0.12)]
    part.beams("chassis", uprights)
    part.beams("chassis", braces)
    # Skids along the ground, with feet.
    for x in (-half + 0.12, half - 0.12):
        part.box("chassis", (x, 6.0, 0.05), (0.16, 7.7, 0.12), 0.012)
        for y in (2.6, 5.8, 9.4):
            part.box("iron", (x, y, 0.02), (0.34, 0.4, 0.09), 0.015)
    # A lip rounded off in steel, and lamps on its corners.
    part.beams("steel", [((-half, long - 0.03, RAMP[1] - 0.05), (half, long - 0.03, RAMP[1] - 0.05), 0.09, 0.08)])
    for x in (-half + 0.25, half - 0.25):
        part.box("iron", (x, long + 0.03, RAMP[1] - 0.2), (0.2, 0.08, 0.14), 0.012)
        part.box("lamp", (x, long + 0.075, RAMP[1] - 0.2), (0.15, 0.03, 0.09), 0.01)


def trailer(part):
    half = WIDTH / 2
    back, front = TRAILER
    # A plank deck in a steel frame.
    rnd = part.random
    lanes = 9
    each = (WIDTH - 0.2) / lanes
    part.beams("planks", [((-half + 0.1 + each * (i + 0.5), back + 0.08, DECK - 0.04), (-half + 0.1 + each * (i + 0.5), front - 0.08, DECK - 0.04), each - 0.012, 0.06 + rnd.uniform(0, 0.006)) for i in range(lanes)])
    for s in (-1, 1):
        part.box("red", (s * (half - 0.05), (back + front) / 2, DECK - 0.1), (0.1, front - back, 0.2), 0.012)
        # The beams that carry it, shallower over the cab's coupling.
        part.side("chassis", [(back + 0.1, DECK - 0.07), (front - 0.1, DECK - 0.07), (front - 0.1, DECK - 0.3), (front - 2.0, DECK - 0.32), (front - 2.7, DECK - 0.6), (back + 4.2, DECK - 0.6), (back + 3.4, DECK - 0.36), (back + 0.1, DECK - 0.36)], s * 0.48 - 0.06, s * 0.48 + 0.06, 0.008)
        # Marker lamps and lashing hooks.
        for i in range(5):
            y = back + 1.0 + i * (front - back - 2) / 4
            part.box("lamp" if i in (0, 4) else "orange", (s * (half + 0.012), y, DECK - 0.1), (0.03, 0.12, 0.06), 0.006)
            part.rods("iron", [((s * (half + 0.01), y + 0.35, DECK - 0.17), (s * (half + 0.01), y + 0.5, DECK - 0.17), 0.014)], 6)
        # Landing legs.
        part.box("chassis", (s * 0.8, front - 3.4, 0.72), (0.15, 0.17, 0.9), 0.012)
        part.box("steel", (s * 0.8, front - 3.4, 0.28), (0.11, 0.12, 0.42), 0.008)
        part.box("iron", (s * 0.8, front - 3.4, 0.06), (0.3, 0.32, 0.05), 0.01)
        # A tool locker under each side.
        part.box("chassis", (s * 0.95, front - 5.2, 0.78), (0.5, 1.1, 0.5), 0.02)
        part.box("steel", (s * 1.21, front - 5.2, 0.84), (0.02, 0.16, 0.06), 0.006)
    part.beams("chassis", [((-half + 0.1, y, DECK - 0.15), (half - 0.1, y, DECK - 0.15), 0.1, 0.12) for y in [back + 0.5 + i for i in range(11) if back + 0.5 + i < front]])
    part.rods("iron", [((-0.8, front - 3.4, 0.95), (0.8, front - 3.4, 0.95), 0.03), ((0.0, front - 0.9, DECK - 0.42), (0.0, front - 0.9, DECK - 0.1), 0.05)], 8)
    # Two axles, double tyres under steel guards.
    for y in (back + 1.2, back + 2.5):
        part.rod("iron", (-1.0, y, 0.55), (1.0, y, 0.55), 0.065, sides=10)
        for s in (-1, 1):
            tyre(part, (s * 1.1, y, 0.55), s, 0.55, 0.3, 0.3, 22, 3, 0.02)
            dish(part, (s * 1.1, y, 0.55), s, 0.3, 0.3, "white", 8)
            part.lathe("rubber", (s * 0.77, y, 0.55), (s, 0, 0), [(-0.13, 0.3), (-0.13, 0.5), (-0.09, 0.545), (0.09, 0.545), (0.13, 0.5), (0.13, 0.3)], 28, smooth=50)
            part.side("iron", [(y - 0.45, 0.93), (y - 0.18, 0.87), (y + 0.18, 0.87), (y + 0.45, 0.93), (y + 0.42, 0.96), (y + 0.16, 0.9), (y - 0.16, 0.9), (y - 0.42, 0.96)], s * 0.48, s * 0.54, 0)
    # Rear bumper with lamps and a striped board.
    part.box("iron", (0, back + 0.1, 0.62), (2.2, 0.1, 0.14), 0.015)
    part.beams("iron", [((s * 0.6, back + 0.12, 0.62), (s * 0.6, back + 0.12, DECK - 0.1), 0.08, 0.08) for s in (-1, 1)])
    for s in (-1, 1):
        part.box("lamp", (s * 0.95, back + 0.035, 0.62), (0.24, 0.03, 0.09), 0.008)
    # A headboard, and the ballast that holds it all down.
    part.beams("red", [((-half + 0.1, front - 0.08, z), (half - 0.1, front - 0.08, z), 0.1, 0.06, Y) for z in (DECK + 0.1, DECK + 1.0)])
    part.beams("red", [((x, front - 0.08, DECK), (x, front - 0.08, DECK + 1.05), 0.08, 0.06, Y) for x in (-1.15, -0.4, 0.4, 1.15)])
    part.beams("steel", [((-1.1, front - 0.08, DECK + 0.2 + i * 0.1), (1.1, front - 0.08, DECK + 0.2 + i * 0.1), 0.05, 0.015, Y) for i in range(8)])
    for x in (-0.62, 0.62):
        for y in (front - 1.0, front - 2.2):
            part.box("iron", (x, y, DECK + 0.3), (1.05, 1.0, 0.56), 0.03)
            part.rods("steel", [((x - 0.2, y, DECK + 0.58), (x - 0.2, y, DECK + 0.66), 0.018), ((x + 0.2, y, DECK + 0.58), (x + 0.2, y, DECK + 0.66), 0.018), ((x - 0.2, y, DECK + 0.65), (x + 0.2, y, DECK + 0.65), 0.018)], 6)
        part.beams("orange", [((x, front - 0.4, DECK + 0.59), (x, front - 2.8, DECK + 0.59), 0.06, 0.012)])


def ramp_truck():
    part = Part("ramp-truck", PALETTE)
    part.vary = 0.12
    ramp(part)
    trailer(part)
    return [part]


HEIGHT = 5.6  # of the underside of the beam's truss
SPAN = 2.7


def truss(part, a, b, wide, deep, bays, side):
    """A square lattice girder from `a` to `b`: `wide` along `side`."""
    a, b, side = Vector(a), Vector(b), Vector(side)
    along = (b - a).normalized()
    up = along.cross(side)
    corner = lambda t, s, u: a.lerp(b, t) + side * s * wide / 2 + up * u * deep / 2
    around = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    part.rods("alloy", [(corner(0, *c), corner(1, *c), 0.028) for c in around], 8)
    lacing = []
    for i in range(bays):
        for k in range(4):
            c, d = around[k], around[(k + 1) % 4]
            if (i + k) % 2:
                c, d = d, c
            lacing.append((corner(i / bays, *c), corner((i + 1) / bays, *d), 0.013))
    part.rods("alloy", lacing, 5)


def race_gate():
    post, post_light, span, span_light, banner = (Part(name, PALETTE) for name in ("post", "post-light", "span", "span-light", "banner"))
    # A girder on a weighted plate; below that a leg into uneven ground.
    truss(post, (0, 0, 0.1), (0, 0, HEIGHT + 0.36), 0.34, 0.34, 15, X)
    post.box("iron", (0, 0, -0.95), (0.3, 0.3, 2.1), 0.02)
    post.box("iron", (0, 0, 0.08), (1.0, 1.0, 0.06), 0.012)
    for x, y, turn in ((-0.36, 0.1, 0.1), (-0.34, -0.32, 1.5), (-0.3, 0.38, 1.7), (0.0, -0.36, 0.1), (0.02, 0.38, 0.0)):
        post.box("sack", (x, y, 0.18), (0.27, 0.46, 0.15), 0.06, turn=(0, 0, turn), segments=3)
    # A padded sleeve at bumper height, striped.
    for i in range(4):
        post.box("cloth-white" if i % 2 else "orange", (0, 0, 0.55 + i * 0.3), (0.44, 0.44, 0.3), 0.03)
    post.box("iron", (0, 0, HEIGHT + 0.38), (0.42, 0.42, 0.04), 0.01)
    # Light bars up both faces and the inner side.
    for way in ((0, -1), (0, 1), (1, 0)):
        out = Vector((*way, 0))
        side = out.cross(Vector(Z))
        for low, high in ((1.85, 3.0), (3.15, 4.3), (4.45, 5.5)):
            post.beams("dark", [(out * 0.2 + Vector((0, 0, low - 0.04)), out * 0.2 + Vector((0, 0, high + 0.04)), 0.27, 0.05, out)])
            post_light.beams("dark", [(out * 0.225 + Vector((0, 0, low)), out * 0.225 + Vector((0, 0, high)), 0.19, 0.04, out)])
    # The beam's girder, with a lit board hung under it.
    half = SPAN / 2
    truss(span, (-half, 0, HEIGHT + 0.17), (half, 0, HEIGHT + 0.17), 0.3, 0.3, 6, Y)
    span.box("dark", (0, 0, HEIGHT - 0.29), (SPAN, 0.08, 0.56), 0)
    span.beams("alloy", [((-half, y, HEIGHT - z), (half, y, HEIGHT - z), 0.035, 0.05, Y) for y in (-0.055, 0.055) for z in (0.02, 0.56)])
    span.beams("alloy", [((x, y, HEIGHT - 0.56), (x, y, HEIGHT - 0.02), 0.03, 0.05, Y) for y in (-0.055, 0.055) for x in (-half + 0.015, half - 0.015)])
    span_light.box("dark", (0, 0, HEIGHT - 0.29), (SPAN - 0.1, 0.13, 0.46), 0)
    # The finish's cloth, four squares to a stretch and laced to the girder.
    square = SPAN / 4
    for column in range(4):
        for row in range(2):
            surface = "cloth-black" if (column + row) % 2 else "cloth-white"
            banner.beams(surface, [((-half + square * column, 0, HEIGHT - 0.42 - row * 0.7), (-half + square * (column + 1), 0, HEIGHT - 0.42 - row * 0.7), 0.7, 0.05, Y)])
        banner.rods("black", [((-half + square * (column + 0.5) + d, 0, HEIGHT - 0.1), (-half + square * (column + 0.5), 0, HEIGHT + 0.03), 0.01) for d in (-0.06, 0.06)], 5)
    banner.beams("alloy", [((-half, 0, HEIGHT - 1.49), (half, 0, HEIGHT - 1.49), 0.06, 0.06)])
    return [post, post_light, span, span_light, banner]


# name: (builder, texture size, reach of the grime)
PROPS = {"ramp-truck": (ramp_truck, 2048, 0.2), "race-gate": (race_gate, 1024, 0.12)}


def main():
    folder, only = arguments(__doc__)
    for name, (build, size, reach) in PROPS.items():
        if only is None or name in only:
            reset()
            export(OUT / f"{name}.glb", finish_baked(build(), folder, size, reach))


main()
