"""Builds assets/ships/omd.glb from scratch: the wooden gunboats OMd 1 and
OMd 2 of the Czechoslovak navy, 21 m long, after photographs of OMd 2 from
the 1920s. Built as torpedo recovery boats, they took a mountain gun at each
end.

The file is a set of named nodes, bow to +Y (the game's -Z), waterline at
height 0. "gun-fore", "gun-aft", "mg-fore" and "mg-aft" turn about their
upright axis; the barrels under each tilt about X. "number-1" and "number-2"
are the names on the bow, of which a boat shows one.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_omd.py -- <texture folder>
"""

import math
import sys
from pathlib import Path

import bmesh
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import arguments, reset  # noqa: E402
from blender_ships import PALETTE, SHIPS, X, Y, Z, Fleet, Hull, block, bollards, buoy, flag, girdle, ladder, new, port, rail, rivets, wires  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

LOOKS = {
    **PALETTE,
    "planks": Surface("hull-planks", (0.29, 0.31, 0.31)),
    "laid": Surface("deck-planks", (0.45, 0.4, 0.33)),
    "cabin": Surface("boards", (0.33, 0.35, 0.35), 1.5, contrast=0.55, rough=0.95, wear=0.7, bare=(0.47, 0.42, 0.35), bare_metal=0.0, grime=0.8),
}
HULL_LOOKS = ("planks", "laid", "wood")

WIDE = [(0, 0.06), (1, 0.62), (3, 1.32), (6, 1.8), (9, 1.98), (13, 1.95), (17, 1.68), (21, 1.0)]
WATER = [(0, 0.03), (1, 0.34), (3, 0.95), (6, 1.55), (9, 1.82), (13, 1.82), (17, 1.5), (21, 0.8)]
KEEL = [(0, -0.5), (0.8, -0.85), (3, -1.0), (13, -0.95), (18, -0.6), (21, -0.3)]
MAIN = Hull(21.0, WIDE, WATER, KEEL, [(0, 1.8), (4, 1.52), (9, 1.25), (14, 1.12), (21, 1.08)], [(0, 1.86), (4, 1.58), (9, 1.31), (14, 1.18), (21, 1.14)])
LOW = Hull(21.0, [(d, w * 0.985) for d, w in WIDE], WATER, KEEL, [(0, 0.72), (21, 0.66)], [(0, 0.86), (21, 0.82)])
# Where the deck steps down to the stern.
STEP = 17.9
GUNS, MGS = (3.2, 19.3), (8.6, 14.9)
# Height of the cabin's roof over the water, and of a pedestal over its deck.
ROOF, PEDESTAL = 2.62, 0.72


def pedestal(part, at):
    part.lathe("dark", at, Z, [(0, 0.46), (0.05, 0.46), (0.05, 0.33), (PEDESTAL - 0.12, 0.33), (PEDESTAL - 0.1, 0.38), (PEDESTAL - 0.01, 0.38), (PEDESTAL - 0.01, 0)], 24, 0.006)
    girdle(part, "dark", at + Z * 0.12, 0.33, 18)
    girdle(part, "dark", at + Z * (PEDESTAL - 0.18), 0.33, 18)
    part.bolts("dark", at + Z * 0.05, Z, 0.4, 10, 0.022)


def carriage():
    """The turning part of the mountain gun's mounting."""
    part = new("gun", LOOKS)
    part.lathe("gun", (0, 0, 0), Z, [(0, 0.34), (0.05, 0.34), (0.08, 0.2), (0.2, 0.15)], 20)
    for s in (-1, 1):
        part.side("dark", [(-0.24, 0.06), (0.22, 0.06), (0.1, 0.6), (-0.1, 0.6)], s * 0.19 - 0.02, s * 0.19 + 0.02, 0.006)
        part.lathe("gun", (s * 0.17, 0, BARREL.z), X * s, [(0, 0.07), (0.08, 0.07), (0.08, 0)], 14)
    # Laying wheels, and the gunner's seat.
    for at, axis in (((-0.3, -0.15, 0.35), X), ((0.3, -0.2, 0.3), X)):
        part.ring("gun", at, axis, 0.13, 0.014, 18, 6)
        part.rods("gun", [(Vector(at) - Z * 0.13, Vector(at) + Z * 0.13, 0.01), (Vector(at) - Y * 0.13, Vector(at) + Y * 0.13, 0.01), ((0.2 * (1 if at[0] > 0 else -1), at[1], at[2]), at, 0.018)], 6)
    part.rods("dark", [((-0.2, -0.2, 0.1), (-0.42, -0.72, 0.12), 0.025), ((-0.42, -0.72, 0.12), (-0.42, -0.72, 0.3), 0.02)], 6)
    part.lathe("wood", (-0.42, -0.72, 0.3), Z, [(0, 0.15), (0.03, 0.16), (0.04, 0)], 14)
    return part


BARREL = Vector((0, 0, 0.55))


def barrel():
    """The short 75 mm barrel over its recoil gear."""
    part = new("barrel", LOOKS)
    part.lathe("gun", (0, -0.42, 0.05), Y, [(0, 0.1), (0.3, 0.1), (0.32, 0.092), (0.95, 0.075), (1.3, 0.066), (1.32, 0.08), (1.42, 0.08), (1.42, 0.0385), (0.9, 0.0385)], 20)
    part.box("gun", (0, -0.5, 0.05), (0.27, 0.26, 0.27), 0.02)
    part.rods("gun", [((0.13, -0.5, 0.08), (0.27, -0.5, 0.12), 0.014)], 6)
    part.box("dark", (0, 0.12, -0.1), (0.25, 1.05, 0.16), 0.03)
    part.lathe("dark", (0, 0.6, -0.1), Y, [(0, 0.07), (0.1, 0.07), (0.12, 0.05), (0.12, 0)], 14)
    part.box("dark", (-0.2, -0.12, 0.2), (0.07, 0.2, 0.12), 0.01)
    part.lathe("dark", (-0.2, -0.3, 0.3), Y, [(0, 0.03), (0.4, 0.024), (0.4, 0)], 10)
    return part


def mg_post():
    """A pintle for a water-cooled Schwarzlose."""
    part = new("mg", LOOKS)
    part.lathe("dark", (0, 0, 0), Z, [(0, 0.2), (0.03, 0.2), (0.05, 0.05), (0.8, 0.04), (0.8, 0)], 14)
    part.beams("dark", [((s * 0.08, 0, 0.76), (s * 0.08, 0, 0.95), 0.08, 0.02, X) for s in (-1, 1)] + [((-0.09, 0, 0.77), (0.09, 0, 0.77), 0.08, 0.04)])
    return part


def mg_gun():
    part = new("mg-gun", LOOKS)
    part.box("dark", (0, -0.15, 0), (0.12, 0.42, 0.17), 0.015)
    part.lathe("gun", (0, 0.05, 0.01), Y, [(0, 0.055), (0.42, 0.055), (0.45, 0.03), (0.5, 0.03), (0.6, 0.05), (0.6, 0.012), (0.5, 0.012)], 14)
    part.rods("dark", [((s * 0.1, -0.4, 0.07), (s * 0.1, -0.4, -0.08), 0.016) for s in (-1, 1)] + [((-0.1, -0.38, 0), (0.1, -0.38, 0), 0.012)], 6)
    part.box("dark", (0.17, -0.1, -0.03), (0.2, 0.2, 0.2), 0.01)
    return part


def cabin(part):
    """The long cabin: a rounded steel front, a boxed middle with round
    lights, the wheelhouse, and a lower part behind with square windows."""
    y, deck = MAIN.y, 1.15

    def shell(surface, rows, bevel=0.03):
        """Between frames of (d, half breadth, top)."""
        for (d0, w0, t0), (d1, w1, t1) in zip(rows, rows[1:]):
            points = []
            for d, w, t in ((d0, w0, t0), (d1, w1, t1)):
                points += [(s * w * a, y(d), b) for s in (-1, 1) for a, b in ((1, deck - 0.1), (1, t - (t - deck) * 0.28), (0.86, t - (t - deck) * 0.06), (0.4, t))]
            part.hull(surface, points, bevel)

    # The steel front rises out of the deck like a turtle's back.
    bm, rows, count = bmesh.new(), [], 12
    for i in range(15):
        a = math.pi / 2 * i / 14
        d, w = 4.7 + 2.68 * (1 - math.cos(a)), 0.12 + 1.2 * math.sin(a) ** 0.7
        foot, top = 1.3, 1.5 + (ROOF - 1.52) * math.sin(a) ** 0.9
        ring = []
        for k in range(count + 1):
            t = math.pi * k / count
            c, n = math.cos(t), math.sin(t)
            ring.append((math.copysign(abs(c) ** 0.45, c) * w, y(d), foot + (top - foot) * n ** 0.6))
        rows.append([bm.verts.new(p) for p in ring])
    for a, b in zip(rows, rows[1:]):
        for k in range(count):
            bm.faces.new((a[k], a[k + 1], b[k + 1], b[k]))
    for row in (rows[0], rows[-1]):
        bm.faces.new(row)
    part._add(bm, "grey", smooth=50)
    for d, w in ((6.0, 1.09), (7.25, 1.323)):
        for s in (-1, 1):
            rivets(part, "grey", [(Vector((s * w, y(d), 1.45 + 0.09 * k)), X * s) for k in range(6)], 0.015)
    shell("cabin", [(7.35, 1.32, ROOF), (13.0, 1.38, ROOF)], 0.02)
    shell("cabin", [(14.35, 1.32, 2.3), (17.4, 1.12, 2.2)], 0.02)
    for s in (-1, 1):
        for d in (8.1, 9.3, 10.5, 11.7):
            port(part, (s * 1.375, y(d), 1.95), X * s, 0.13)
        for d in (15.0, 15.9, 16.7):
            w = 1.32 - 0.2 * (d - 14.35) / 3.05
            part.box("wood", (s * w, y(d), 1.76), (0.05, 0.56, 0.42), 0.01)
            part.box("pane", (s * (w + 0.012), y(d), 1.76), (0.05, 0.46, 0.32), 0.004)
        # Handrails along the roof.
        run = [Vector((s * 1.08, y(d), ROOF + 0.12)) for d in (7.6, 8.8, 10.0, 11.0)]
        part.rods("grey", [(a, b, 0.018) for a, b in zip(run, run[1:])] + [(a, a - Z * 0.2, 0.014) for a in run], 6)
        ladder(part, (s * 1.44, y(12.6), 1.2), (s * 1.44, y(12.6), 2.6), 0.36, Y)
    part.beams("wood", [((s * 1.37, y(7.4), 2.33), (s * 1.42, y(13.0), 2.33), 0.05, 0.06) for s in (-1, 1)])
    # The wheelhouse, armoured, with slits.
    house = [(-0.72, 0.68), (0.72, 0.68), (0.98, 0.35), (0.98, -0.68), (-0.98, -0.68), (-0.98, 0.35)]
    middle = (0, y(13.65))
    block(part, "dark", house, deck - 0.1, 3.3, middle, 0.94, 0.02)
    block(part, "dark", house, 3.28, 3.34, middle, 0.98, 0.01)
    for x in (-0.34, 0.34):
        part.box("pane", (x, y(13.65) + 0.652, 3.02), (0.42, 0.03, 0.13), 0.004)
    for s in (-1, 1):
        part.box("pane", (s * 0.93, y(13.65) - 0.1, 3.02), (0.03, 0.42, 0.13), 0.004)
        part.box("grey", (s * 0.97, y(13.8), 2.1), (0.05, 0.6, 1.5), 0.015)
    # Before it the lookout's stand, screened with canvas.
    low = [(-1.05, 0.72), (1.05, 0.72), (1.05, -0.72), (-1.05, -0.72)]
    posts = []
    for (ax, ay), (bx, by) in zip(low, low[1:] + low[:1]):
        a, b = Vector((ax, y(12.05) + ay, ROOF)), Vector((bx, y(12.05) + by, ROOF))
        inward = Vector((0, y(12.05), ROOF))
        a2, b2 = (inward + (p - inward) * 0.84 + Z * 1.12 for p in (a, b))
        out = (b - a).cross(Z).normalized() * 0.014
        part.hull("canvas", [p + e for p in (a, b, a2, b2) for e in (out, -out)], 0)
        posts += [(a, a2 + Z * 0.05, 0.022), (a2, b2, 0.02)]
    part.rods("wood", posts, 7)
    part.lathe("grey", (0.62, y(11.7), ROOF), Z, [(0, 0.05), (1.3, 0.04)], 10)
    part.lathe("black", (0.62, y(11.7) - 0.14, ROOF + 1.46), Y, [(0, 0), (0, 0.13), (0.08, 0.18), (0.3, 0.18), (0.3, 0.15), (0.26, 0.15), (0.26, 0)], 18)
    # The engine's exhaust and a hatch on the after roof.
    part.lathe("dark", (-0.7, y(14.8), 2.2), Z, [(0, 0.11), (0.6, 0.11), (0.6, 0.085), (0.1, 0.085)], 12)
    part.box("wood", (0, y(16.4), 2.27), (0.9, 0.9, 0.1), 0.02)
    for s in (-1, 1):
        buoy(part, (s * 1.02, y(13.15) - 0.02, 2.75), X * s, 0.3)


def build(folder):
    fleet = Fleet(folder)
    part = new("hull", LOOKS)
    MAIN.loft(part, 0, STEP, HULL_LOOKS)
    LOW.loft(part, STEP, 21, HULL_LOOKS)
    cabin(part)
    for hull, d0, d1 in ((MAIN, 0.1, STEP), (LOW, STEP, 21)):
        for s in (-1, 1):
            run = [hull.skin(d0 + (d1 - d0) * i / 24, hull.deck(d0 + (d1 - d0) * i / 24) - 0.03, s, 0.02) for i in range(25)]
            part.rods("wood", [(a, b, 0.05) for a, b in zip(run, run[1:])], 8)
    stands = [MAIN.on(GUNS[0], 0), LOW.on(GUNS[1], 0)]
    for at in stands:
        pedestal(part, at)
    # Bow: bowsprit, anchor, bollards, jackstaff.
    stem = MAIN.on(0, 0, 0.12)
    part.beams("wood", [(stem - Y * 1.2, stem + Y * 0.75, 0.16, 0.14)])
    ring = stem + Vector((0, 0.65, -0.1))
    wires(part, [(ring, ring - Z * 0.35), (ring, stem - Y * 0.9)], 0.016)
    crown = ring + Vector((0, -0.25, -0.95))
    part.rods("dark", [(ring - Z * 0.35, crown, 0.03), (ring + Vector((-0.3, 0, -0.42)), ring + Vector((0.3, 0, -0.42)), 0.022)], 8)
    for s in (-1, 1):
        tip = crown + Vector((0, s * 0.36, 0.26))
        part.cable("dark", [crown, crown + Vector((0, s * 0.24, 0.04)), tip], 0.03, 6, 4)
        part.hull("dark", [tip + Z * 0.12, tip + X * 0.07, tip - X * 0.07, tip + Y * s * 0.05], 0.004)
        bollards(part, MAIN.on(1.7, s * 0.55))
        bollards(part, LOW.on(20.2, s * 0.75))
        rail(part, [MAIN.on(d, s * (MAIN.deck_half(d) - 0.1)) for d in (13.4, 14.8, 16.2, 17.6)], 0.8, (0.77, 0.42))
    part.rod("grey", MAIN.on(1.0, 0), MAIN.on(1.0, 0, 3.0), 0.025, 0.014, 8)
    for i in range(4):
        part.ring("rope", MAIN.on(4.3, 0.75, 0.03 + i * 0.04), Z, 0.27 - i * 0.012, 0.024, 18, 6)
    # Ready ammunition.
    for at in (MAIN.on(4.2, -0.75, 0.2), LOW.on(18.5, 0.95, 0.2)):
        part.box("wood", at, (0.42, 0.7, 0.36), 0.015)
        part.beams("dark", [(at + Vector((-0.215, v, 0)), at + Vector((0.215, v, 0)), 0.05, 0.37) for v in (-0.22, 0.22)])
    part.beams("wood", [(LOW.on(STEP + 0.12, -0.9, 0.22), LOW.on(STEP + 0.12, 0.9, 0.22), 0.26, 0.06)])
    # The mast, with its long aerial.
    foot = Vector((0, MAIN.y(12.86), ROOF))
    top = foot + Z * 6.2
    part.lathe("wood", foot, Z, [(0, 0.075), (3.6, 0.06), (6.2, 0.03), (6.22, 0.05), (6.28, 0)], 10)
    part.rods("wood", [(top - Z * 0.75 - X * 0.8, top - Z * 0.75 + X * 0.8, 0.03)], 7)
    wires(part, [(top - Z * 0.75 + X * s * 0.7, MAIN.on(1.0, s * 0.05, 2.9)) for s in (-1, 1)] + [(top - Z * 1.0, MAIN.on(15.6, s * 1.5)) for s in (-1, 1)], 0.009)
    # Rudder, propeller, ensign staff.
    y = MAIN.y(21)
    part.hull("boot", [(x, y + a, z) for x in (-0.03, 0.03) for a, z in ((0.04, 0.35), (-0.5, 0.3), (-0.55, -0.6), (0.04, -0.6))], 0.01)
    shaft = Vector((0, y + 0.55, -0.55))
    part.lathe("brass", shaft, -Y, [(0, 0.07), (0.14, 0.07), (0.22, 0)], 10)
    part.rods("brass", [(shaft - Y * 0.06, shaft + Vector((math.cos(a) * 0.36, -0.06, math.sin(a) * 0.36)), 0.03, 0.09) for a in (0.5, 0.5 + math.tau / 3, 0.5 + 2 * math.tau / 3)], 8)
    part.rod("wood", LOW.on(20.75, 0), LOW.on(20.9, 0, 2.1), 0.028, 0.016, 8)

    names = []
    for number in (1, 2):
        name = new(f"number-{number}", LOOKS)
        for s in (-1, 1):
            # A small d, as painted.
            for text, size, d, z in (("OM", 0.92, -0.62, 0.0), ("d", 0.66, 0.36, -0.09), (str(number), 0.92, 1.02, 0.0)):
                MAIN.letter(name, "black", text, size, 2.25 - s * d, 0.98 + z, s, 0.014)
        names.append(name)
    hull, base, tube, post, gun, *names = fleet.meshes([part, carriage(), barrel(), mg_post(), mg_gun(), *names], 2048)
    hull = fleet.node("hull", hull)
    for number, name in enumerate(names, 1):
        fleet.node(f"number-{number}", name, parent=hull)
    for i, end in enumerate(("fore", "aft")):
        turn = i * math.pi
        mount = fleet.node(f"gun-{end}", base, stands[i] + Z * PEDESTAL, turn, hull)
        fleet.node(f"barrel-{end}", tube, BARREL, 0, mount)
        mount = fleet.node(f"mg-{end}", post, (0, MAIN.y(MGS[i]), (ROOF, 2.27)[i]), turn, hull)
        fleet.node(f"mgs-{end}", gun, (0, 0, 0.92), 0, mount)
    fleet.node("flag-stern", fleet.cloth(flag(width=1.2)), LOW.on(20.86, 0, 1.25), 0, hull)
    fleet.write(SHIPS / "omd.glb")


if __name__ == "__main__":
    where, _ = arguments(__doc__)
    reset()
    build(where)
