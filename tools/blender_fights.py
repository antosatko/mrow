"""Builds what the fights with the wrecks and the armoured train need:

- weapons/coax.glb: the machine gun beside the cannon's barrel, in the
  cannon's own frame (`gun_frame` in gameplay/weapons/model.rs).
- props/station-clock.glb: a clock for a station's gable, its back on the wall
  at the origin. Nodes "hour" and "minute" stand at twelve and turn about Y.
  props/station-clock-broken.glb is what is left of it, and
  props/station-clock-fuse.glb, in the same frame, the box it is wired to.
- props/sea-chest.glb: the wrecks' loot, afloat with the water at height 0.

Front is +Y, up is +Z.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_fights.py -- <texture folder> [name,name,...]
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import math
from blender_kit import Part, export, finish_baked, reset
from blender_surfaces import Surface

X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def painted(tint, **options):
    return Surface("paint", tint, **{"tile": 0.7, "rough": 1.4, "chips": 0.35, "contrast": 0.6, "wear": 0.8, "bare": (0.48, 0.47, 0.45), "grime": 0.7, **options})


PALETTE = {
    "gunmetal": Surface("steel", (0.3, 0.305, 0.315), 0.35, 0.8, 1.35, wear=0.9, bare=(0.68, 0.68, 0.69), grime=0.4),
    "worn": Surface("scratched", (0.5, 0.5, 0.5), 0.2, 0.95, 1.1, wear=0.5, bare=(0.7, 0.7, 0.7), grime=0.8, across=True),
    "bore": Surface("rubber", (0.015, 0.015, 0.015), 0.2, grime=0.0),
    "black": Surface("rubber", (0.07, 0.07, 0.075), 0.15, 0.0, 0.9, grime=0.3),
    "brass": Surface("scratched", (0.83, 0.64, 0.3), 0.1, 1.0, 0.8, grime=0.6, across=True),
    "olive": painted((0.33, 0.35, 0.22)),
    "olive-dark": painted((0.25, 0.27, 0.17)),
    "green": painted((0.09, 0.2, 0.15)),
    "white": painted((0.8, 0.77, 0.68), chips=0.1),
    "red": painted((0.58, 0.1, 0.07)),
    "wood": Surface("timber", (0.42, 0.29, 0.18), 0.5, 0.0, 1.0, grime=0.8),
    "rust": Surface("rust", (0.42, 0.25, 0.16), 0.6, 0.4, 1.4, grime=0.6),
    "rope": Surface("canvas", (0.55, 0.46, 0.3), 0.1, 0.0, 1.0, bump=1.5, grime=0.7),
}


def coax():
    """A heavy machine gun over the cannon's barrel, in the gun's frame. It
    clears the barrel's evacuator (radius 0.085) when the barrel recoils.
    Muzzle at (0, 1.2, 0.17)."""
    p, z = Part("coax", PALETTE), 0.17
    # Saddle from the mantlet up to the cradle.
    p.hull("olive-dark", [(s * x, y, h) for s in (-1, 1) for x, y, h in ((0.075, 0.02, 0.1), (0.075, 0.13, 0.08), (0.05, 0.05, 0.135), (0.05, 0.24, 0.135))], 0.006)
    for s in (-1, 1):
        p.box("olive-dark", (s * 0.05, 0.27, 0.15), (0.012, 0.42, 0.06), 0.003)
        p.bolts("worn", (s * 0.056, 0.12, 0.155), (s, 0, 0), 0.014, 3, 0.007)
        p.bolts("worn", (s * 0.056, 0.42, 0.155), (s, 0, 0), 0.014, 3, 0.007)
    # Receiver, top cover, feed tray, back plate with its buffer.
    p.box("gunmetal", (0, 0.25, z), (0.08, 0.46, 0.085), 0.006)
    p.box("gunmetal", (0, 0.27, z + 0.05), (0.07, 0.25, 0.022), 0.006)
    p.box("worn", (0, 0.16, z + 0.052), (0.05, 0.035, 0.026), 0.004)
    p.lathe("gunmetal", (0, 0.03, z), (0, -1, 0), [(0, 0.036), (0.05, 0.034), (0.07, 0.02), (0.07, 0)], 16, 0.003)
    p.rod("worn", (0.04, 0.2, z + 0.012), (0.085, 0.2, z + 0.012), 0.008)
    p.ball("black", (0.092, 0.2, z + 0.012), 0.014)
    # Slotted jacket, barrel, flash hider.
    p.lathe("gunmetal", (0, 0.47, z), Y, [(0, 0.04), (0.03, 0.04), (0.035, 0.03), (0.34, 0.03), (0.345, 0.035), (0.37, 0.035)], 20, 0.002)
    for ring in range(6):
        for k in range(6):
            a = math.tau * (k + ring % 2 / 2) / 6
            y = 0.535 + ring * 0.044
            c, s = math.cos(a), math.sin(a)
            p.rod("bore", (0.026 * c, y, z + 0.026 * s), (0.0312 * c, y, z + 0.0312 * s), 0.0095, sides=8)
    p.rod("gunmetal", (0, 0.8, z), (0, 1.12, z), 0.017, sides=16)
    p.lathe("gunmetal", (0, 1.09, z), Y, [(0, 0.018), (0.02, 0.025), (0.11, 0.029), (0.11, 0.015), (0.06, 0.013)], 16, 0.002)
    p.rod("bore", (0, 1.13, z), (0, 1.165, z), 0.0145)
    for k in range(4):
        a = math.tau * k / 4
        p.box("bore", (0.0265 * math.cos(a), 1.15, z + 0.0265 * math.sin(a)), (0.006, 0.055, 0.006), 0, turn=(0, -a, 0))
    # Ammunition box on the left, its belt climbing into the feed.
    p.box("olive", (-0.155, 0.27, z - 0.005), (0.11, 0.24, 0.15), 0.008)
    p.box("olive-dark", (-0.155, 0.27, z + 0.073), (0.118, 0.248, 0.014), 0.004)
    p.box("worn", (-0.213, 0.27, z + 0.045), (0.008, 0.05, 0.06), 0.002)
    p.box("olive-dark", (-0.09, 0.27, z - 0.05), (0.04, 0.1, 0.02), 0.003)
    for k in range(8):
        t = k / 7
        x, h = -0.13 + 0.092 * t, z + 0.082 + 0.024 * math.sin(math.pi * t) - 0.036 * t
        p.rod("brass", (x, 0.2, h), (x, 0.275, h), 0.0068, sides=8)
        p.rod("worn", (x, 0.275, h), (x, 0.315, h), 0.0058, 0.0015, sides=8)
    # Sight post and a cable to the turret.
    p.box("gunmetal", (0, 0.45, z + 0.055), (0.008, 0.014, 0.05), 0.001)
    p.cable("black", [(0.03, 0.03, z - 0.02), (0.07, -0.03, z - 0.04), (0.09, 0.02, 0.11)], 0.007, 6, 5)
    return [p]


# The clock covers the one modelled into the station's gable (radius 0.66).
R = 0.78


def rim(p, surface="green"):
    p.lathe(surface, (0, 0, 0), Y, [(0, R + 0.07), (0.1, R + 0.07), (0.17, R + 0.03), (0.19, R - 0.02), (0.14, R - 0.05), (0.0, R - 0.05)], 48, 0.0, 30)


def clock():
    """The station's clock, its back on the wall at the origin. The hands are
    meshes of their own, pointing to twelve, turning about Y."""
    p, hour, minute = (Part(n, PALETTE) for n in ("case", "hour", "minute"))
    rim(p)
    p.lathe("white", (0, 0.05, 0), Y, [(0, R - 0.02), (0.03, R - 0.02), (0.031, 0)], 48)
    p.ring("black", (0, 0.083, 0), Y, R - 0.09, 0.006, 48, 6)
    for i in range(60):
        a, big = math.tau * i / 60, i % 5 == 0
        c, s = math.sin(a), math.cos(a)
        low, wide = (R - 0.27, 0.05 if i % 15 == 0 else 0.032) if big else (R - 0.135, 0.01)
        p.beams("black", [((low * c, 0.084, low * s), ((R - 0.1) * c, 0.084, (R - 0.1) * s), wide, 0.008, Y)])
    p.bolts("brass", (0, 0.17, 0), Y, R + 0.035, 12, 0.014)
    # Crest above, bracket below, a lamp leaning over the dial.
    p.hull("green", [(x, y, z) for y in (0, 0.13) for x, z in ((-0.34, R), (0.34, R), (0.2, R + 0.17), (-0.2, R + 0.17), (0, R + 0.25))], 0.012)
    p.ball("brass", (0, 0.07, R + 0.28), 0.05)
    p.hull("green", [(x, y, z) for x, z in ((-0.22, -R), (0.22, -R), (0, -R - 0.2)) for y in (0, 0.11)], 0.012)
    p.cable("black", [(0, 0.1, R + 0.13), (0, 0.34, R + 0.24), (0, 0.5, R + 0.12)], 0.016, 8, 6)
    p.lathe("green", (0, 0.5, R + 0.14), (0, -0.35, -1), [(0, 0.03), (0.04, 0.05), (0.14, 0.15), (0.13, 0.13)], 20, 0.0)
    for q, long, back, wide, y in ((hour, 0.4, 0.1, 0.075, 0.1), (minute, 0.6, 0.14, 0.05, 0.118)):
        q.hull("black", [(x, y + e, z) for e in (-0.005, 0.005) for x, z in ((-wide * 0.4, -back), (wide * 0.4, -back), (wide, long * 0.72), (-wide, long * 0.72), (0, long))], 0.002)
        q.lathe("brass", (0, y - 0.006, 0), Y, [(0, 0.055), (0.016, 0.055), (0.02, 0.03), (0.026, 0)], 20)
    return [p, hour, minute]


def gear(p, surface, centre, radius, teeth):
    cx, cy, cz = centre
    p.lathe(surface, (cx, cy, cz), Y, [(0, radius * 0.3), (0, radius), (0.02, radius), (0.02, radius * 0.3)], 28, 0.0)
    p.beams(surface, [((cx + radius * 0.95 * math.cos(a), cy + 0.01, cz + radius * 0.95 * math.sin(a)), (cx + radius * 1.13 * math.cos(a), cy + 0.01, cz + radius * 1.13 * math.sin(a)), radius * 0.14, 0.018, Y) for a in (math.tau * i / teeth for i in range(teeth))])
    p.lathe("worn", (cx, cy, cz), Y, [(0, 0.022), (0.05, 0.018), (0.05, 0)], 10)


def clock_broken():
    """What a shot leaves: a scorched case, shards of the dial round the
    works, a spring hanging out and one hand dangling."""
    p = Part("broken", PALETTE)
    rim(p, "rust")
    p.lathe("bore", (0, 0.02, 0), Y, [(0, R - 0.03), (0.01, R - 0.03), (0.011, 0)], 48)
    # Shards still held by the rim; none at the upper right, where it was hit.
    for i, inner in enumerate((0.62, None, None, None, 0.6, 0.44, 0.3, 0.36, 0.22, 0.42, 0.33, 0.55)):
        if inner is None:
            continue
        a, b = math.tau * (i + 0.03) / 12, math.tau * (i + 0.97) / 12
        m = a + (b - a) * (0.3 + 0.4 * (i * 7 % 5) / 4)
        at = lambda turn, r, y: (r * math.sin(turn), y, r * math.cos(turn))
        p.hull("white", [at(t, r, y) for y in (0.06, 0.078) for t, r in ((a, R - 0.03), (b, R - 0.03), (m, inner))], 0)
        p.beams("black", [(at(a, R - 0.24, 0.081), at(a, R - 0.1, 0.081), 0.032, 0.008, Y)] if inner < 0.5 else [])
    # The works.
    p.box("worn", (0, 0.035, 0), (0.62, 0.012, 0.09), 0.003, turn=(0, 0.5, 0))
    p.box("worn", (0, 0.035, 0), (0.62, 0.012, 0.09), 0.003, turn=(0, -0.9, 0))
    gear(p, "brass", (-0.04, 0.045, -0.02), 0.19, 26)
    gear(p, "brass", (0.2, 0.05, 0.14), 0.1, 16)
    gear(p, "worn", (0.13, 0.055, -0.2), 0.075, 12)
    coil = [(0.12 + 0.05 * math.cos(k * 0.9), 0.1 + 0.006 * k + 0.05 * math.sin(k * 0.9), -0.1 - 0.021 * k) for k in range(34)]
    p.cable("worn", coil, 0.006, 5, 2)
    p.hull("black", [(x * 0.9 + 0.32 * -z * 0.4 - 0.05, y - z * 0.05, z) for y in (0.1, 0.11) for x, z in ((-0.02, 0.1), (0.02, 0.1), (0.05, -0.42), (-0.05, -0.42), (0, -0.6))], 0.002)
    # Rim torn open where it was hit, and what is left of the crest.
    for a, out, lift in ((0.55, 0.1, 0.16), (0.8, 0.16, 0.24), (1.08, 0.13, 0.2), (1.32, 0.07, 0.12)):
        c, s = math.sin(a), math.cos(a)
        r = R - 0.02
        p.hull("rust", [(r * c + 0.09 * s, 0.13, r * s - 0.09 * c), (r * c - 0.09 * s, 0.13, r * s + 0.09 * c), (r * c, 0.1, r * s), ((r + out) * c, 0.13 + lift, (r + out) * s)], 0)
    p.hull("green", [(x, y, z) for y in (0, 0.13) for x, z in ((-0.34, R), (0.04, R), (-0.06, R + 0.13), (-0.2, R + 0.17))], 0.01)
    p.hull("green", [(x, y, z) for x, z in ((-0.22, -R), (0.22, -R), (0, -R - 0.2)) for y in (0, 0.11)], 0.012)
    return [p]


def clock_fuse():
    """What gives the clock away: a red box on the wall beside the station's
    door with its lamp, and wires up to the clock. In the clock's frame, where
    the gable stands at y -0.23 down to z -1.22 and the wall behind at -0.35."""
    p, lamp = Part("fuse", PALETTE), Part("lamp", PALETTE)
    x, wall, z = 2.04, -0.35, -3.9
    p.box("gunmetal", (x, wall + 0.02, z), (0.48, 0.04, 0.62), 0.008)
    p.box("red", (x, wall + 0.12, z), (0.4, 0.2, 0.52), 0.015)
    p.box("red", (x, wall + 0.23, z - 0.03), (0.34, 0.03, 0.4), 0.01)
    p.bolts("worn", (x, wall + 0.245, z - 0.03), Y, 0.145, 4, 0.014)
    p.box("black", (x, wall + 0.247, z - 0.05), (0.2, 0.012, 0.08), 0.003)
    p.lathe("black", (x, wall + 0.13, z + 0.25), Z, [(0, 0.1), (0.05, 0.1), (0.06, 0.08), (0.06, 0)], 20, 0.003)
    lamp.lathe("red", (x, wall + 0.13, z + 0.31), Z, [(0, 0.08), (0.08, 0.078), (0.13, 0.05), (0.15, 0)], 20, 0.0, 60)
    # Three wires, slack between their clips: over the gable, off its lower
    # edge to the wall, and down.
    for k, surface in enumerate(("black", "red", "black")):
        o = (k - 1) * 0.055
        gable, low = -0.2, wall + 0.03
        p.cable(surface, [(0.5 + o, 0.06, -0.62), (0.66 + o, -0.1, -0.86), (0.95 + o, gable, -1.0 - o), (1.35 + o, gable, -1.02 - o), (1.72 + o, gable, -1.1 - o), (1.86 + o, gable + 0.01, -1.24), (1.9 + o, low + 0.02, -1.45), (x - 0.06 * k + 0.02 + o, low, -2.1), (x + 0.03 + o, low, -2.8), (x + o * 0.8, low + 0.02, -3.4), (x - 0.14 + o * 0.4, low + 0.07, -3.6), (x - 0.14 + o * 0.4, wall + 0.12, -3.66)], 0.019, 7, 6)
    for at, size in (((1.35, -0.185, -1.02), (0.05, 0.06, 0.2)), ((1.97, wall + 0.035, -2.1), (0.24, 0.07, 0.05)), ((2.06, wall + 0.035, -2.8), (0.24, 0.07, 0.05))):
        p.box("worn", at, size, 0.004)
    return [p, lamp]


def sea_chest():
    """Loot afloat: an iron-bound chest lashed between two drums, with an
    eye for the harpoon and a flag to find it by. Waterline at height 0."""
    p = Part("sea-chest", PALETTE)
    long, deep, low, high = 1.5, 0.86, -0.12, 0.62
    for k in range(4):
        h = (high - low) / 4
        p.box("wood", (0, 0, low + h * (k + 0.5)), (long, deep, h - 0.012), 0.01)
    # Barrel lid of staves.
    for k in range(7):
        a = math.pi * (k + 0.5) / 7
        p.box("wood", (0, math.cos(a) * (deep / 2 - 0.03), high + math.sin(a) * 0.24), (long, 0.215, 0.05), 0.008, turn=(math.atan2(-math.cos(a) * 0.24, math.sin(a) * deep / 2) , 0, 0))
    for s in (-1, 1):
        p.hull("wood", [(s * x, math.cos(a) * (deep / 2 - 0.012), high - 0.02 + math.sin(a) * 0.262) for x in (long / 2 - 0.05, long / 2 - 0.01) for a in (math.pi * i / 8 for i in range(9))], 0)
    p.box("black", (0, 0, high), (long + 0.012, deep + 0.012, 0.022), 0.003)
    for x in (-0.6, 0, 0.6):
        arc = [(x, math.cos(a) * (deep / 2 + 0.005), high + math.sin(a) * 0.272) for a in (math.pi * i / 10 for i in range(11))]
        path = [(x, deep / 2 + 0.012, low), *arc, (x, -deep / 2 - 0.012, low)]
        p.beams("rust", [(a, b, 0.022, 0.085, X) for a, b in zip(path, path[1:])])
        for y in (-1, 1):
            for z in (0.0, 0.2, 0.42):
                p.ball("rust", (x, y * (deep / 2 + 0.024), z), 0.017)
    # Hasp and padlock.
    p.box("rust", (0.0, deep / 2 + 0.035, high - 0.06), (0.14, 0.02, 0.2), 0.004)
    p.box("brass", (0.0, deep / 2 + 0.065, high - 0.17), (0.12, 0.05, 0.11), 0.012)
    p.cable("worn", [(-0.035, deep / 2 + 0.065, high - 0.12), (-0.03, deep / 2 + 0.065, high - 0.05), (0.03, deep / 2 + 0.065, high - 0.05), (0.035, deep / 2 + 0.065, high - 0.12)], 0.01, 6, 5)
    # Drums along both sides, half sunk.
    for s in (-1, 1):
        y = s * (deep / 2 + 0.31)
        p.lathe("red" if s < 0 else "olive", (-0.62, y, 0.03), X, [(0, 0), (0.0, 0.25), (0.02, 0.28), (0.4, 0.28), (0.415, 0.295), (0.43, 0.28), (0.81, 0.28), (0.825, 0.295), (0.84, 0.28), (1.22, 0.28), (1.24, 0.25), (1.24, 0)], 28, 0.0, 35)
        p.lathe("worn", (0.62, y + 0.12, 0.15), X, [(0, 0.03), (0.02, 0.03), (0.02, 0)], 10)
    # Lashings over it all.
    for x in (-0.33, 0.33):
        w = deep / 2
        p.cable("rope", [(x, -w - 0.61, 0.0), (x, -w - 0.5, 0.27), (x, -w - 0.18, 0.4), (x, -w + 0.05, high + 0.17), (x, 0, high + 0.29), (x, w - 0.05, high + 0.17), (x, w + 0.18, 0.4), (x, w + 0.5, 0.27), (x, w + 0.61, 0.0)], 0.022, 8, 5)
    # The eye, and the pole with its flag.
    p.lathe("rust", (0, 0, high + 0.24), Z, [(0, 0.1), (0.04, 0.1), (0.05, 0.04), (0.09, 0.04)], 16, 0.003)
    p.ring("rust", (0, 0, high + 0.42), X, 0.1, 0.024, 22, 8)
    p.rod("wood", (-0.68, 0.3, low), (-0.74, 0.32, 2.15), 0.022, 0.015)
    for k in range(4):
        x0, x1 = -0.74 - k * 0.14, -0.74 - (k + 1) * 0.14
        y0, y1 = (0.32 + 0.05 * math.sin(k * 1.7), 0.32 + 0.05 * math.sin((k + 1) * 1.7))
        t0, t1 = 0.2 - k * 0.022, 0.2 - (k + 1) * 0.022
        p.hull("red", [(x, y + e, 1.9 + s * t - 0.03 * j) for e in (-0.004, 0.004) for x, y, t, j in ((x0, y0, t0, k), (x1, y1, t1, k + 1)) for s in (-1, 1)], 0)
    return [p]


BUILDS = {"coax": (coax, 1024), "station-clock": (clock, 1024), "station-clock-broken": (clock_broken, 1024), "station-clock-fuse": (clock_fuse, 512), "sea-chest": (sea_chest, 1024)}

FOLDERS = {"coax": "weapons"}

if __name__ == "__main__":
    textures, *asked = sys.argv[sys.argv.index("--") + 1 :]
    for name in asked[0].split(",") if asked else BUILDS:
        build, size = BUILDS[name]
        reset()
        parts = finish_baked(build(), Path(textures), size)
        export(ROOT / "assets" / FOLDERS.get(name, "props") / f"{name}.glb", parts)
