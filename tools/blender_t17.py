"""Builds assets/hunters/tank.glb: the sniper that hides in the woods, a Škoda
T-17 on the plates its designer shaped in Sprocket (`t17_plates.json`, taken out
of the blueprint by `sprocket_plates.py`). Everything else is modelled here,
where the blueprint has it: hatches, sights, exhausts, running gear.

It shows who the tank is (docs/design/characters.md): a gun far longer than the
hull with the rings of old kills, welded patches and faded paint from the war,
fir boughs to hide under, and big sights that are cracked, clouded or boarded
up, with a spare lens wired before the best of them like a pair of spectacles.

Front to +Y (the game's -Z), standing on the ground at height 0. "hull" holds
"turret" (turns about its upright axis) and in it "guns" (tilts about X);
"wheel-<l|r><0..3>" from the front, "roller-<l|r><0..2>", "idler-<l|r>" and
"sprocket-<l|r>" roll about X; and "link" is one link of the tracks lying on the
ground at the origin, `PITCH` long, which the game lays round the wheels
(`gameplay/hunters/tracks.rs`, which holds the same measures).

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_t17.py -- <texture folder>
"""

import json
import math
import random
import sys
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_battle import Hit, crater, dent, gouge, hole, strike  # noqa: E402
from blender_hunters import OUT, bough  # noqa: E402
from blender_kit import arguments, reset  # noqa: E402
from blender_ships import X, Y, Z, Fleet, new  # noqa: E402
from blender_soviet import grab  # noqa: E402
from blender_tank import LOOKS, Skin, across, boughs, glass, net, patch, plates, rounded, trunk  # noqa: E402

PLATES = json.loads((Path(__file__).resolve().parent / "t17_plates.json").read_text())
# The blueprint can only have flat facets: these nodes are castings.
CAST = ("turret", "guns")

# The hull's bottom stands this high. Then the places of the wheels' axles, how
# far ahead and up, and their radii without the track, as in the blueprint; the
# road wheels are on swing arms, 0.415 m ahead of where those are mounted.
UP = 0.445
WHEELS, WHEEL = (1.545, 0.391, -0.763, -1.917), 0.41
IDLER, SPROCKET = (2.313, 0.848, 0.275), (-2.754, 0.665, 0.3)
# Each midway between two road wheels, which then clear it however far they rise.
ROLLERS, ROLLER = ((0.968, 0.958), (-0.186, 0.924), (-1.34, 0.89)), 0.1
TRACK, WIDE, PITCH, THICK = 1.07, 0.45, 0.17, 0.06
TURRET = Vector(PLATES["at"]["turret"]) + Z * UP
GUNS = Vector(PLATES["at"]["guns"])
# The gun: its line beside the axis, where the barrel begins and ends.
SIDE, BREECH, MUZZLE = 0.0158, 0.171, 3.971
# The middle of the reflector's glass, on the guns; `LAMP` of
# `gameplay/hunters/reflector.rs` is the same place.
LAMP = Vector((-0.27, 0.56, 0.5))


# ---- Its parts ----

def hull():
    part, skin = new("hull", LOOKS), Skin(PLATES["hull"], UP)
    place = lambda x, y, z: Vector((x, y, z + UP))  # noqa: E731
    glacis = lambda x, z: skin.cast(place(x, 6, z), -Y)  # noqa: E731
    flank = lambda s, y, z: skin.flank(s, y, z + UP)  # noqa: E731
    lots = random.Random(5)
    # Shells: on the glacis, where it faced them, and on the flanks, where it
    # did not; one went through behind the last box.
    hits = [crater(*glacis(x, z), size) for x, z, size in ((0.22, 0.84, 0.062), (-0.72, 1.1, 0.075), (0.92, 1.14, 0.05), (0.08, 1.17, 0.045), (-0.98, 0.8, 0.055))]
    hits += [crater(*flank(s, y, z), size) for s, y, z, size in ((1, 0.72, 0.95, 0.055), (1, 0.55, 1.04, 0.042), (1, -1.6, 1.12, 0.06), (-1, 0.4, 0.93, 0.055), (-1, 0.95, 1.05, 0.04), (-1, -0.75, 1.1, 0.062))]
    hits += [hole(*flank(1, -2.1, 1.02), 0.045), hole(*flank(-1, -2.2, 1.12), 0.038)]
    hits += [gouge(*glacis(x, z), way, long, size) for x, z, way, long, size in ((0.62, 0.72, (0.5, 1, 0), 0.5, 0.034), (-0.42, 0.98, (-0.25, 1, 0), 0.42, 0.028), (0.4, 1.12, (0.9, 0.4, 0), 0.3, 0.024))]
    hits += [gouge(*flank(s, y, z), (0, 1, tilt), long, size) for s, y, z, tilt, long, size in ((1, 0.1, 0.92, 0.12, 0.7, 0.03), (-1, -0.2, 1.0, -0.08, 0.95, 0.034), (-1, -1.75, 0.95, 0.2, 0.45, 0.026), (1, -1.1, 0.95, -0.1, 0.5, 0.024))]
    # The boxes along its sides are thin, and have met many trees.
    hits += [dent(*flank(s, y, z), size, deep) for s, y, z, size, deep in ((1, 0.95, 1.05, 0.3, 0.05), (1, -1.35, 1.0, 0.34, 0.06), (1, -2.2, 1.08, 0.3, 0.045), (-1, 0.6, 1.0, 0.32, 0.055), (-1, -0.45, 1.05, 0.3, 0.06), (-1, -2.0, 1.0, 0.36, 0.07))]
    # Splinters and small arms.
    for _ in range(26):
        s = lots.choice((-1, 1))
        hits.append(crater(*flank(s, lots.gauss(-0.3 * s, 0.7), lots.uniform(0.86, 1.14)), lots.uniform(0.013, 0.022), 0.2))
    hits += [crater(*glacis(lots.gauss(-0.4, 0.4), lots.uniform(0.75, 1.15)), lots.uniform(0.014, 0.024), 0.2) for _ in range(14)]
    # Smoke of years about the exhausts.
    for s in (-1, 1):
        at, out = skin.cast(place(s * 0.597, -6, 1.12), Y)
        hits.append(Hit(at, out, 0.2, 0.0, bare=0.3, soot=0.95, spread=1.4))
    plates(part, PLATES["hull"], UP, 11, hits)
    # The driver's sight, its glass boarded up but for a slit.
    at = place(0, 1.3, 1.3)
    part.hull("olive", [at + Vector((s * x, y, z)) for s in (-1, 1) for x, y, z in ((0.17, -0.1, 0), (0.17, 0.1, 0), (0.14, -0.09, 0.11), (0.14, 0.07, 0.11))], 0.008)
    part.box("pane", at + Vector((0, 0.088, 0.055)), (0.24, 0.012, 0.06), 0.002)
    part.box("wood", at + Vector((0.055, 0.102, 0.052)), (0.13, 0.016, 0.1), 0.003, turn=(0, 0.12, 0))
    for s in (-1, 1):
        # A lamp, and tow eyes with shackles.
        lamp = place(s * 1.12, 2.1, 0.86)
        part.rod("olive", lamp - Z * 0.1, lamp + Z * 0.02, 0.018)
        part.lathe("olive", lamp + Vector((0, -0.05, 0.07)), Y, [(0, 0.03), (0.03, 0.08), (0.12, 0.09), (0.12, 0.078), (0.1, 0.078)], 18)
        if s < 0:
            glass(part, lamp + Vector((0, 0.045, 0.07)), Y, 0.077, 5)
        for y, z, t in ((2.4, 0.56, 1), (-3.12, 0.5, -1)):
            at, out = skin.cast(place(s * 0.58, y + t * 2, z), Vector((0, -t, 0)))
            part.box("olive", at + Y * t * 0.03, (0.05, 0.12, 0.13), 0.012)
            part.ring("iron", at + Vector((0, t * 0.1, -0.03)), X, 0.05, 0.016, 14, 6)
        # Exhausts under hoods, and the fans' caps on the deck.
        pipe, away = place(s * 0.597, -2.74, 1.1), Vector((0, -0.79, 0.61))
        part.lathe("iron", pipe - away * 0.05, away, [(0, 0.085), (0.22, 0.075), (0.22, 0.058), (0.05, 0.058)], 16)
        part.lathe("patch", pipe - away * 0.03, away, [(0, 0.13), (0.07, 0.12), (0.09, 0.085)], 16)
        spot, out = skin.top(s * 0.43, -2.13)
        part.lathe("olive", spot, out, [(0, 0.14), (0.04, 0.14), (0.075, 0.1), (0.085, 0)], 18)
        part.bolts("olive", spot + out * 0.004, out, 0.165, 8, 0.011)
        # Rails to climb on by, at the back.
        for z in (0.78, 1.1):
            a, out = skin.cast(place(s * 0.95, -6, z), Y)
            b, _ = skin.cast(place(s * 1.15, -6, z), Y)
            grab(part, a, b, out)
        # Straps on the boxes along its sides.
        for y in (0.79, 0.29, 0.123, -0.377, -0.544, -1.044, -1.197, -1.697, -1.865, -2.365):
            at, out = skin.flank(s, y, 1.2 + UP)
            part.beams("dark", [(at + out * 0.006 - Z * 0.1, at + out * 0.006 + Z * 0.02, 0.03, 0.012, out)])
            part.rods("iron", [(at + out * 0.016 - Y * 0.02 - Z * 0.09, at + out * 0.016 + Y * 0.02 - Z * 0.09, 0.009)], 6)
    # One box was shot away, and its place closed with raw plate.
    patch(part, skin, (5, -0.12, 1.06 + UP), -X, 0.6, 0.34, 0.05)
    # Struck, and patched, on the glacis and the flank.
    patch(part, skin, place(0.62, 6, 0.95), -Y, 0.34, 0.27, 0.35, "primer")
    patch(part, skin, (-5, -1.45, 1.1 + UP), X, 0.3, 0.26, -0.25)
    # Spare links on the glacis, as the blueprint has them, and at the back.
    for x in (-0.36, -0.1):
        for k in range(2):
            at, out = skin.cast(place(x, 6, 0.95 + 0.14 * k), -Y)
            a, b = across(out, Z)
            for piece in ((0.0, 0.215, 0.13, 0.03), (0.028, 0.04, 0.07, 0.05)):
                m = at + out * (0.02 + piece[0])
                part.beams("track", [(m - X * piece[1] / 2, m + X * piece[1] / 2, piece[2], piece[3], out)])
    # A trunk to climb out of mud with, across the back of the deck.
    deck = skin.top(0, -2.4)[0].z
    trunk(part, Vector((0, -2.5, deck + 0.2)), 2.5, 0.165)
    for x, way in ((0.8, (0.4, -1, 0.05)), (-0.75, (-0.5, -1, 0.05)), (0.1, (-0.1, -1, 0.1))):
        bough(part, Vector((x, -2.42, deck + 0.37)), way, 0.95)
    net(part, skin, ((-1.2, -0.35), (1.5, 2.45)))
    net(part, skin, ((0.35, 1.2), (-2.5, -1.75)))
    boughs(part, skin, ((-0.95, 1.75, (-0.4, 1, -0.45)), (0.95, 1.95, (0.5, 1, -0.45)), (0.45, 2.1, (0.1, 1, -0.5)), (1.2, 0.6, (1, 0.3, -0.7)), (-1.2, 0.2, (-1, -0.2, -0.7)), (1.2, -1.2, (1, -0.4, -0.6)), (-1.2, -1.6, (-1, -0.4, -0.6))))
    return part


def turret():
    part, skin = new("turret", LOOKS), Skin(PLATES["turret"])
    front = lambda x, z: skin.cast((x, 5, z), -Y)  # noqa: E731
    cheek = lambda s, y, z: skin.cast((s * 3, y, z), -X * s)  # noqa: E731
    lots = random.Random(8)
    hits = [crater(*front(x, z), size) for x, z, size in ((0.72, 0.3, 0.07), (-0.62, 0.45, 0.058), (-0.85, 0.22, 0.05), (0.98, 0.42, 0.042))]
    hits += [crater(*cheek(s, y, z), size) for s, y, z, size in ((-1, -0.15, 0.36, 0.075), (-1, 0.42, 0.2, 0.06), (-1, -0.7, 0.3, 0.05), (1, -0.35, 0.22, 0.062), (1, 0.55, 0.14, 0.045))]
    # The one that blinded it, across the brow beside the sights, and more
    # that slid off its round sides.
    hits += [gouge(*skin.top(0.72, 0.5), (0.35, -1, 0), 0.75, 0.036), gouge(*front(-0.4, 0.56), (-1, -0.5, 0.1), 0.45, 0.03)]
    hits += [gouge(*cheek(s, y, z), (0, 1, tilt), long, size) for s, y, z, tilt, long, size in ((-1, 0.1, 0.5, 0.1, 0.7, 0.033), (1, -0.75, 0.36, -0.12, 0.55, 0.03), (1, 0.35, 0.52, 0.05, 0.4, 0.026))]
    hits.append(hole(*cheek(1, -0.95, 0.2), 0.042))
    hits += [crater(*cheek(lots.choice((-1, 1)), lots.uniform(-0.9, 0.9), lots.uniform(0.08, 0.5)), lots.uniform(0.013, 0.024), 0.2) for _ in range(24)]
    hits += [crater(*front(lots.uniform(-0.95, 0.95), lots.uniform(0.1, 0.55)), lots.uniform(0.013, 0.024), 0.2) for _ in range(16)]
    plates(part, PLATES["turret"], 0.0, 9, hits, "cast-")
    part.lathe("iron", (0, 0, -0.03), Z, [(0, 0.86), (0.04, 0.86), (0.04, 0)], 40)
    # The cupola's hatch in two halves, and the blocks to see out by round it:
    # one boarded up, one gone milky, the rest dead.
    hub = Vector((-0.33 - 0.055, -0.145, 0.808))
    for s in (-1, 1):
        part.hull("green", [hub + Vector((s * 0.008 + s * 0.27 * math.sin(a), 0.27 * math.cos(a), z)) for a in (math.pi * k / 8 for k in range(9)) for z in (0, 0.028)], 0.006)
        part.rods("olive", [(hub + Vector((s * 0.29, -0.07, 0.02)), hub + Vector((s * 0.29, 0.07, 0.02)), 0.02), (hub + Vector((s * 0.09, -0.05, 0.055)), hub + Vector((s * 0.09, 0.05, 0.055)), 0.009)], 8)
    for i in range(6):
        way = Vector((math.sin(math.tau * i / 6 + 0.3), math.cos(math.tau * i / 6 + 0.3), 0))
        at, out = skin.cast(hub - Z * 0.09 + way * 2, -way)
        side = Z.cross(way)
        part.beams("olive", [(at - side * 0.1, at + side * 0.1, 0.085, 0.05, out)])
        part.beams("lens" if i == 1 else "pane", [(at - side * 0.075 + out * 0.024, at + side * 0.075 + out * 0.024, 0.045, 0.008, out)])
        if i in (0, 4):
            part.beams("wood", [(at - side * 0.1 + out * 0.034 + Z * 0.02, at + side * 0.1 + out * 0.034 - Z * 0.02, 0.05, 0.014, out)])
    # The gunner's periscope on its mast, whose glass is long smashed.
    at = Vector((0, 0.6, 0.76))
    part.box("olive", at, (0.1, 0.075, 0.1), 0.008)
    part.box("pane", at + Y * 0.036, (0.07, 0.012, 0.06), 0.002)
    part.beams("lens", [(at + Vector((-0.034, 0.043, -0.03)), at + Vector((-0.012, 0.043, 0.02)), 0.02, 0.004, Y), (at + Vector((0.03, 0.043, -0.03)), at + Vector((0.02, 0.043, 0.0)), 0.026, 0.004, Y)])
    # What it aims with now: a great telescope off some other gun, on
    # brackets, its lens cracked, with a second lens wired on before it.
    roof = skin.top(0.4, 0.42)[0].z
    line = Vector((0.4, 0, max(roof, skin.top(0.4, 0.0)[0].z) + 0.15))
    part.lathe("dark", line - Y * 0.42, Y, [(0, 0.045), (0.05, 0.062), (0.11, 0.062), (0.13, 0.05), (0.62, 0.056), (0.74, 0.115), (1.02, 0.122), (1.02, 0.106), (0.93, 0.106), (0.93, 0)], 26, 0.003)
    for y in (0.0, 0.52):
        part.ring("dark", line + Y * y, Y, 0.064 if y < 0.2 else 0.122, 0.011, 24, 6)
    glass(part, line + Y * 0.52, Y, 0.105, 9)
    part.lathe("lens", line - Y * 0.426, -Y, [(0, 0.036), (0.004, 0)], 14)
    for y in (-0.2, 0.14):
        foot, out = skin.top(0.4, y)
        part.hull("olive", [foot + Vector((s * x, t * 0.025, z)) for s in (-1, 1) for t in (-1, 1) for x, z in ((0.085, -0.03), (0.05, line.z - foot.z - 0.03))], 0.005)
        part.ring("olive", line + Y * y, Y, 0.066, 0.013, 20, 6)
        part.rods("iron", [(foot + Vector((s * 0.07, 0.03 * t, 0.0)), foot + Vector((s * 0.07, 0.03 * t, 0.03)), 0.012) for s in (-1, 1) for t in (-1, 1)], 6)
    front = line + Y * 0.74 + Z * 0.012
    part.ring("brass", front, Y, 0.118, 0.012, 28, 8)
    glass(part, front - Y * 0.006, Y, 0.112, 3)
    ends = [(front + Vector((0.122 * math.cos(a), 0, 0.122 * math.sin(a))), line + Vector((0.125 * math.cos(a), 0.45, 0.125 * math.sin(a)))) for a in (0.5, 2.6, 4.4)]
    part.rods("iron", [(a, b, 0.006) for a, b in ends], 6)
    for k in range(4):
        part.ring("iron", line + Y * (0.43 + 0.014 * k), Y, 0.124, 0.0045, 24, 5)
    # A hood of canvas over it, against the sun.
    part.hull("tarp", [line + Vector((0.14 * math.sin(a), y, 0.14 * math.cos(a) + 0.004)) for a in (-0.9, -0.45, 0, 0.45, 0.9) for y in (0.3, 0.6)] + [line + Vector((0.128 * math.sin(a), y, 0.128 * math.cos(a) + 0.004)) for a in (-0.9, 0.9) for y in (0.3, 0.6)], 0.004)
    # An aerial, bent; eyes to lift it by; bins at the back.
    at, out = skin.top(-0.7, -0.73)
    part.lathe("olive", at, Z, [(0, 0.045), (0.05, 0.04), (0.09, 0.02), (0.09, 0)], 12)
    part.rods("dark", [(at + Z * 0.08, at + Vector((-0.02, -0.12, 0.65)), 0.007, 0.005), (at + Vector((-0.02, -0.12, 0.65)), at + Vector((-0.12, -0.42, 1.05)), 0.005, 0.003)], 6)
    for x, y in ((0, -0.92), (-0.64, 1.0), (0.64, 1.0)):
        at, out = skin.top(x, y)
        part.ring("olive", at + out * 0.03, X if x == 0 else Vector((x, -0.6, 0)).normalized(), 0.05, 0.014, 14, 6)
    for s in (-1, 1):
        a, out = skin.flank(s, -0.25, 0.42)
        b, _ = skin.flank(s, -0.75, 0.42)
        grab(part, a, b, out)
    patch(part, skin, (3, 0.1, 0.34), -X, 0.33, 0.25, 0.2)
    patch(part, skin, (-0.5, -4, 0.42), Y, 0.3, 0.22, -0.3, "primer")
    # A solid shot that stuck fast.
    at, out = skin.cast((-3, -0.15, 0.36), X)
    line = (out + Vector((0, 0.5, 0.1))).normalized()
    part.lathe("iron", at - line * 0.06, line, [(0, 0.029), (0.125, 0.029), (0.13, 0.025), (0.13, 0.012), (0.1, 0.012), (0.1, 0)], 16)
    net(part, skin, ((-0.6, 0.6), (-1.15, -0.5)))
    boughs(part, skin, ((0.85, 0.1, (1, 0.2, -0.45)), (-0.9, 0.25, (-1, 0.1, -0.45)), (0.7, -0.7, (0.9, -0.6, -0.4)), (-0.6, -0.95, (-0.6, -1, -0.35)), (0.2, -1.0, (0.2, -1, -0.3))), (0.6, 0.95))
    return part


def guns():
    part = new("guns", LOOKS)
    skin = Skin(PLATES["guns"])
    front = lambda x, z: skin.cast((x, 5, z), -Y)  # noqa: E731
    hits = [crater(*front(-0.26, 0.1), 0.045), crater(*front(0.2, -0.16), 0.038), crater(*front(-0.12, -0.2), 0.022), crater(*front(-0.33, -0.05), 0.018), gouge(*front(-0.2, 0.2), (-1, 0, 0.35), 0.26, 0.024)]
    plates(part, PLATES["guns"], 0.0, 2, hits, "cast-")
    line = Vector((SIDE, 0, 0))
    long = MUZZLE - BREECH
    # As in the blueprint: 1.2 m that tapers, then 2.6 m straight; the bore.
    part.lathe("gun", line + Y * BREECH, Y, [(0, 0.1175), (0.5, 0.093), (1.2, 0.0575), (long - 0.16, 0.0575), (long - 0.15, 0.066), (long, 0.066), (long, 0.0375), (long - 0.7, 0.0375)], 24)
    # A ring of white for each kill, the oldest nearly gone, and rags round the
    # barrel to break its line.
    for k in range(7):
        part.lathe("faded", line + Y * (1.62 + 0.085 * k), Y, [(0, 0.0582), (0, 0.0592), (0.03, 0.0592), (0.03, 0.0582), (0, 0.0582)], 24)
    lots = part.random
    for from_, to in ((2.5, 2.95), (3.3, 3.52)):
        y = from_
        while y < to:
            part.lathe("net", line + Y * y, Vector((lots.uniform(-0.12, 0.12), 1, lots.uniform(-0.12, 0.12))), [(0, 0.058), (0.004, 0.067), (0.045, 0.069), (0.05, 0.058)], 14)
            y += 0.042
        for _ in range(3):
            a = line + Vector((lots.uniform(-0.04, 0.04), lots.uniform(from_, to), -0.05))
            part.beams("net", [(a, a + Vector((lots.uniform(-0.04, 0.04), lots.uniform(-0.06, 0.06), -lots.uniform(0.1, 0.22))), 0.04, 0.006, X)])
    # The machine gun beside it, out of the shield.
    part.lathe("olive", (0.235, 0.36, 0.0), Y, [(0, 0.06), (0.1, 0.055), (0.12, 0.03)], 12)
    part.lathe("gun", (0.235, 0.42, 0.0), Y, [(0, 0.022), (0.3, 0.022), (0.3, 0.009), (0.2, 0.009)], 10)
    bough(part, line + Vector((0, 1.0, 0.09)), Vector((-0.5, 0.8, -0.2)), 0.75)
    bough(part, line + Vector((0, 0.9, 0.09)), Vector((0.6, 0.6, -0.25)), 0.65)
    reflector(part, Skin(PLATES["guns"]))
    return part


def reflector(part, skin):
    """A searchlight with red glass on the mantlet, to see through smoke."""
    part.lathe("olive", LAMP - Y * 0.34, Y, [(0, 0), (0, 0.07), (0.03, 0.125), (0.12, 0.195), (0.2, 0.216), (0.35, 0.222), (0.35, 0.205), (0.325, 0.205), (0.325, 0)], 36, 0.003)
    glass(part, LAMP - Y * 0.016, Y, 0.205, 3, "red-lens")
    part.ring("iron", LAMP + Y * 0.008, Y, 0.215, 0.012, 36, 6)
    # Bars before the glass; ribs where it cools.
    part.rods("iron", [(LAMP + Vector((x, 0.028, -h)), LAMP + Vector((x, 0.028, h)), 0.006) for x, h in ((-0.1, 0.188), (0, 0.213), (0.1, 0.188))], 6)
    for k in range(3):
        part.ring("olive", LAMP - Y * (0.13 - 0.034 * k), Y, 0.219, 0.008, 36, 6)
    # Its fork, on a foot welded to the casting.
    foot, out = skin.cast(LAMP + Vector((0.08, -0.27, 2)), -Z)
    low = LAMP + Vector((0, -0.17, -0.255))
    part.hull("olive", [foot + Vector((s * 0.085, t * 0.05, -0.04)) for s in (-1, 1) for t in (-1, 1)] + [low + Vector((s * 0.065, t * 0.035, 0)) for s in (-1, 1) for t in (-1, 1)], 0.005)
    part.beams("olive", [(low - X * 0.247, low + X * 0.247, 0.06, 0.018, Z)] + [(low + X * s * 0.24, LAMP + Vector((s * 0.24, -0.17, 0.04)), 0.06, 0.016, X) for s in (-1, 1)])
    part.rods("iron", [(LAMP + Vector((s * 0.21, -0.17, 0)), LAMP + Vector((s * 0.272, -0.17, 0)), 0.024) for s in (-1, 1)], 8)
    # The cable, into the casting beside the gun.
    part.cable("rubber", [LAMP + Vector((0, -0.335, 0)), LAMP + Vector((0.04, -0.39, -0.06)), LAMP + Vector((0.12, -0.36, -0.2)), foot + Vector((0.1, -0.06, -0.03))], 0.014)


def road_wheel():
    """A pressed pair with a tyre each, seen from outside at +X."""
    part = new("wheel", LOOKS)
    r = WHEEL
    for x in (-0.1, 0.1):
        tyre = part.lathe("rubber", (x - 0.075, 0, 0), X, [(0, r - 0.07), (0, r - 0.012), (0.012, r), (0.138, r), (0.15, r - 0.012), (0.15, r - 0.07), (0, r - 0.07)], 36)
        # Pieces torn out of the tyre.
        for a, size in ((0.7 + x * 5, 0.045), (2.9 - x * 9, 0.032), (4.6 + x * 3, 0.055)):
            way = Vector((0, math.cos(a), math.sin(a)))
            strike(tyre, [Hit(way * (r - 0.004) + X * (x + (0.06 if x > 0 else -0.06)), way, size, size * 0.55, steep=2.0, bare=0.0)], 30)
        part.lathe("wheel", (x - 0.07, 0, 0), X, [(0, r - 0.068), (0.14, r - 0.068), (0.14, r - 0.1), (0.095, r - 0.125), (0.075, 0.13), (0, 0.13)], 30)
    out = 0.1 + 0.07
    part.lathe("wheel", (out - 0.07, 0, 0), X, [(0, 0.14), (0.06, 0.12), (0.085, 0.085), (0.095, 0)], 20)
    part.bolts("wheel", (out - 0.05, 0, 0), X, 0.165, 8, 0.014)
    part.bolts("wheel", (out - 0.022, 0, 0), X, 0.1, 5, 0.012)
    # Pressed ribs from the hub to the rim.
    part.beams("wheel", [(w * 0.14 + X * (out - 0.055), w * (r - 0.115) + X * (out - 0.035), 0.045, 0.024, X) for w in (Vector((0, math.cos(a), math.sin(a))) for a in (math.tau * i / 8 for i in range(8)))])
    return part


def idler():
    part = new("idler", LOOKS)
    r = IDLER[2]
    for x in (-0.1, 0.1):
        part.lathe("wheel", (x - 0.06, 0, 0), X, [(0, r - 0.05), (0, r), (0.12, r), (0.12, r - 0.05), (0.07, r - 0.075), (0.07, 0.06), (0, 0.06)], 28)
    part.lathe("wheel", (-0.17, 0, 0), X, [(0, 0.075), (0.34, 0.075), (0.37, 0.05), (0.37, 0)], 16)
    part.bolts("wheel", (0.11, 0, 0), X, 0.125, 6, 0.014)
    return part


def sprocket():
    """The drive wheel at the back: two toothed rings on a drum."""
    part = new("sprocket", LOOKS)
    r = SPROCKET[2]
    part.lathe("wheel", (-0.13, 0, 0), X, [(0, 0.2), (0.26, 0.2), (0.29, 0.12), (0.33, 0.1), (0.34, 0)], 26)
    teeth = 11
    for x in (-0.14, 0.14):
        outline = []
        for i in range(teeth):
            for part_of, high in ((0.0, r - 0.045), (0.3, r - 0.04), (0.42, r + 0.03), (0.58, r + 0.03), (0.7, r - 0.04)):
                a = math.tau * (i + part_of) / teeth
                outline.append((high * math.cos(a), high * math.sin(a)))
        part.side("iron", outline, x - 0.016, x + 0.016, 0.0)
    part.bolts("wheel", (0.156, 0, 0), X, 0.225, 11, 0.012)
    part.bolts("wheel", (0.155, 0, 0), X, 0.15, 8, 0.012)
    return part


def roller():
    part = new("roller", LOOKS)
    for x in (-0.095, 0.095):
        part.lathe("rubber", (x - 0.06, 0, 0), X, [(0, ROLLER - 0.008), (0.008, ROLLER), (0.112, ROLLER), (0.12, ROLLER - 0.008), (0.12, 0.05), (0, 0.05), (0, ROLLER - 0.008)], 20)
    part.lathe("wheel", (-0.3, 0, 0), X, [(0, 0.05), (0.47, 0.05), (0.49, 0.03), (0.49, 0)], 12)
    return part


def link():
    """One link lying on the ground, its horn up, where the wheels run."""
    part = new("link", LOOKS)
    part.box("track", (0, 0, 0.032), (WIDE, PITCH - 0.022, 0.034), 0.006, segments=1)
    part.box("track", (0, 0, 0.009), (WIDE - 0.02, 0.04, 0.026), 0.005, segments=1)
    for s in (-1, 1):
        part.box("track", (s * (WIDE / 2 - 0.02), 0, 0.014), (0.03, PITCH - 0.035, 0.028), 0.004, segments=1)
    part.hull("track", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.02, -0.045, 0.045), (0.02, 0.045, 0.045), (0.012, -0.018, 0.12), (0.012, 0.018, 0.12))], 0.004)
    for x in (-0.17, -0.06, 0.06, 0.17):
        part.rod("track", (x - 0.04, PITCH / 2, 0.032), (x + 0.04, PITCH / 2, 0.032), 0.02, sides=7)
    return part


def cast():
    """Rounds the castings, before anything is set on them."""
    for node in CAST:
        PLATES[node] = [rounded(plate) for plate in PLATES[node]]


def build(folder):
    cast()
    fleet = Fleet(folder)
    body, drum, gun, wheel, front, back, small, shoe = fleet.meshes([hull(), turret(), guns(), road_wheel(), idler(), sprocket(), roller(), link()], 2048, samples=4)
    body = fleet.node("hull", body)
    drum = fleet.node("turret", drum, TURRET, 0, body)
    fleet.node("guns", gun, GUNS, 0, drum)
    for side, s in (("l", -1), ("r", 1)):
        turn = 0 if s > 0 else math.pi
        for i, y in enumerate(WHEELS):
            fleet.node(f"wheel-{side}{i}", wheel, (s * TRACK, y, WHEEL + THICK), turn, body)
        for i, (y, z) in enumerate(ROLLERS):
            fleet.node(f"roller-{side}{i}", small, (s * TRACK, y, z), turn, body)
        for name, mesh, (y, z, _) in (("idler", front, IDLER), ("sprocket", back, SPROCKET)):
            fleet.node(f"{name}-{side}", mesh, (s * TRACK, y, z), turn, body)
    fleet.node("link", shoe, (0, 0, 0), 0, body)
    fleet.write(OUT / "tank.glb")


if __name__ == "__main__":
    textures, _ = arguments(__doc__)
    reset()
    build(textures)
