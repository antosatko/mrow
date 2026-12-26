"""Builds assets/hunters/mu6.glb: the tank's apprentice, a Škoda MU-6 on the
plates its designer shaped in Sprocket (`mu6_plates.json`, taken out of the
blueprint by `sprocket_plates.py`). Everything else is modelled here.

It copies the old sniper in all it can (docs/design/characters.md): the same
paint, still fresh, too many fir boughs, and one ring on its gun. But it has what the other lost: good eyes, a pair of trench glasses on
its roof. It carries pots of smoke and a stack of mines.

Front to +Y (the game's -Z), standing on the ground at height 0. The nodes are
named as in `blender_t17.py`, with six road wheels a side, four rollers, and the
sprocket at the front; `gameplay/hunters/tracks.rs` holds the same measures.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_mu6.py -- <texture folder>
"""

import json
import math
import random
import sys
from dataclasses import replace
from pathlib import Path

from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_battle import crater, dent, gouge  # noqa: E402
from blender_hunters import OUT, bough  # noqa: E402
from blender_kit import arguments, reset  # noqa: E402
from blender_ships import X, Y, Z, Fleet, new, rivets  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_tank import LOOKS as TANK, Skin, across, boughs, net, plates  # noqa: E402

PLATES = json.loads((Path(__file__).resolve().parent / "mu6_plates.json").read_text())
HATCH = PLATES["turret"][3]
# Its paint is the old one's, years younger.
YOUNG = {name: replace(look, peel=look.peel * 0.22, wear=0.7, scratches=0.4) for name, look in TANK.items() if look.peel}
TINTS = ("green", "earth", "ochre")
LOOKS = {
    **TANK,
    **YOUNG,
    # Mud reaches up to a height over each part's own origin: only the hull's
    # is near the ground.
    **{tint: replace(YOUNG[tint], mud=0.3) for tint in TINTS},
    **{"high-" + tint: replace(YOUNG[tint], mud=None) for tint in TINTS},
    # Glass that is still clear.
    "clear": Surface("concrete", (0.09, 0.15, 0.19), 0.35, rough=0.12, contrast=0.3, bump=0.05, grime=0.2),
    "scarf": Surface("canvas", (0.47, 0.1, 0.07), 0.2, contrast=1.3, rough=1.1),
}

# As in `blender_t17.py`. The blueprint has the road wheels further back, on
# arms; they are spread evenly between the wheels at the ends.
UP = 0.146
WHEELS, WHEEL = (1.085, 0.679, 0.288, -0.118, -0.509, -0.915), 0.15
SPROCKET, IDLER = (1.792, 0.623, 0.275), (-1.574, 0.326, 0.175)
ROLLERS, ROLLER = ((1.2, 0.75), (0.37, 0.652), (-0.46, 0.554), (-1.2, 0.467)), 0.075
TRACK, WIDE, PITCH, THICK = 0.8, 0.27, 0.1, 0.035
TURRET = Vector(PLATES["at"]["turret"]) + Z * UP
GUNS = Vector(PLATES["at"]["guns"])
# How high the barrel is over the pin its mount tips on.
BORE = 0.1155


def cast():
    """Closes what the blueprint has on one side only."""
    for plate in list(PLATES["hull"]):
        xs = [p[0] for p in plate["points"]]
        lids = len(plate["points"]) == 4 and min(p[2] for p in plate["points"]) > 1.1
        if max(xs) < -0.6 or (lids and max(xs) < 0):
            PLATES["hull"].append({**plate, "points": [[-x, y, z] for x, y, z in plate["points"]], "faces": [face[::-1] for face in plate["faces"]]})


def eye(part, at, way, radius):
    """A clean round lens in a hood."""
    way = Vector(way).normalized()
    part.lathe("dark", at - way * 0.05, way, [(0, radius * 0.7), (0.02, radius * 1.12), (0.085, radius * 1.16), (0.085, radius), (0.055, radius), (0.055, 0)], 22)
    part.lathe("clear", at + way * 0.004, way, [(0, radius * 0.99), (0.006, radius * 0.9), (0.02, radius * 0.45), (0.024, 0)], 22, smooth=80)


def machine_gun(part, at, way, long, radius):
    """A barrel in a jacket with holes, out of a ball in the plate."""
    way = Vector(way).normalized()
    up, right = across(way, Z)
    part.lathe("gun", at, way, [(0, radius), (long * 0.72, radius), (long * 0.74, radius * 0.5), (long * 0.94, radius * 0.5), (long * 0.95, radius * 0.85), (long, radius * 0.95), (long, radius * 0.35), (long * 0.9, radius * 0.35)], 14)
    rows = max(3, int(long * 0.6 / (radius * 1.9)))
    for i in range(rows):
        for k in range(5):
            a = math.tau * (k + 0.5 * (i % 2)) / 5
            out = up * math.cos(a) + right * math.sin(a)
            spot = at + way * (long * 0.1 + i * long * 0.6 / rows) + out * radius
            part.lathe("black", spot - out * 0.001, out, [(0, radius * 0.38), (0.002, radius * 0.38), (0.002, 0)], 7)


def hull():
    part, skin = new("hull", LOOKS), Skin(PLATES["hull"], UP)
    place = lambda x, y, z: Vector((x, y, z + UP))  # noqa: E731
    lots = random.Random(4)
    flank = lambda s, y, z: skin.flank(s, y, z + UP)  # noqa: E731
    # It has seen little yet: bumps from trees, and its first few hits.
    hits = [dent(*flank(1, 0.75, 0.93), 0.2, 0.03), dent(*flank(-1, -0.9, 0.95), 0.22, 0.03), gouge(*flank(1, -0.4, 0.9), (0, 1, 0.1), 0.35, 0.016), crater(*skin.cast(place(0.24, 6, 0.5), -Y), 0.03, 0.2)]
    hits += [crater(*flank(lots.choice((-1, 1)), lots.uniform(-1.2, 1.0), lots.uniform(0.82, 1.05)), lots.uniform(0.01, 0.015), 0.15) for _ in range(9)]
    plates(part, PLATES["hull"], UP, 23, hits)
    # Darkness behind the slits and the grille, and glass at the open port.
    part.box("pane", place(0, 1.33, 0.95), (1.1, 0.02, 0.2), 0.002)
    part.box("clear", place(0.25, 1.35, 0.97), (0.33, 0.012, 0.13), 0.002)
    part.box("pane", place(0, -1.5, 0.92), (1.25, 0.02, 0.36), 0.002)
    part.box("pane", place(0, -1.2, 1.06), (1.25, 0.8, 0.02), 0.002)
    # The two guns in the front plate.
    for x in (-0.14, 0.52):
        at = place(x, 1.42, 0.945)
        part.lathe("olive", at - Y * 0.03, Y, [(0, 0.085), (0.035, 0.08), (0.06, 0.06), (0.078, 0.03), (0.08, 0)], 18, smooth=70)
        machine_gun(part, at + Y * 0.03, Y, 0.42, 0.021)
    for s in (-1, 1):
        lamp = place(s * 0.52, 1.72, 0.86)
        part.rod("olive", lamp - Z * 0.16, lamp, 0.014)
        eye(part, lamp + Y * 0.03, Y, 0.062)
        at = place(s * 0.42, -1.72, 0.5)
        part.ring("iron", at, X, 0.045, 0.012, 14, 6)
        pipe = place(s * 0.66, -1.25, 1.0)
        part.lathe("patch", pipe, Vector((s * 0.4, -1, 0.35)), [(0, 0.04), (0.42, 0.038), (0.42, 0.027), (0.2, 0.027)], 12)
        rivets(part, "olive", [flank(s, y, 1.0) for y in (0.62, 0.42, 0.22, 0.02, -0.18, -0.38, -0.58)], 0.026)
        rivets(part, "olive", [flank(s, y, 0.79) for y in (0.62, 0.42, 0.22, 0.02, -0.18, -0.38, -0.58)], 0.026)
    # Mines stacked on its engine deck.
    deck = skin.top(0.3, -1.3)[0].z
    for k in range(4):
        at = Vector((0.36 + lots.uniform(-0.012, 0.012), -1.08, deck + 0.012 + 0.062 * k))
        part.lathe("olive", at, Z, [(0, 0.13), (0.012, 0.145), (0.04, 0.145), (0.052, 0.12), (0.052, 0.04), (0.06, 0.035), (0.06, 0)], 20)
    part.beams("dark", [(Vector((0.36, -1.24, deck + 0.262)), Vector((0.36, -0.92, deck + 0.262)), 0.035, 0.006, Z), *[(Vector((0.36, -1.08 + t * 0.16, deck)), Vector((0.36, -1.08 + t * 0.16, deck + 0.262)), 0.035, 0.006, Y) for t in (-1, 1)]])
    net(part, skin, ((-0.6, -0.1), (-1.3, -0.85)), 0.055)
    boughs(part, skin, ((-0.7, 0.75, (-0.7, 0.7, -0.5)), (0.72, 0.6, (0.8, 0.5, -0.5)), (0.8, -0.3, (1, -0.3, -0.5)), (-0.8, -0.35, (-1, -0.3, -0.5)), (-0.3, 1.85, (-0.1, 1, -0.5)), (-0.62, -1.3, (-0.6, -1, -0.3)), (0.66, -1.35, (0.6, -1, -0.3))), (0.5, 0.8))
    return part


def turret():
    part, skin = new("turret", LOOKS), Skin(PLATES["turret"])
    side = lambda s, y, z: skin.flank(s, y, z)  # noqa: E731
    lots = random.Random(6)
    hits = [gouge(*side(-1, 0.2, 0.36), (0, 1, 0.15), 0.3, 0.017), crater(*side(1, 0.1, 0.4), 0.026, 0.2), dent(*side(1, -0.3, 0.25), 0.16, 0.02)]
    hits += [crater(*side(lots.choice((-1, 1)), lots.uniform(-0.4, 0.4), lots.uniform(0.12, 0.52)), lots.uniform(0.009, 0.014), 0.15) for _ in range(8)]
    # The front hatch, a flat plate in the blueprint, stands ajar.
    fixed = [plate for plate in PLATES["turret"] if plate is not HATCH]
    plates(part, fixed, 0.0, 14, hits, "high-")
    hinge = Vector((0, min(y for _, y, _ in HATCH["points"]), max(z for *_, z in HATCH["points"])))
    tip = Matrix.Rotation(math.radians(26), 3, "X")
    lid = [Vector(p) - hinge for p in HATCH["points"]]
    part.hull("high-green", [hinge + tip @ (p + Z * up) for p in lid for up in (0.004, 0.028)], 0.004)
    long = max(p.y for p in lid)
    part.hull("black", [hinge + Vector((p.x * 0.93, p.y * 0.95 + 0.005, z)) for p in lid for z in (-0.035, -0.03)], 0.0)
    for s in (-1, 1):
        part.rod("iron", hinge + Vector((s * 0.3 - 0.06, 0, 0.012)), hinge + Vector((s * 0.3 + 0.06, 0, 0.012)), 0.016)
        # A stay holds it up.
        part.rod("iron", hinge + Vector((s * 0.36, long * 0.6, -0.02)), hinge + tip @ Vector((s * 0.36, long * 0.68, 0.004)), 0.008)
        grip = [hinge + tip @ Vector((s * 0.2 + x, long * 0.8, z)) for x, z in ((-0.05, 0.028), (-0.05, 0.055), (0.05, 0.055), (0.05, 0.028))]
        part.rods("iron", [(a, b, 0.008) for a, b in zip(grip, grip[1:])], 7)
    part.lathe("iron", (0, 0, -0.03), Z, [(0, 0.56), (0.03, 0.56), (0.03, 0)], 32)
    roof = skin.top(0, -0.2)[0].z
    # Its hatches, and rivets round the foot.
    for s in (-1, 1):
        part.beams("olive", [(Vector((s * 0.23 - 0.07, -0.09, roof + 0.012)), Vector((s * 0.23 + 0.07, -0.09, roof + 0.012)), 0.05, 0.022, Z)])
        part.rods("iron", [(Vector((s * 0.23, -0.32, roof + 0.03)), Vector((s * 0.23, -0.22, roof + 0.03)), 0.009)], 7)
    round_ = [skin.cast(Vector((math.sin(a) * 2, math.cos(a) * 2, 0.06)), Vector((-math.sin(a), -math.cos(a), 0))) for a in (math.tau * k / 22 for k in range(3, 20))]
    rivets(part, "olive", round_, 0.023)
    # Its eyes: trench glasses, wide apart, and nothing wrong with them.
    foot = Vector((-0.04, 0.12, roof))
    part.lathe("olive", foot, Z, [(0, 0.075), (0.03, 0.07), (0.05, 0.035), (0.14, 0.035), (0.14, 0)], 16)
    hub = foot + Z * 0.14
    part.rod("olive", hub - X * 0.075, hub + X * 0.075, 0.034, sides=14)
    for s in (-1, 1):
        low, high = hub + Vector((s * 0.06, 0, 0)), hub + Vector((s * 0.2, 0.0, 0.3))
        part.rod("olive", low, high, 0.036, 0.042, 14)
        part.ring("dark", low.lerp(high, 0.3), high - low, 0.04, 0.007, 16, 6)
        eye(part, high + Vector((0, 0.04, 0.03)), Y, 0.078)
        part.rod("dark", low - Y * 0.02, low - Vector((0, 0.1, 0.02)), 0.02, sides=10)
    # A gunner's glass in the left port, and the small gun in the right mount.
    at, out = skin.cast((-0.29, 5, 0.43), -Y)
    part.beams("clear", [(at - Z * 0.05, at + Z * 0.05, 0.05, 0.02, out)])
    at, out = skin.cast((0.33, 5, 0.27), -Y)
    part.lathe("olive", at - out * 0.02, out, [(0, 0.06), (0.035, 0.055), (0.06, 0.03), (0.062, 0)], 16, smooth=70)
    # Pots of smoke, three a side, that throw up and back.
    for s in (-1, 1):
        at, out = side(s, -0.38, 0.42)
        along = across(out, Y)[0]
        part.beams("iron", [(at - along * 0.16 + out * 0.02, at + along * 0.16 + out * 0.02, 0.05, 0.03, out)])
        for k in (-1, 0, 1):
            foot_ = at + along * 0.105 * k + out * 0.075 - Z * 0.03
            way = Vector((s * 0.45, -0.35, 1)).normalized()
            part.lathe("olive", foot_ - way * 0.07, way, [(0, 0.028), (0.01, 0.042), (0.19, 0.042), (0.2, 0.046), (0.215, 0.046), (0.215, 0.034), (0.08, 0.034), (0.08, 0)], 14)
    net(part, skin, ((-0.42, 0.42), (-0.5, -0.12)), 0.06)
    # As many boughs as the old one, on half the roof.
    boughs(part, skin, ((0.4, -0.3, (1, -0.5, -0.35)), (-0.42, -0.28, (-1, -0.5, -0.35)), (0.1, -0.5, (0.2, -1, -0.3)), (-0.2, -0.48, (-0.3, -1, -0.3)), (0.47, 0.1, (1, 0.3, -0.4)), (-0.47, 0.08, (-1, 0.3, -0.4))), (0.45, 0.7))
    return part


def guns():
    part = new("guns", LOOKS)
    plates(part, PLATES["guns"], 0.0, 5, kind="high-")
    # A heavy machine gun where the blueprint has a cannon, and its first ring.
    machine_gun(part, Vector((0, 0.5, BORE)), Y, 0.75, 0.034)
    part.lathe("faded", (0, 1.052, BORE), Y, [(0, 0.0175), (0, 0.0185), (0.03, 0.0185), (0.03, 0.0175), (0, 0.0175)], 18)
    # A scarf tied round it, its ends hanging.
    for k in range(3):
        part.lathe("scarf", (0, 0.565 + 0.026 * k, BORE), Vector((0.08 * (k - 1), 1, 0.1 * (-1) ** k)), [(0, 0.034), (0.004, 0.044), (0.026, 0.045), (0.03, 0.034)], 14)
    for x, long in ((-0.012, 0.24), (0.022, 0.17)):
        a = Vector((x, 0.595, BORE - 0.04))
        middle = a + Vector((x * 1.5, -0.02, -long * 0.5))
        part.beams("scarf", [(a, middle, 0.05, 0.006, Y), (middle, middle + Vector((x, 0.03, -long * 0.5)), 0.055, 0.006, Y)])
    bough(part, Vector((0, 0.72, BORE + 0.04)), Vector((0.5, 0.7, -0.15)), 0.42)
    return part


def road_wheel():
    """A small pair with a tyre each, seen from outside at +X."""
    part = new("wheel", LOOKS)
    r = WHEEL
    for x in (-0.055, 0.055):
        part.lathe("rubber", (x - 0.035, 0, 0), X, [(0, r - 0.032), (0, r - 0.006), (0.006, r), (0.064, r), (0.07, r - 0.006), (0.07, r - 0.032), (0, r - 0.032)], 26)
        part.lathe("wheel", (x - 0.03, 0, 0), X, [(0, r - 0.031), (0.06, r - 0.031), (0.06, r - 0.045), (0.035, r - 0.055), (0.03, 0.05), (0, 0.05)], 22)
    part.lathe("wheel", (-0.09, 0, 0), X, [(0, 0.045), (0.185, 0.045), (0.2, 0.03), (0.2, 0)], 14)
    part.bolts("wheel", (0.087, 0, 0), X, 0.07, 6, 0.008)
    return part


def idler():
    part = new("idler", LOOKS)
    r = IDLER[2]
    for x in (-0.055, 0.055):
        part.lathe("wheel", (x - 0.025, 0, 0), X, [(0, r - 0.03), (0, r), (0.05, r), (0.05, r - 0.03), (0.03, r - 0.045), (0.03, 0.04), (0, 0.04)], 24)
    part.lathe("wheel", (-0.1, 0, 0), X, [(0, 0.045), (0.2, 0.045), (0.215, 0.03), (0.215, 0)], 14)
    return part


def sprocket():
    part = new("sprocket", LOOKS)
    r = SPROCKET[2]
    part.lathe("wheel", (-0.09, 0, 0), X, [(0, 0.17), (0.18, 0.17), (0.2, 0.1), (0.21, 0)], 24)
    teeth = 17
    for x in (-0.085, 0.085):
        outline = []
        for i in range(teeth):
            for part_of, high in ((0.0, r - 0.028), (0.3, r - 0.024), (0.42, r + 0.018), (0.58, r + 0.018), (0.7, r - 0.024)):
                a = math.tau * (i + part_of) / teeth
                outline.append((high * math.cos(a), high * math.sin(a)))
        part.side("iron", outline, x - 0.01, x + 0.01, 0.0)
    part.bolts("wheel", (0.093, 0, 0), X, 0.2, 9, 0.01)
    return part


def roller():
    part = new("roller", LOOKS)
    for x in (-0.055, 0.055):
        part.lathe("rubber", (x - 0.03, 0, 0), X, [(0, ROLLER - 0.005), (0.005, ROLLER), (0.055, ROLLER), (0.06, ROLLER - 0.005), (0.06, 0.03), (0, 0.03), (0, ROLLER - 0.005)], 18)
    part.lathe("wheel", (-0.16, 0, 0), X, [(0, 0.03), (0.26, 0.03), (0.27, 0.02), (0.27, 0)], 10)
    return part


def link():
    """One link lying on the ground, its horn up, where the wheels run."""
    part = new("link", LOOKS)
    part.box("track", (0, 0, 0.019), (WIDE, PITCH - 0.013, 0.02), 0.003, segments=1)
    part.box("track", (0, 0, 0.005), (WIDE - 0.012, 0.024, 0.014), 0.002, segments=1)
    part.hull("track", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.012, -0.026, 0.027), (0.012, 0.026, 0.027), (0.007, -0.01, 0.068), (0.007, 0.01, 0.068))], 0.002)
    return part


def build(folder):
    cast()
    fleet = Fleet(folder)
    body, drum, gun, wheel, front, back, small, shoe = fleet.meshes([hull(), turret(), guns(), road_wheel(), sprocket(), idler(), roller(), link()], 1536, reach=0.2, samples=4)
    body = fleet.node("hull", body)
    drum = fleet.node("turret", drum, TURRET, 0, body)
    fleet.node("guns", gun, GUNS, 0, drum)
    for side, s in (("l", -1), ("r", 1)):
        turn = 0 if s > 0 else math.pi
        for i, y in enumerate(WHEELS):
            fleet.node(f"wheel-{side}{i}", wheel, (s * TRACK, y, WHEEL + THICK), turn, body)
        for i, (y, z) in enumerate(ROLLERS):
            fleet.node(f"roller-{side}{i}", small, (s * TRACK, y, z), turn, body)
        for name, mesh, (y, z, _) in (("sprocket", front, SPROCKET), ("idler", back, IDLER)):
            fleet.node(f"{name}-{side}", mesh, (s * TRACK, y, z), turn, body)
    fleet.node("link", shoe, (0, 0, 0), 0, body)
    fleet.write(OUT / "mu6.glb")


if __name__ == "__main__":
    textures, _ = arguments(__doc__)
    reset()
    build(textures)
