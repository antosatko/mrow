"""Builds the armoured train in assets/trains/ from scratch: a steam engine,
two turret cars, an assault car, an engineers' wagon and a flat wagon, after the Czechoslovak armoured
trains of the 1930s. The turret cars carry the turrets of tanks, a T-34's and a
KV-1's (`blender_soviet.py`), as Soviet trains did.

Each file is a set of named nodes, front to +Y (the game's -Z), standing on
the rails at height 0 with its middle at the origin. "hull" holds the rest.
Turning about their upright axis: "turret" and "mg-..." (any of them), and
"searchlight". Tilting about X: the "guns" and "mgs-..." under those, and the
"mortar". "vent-left" and "vent-right" swing up about Y and bare the engine's
glowing "core-..."; "hatch-left" and "hatch-right" swing out about Y over the
mortar. Their `OPEN` angles are in degrees.

`fits` holds the shape a tunnel leaves over one of its two tracks, by
`terrain/roads/tunnels.rs`; the script stops if anything reaches past it. The
turret's guns, held level, pass the walls and the other track's train only
within `ARC` degrees of straight ahead or astern.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_armoured_train.py -- <texture folder> [name,name,...]
"""

import json
import math
import struct
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_soviet as soviet  # noqa: E402
from blender_kit import arguments, reset  # noqa: E402
from blender_railway import bogie, ends  # noqa: E402
from blender_ships import PALETTE, X, Y, Z, Fleet, block, girdle, ladder, new, rivets, wires  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_yard import digits  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "trains"

# Lengths over the buffers, which `MAKE_UP` in `railways/armoured.rs` repeats.
LENGTH = {"flat": 8.5, "turret": 14.2, "assault": 14.2, "engine": 16.4, "engineers": 10.4}
# Half the breadth of the armour, and the heights of its foot, its knee,
# where it leans in, and its roof.
WIDE, FOOT, KNEE, ROOF = 1.5, 0.42, 2.12, 3.12
BROW = 1.16
OPEN = {"vent": 105, "hatch": 118}
ARC = 32

# A track's middle from the tunnel's, the rail heads over its floor, half the
# tunnel's breadth, its walls' height and its crown's; and room to spare.
TRACK, HEAD, HALF, SPRING, CROWN, SPARE = 2.1, 0.52, 6.5, 2.6, 6.0, 0.25


def plate(tint, **options):
    """Bare steel plate, rubbed bright at its edges and dirty in its corners."""
    return Surface("steel", tint, **{"tile": 1.7, "metallic": 0.7, "rough": 1.35, "contrast": 1.7, "bump": 1.0, "wear": 0.8, "bare": (0.62, 0.61, 0.59), "bare_metal": 0.9, "grime": 1.3, **options})


LOOKS = {
    **PALETTE,
    **soviet.LOOKS,
    "armour": plate((0.42, 0.425, 0.43)),
    "trim": plate((0.29, 0.29, 0.295), tile=0.9),
    "iron": Surface("steel", (0.19, 0.185, 0.18), 0.6, 0.6, 1.7, contrast=2.0),
    "zinc": Surface("steel", (0.4, 0.4, 0.39), 1.2, 0.55, 1.6, contrast=2.0),
    "grime": Surface("rust", (0.2, 0.165, 0.14), 1.1, 0.2, 1.4),
    "sand": Surface("canvas", (0.5, 0.43, 0.3), 0.35, contrast=1.3, wear=0.0, grime=1.0),
    "tarp": Surface("canvas", (0.25, 0.27, 0.18), 0.5, contrast=1.2, wear=0.0, grime=1.0),
    "coal": Surface("rust", (0.06, 0.06, 0.065), 0.5, 0.0, 0.9, bump=2.0),
    "stencil": Surface("paint", (0.7, 0.68, 0.6), 2.6, rough=4.0, chips=0.03, contrast=0.35),
    "band": Surface("paint", (0.72, 0.49, 0.08), 2.0, rough=2.4, chips=0.05, contrast=0.4, grime=1.0),
    "bottle": Surface("paint", (0.1, 0.22, 0.36), 2.0, rough=2.0, chips=0.04, contrast=0.4, grime=1.0),
    "ember": Surface("rust", (0.95, 0.4, 0.12), 0.6, 0.0, 1.0, contrast=2.2),
    "lens": Surface("concrete", (0.95, 0.93, 0.82), 0.5, rough=0.3, contrast=0.3, bump=0.1),
}
GLOW = {"ember": (1.0, 0.32, 0.06), "lens": (0.5, 0.47, 0.36)}


def fits(x, z):
    """Whether a tunnel leaves room at `x` beside and `z` over a track,
    whichever way round the train is and whichever track it is on."""
    across = (TRACK + abs(x) + SPARE) / HALF
    return across < 1 and z < SPRING + (CROWN - SPRING) * math.sqrt(1 - across * across) - HEAD - SPARE


# ---- Parts the cars share ----

def shell(part, y0, y1, nose=(0.0, 0.0), roof=ROOF, wide=WIDE, brow=BROW, foot=FOOT, plate=1.55):
    """An armoured body from `y0` to `y1`: upright to the knee, leaning in
    over it. `nose` is how far each end rakes back up to the roof."""
    low, high = y0 + nose[0], y1 - nose[1]
    part.hull("armour", [(s * wide, y, z) for s in (-1, 1) for y in (y0, y1) for z in (foot + 0.62, KNEE)] + [(s * (wide - 0.08), y, foot + 0.55) for s in (-1, 1) for y in (y0, y1)] + [(s * brow, y, roof) for s in (-1, 1) for y in (low, high)], 0.018)
    # Straps over the seams between plates, and their rivets.
    count = max(1, round((y1 - y0) / plate))
    slope = Vector((roof - KNEE, 0, wide - brow)).normalized()
    straps, heads = [], []
    for i in range(count + 1):
        y = y0 + 0.13 + (y1 - y0 - 0.26) * i / count
        t = min(max(low - y, y - high, 0) / max(nose[0], nose[1], 0.01), 1) if nose != (0, 0) else 0
        for s in (-1, 1):
            straps.append(((s * (wide + 0.004), y, foot + 0.64), (s * (wide + 0.004), y, KNEE), 0.1, 0.016, X))
            for e in (-0.09, 0.09):
                heads += [(Vector((s * (wide + 0.002), y + e, foot + 0.75 + 0.17 * k)), Vector((s, 0, 0))) for k in range(6)]
            if t < 0.02:
                out = Vector((s * slope.x, 0, slope.z))
                a, b = Vector((s * wide, y, KNEE)), Vector((s * brow, y, roof))
                straps.append((a + out * 0.004, b + out * 0.004, 0.1, 0.016, out))
                heads += [(a.lerp(b, (k + 0.6) / 6) + Y_(e) + out * 0.002, out) for k in range(6) for e in (-0.09, 0.09)]
    part.beams("trim", straps)
    for s in (-1, 1):
        n = int((y1 - y0) / 0.2)
        heads += [(Vector((s * (wide + 0.002), y0 + 0.1 + 0.2 * k, KNEE - 0.07)), Vector((s, 0, 0))) for k in range(n)]
    rivets(part, "trim", heads, 0.016)


def Y_(d):
    return Vector((0, d, 0))


def skirt(part, y0, y1, gaps=(), wide=WIDE, foot=FOOT):
    """Hanging plates that cover the wheels to their axles. `gaps` are the
    places of the hinges between them."""
    marks = [y0, *gaps, y1]
    for a, b in zip(marks, marks[1:]):
        for s in (-1, 1):
            part.box("armour", (s * (wide - 0.035), (a + b) / 2, foot + 0.36), (0.05, b - a - 0.03, 0.66), 0.012)
            part.rods("iron", [((s * (wide + 0.0), y, foot + 0.68), (s * (wide + 0.0), y + 0.22, foot + 0.68), 0.026) for y in (a + 0.12, b - 0.34)], 8)
            rivets(part, "trim", [(Vector((s * (wide - 0.01), y, foot + 0.12)), Vector((s, 0, 0))) for y in (a + 0.12, (a + b) / 2, b - 0.12)], 0.018)


def frame(part, half, floor=1.12):
    """What is under the armour: the frame, buffers and couplings."""
    ends(part, half, floor + 0.12)
    part.box("grime", (0, 0, floor - 0.08), (2.5, 2 * half - 0.2, 0.24), 0.02)
    part.box("grime", (0, 0, 0.72), (1.5, max(half - 3.2, 1.2), 0.5), 0.05)


def slit(part, at, out, wide=0.46):
    """A sight slit under a hinged shutter, on a wall facing `out`."""
    at, out = Vector(at), Vector(out).normalized()
    way = Z.cross(out).normalized()
    up = out.cross(way)
    part.beams("black", [(at - way * wide / 2 + out * 0.006, at + way * wide / 2 + out * 0.006, 0.075, 0.02, out)])
    part.beams("trim", [(at - way * (wide / 2 + 0.05) + up * 0.105 + out * 0.03, at + way * (wide / 2 + 0.05) + up * 0.105 + out * 0.03, 0.13, 0.03, out + up * 0.35)])
    part.rods("iron", [(at - way * wide / 2 + up * 0.17 + out * 0.02, at + way * wide / 2 + up * 0.17 + out * 0.02, 0.016)], 6)


def leaning(y, z, side, roof=ROOF, wide=WIDE, brow=BROW):
    """A place on the leaning upper side, and the way it faces."""
    t = (z - KNEE) / (roof - KNEE)
    return Vector((side * (wide + (brow - wide) * t), y, z)), Vector((side * (roof - KNEE), 0, wide - brow)).normalized()


def door(part, y, side, wide=0.72):
    x = side * (WIDE + 0.012)
    part.box("armour", (x, y, 1.62), (0.035, wide, 0.98), 0.014)
    part.rods("iron", [((x + side * 0.02, y - wide / 2 + 0.04, z), (x + side * 0.02, y - wide / 2 + 0.04, z + 0.16), 0.024) for z in (1.24, 1.86)] + [((x + side * 0.035, y + wide / 2 - 0.12, 1.5), (x + side * 0.035, y + wide / 2 - 0.12, 1.74), 0.016)], 8)
    slit(part, (x + side * 0.014, y, 1.88), (side, 0, 0), 0.26)
    part.rods("iron", [((side * (WIDE + 0.05), y + e * (wide / 2 + 0.09), 1.2), (side * (WIDE + 0.05), y + e * (wide / 2 + 0.09), 2.0), 0.015) for e in (-1, 1)], 6)
    # A step hung under it.
    part.beams("iron", [((side * 1.46, y - 0.24, 0.36), (side * 1.46, y + 0.24, 0.36), 0.16, 0.03)])
    part.rods("iron", [((side * 1.5, y + e * 0.23, 0.36), (side * 1.5, y + e * 0.23, 1.0), 0.014) for e in (-1, 1)], 6)


def ball_mount(part, at, out, gun=True):
    """A machine gun in a ball, fixed in a wall."""
    at, out = Vector(at), Vector(out).normalized()
    part.lathe("trim", at - out * 0.02, out, [(0, 0.24), (0.05, 0.23), (0.07, 0.17), (0.02, 0.15)], 18)
    part.lathe("iron", at - out * 0.06, out, [(0, 0.15), (0.09, 0.145), (0.15, 0.1), (0.18, 0)], 16)
    part.bolts("iron", at + out * 0.03, out, 0.2, 8, 0.016)
    if gun:
        part.lathe("gun", at + out * 0.08, out, [(0, 0.034), (0.3, 0.034), (0.31, 0.02), (0.4, 0.02), (0.4, 0.008), (0.36, 0.008)], 10)


def headlamps(part, y, way, z=1.5, x=1.0):
    for s in (-1, 1):
        at = Vector((s * x, y, z))
        part.lathe("black", at - Y * way * 0.02, Y * way, [(0, 0.06), (0.03, 0.14), (0.14, 0.15), (0.14, 0.135), (0.1, 0.13), (0.1, 0)], 16)
        # Blacked out but for a slot.
        part.lathe("black", at + Y * way * 0.105, Y * way, [(0, 0.132), (0.012, 0.13), (0.014, 0)], 16)
        part.beams("lens", [(at + Vector((-0.085, way * 0.122, 0)), at + Vector((0.085, way * 0.122, 0)), 0.035, 0.012, Y)])


def stowage(part, y, z, side):
    """A rolled tarpaulin on brackets along the roof's edge."""
    x = side * 0.92
    part.rod("tarp", (x, y - 0.7, z + 0.13), (x, y + 0.7, z + 0.13), 0.13, sides=12, bevel=0.03)
    part.beams("dark", [((x - 0.15, y + e, z + 0.02), (x + 0.15, y + e, z + 0.02), 0.05, 0.03) for e in (-0.45, 0.45)])
    for e in (-0.45, 0.45):
        part.ring("dark", (x, y + e, z + 0.13), Y, 0.134, 0.012, 14, 5)


def mg_turret():
    """A small turret with a sloped front; a pair of guns goes in it."""
    part = new("mg-turret", LOOKS)
    r = 0.55
    ring = [(math.cos(math.tau * i / 20), math.sin(math.tau * i / 20)) for i in range(20)]
    part.lathe("iron", (0, 0, 0), Z, [(0, r + 0.09), (0.05, r + 0.09), (0.07, r + 0.02), (0.07, 0)], 28)
    part.hull("armour", [(x * r, y * r, 0.05) for x, y in ring] + [(x * r * 0.86, y * r * 0.86 - 0.03, 0.62 - max(0, y) * 0.12) for x, y in ring], 0.02)
    girdle(part, "trim", (0, 0, 0.12), r - 0.005, 22, 0.013)
    part.box("dark", (0, r - 0.1, 0.33), (0.44, 0.14, 0.26), 0.025)
    part.lathe("trim", (0, -0.16, 0.6), Z, [(0, 0.2), (0.035, 0.2), (0.05, 0.17), (0.05, 0)], 18)
    part.rods("iron", [((-0.07, -0.16, 0.67), (0.07, -0.16, 0.67), 0.012)], 6)
    for s in (-1, 1):
        slit(part, (s * (r - 0.055), 0.0, 0.4), (s, 0, 0.18), 0.2)
    return part


def mg_guns():
    """Two water-cooled vz. 24s."""
    part = new("mgs", LOOKS)
    for s in (-1, 1):
        x = s * 0.11
        part.lathe("gun", (x, -0.02, 0), Y, [(0, 0.05), (0.03, 0.056), (0.52, 0.056), (0.55, 0.033), (0.61, 0.033), (0.63, 0.042), (0.7, 0.038), (0.7, 0.012), (0.62, 0.012)], 12)
    part.box("dark", (0, -0.12, 0), (0.36, 0.22, 0.17), 0.02)
    return part


MG_PIVOT = Vector((0, 0.42, 0.33))


# ---- The cars ----

def turret_car(tank, number):
    """A tank's turret ahead, a citadel with a small one behind it."""
    half = LENGTH["turret"] / 2 - 0.47
    part = new("hull", LOOKS)
    frame(part, half)
    for y in (-4.4, 4.4):
        bogie(part, y, 2.2, 0.46)
    shell(part, -half + 0.1, half - 0.1, (0.55, 0.9))
    skirt(part, -half + 0.25, half - 0.25, (-3.4, -0.1, 3.3))
    # The turret's barbette, and the citadel with its lookout.
    at = Vector((0, 2.0, ROOF - 0.03))
    part.lathe("trim", at, Z, [(0, 1.52), (0.05, 1.52), (0.12, 1.4), (0.16, 1.4), (0.16, 0)], 36, 0.008)
    girdle(part, "iron", at + Z * 0.06, 1.46, 32)
    block(part, "armour", [(-1.02, 1.0), (1.02, 1.0), (1.1, 0.6), (1.1, -1.5), (-1.1, -1.5), (-1.1, 0.6)], ROOF - 0.05, 3.62, (0, -2.0), 0.9, 0.018)
    for s in (-1, 1):
        for y in (-2.0, -2.9):
            slit(part, (s * 1.055, y, 3.42), (s, 0, 0.2), 0.42)
        slit(part, (s * 0.45, -1.015, 3.42), (0, 1, 0.15), 0.4)
        door(part, -2.2, s)
        door(part, 5.05, s, 0.66)
        for y in (0.2, 2.0, 3.8, -4.1, -5.3):
            slit(part, *leaning(y, 2.62, s))
        ball_mount(part, (s * WIDE, -4.6, 1.72), (s, 0, 0))
        ball_mount(part, (s * WIDE, 1.0, 1.72), (s, 0, 0))
        stowage(part, -5.0 if s > 0 else 5.0, ROOF, s)
        digits(part, "stencil", "31", (s * (WIDE + 0.018), 3.1, 1.72), (0, s, 0), 0.42)
    part.lathe("trim", (0, -2.55, 3.6), Z, [(0, 0.34), (0.2, 0.33), (0.26, 0.24), (0.28, 0)], 22)
    girdle(part, "iron", (0, -2.55, 3.68), 0.335, 16, 0.012)
    part.rods("black", [((0.335 * math.cos(a), -2.55 + 0.335 * math.sin(a), 3.72), (0.345 * math.cos(a), -2.55 + 0.345 * math.sin(a), 3.72), 0.03) for a in (math.tau * i / 8 for i in range(8))], 8)
    # A frame aerial round the citadel, as on wireless cars of the time.
    posts = [Vector((s * 1.0, y, 3.62)) for s, y in ((1, -1.2), (1, -3.3), (-1, -3.3), (-1, -1.2))]
    part.rods("zinc", [(p, p + Z * 0.42, 0.014) for p in posts] + [(a + Z * 0.42, b + Z * 0.42, 0.02) for a, b in zip(posts, posts[1:])], 8)
    ladder(part, (0.0, -half + 0.04, 1.25), (0.0, -half + 0.6, 3.1), 0.4)
    headlamps(part, half - 0.06, 1)
    headlamps(part, -half + 0.06, -1)
    turret, guns = soviet.TURRETS[tank](new, LOOKS, number)
    return part, turret, guns, at + Z * 0.16


def assault_car():
    """Machine guns on every side, and a mortar under split hatches."""
    half = LENGTH["assault"] / 2 - 0.47
    part = new("hull", LOOKS)
    frame(part, half)
    for y in (-4.4, 4.4):
        bogie(part, y, 2.2, 0.46)
    skirt(part, -half + 0.25, half - 0.25, (-3.4, 0.0, 3.4))
    # Two bodies with the mortar's pit between them.
    pit, wall = 1.15, 0.84
    shell(part, pit, half - 0.1, (0.0, 0.8))
    shell(part, -half + 0.1, -pit, (0.8, 0.0))
    for s in (-1, 1):
        part.hull("armour", [(s * x, y, z) for y in (-pit - 0.02, pit + 0.02) for x, z in ((WIDE, FOOT + 0.62), (WIDE, KNEE), (BROW, ROOF), (wall, ROOF), (wall, FOOT + 0.62))], 0.012)
        rivets(part, "trim", [(Vector((s * (WIDE + 0.002), y, z)), Vector((s, 0, 0))) for y in (-0.9, -0.3, 0.3, 0.9) for z in (1.2, KNEE - 0.07)])
        part.beams("dark", [((s * (wall + 0.03), -pit, ROOF + 0.02), (s * (wall + 0.03), pit, ROOF + 0.02), 0.1, 0.05)])
        part.beams("iron", [((s * (wall + 0.06), y - 0.12, ROOF + 0.06), (s * (wall + 0.06), y + 0.12, ROOF + 0.06), 0.09, 0.09) for y in (-0.75, 0.75)])
        # Shells in racks along the pit's walls.
        part.rods("trim", [((s * 0.74, -0.85 + 0.19 * k, 1.5), (s * 0.74, -0.85 + 0.19 * k, 1.95), 0.062, 0.03) for k in range(10)], 10)
        part.beams("wood", [((s * 0.74, -1.0, z), (s * 0.74, 1.0, z), 0.17, 0.04) for z in (1.48, 1.78)])
        for t in (-1, 1):
            door(part, t * 2.1, s)
            for y in (3.35, 4.75):
                ball_mount(part, (s * WIDE, t * y, 1.72), (s, 0, 0))
            for y in (1.7, 3.0, 5.4):
                slit(part, *leaning(t * y, 2.62, s))
        digits(part, "stencil", "32", (s * (WIDE + 0.018), 0.0, 1.66), (0, s, 0), 0.42)
    part.box("wood", (0, 0, 1.3), (2 * wall + 0.02, 2 * pit, 0.06), 0)
    for t in (-1, 1):
        ball_mount(part, (0.55, t * (half - 0.09), 1.8), (0, t, 0))
        ladder(part, (-0.55, t * (half - 0.04), 1.25), (-0.55, t * (half - 0.82), 3.12), 0.38)
        headlamps(part, t * (half - 0.06), t)
        part.lathe("trim", (0, t * 3.4, ROOF - 0.02), Z, [(0, 0.78), (0.05, 0.78), (0.1, 0.7), (0.1, 0)], 30)
        girdle(part, "iron", (0, t * 3.4, ROOF + 0.03), 0.74, 20, 0.013)
        stowage(part, t * 1.98, ROOF, t)
        # A periscope and two mushroom vents.
        part.rod("iron", (0.55 * t, t * 4.7, ROOF), (0.55 * t, t * 4.7, ROOF + 0.4), 0.05, sides=10)
        part.box("iron", (0.55 * t, t * 4.72, ROOF + 0.44), (0.14, 0.18, 0.12), 0.015)
        part.lathe("grey", (-0.5 * t, t * 4.8, ROOF), Z, [(0, 0.13), (0.14, 0.13), (0.16, 0.24), (0.22, 0.2), (0.25, 0)], 16)
    # The mortar, muzzle up, on a turning plate.
    part.lathe("iron", (0, 0, 1.33), Z, [(0, 0.62), (0.07, 0.62), (0.1, 0.5), (0.1, 0)], 28)
    part.beams("dark", [((s * 0.3, -0.05, 1.4), (s * 0.3, -0.05, 2.0), 0.4, 0.07, X) for s in (-1, 1)])
    mortar = new("mortar", LOOKS)
    mortar.lathe("gun", (0, 0, -0.42), Z, [(0, 0.1), (0.05, 0.19), (0.5, 0.2), (0.52, 0.165), (1.2, 0.15), (1.21, 0.18), (1.32, 0.18), (1.32, 0.115), (0.5, 0.115), (0.5, 0)], 22)
    mortar.rods("dark", [((-0.33, 0, 0), (0.33, 0, 0), 0.085)], 14)
    for s in (-1, 1):
        mortar.rods("zinc", [((s * 0.12, 0.2, -0.1), (s * 0.12, 0.2, 0.55), 0.04)], 10)
    hatches = []
    for s in (-1, 1):
        # Hinged at the origin, lying shut towards the middle.
        hatch = new("hatch", LOOKS)
        hatch.box("armour", (-s * 0.45, 0, 0.0), (0.88, 2 * pit - 0.04, 0.055), 0.014)
        hatch.beams("trim", [((-s * 0.06, y, 0.035), (-s * 0.84, y, 0.035), 0.09, 0.03) for y in (-0.75, 0.0, 0.75)])
        hatch.rods("iron", [((0, y - 0.1, 0), (0, y + 0.1, 0), 0.036) for y in (-0.45, 0.45)] + [((-s * 0.72, -0.35, 0.06), (-s * 0.72, -0.15, 0.06), 0.014)], 8)
        rivets(hatch, "trim", [(Vector((-s * x, y, 0.028)), Z) for x in (0.1, 0.8) for y in (-1.05, -0.4, 0.4, 1.05)])
        hatches.append(hatch)
    return part, mortar, hatches, Vector((0, -0.05, 1.98)), Vector((wall + 0.06, 0, ROOF + 0.1))


def steam_engine():
    """A tank engine under armour, its furnace behind vents on both sides."""
    half = LENGTH["engine"] / 2 - 0.47
    part = new("hull", LOOKS)
    ends(part, half, 1.24)
    part.box("grime", (0, 0, 1.0), (2.2, 2 * half - 0.2, 0.3), 0.02)
    # Four coupled axles with their rods, and a bogie under the bunker.
    wheel = 0.6
    drivers = [4.6 - 1.45 * i for i in range(4)]
    for y in drivers:
        part.rod("iron", (-0.95, y, wheel), (0.95, y, wheel), 0.1, sides=10)
        for s in (-1, 1):
            part.lathe("iron", (s * 0.6775, y, wheel), X * s, [(0, 0.2), (0, wheel + 0.03), (0.03, wheel + 0.03), (0.035, wheel), (0.14, wheel - 0.004), (0.14, wheel - 0.08), (0.09, wheel - 0.1), (0.09, 0.2), (0.17, 0.18), (0.17, 0)], 32, smooth=30)
            part.beams("iron", [((s * 0.8, y, wheel), (s * 0.8, y + 0.5 * math.cos(a), wheel + 0.5 * math.sin(a)), 0.07, 0.05, X) for a in (math.tau * k / 9 for k in range(9))])
            part.hull("dark", [(s * x, y + a * 0.24, wheel + b) for x in (0.79, 0.85) for a in (-1, 1) for b in (0.24, 0.46)], 0.01)
    for s in (-1, 1):
        part.beams("zinc", [((s * 0.95, drivers[-1], wheel - 0.26), (s * 0.95, drivers[0], wheel - 0.26), 0.13, 0.05, X), ((s * 1.03, drivers[1], wheel - 0.26), (s * 1.03, 6.1, wheel + 0.02), 0.12, 0.05, X)])
        part.rods("iron", [((s * 0.85, y, wheel - 0.26), (s * 1.06, y, wheel - 0.26), 0.06) for y in drivers], 10)
        part.lathe("black", (s * 1.08, 5.9, 0.66), Y, [(0, 0.24), (0.06, 0.29), (0.94, 0.29), (1.0, 0.24), (1.0, 0)], 20, 0.01)
    bogie(part, -5.0, 2.0, 0.46)
    # Bodies: over the boiler, the cab standing higher, the bunker behind.
    vents = (-0.35, 1.75)
    shell(part, vents[1], half - 0.12, (0.0, 1.25))
    shell(part, -2.95, vents[0])
    shell(part, -half + 0.12, -4.55, (0.5, 0.0), 2.86, brow=1.25)
    cab = 3.72
    part.hull("armour", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((WIDE, -2.95, FOOT + 0.62), (WIDE, -4.6, FOOT + 0.62), (WIDE, -2.95, KNEE + 0.3), (WIDE, -4.6, KNEE + 0.3), (1.1, -3.1, cab), (1.1, -4.5, cab))], 0.018)
    part.box("trim", (0, -3.8, cab + 0.02), (1.5, 0.9, 0.06), 0.015)
    skirt(part, 5.35, half - 0.3, (), WIDE, 0.62)
    skirt(part, -half + 0.3, -3.6, (-5.6,))
    for s in (-1, 1):
        # Over the wheels the armour stops higher, for the rods.
        part.box("armour", (s * (WIDE - 0.035), 0.88, 1.06), (0.05, 8.9, 0.32), 0.012)
        slit(part, (s * 1.36, -3.8, 2.98), (s * 1.0, 0, 0.32), 0.5)
        slit(part, (s * 0.55, -2.975, 3.35), (0, 1, 0.12), 0.46)
        slit(part, (s * 0.55, -4.565, 3.35), (0, -1, 0.12), 0.46)
        door(part, -3.78, s, 0.7)
        slit(part, *leaning(-1.6, 2.62, s))
        for y in (3.0, 4.6):
            slit(part, *leaning(y, 2.62, s), 0.36)
        digits(part, "stencil", "3", (s * (WIDE + 0.018), -5.9, 1.72), (0, s, 0), 0.5)
        # The furnace's alcove: posts, sill and the lintel the vent hangs on.
        part.hull("armour", [(s * x, y, z) for y in (vents[0] - 0.02, vents[1] + 0.02) for x, z in ((WIDE, 2.2), (BROW, ROOF), (0.4, ROOF), (0.4, 2.2))], 0.014)
        part.box("armour", (s * 1.2, (vents[0] + vents[1]) / 2, 1.13), (0.6, vents[1] - vents[0] + 0.04, 0.2), 0.012)
        part.beams("dark", [((s * 1.42, y, 1.2), (s * 1.42, y, 2.24), 0.1, 0.14, X) for y in (vents[0] + 0.05, vents[1] - 0.05)])
        part.rods("iron", [((s * (WIDE + 0.02), vents[0] + 0.1, 2.2), (s * (WIDE + 0.02), vents[1] - 0.1, 2.2), 0.03)], 10)
        # Sand pipes, a hose and handrails.
        part.rods("iron", [((s * (WIDE + 0.045), 2.3, 1.85), (s * (WIDE + 0.045), 6.5, 1.85), 0.016)], 6)
    part.box("grime", (0, 0.7, 1.75), (1.5, vents[1] - vents[0], 1.2), 0.02)
    # Chimney in an armoured collar, dome, whistle, steam pipes.
    part.lathe("trim", (0, 5.35, ROOF - 0.02), Z, [(0, 0.5), (0.62, 0.42), (0.62, 0.34), (0.1, 0.3)], 26)
    part.lathe("black", (0, 5.35, ROOF), Z, [(0, 0.29), (0.9, 0.27), (0.94, 0.34), (1.06, 0.34), (1.06, 0.24), (0.2, 0.22), (0.2, 0)], 26)
    part.lathe("trim", (0, 3.4, ROOF - 0.02), Z, [(0, 0.52), (0.06, 0.52), (0.1, 0.44), (0.42, 0.42), (0.58, 0.28), (0.62, 0)], 28)
    girdle(part, "iron", (0, 3.4, ROOF + 0.03), 0.48, 18, 0.013)
    part.box("armour", (0, 0.7, ROOF + 0.12), (1.3, 1.7, 0.26), 0.03, taper=0.86)
    part.beams("black", [((-0.45, 0.1 + 0.2 * k, ROOF + 0.262), (0.45, 0.1 + 0.2 * k, ROOF + 0.262), 0.09, 0.012) for k in range(7)])
    for s in (-1, 1):
        part.lathe("brass", (s * 0.24, -2.6, ROOF), Z, [(0, 0.03), (0.16, 0.03), (0.17, 0.06), (0.38, 0.06), (0.42, 0)], 12)
        part.cable("zinc", [(s * 0.5, 4.9, ROOF + 0.02), (s * 0.62, 4.2, ROOF + 0.14), (s * 0.62, 2.6, ROOF + 0.14), (s * 0.5, 1.7, ROOF + 0.02)], 0.055, 10, 5)
    # Coal, heaped in its bunker behind low plates.
    part.beams("trim", [((s * 1.02, -half + 0.75, 2.93), (s * 1.02, -4.6, 2.93), 0.05, 0.3) for s in (-1, 1)] + [((-1.02, -half + 0.75, 2.93), (1.02, -half + 0.75, 2.93), 0.05, 0.3)])
    heap = part.random
    for _ in range(110):
        x, y = heap.uniform(-0.88, 0.88), heap.uniform(-half + 0.92, -4.75)
        z = 2.86 + 0.24 * (1 - (x / 0.95) ** 2) * heap.uniform(0.5, 1)
        size = heap.uniform(0.08, 0.17)
        part.hull("coal", [(x + heap.uniform(-size, size), y + heap.uniform(-size, size), z + heap.uniform(-size, size) * 0.7) for _ in range(7)], 0)
    headlamps(part, half - 0.08, 1, 1.62)
    headlamps(part, -half + 0.08, -1, 1.62)
    part.lathe("black", (0, half - 0.75, 2.62), Y, [(0, 0.08), (0.08, 0.17), (0.3, 0.18), (0.3, 0.16), (0.24, 0.15), (0.24, 0)], 18)
    part.lathe("lens", (0, half - 0.53, 2.62), Y, [(0, 0.15), (0.03, 0.12), (0.045, 0)], 18)
    ladder(part, (-0.6, -half + 0.05, 1.25), (-0.6, -half + 0.45, 2.8), 0.38)
    # The furnace behind its louvres.
    cores, flaps = [], []
    long = vents[1] - vents[0] - 0.24
    for s in (-1, 1):
        core = new("core", LOOKS)
        core.box("ember", (0, 0, 0), (0.1, long, 0.9), 0.02)
        core.beams("grime", [((s * 0.07, -long / 2 + long * k / 7, -0.45), (s * 0.07, -long / 2 + long * k / 7, 0.45), 0.05, 0.06, X) for k in range(8)] + [((s * 0.08, -long / 2, z), (s * 0.08, long / 2, z), 0.05, 0.05, X) for z in (-0.2, 0.2)])
        cores.append(core)
        flap = new("vent", LOOKS)
        # Hinged along its upper edge; louvres let the glow through.
        flap.beams("trim", [((0, e * (long / 2 - 0.01), -0.02), (0, e * (long / 2 - 0.01), -0.96), 0.12, 0.05, X) for e in (-1, 1)] + [((0, -long / 2, z), (0, long / 2, z), 0.12, 0.05, X) for z in (-0.06, -0.92)])
        for k in range(7):
            flap.box("armour", (0, 0, -0.17 - 0.112 * k), (0.02, long - 0.1, 0.115), 0.004, (0, s * 0.62, 0))
        flap.rods("iron", [((s * 0.045, e * 0.5 - 0.1, -0.88), (s * 0.045, e * 0.5 + 0.1, -0.88), 0.015) for e in (-1, 1)], 6)
        flaps.append(flap)
    middle = (vents[0] + vents[1]) / 2
    return part, cores, flaps, Vector((1.26, middle, 1.72)), Vector((WIDE + 0.02, middle, 2.2))


def flat_wagon():
    """Pushed ahead to set off mines: a plough, sandbags, a gun and a lamp."""
    half = LENGTH["flat"] / 2 - 0.47
    part = new("hull", LOOKS)
    ends(part, half, 1.16)
    part.box("grime", (0, 0, 1.0), (2.5, 2 * half - 0.2, 0.22), 0.02)
    for s in (-1, 1):
        part.side("grime", [(-half + 0.3, 0.88), (half - 0.3, 0.88), (half - 1.2, 0.62), (-half + 1.2, 0.62)], s * 1.0 - 0.05, s * 1.0 + 0.05, 0.01)
    # Two axles in plain guards.
    for y in (-2.0, 2.0):
        part.rod("iron", (-0.95, y, 0.46), (0.95, y, 0.46), 0.09, sides=10)
        for s in (-1, 1):
            part.lathe("iron", (s * 0.6775, y, 0.46), X * s, [(0, 0.2), (0, 0.49), (0.03, 0.49), (0.035, 0.46), (0.14, 0.456), (0.14, 0.39), (0.08, 0.36), (0.08, 0.17), (0.18, 0.15), (0.18, 0)], 28, smooth=30)
            part.box("grime", (s * 1.02, y, 0.48), (0.2, 0.32, 0.34), 0.03)
            part.beams("grime", [((s * 1.02, y - 0.62 + 0.04 * k, 0.72 + 0.035 * k), (s * 1.02, y + 0.62 - 0.04 * k, 0.72 + 0.035 * k), 0.09, 0.03) for k in range(5)])
    floor = 1.2
    part.beams("wood", [((-1.42, -half + 0.12 + 0.2 * k, floor - 0.04), (1.42, -half + 0.12 + 0.2 * k, floor - 0.04), 0.19, 0.07) for k in range(int((2 * half - 0.2) / 0.2) + 1)])
    part.beams("dark", [((s * 1.44, -half + 0.05, floor - 0.06), (s * 1.44, half - 0.05, floor - 0.06), 0.08, 0.16) for s in (-1, 1)])
    # The plough, clear of the rails.
    tip, y0 = half + 0.34, half - 0.12
    for s in (-1, 1):
        part.hull("armour", [(0, tip, 0.1), (0, tip - 0.06, 0.1), (0, tip - 0.2, 0.98), (0, tip - 0.26, 0.98), (s * 1.42, y0 + 0.02, 0.1), (s * 1.42, y0 - 0.06, 0.1), (s * 1.46, y0 - 0.16, 0.98), (s * 1.46, y0 - 0.24, 0.98)], 0.012)
        rivets(part, "trim", [(Vector((s * t * 1.42, tip - 0.06 - t * (tip - y0 - 0.02), 0.75)), Vector((s * 0.3, 1, 0.1)).normalized()) for t in (0.15, 0.35, 0.55, 0.75, 0.92)], 0.02)
        part.rods("dark", [((s * 0.7, y0 - 0.5, 0.86), (s * 0.7, y0 + 0.1, 0.4), 0.045)], 8)
    # Sandbags round the gun, laid like bricks.
    bags = part.random
    nest = []
    for row in range(4):
        line = [(s * 1.12, 0.1 + 0.52 * k + 0.26 * (row % 2), 0) for s in (-1, 1) for k in range(5)] + [(-0.8 + 0.53 * k + 0.2 * (row % 2), 2.75, 1) for k in range(4)] + [(s * (0.86 - 0.0 * row), -0.12, 1) for s in (-1, 1)]
        nest += [(x, y, floor + 0.09 + 0.165 * row, across) for x, y, across in line if row < 3 or y > 0.6]
    for x, y, z, across in nest:
        a, b = (0.27, 0.15) if across else (0.15, 0.27)
        a, b = a * bags.uniform(0.93, 1.07), b * bags.uniform(0.93, 1.07)
        turn = bags.uniform(-0.09, 0.09)
        shape = []
        for h, k in ((-0.085, 0.86), (-0.03, 1.0), (0.04, 0.99), (0.09, 0.8)):
            for i in range(12):
                c, n = math.cos(math.tau * i / 12), math.sin(math.tau * i / 12)
                u, v = a * k * math.copysign(abs(c) ** 0.6, c), b * k * math.copysign(abs(n) ** 0.6, n)
                shape.append((x + u - v * turn, y + v + u * turn, z + h + 0.012 * bags.uniform(-1, 1)))
        part.hull("sand", shape, 0.02)
    # Spare rails, sleepers and tools behind.
    for k in range(3):
        x = -1.15 + 0.16 * k
        part.side("iron", [(-half + 0.25, floor + 0.0), (-0.45, floor + 0.0), (-0.45, floor + 0.03), (-half + 0.25, floor + 0.03)], x - 0.065, x + 0.065, 0.003)
        part.beams("iron", [((x, -half + 0.25, floor + 0.075), (x, -0.45, floor + 0.075), 0.02, 0.1), ((x, -half + 0.25, floor + 0.135), (x, -0.45, floor + 0.135), 0.066, 0.035)])
    for row in range(2):
        for k in range(4 - row):
            part.box("wood", (0.35 + 0.13 * row, -half + 0.62 + 0.3 * k + 0.13 * row, floor + 0.08 + 0.165 * row), (1.75, 0.25, 0.15), 0.012, (0, 0, bags.uniform(-0.03, 0.03)))
    part.box("trim", (0.75, -1.25, floor + 0.2), (0.9, 0.46, 0.4), 0.02)
    part.beams("dark", [((0.75 + e, -1.49, floor + 0.2), (0.75 + e, -1.01, floor + 0.2), 0.05, 0.42) for e in (-0.28, 0.28)])
    # Stakes with chains along the sides.
    for s in (-1, 1):
        spots = [Vector((s * 1.4, y, floor)) for y in (-half + 0.3, -2.4, -1.2, -0.35)]
        part.rods("trim", [(p, p + Z * 0.8, 0.026) for p in spots], 8)
        wires(part, [(a + Z * h, b + Z * h) for a, b in zip(spots, spots[1:]) for h in (0.4, 0.76)], 0.012, "iron")
        for y in (-3.2, 0.9):
            part.beams("stencil", [((s * 1.485, y - 0.18, floor - 0.06), (s * 1.485, y + 0.18, floor - 0.06), 0.07, 0.008, X)])
    headlamps(part, half + 0.0, 1, 1.42 - 0.06, 1.18)
    # Stands of the gun and the lamp.
    part.lathe("dark", (0, 1.3, floor), Z, [(0, 0.4), (0.05, 0.4), (0.07, 0.16), (0.5, 0.12), (0.52, 0.18), (0.56, 0.18), (0.56, 0)], 20)
    part.lathe("dark", (0.85, 3.2, floor), Z, [(0, 0.26), (0.04, 0.26), (0.06, 0.08), (0.62, 0.07), (0.64, 0.13), (0.68, 0.13), (0.68, 0)], 16)
    mount = new("mg", LOOKS)
    mount.lathe("iron", (0, 0, 0), Z, [(0, 0.17), (0.06, 0.16), (0.08, 0.08), (0.2, 0.07), (0.2, 0)], 16)
    for s in (-1, 1):
        # A shield in two leaves either side of the guns.
        mount.hull("armour", [(s * x, y, z) for x, y0_, y1_ in ((0.25, 0.42, 0.45), (0.72, 0.2, 0.23)) for y, z in ((y0_, 0.02), (y1_, 0.02), (y0_ - 0.12, 0.8), (y1_ - 0.12, 0.8))], 0.008)
        mount.beams("dark", [((s * 0.24, -0.02, 0.2), (s * 0.24, 0.0, 0.42), 0.16, 0.04, X), ((s * 0.24, 0.0, 0.16), (s * 0.45, 0.3, 0.2), 0.05, 0.04)])
    mount.hull("armour", [(s * 0.27, y, z) for s in (-1, 1) for y, z in ((0.33, 0.58), (0.36, 0.58), (0.3, 0.8), (0.33, 0.8))], 0.006)
    mount.rods("dark", [((-0.26, 0, 0.18), (0.26, 0, 0.18), 0.04)], 8)
    lamp, lens = new("searchlight", LOOKS), new("lens", LOOKS)
    lamp.beams("dark", [((s * 0.3, 0, 0.1), (s * 0.3, 0, 0.42), 0.09, 0.04, X) for s in (-1, 1)] + [((-0.32, 0, 0.1), (0.32, 0, 0.1), 0.1, 0.04), ((0, 0, 0), (0, 0, 0.1), 0.12, 0.12)])
    lamp.lathe("black", (0, -0.2, 0.42), Y, [(0, 0), (0, 0.17), (0.06, 0.24), (0.1, 0.26), (0.4, 0.26), (0.4, 0.28), (0.44, 0.28), (0.44, 0.25), (0.36, 0.25), (0.36, 0)], 24)
    lens.lathe("lens", (0, 0.17, 0.42), Y, [(0, 0.245), (0.02, 0.23), (0.035, 0.1), (0.04, 0)], 24)
    return part, mount, lamp, lens, Vector((0, 1.3, floor + 0.56)), Vector((0.85, 3.2, floor + 0.68))


def engineers_wagon():
    """A workshop: a cabin, and an open bench under a gantry with spare parts.
    It has no guns; yellow bands mark it."""
    half = LENGTH["engineers"] / 2 - 0.47
    part = new("hull", LOOKS)
    frame(part, half)
    for y in (-2.9, 2.9):
        bogie(part, y, 1.8, 0.46)
    skirt(part, -half + 0.25, half - 0.25, (0.0,))
    # The cabin fills the front, the bench the rear.
    wall, floor = 0.35, 1.24
    shell(part, wall, half - 0.1, (0.0, 0.7))
    part.beams("wood", [((-1.42, -half + 0.12 + 0.2 * k, floor - 0.04), (1.42, -half + 0.12 + 0.2 * k, floor - 0.04), 0.19, 0.07) for k in range(int((half + wall - 0.1) / 0.2) + 1)])
    for s in (-1, 1):
        door(part, 1.3, s)
        for y in (2.5, 3.7):
            slit(part, *leaning(y, 2.62, s))
        # Low sides, with bands that say what it is.
        part.box("armour", (s * 1.46, (wall - half) / 2, 1.52), (0.06, half + wall - 0.12, 0.62), 0.012)
        for k in range(7):
            y = -half + 0.5 + 0.68 * k
            part.beams("band", [((s * 1.496, y - 0.16, 1.26), (s * 1.496, y + 0.16, 1.78), 0.2, 0.012, X)])
        rivets(part, "trim", [(Vector((s * 1.492, -half + 0.16 + 0.4 * k, z)), Vector((s, 0, 0))) for k in range(12) for z in (1.23, 1.81)], 0.016)
        digits(part, "stencil", "40", (s * (WIDE + 0.018), 2.75, 1.72), (0, s, 0), 0.42)
        # Oxygen and gas for the torches.
        for k, look in enumerate(("bottle", "bottle", "red")):
            at = Vector((s * 1.22, 0.1 - 0.27 * k, floor))
            part.lathe(look, at, Z, [(0, 0.115), (1.05, 0.115), (1.17, 0.05), (1.22, 0.045), (1.22, 0.07), (1.3, 0.07), (1.3, 0)], 16)
        part.beams("dark", [((s * 1.09, 0.25, floor + 0.7), (s * 1.09, -0.6, floor + 0.7), 0.02, 0.07)])
    # The gantry over the bench, its trolley and hook.
    top = 3.02
    for y in (-half + 0.35, -0.75):
        for s in (-1, 1):
            part.beams("trim", [((s * 1.28, y, floor), (s * 1.02, y, top), 0.14, 0.12, Y), ((s * 1.2, y, 2.2), (s * 0.62, y, top), 0.08, 0.08, Y)])
        part.beams("trim", [((-1.1, y, top), (1.1, y, top), 0.14, 0.16)])
    part.beams("band", [((0, -half + 0.25, top - 0.1), (0, -0.65, top - 0.1), 0.2, 0.05), ((0, -half + 0.25, top + 0.08), (0, -0.65, top + 0.08), 0.2, 0.05)])
    part.beams("iron", [((0, -half + 0.25, top), (0, -0.65, top), 0.05, 0.18)])
    part.box("dark", (0, -2.3, top - 0.22), (0.34, 0.44, 0.2), 0.03)
    part.rods("iron", [((s * 0.06, -2.3, top - 0.3), (s * 0.06, -2.3, 2.34), 0.014) for s in (-1, 1)], 6)
    part.box("iron", (0, -2.3, 2.28), (0.2, 0.14, 0.18), 0.03)
    part.cable("iron", [(0, -2.3, 2.2), (0, -2.3, 2.1), (0.08, -2.3, 2.03), (0.02, -2.3, 1.95), (-0.07, -2.3, 2.0)], 0.022, 8, 5)
    # A gun barrel under it on trestles, half finished.
    for y in (-3.6, -1.5):
        part.beams("wood", [((s * 0.42, y, floor), (s * 0.12, y, 1.72), 0.12, 0.08) for s in (-1, 1)] + [((-0.32, y, 1.72), (0.32, y, 1.72), 0.14, 0.08)])
    part.lathe("gun", (0, -4.0, 1.86), Y, [(0, 0.05), (0, 0.1), (0.35, 0.1), (0.4, 0.075), (2.2, 0.095), (2.25, 0.13), (2.9, 0.14), (2.9, 0)], 20)
    # Plates against one side, wheels against the other, a bench with a vice.
    for k in range(4):
        part.beams("armour", [((-1.3 + 0.06 * k, -3.4 + 0.1 * k, floor + 0.42), (-1.3 + 0.06 * k, -1.7 + 0.1 * k, floor + 0.42), 0.03, 0.8)])
    for k in range(2):
        part.lathe("iron", (1.28 - 0.17 * k, -3.6 + 0.25 * k, floor + 0.42), X, [(0, 0.1), (0, 0.42), (0.1, 0.42), (0.1, 0.36), (0.05, 0.33), (0.05, 0.12), (0.12, 0.1), (0.12, 0)], 24)
    part.box("wood", (1.05, -1.75, floor + 0.72), (0.62, 1.3, 0.07), 0.01)
    part.beams("dark", [((1.05 + e * 0.24, -1.75 + t * 0.55, floor), (1.05 + e * 0.24, -1.75 + t * 0.55, floor + 0.7), 0.07, 0.07) for e in (-1, 1) for t in (-1, 1)])
    part.box("iron", (0.86, -1.4, floor + 0.84), (0.2, 0.14, 0.16), 0.015)
    part.rods("iron", [((0.66, -1.4, floor + 0.84), (1.0, -1.4, floor + 0.84), 0.02), ((0.67, -1.49, floor + 0.84), (0.67, -1.31, floor + 0.84), 0.012)], 8)
    part.box("red", (1.1, -2.1, floor + 0.86), (0.4, 0.22, 0.2), 0.02)
    # Lamps for work by night, and the chimney of the forge in the cabin.
    for s in (-1, 1):
        part.lathe("black", (s * 0.7, wall - 0.02, 2.82), -Y + Z * -0.5, [(0, 0.05), (0.05, 0.12), (0.13, 0.14), (0.13, 0.12), (0.1, 0)], 16)
        part.lathe("lens", (s * 0.7, wall - 0.11, 2.775), -Y + Z * -0.5, [(0, 0.115), (0.01, 0)], 16)
    part.lathe("grime", (-0.45, 3.1, ROOF - 0.03), Z, [(0, 0.2), (0.05, 0.2), (0.06, 0.12), (0.42, 0.11), (0.42, 0.17), (0.5, 0.15), (0.52, 0)], 18)
    stowage(part, 1.6, ROOF, 1)
    ladder(part, (0.0, half - 0.04, 1.25), (0.0, half - 0.7, 3.1), 0.4)
    headlamps(part, -half + 0.06, -1)
    return part


# ---- Writing them ----

def check(name, fleet):
    """Stops if a node, turned as it is when shut, reaches past a tunnel."""
    bpy.context.view_layer.update()
    worst, high, wide = 9.0, 0.0, 0.0
    for obj in fleet.nodes:
        for v in obj.data.vertices:
            at = obj.matrix_world @ v.co
            high, wide = max(high, at.z), max(wide, abs(at.x))
            assert fits(at.x, at.z), f"{name}: {obj.name} reaches {tuple(round(c, 2) for c in at)}"
            across = (TRACK + abs(at.x)) / HALF
            worst = min(worst, SPRING + (CROWN - SPRING) * math.sqrt(1 - across * across) - HEAD - at.z)
    guns = next((o for o in fleet.nodes if o.name == "guns"), None)
    if guns:
        mount = guns.parent
        for angle in (-ARC, ARC):
            mount.rotation_euler.z = math.radians(angle)
            bpy.context.view_layer.update()
            for at in (guns.matrix_world @ v.co for v in guns.data.vertices):
                # The other train is as wide as those that run now.
                assert fits(at.x, at.z) and abs(at.x) < 2 * TRACK - 1.45 - SPARE, f"{name}: the guns do not pass at {angle} degrees"
        mount.rotation_euler.z = 0
        bpy.context.view_layer.update()
    print(f"{name}: {high:.2f} m high, {2 * wide:.2f} m wide, {worst:.2f} m under the vault at the closest")


def light(path):
    """Makes the materials of `GLOW` shine; the exporter knows nothing of it."""
    raw = path.read_bytes()
    size = struct.unpack_from("<I", raw, 12)[0]
    document = json.loads(raw[20 : 20 + size])
    for material in document["materials"]:
        glow = GLOW.get(material["name"].split(".")[0])
        if glow:
            material["emissiveFactor"] = list(glow)
            material["emissiveTexture"] = dict(material["pbrMetallicRoughness"]["baseColorTexture"])
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    rest = raw[20 + size :]
    path.write_bytes(struct.pack("<4sII", b"glTF", 2, 20 + len(text) + len(rest)) + struct.pack("<II", len(text), 0x4E4F534A) + text + rest)


def finish(name, fleet):
    check(name, fleet)
    target = OUT / f"armoured-{name}.glb"
    fleet.write(target)
    light(target)


def small_turret(fleet, name, pot, twin, at, turn, hull):
    mount = fleet.node(f"mg-{name}", pot, at, turn, hull)
    fleet.node(f"mgs-{name}", twin, MG_PIVOT, 0, mount)


def build_turret(folder, name, tank, number):
    part, turret, guns, at = turret_car(tank, number)
    fleet = Fleet(folder)
    hull, drum, pair, pot, twin = fleet.meshes([part, turret, guns, mg_turret(), mg_guns()], 2048)
    hull = fleet.node("hull", hull)
    drum = fleet.node("turret", drum, at, 0, hull)
    fleet.node("guns", pair, soviet.PIVOT[tank], 0, drum)
    small_turret(fleet, "aft", pot, twin, (0, -4.85, ROOF - 0.01), math.pi, hull)
    finish(name, fleet)


def build_assault(folder):
    part, mortar, hatches, pivot, hinge = assault_car()
    fleet = Fleet(folder)
    hull, tube, left, right, pot, twin = fleet.meshes([part, mortar, *hatches, mg_turret(), mg_guns()], 2048)
    hull = fleet.node("hull", hull)
    fleet.node("mortar", tube, pivot, 0, hull)
    fleet.node("hatch-left", left, (-hinge.x, hinge.y, hinge.z), 0, hull)
    fleet.node("hatch-right", right, hinge, 0, hull)
    for end, t in (("fore", 1), ("aft", -1)):
        small_turret(fleet, end, pot, twin, (0, t * 3.4, ROOF + 0.08), 0 if t > 0 else math.pi, hull)
    finish("assault-car", fleet)


def build_engine(folder):
    part, cores, flaps, core, hinge = steam_engine()
    fleet = Fleet(folder)
    hull, *cores, left, right = fleet.meshes([part, *cores, *flaps], 2048)
    hull = fleet.node("hull", hull)
    for side, s, glow, flap in (("left", -1, cores[0], left), ("right", 1, cores[1], right)):
        fleet.node(f"core-{side}", glow, (s * core.x, core.y, core.z), 0, hull)
        fleet.node(f"vent-{side}", flap, (s * hinge.x, hinge.y, hinge.z), 0, hull)
    finish("engine", fleet)


def build_flat(folder):
    part, mount, lamp, lens, gun, stand = flat_wagon()
    fleet = Fleet(folder)
    hull, mount, twin, lamp = fleet.meshes([part, mount, mg_guns(), lamp], 2048)
    lens, = fleet.meshes([lens], 0)
    hull = fleet.node("hull", hull)
    mount = fleet.node("mg-fore", mount, gun, 0, hull)
    fleet.node("mgs-fore", twin, (0, 0.12, 0.36), 0, mount)
    lamp = fleet.node("searchlight", lamp, stand, 0, hull)
    fleet.node("searchlight-lens", lens, (0, 0, 0), 0, lamp)
    finish("flat-wagon", fleet)


def build_engineers(folder):
    fleet = Fleet(folder)
    hull, = fleet.meshes([engineers_wagon()], 2048)
    fleet.node("hull", hull)
    finish("engineers-wagon", fleet)


BUILDS = {"engineers-wagon": build_engineers, "engine": build_engine, "turret-car": lambda folder: build_turret(folder, "turret-car", "t34", "14"), "turret-car-kv": lambda folder: build_turret(folder, "turret-car-kv", "kv", "27"), "assault-car": build_assault, "flat-wagon": build_flat}


if __name__ == "__main__":
    textures, only = arguments(__doc__)
    for wanted, make in BUILDS.items():
        if only is None or wanted in only:
            reset()
            make(textures)
