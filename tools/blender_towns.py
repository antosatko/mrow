"""Builds assets/props/town-kit.glb: the parts town buildings are dressed
with, one mesh each, found by name (`gameplay/terrain/towns/kit.rs` lists
them). The game copies them onto walls it sizes itself, so the file holds only
shapes: each material is named "<surface>:<role>", the surface naming a
texture set of `tools/make_town_textures.py` and the role the colour the
building gives it ("own" keeps the vertex colours).

A part for a wall has its foot at the origin on the wall's face, the wall
behind it (+Y) and the street in front (-Y, the game's +Z). Faces nobody sees,
against the wall, are left out. Parts that stretch are 1 m long along X (or
tall along Z) unless said otherwise.

Usage (Blender 5.x, from the repository root):
    blender -b --factory-startup -P tools/blender_towns.py -- [preview.png]
"""

import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import Part, export, reset, shade  # noqa: E402
from blender_surfaces import Surface, _linear  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "assets" / "props" / "town-kit.glb"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)

# Roles the game colours; everything else brings its own colour.
ROLES = {"trim": "paint", "frame": "paint", "accent": "paint", "wall": "wall", "roof": "roof"}
OWN = {
    "glass": ("glass", (1, 1, 1)),
    "cloth": ("paint", (0.86, 0.83, 0.75)),
    "curtain": ("paint", (0.62, 0.6, 0.55)),
    "room": ("paint", (0.2, 0.15, 0.1)),
    "shelf": ("paint", (0.38, 0.27, 0.17)),
    "iron": ("iron", (0.13, 0.135, 0.14)),
    "zinc": ("iron", (0.5, 0.52, 0.53)),
    "wood": ("paint", (0.36, 0.25, 0.16)),
    "gold": ("paint", (0.78, 0.55, 0.16)),
    "clay": ("paint", (0.6, 0.3, 0.19)),
    "stone": ("ashlar", (0.74, 0.71, 0.64)),
    "leaf": ("paint", (0.17, 0.3, 0.09)),
    "red": ("paint", (0.66, 0.1, 0.08)),
    "orange": ("paint", (0.86, 0.42, 0.08)),
    "yellow": ("paint", (0.85, 0.7, 0.2)),
    "green": ("paint", (0.4, 0.55, 0.16)),
    "blue": ("paint", (0.2, 0.34, 0.55)),
    "pink": ("paint", (0.8, 0.42, 0.5)),
    "white": ("paint", (0.88, 0.87, 0.83)),
    "dark": ("paint", (0.05, 0.05, 0.055)),
    "water": ("glass", (0.6, 1.0, 1.1)),
}
# Metres a tile of each surface covers, as in `Surface::tile`.
TILE = {"paint": 1.0, "iron": 1.0, "ashlar": 2.4, "glass": 1.0, "wall": 3.0, "roof": 2.0}
PALETTE = {name: Surface(f"{surface}:{name}", None, TILE[surface]) for name, surface in ROLES.items()}
PALETTE |= {name: Surface(f"{surface}:own", None, TILE[surface]) for name, (surface, _) in OWN.items()}

PARTS = {}


def kit(name, wall=True):
    """Registers a builder. `wall` parts lose the faces against the wall."""

    def add(build):
        PARTS[name] = (build, wall)
        return build

    return add


def bars(part, surface, items, out=-1):
    """Beams facing the street: (x0, z0, x1, z1, width, depth[, from wall])."""
    part.beams(surface, [((a, out * (d / 2 + (rest[0] if rest else 0)), b), (c, out * (d / 2 + (rest[0] if rest else 0)), e), w, d, Y) for a, b, c, e, w, d, *rest in items])


def panel(part, surface, x, z, wide, tall, out, thick=0.01):
    part.beams(surface, [((x, -out, z), (x, -out, z + tall), wide, thick, Y)])


def frame(part, surface, x, z, wide, tall, width, depth, off=0.0):
    """A frame whose opening is `wide` by `tall`, its foot at `z`."""
    w = wide / 2 + width / 2
    bars(part, surface, [(x - w, z - width, x - w, z + tall + width, width, depth, off), (x + w, z - width, x + w, z + tall + width, width, depth, off), (x - w, z + tall + width / 2, x + w, z + tall + width / 2, width, depth, off), (x - w, z - width / 2, x + w, z - width / 2, width, depth, off)])


def glazing(part, wide, tall, cols, rows, x=0.0, z=0.0, curtains=0, off=0.0):
    """Dark glass in a painted frame with glazing bars."""
    panel(part, "glass", x, z, wide, tall, 0.012 + off)
    if curtains:
        for s in (-1, 1):
            panel(part, "curtain", x + s * wide * 0.4, z, wide * 0.17, tall, 0.021 + off, 0.004)
        if curtains > 1:
            panel(part, "curtain", x, z + tall * 0.72, wide * 0.7, tall * 0.28, 0.02 + off, 0.004)
    f = 0.055
    frame(part, "frame", x, z + f, wide - 2 * f, tall - 2 * f, f, 0.05, off)
    lines = [(x - wide / 2 + wide * i / cols, z + f, x - wide / 2 + wide * i / cols, z + tall - f, 0.05 if cols == 2 else 0.032, 0.042, off) for i in range(1, cols)]
    lines += [(x - wide / 2 + f, z + tall * h, x + wide / 2 - f, z + tall * h, 0.035, 0.036, off) for h in rows]
    bars(part, "frame", lines)


W, H = 1.0, 1.45


def sill(part, wide, z=0.0, deep=0.17):
    bars(part, "trim", [(-wide / 2, z - 0.05, wide / 2, z - 0.05, 0.1, deep)])


@kit("window-plain")
def window_plain(part):
    glazing(part, W, H, 2, (0.68,), curtains=1)
    frame(part, "trim", 0, 0, W, H, 0.1, 0.07)
    sill(part, W + 0.36)


@kit("window-framed")
def window_framed(part):
    """A moulded surround under a small cornice."""
    glazing(part, W, H, 2, (0.34, 0.67), curtains=2)
    frame(part, "trim", 0, 0, W, H, 0.14, 0.09)
    sill(part, W + 0.5, 0, 0.2)
    bars(part, "trim", [(-0.68, H + 0.23, 0.68, H + 0.23, 0.09, 0.14), (-0.76, H + 0.31, 0.76, H + 0.31, 0.07, 0.22), (-0.58, -0.17, -0.58, -0.1, 0.12, 0.13), (0.58, -0.17, 0.58, -0.1, 0.12, 0.13)])


@kit("window-arched")
def window_arched(part):
    """A round-headed surround with a keystone."""
    glazing(part, W, H, 2, (0.5,), curtains=1)
    frame(part, "trim", 0, 0, W, H, 0.12, 0.08)
    n = 7
    ring = [(0.62 * math.cos(math.pi * i / n), H + 0.1 + 0.34 * math.sin(math.pi * i / n)) for i in range(n + 1)]
    bars(part, "trim", [(*a, *b, 0.12, 0.13) for a, b in zip(ring, ring[1:])])
    part.hull("trim", [(x, y, z) for y in (0, -0.18) for x, z in ((-0.07, H + 0.12), (0.07, H + 0.12), (0.11, H + 0.56), (-0.11, H + 0.56))], 0)
    sill(part, W + 0.4)


@kit("window-shutters")
def window_shutters(part):
    glazing(part, W, H, 2, (0.5,), curtains=1)
    frame(part, "trim", 0, 0, W, H, 0.09, 0.06)
    sill(part, W + 0.3)
    for s in (-1, 1):
        x = s * (W / 2 + 0.36)
        panel(part, "accent", x, 0.0, 0.46, H, 0.045, 0.03)
        frame(part, "accent", x, 0.07, 0.34, H - 0.14, 0.06, 0.03, 0.045)
        bars(part, "accent", [(x - 0.17, 0.16 + i * 0.145, x + 0.17, 0.16 + i * 0.145, 0.05, 0.018, 0.058) for i in range(9)])


@kit("window-balcony")
def window_balcony(part):
    """French doors behind an iron railing on a stone slab."""
    glazing(part, 1.15, 2.1, 2, (0.3, 0.72), curtains=1)
    frame(part, "trim", 0, 0, 1.15, 2.1, 0.12, 0.08)
    part.box("trim", (0, -0.36, -0.1), (2.1, 0.72, 0.13), 0)
    for s in (-0.8, 0.8):
        part.hull("trim", [(s + t, y, z) for t in (-0.08, 0.08) for y, z in ((0, -0.16), (-0.5, -0.16), (0, -0.5))], 0)
    rail = [((-1.0, -0.68, z), (1.0, -0.68, z), 0.045, 0.045) for z in (0.06, 0.95)]
    rail += [((s, 0, z), (s, -0.68, z), 0.045, 0.045) for s in (-1, 1) for z in (0.06, 0.95)]
    rail += [((-1 + 0.1429 * i, -0.68, 0.0), (-1 + 0.1429 * i, -0.68, 0.95), 0.022, 0.022) for i in range(15)]
    rail += [((s, -0.17 * i, 0.0), (s, -0.17 * i, 0.95), 0.022, 0.022) for s in (-1, 1) for i in range(1, 4)]
    part.beams("iron", rail)


def blooms(part, points, colours, size=0.075):
    for i, at in enumerate(points):
        part.ball(colours[i % len(colours)], at, size, 3, 5, 0.8)


@kit("flower-box")
def flower_box(part):
    part.box("wood", (0, -0.17, -0.02), (1.15, 0.2, 0.2), 0)
    rnd = part.random
    for i in range(5):
        part.ball("leaf", (-0.46 + i * 0.23, -0.19 + rnd.uniform(-0.03, 0.03), 0.12), 0.15, 3, 6, 0.75)
    blooms(part, [(-0.5 + i * 0.1, -0.27 + rnd.uniform(-0.05, 0.07), 0.19 + rnd.uniform(-0.09, 0.07)) for i in range(11)], ("red", "pink", "white"), 0.05)


@kit("door")
def door(part):
    """A panelled door with a light above it, up two steps."""
    panel(part, "accent", 0, 0, 1.05, 2.15, 0.02, 0.03)
    for x in (-0.25, 0.25):
        for z, tall in ((0.2, 0.65), (1.05, 0.9)):
            frame(part, "accent", x, z, 0.28, tall, 0.05, 0.03, 0.03)
    glazing(part, 1.05, 0.42, 4, (), z=2.2)
    frame(part, "trim", 0, 0, 1.05, 2.68, 0.16, 0.12)
    bars(part, "trim", [(-0.82, 2.96, 0.82, 2.96, 0.1, 0.26), (-0.72, 2.87, 0.72, 2.87, 0.09, 0.18)])
    part.ball("gold", (0.4, -0.08, 1.05), 0.04, 4, 6)
    part.box("stone", (0, -0.24, -0.2), (1.7, 0.48, 0.4), 0)
    part.box("stone", (0, -0.4, -0.37), (2.0, 0.8, 0.4), 0)


@kit("door-porch")
def door_porch(part):
    """A front door under a little tiled roof on two posts."""
    panel(part, "accent", 0, 0, 1.0, 2.1, 0.02, 0.03)
    glazing(part, 0.55, 0.7, 2, (0.5,), z=1.2, off=0.03)
    frame(part, "accent", 0, 0.2, 0.55, 0.7, 0.06, 0.03, 0.03)
    frame(part, "trim", 0, 0, 1.0, 2.1, 0.12, 0.09)
    part.ball("gold", (0.4, -0.08, 1.0), 0.04, 4, 6)
    part.box("stone", (0, -0.65, -0.22), (2.2, 1.3, 0.4), 0)
    part.box("stone", (0, -1.42, -0.38), (1.5, 0.35, 0.4), 0)
    for s in (-1, 1):
        part.box("trim", (s * 0.95, -1.15, 1.17), (0.12, 0.12, 2.35), 0)
        part.beams("trim", [((s * 0.95, 0, 2.32), (s * 0.95, -1.25, 2.32), 0.12, 0.14)])
        part.beams("trim", [((s * 0.95, -1.15, 1.95), (s * 0.6, -1.15, 2.28), 0.07, 0.07)])
        part.beams("roof", [((s * 1.28, -0.66, 2.36), (0, -0.66, 3.02), 1.42, 0.07, (-s * 0.66 * -1, 0, 1.28))])
    part.beams("trim", [((-1.0, -1.17, 2.34), (1.0, -1.17, 2.34), 0.1, 0.14)])
    part.hull("trim", [(x, y, z) for y in (-1.18, -1.24) for x, z in ((-1.05, 2.4), (1.05, 2.4), (0, 2.94))], 0)


SHOP = 3.0  # height of a shopfront under its fascia


def goods(part, wide, z, kind):
    rnd = part.random
    colours = ("red", "yellow", "blue", "white", "green", "orange", "pink")
    x = -wide / 2 + 0.16
    while x < wide / 2 - 0.12:
        w, h = rnd.uniform(0.1, 0.26), rnd.uniform(0.12, 0.42)
        if (kind + int(x * 10)) % 3:
            part.box(rnd.choice(colours), (x, -0.13, z + h / 2), (w, 0.12, h), 0)
        else:
            part.lathe(rnd.choice(colours), (x, -0.13, z), Z, [(0, w * 0.4), (h * 0.6, w * 0.45), (h * 0.8, w * 0.2), (h, w * 0.2)], 7)
        x += w + rnd.uniform(0.04, 0.14)


def shop_bay(part, kind):
    """2 m of shop window: goods on shelves in a lit room behind the bars."""
    panel(part, "room", 0, 0.62, 1.86, 1.95, 0.012)
    panel(part, "shelf", 0, 0.62, 1.86, 0.06, 0.11, 0.2)
    panel(part, "shelf", 0, 1.38, 1.86, 0.035, 0.09, 0.15)
    goods(part, 1.8, 0.68, kind)
    goods(part, 1.8, 1.415, kind + 1)
    part.box("accent", (0, -0.13, 0.28), (2.0, 0.26, 0.68), 0)
    for s in (-0.49, 0.49):
        frame(part, "accent", s, 0.12, 0.72, 0.3, 0.06, 0.03, 0.26)
    bars(part, "accent", [(-1.0, 0.65, 1.0, 0.65, 0.09, 0.32)])
    frame(part, "accent", 0, 0.7, 1.86, 1.86, 0.07, 0.24)
    bars(part, "accent", [(-0.93, 2.1, 0.93, 2.1, 0.05, 0.05, 0.18), *[(x, 0.7, x, 2.6, 0.04, 0.05, 0.18) for x in (-0.31, 0.31)]])
    bars(part, "accent", [(0, 2.8, 0.0001, 2.8, 0.4, 0.2)])
    part.box("accent", (0, -0.1, 2.81), (2.0, 0.2, 0.4), 0)


kit("shop-bay-0")(lambda part: shop_bay(part, 0))
kit("shop-bay-1")(lambda part: shop_bay(part, 1))


@kit("shop-door")
def shop_door(part):
    """The 1.4 m between two shop windows."""
    panel(part, "room", 0, 0, 1.3, SHOP, 0.01)
    panel(part, "accent", 0, 0, 0.98, 2.2, 0.06, 0.05)
    glazing(part, 0.68, 1.35, 1, (), z=0.72, off=0.085)
    frame(part, "accent", 0, 0.0, 1.0, 2.24, 0.1, 0.2)
    glazing(part, 1.0, 0.4, 3, (), z=2.36, off=0.05)
    part.box("accent", (0, -0.1, 2.9), (1.4, 0.2, 0.24), 0)
    part.beams("gold", [((0.41, -0.15, 0.95), (0.41, -0.15, 1.35), 0.03, 0.03)])
    part.box("stone", (0, -0.2, -0.15), (1.4, 0.44, 0.3), 0)
    # A little board that says the shop is open.
    panel(part, "white", 0, 1.5, 0.3, 0.17, 0.15, 0.01)


@kit("shop-pilaster")
def shop_pilaster(part):
    part.box("accent", (0, -0.15, SHOP / 2), (0.3, 0.3, SHOP), 0)
    part.box("accent", (0, -0.17, 0.12), (0.36, 0.35, 0.36), 0)
    frame(part, "accent", 0, 0.5, 0.1, 1.95, 0.04, 0.02, 0.3)
    part.box("accent", (0, -0.18, SHOP - 0.1), (0.38, 0.38, 0.14), 0)


@kit("shop-fascia")
def shop_fascia(part):
    """1 m of signboard and the moulding over it."""
    part.box("accent", (0, -0.15, SHOP + 0.22), (1, 0.3, 0.46), 0)
    bars(part, "gold", [(-0.5, SHOP + 0.38, 0.5, SHOP + 0.38, 0.025, 0.012, 0.3), (-0.5, SHOP + 0.08, 0.5, SHOP + 0.08, 0.025, 0.012, 0.3)])
    bars(part, "accent", [(-0.5, SHOP + 0.49, 0.5, SHOP + 0.49, 0.08, 0.42), (-0.5, SHOP + 0.56, 0.5, SHOP + 0.56, 0.06, 0.52)])


@kit("awning", wall=False)
def awning(part):
    """2 m of striped canvas over a shop window, seen from both sides."""
    n = 8
    top, low, out = SHOP + 0.02, SHOP - 0.62, 1.55
    down = Vector((0, -(out - 0.3), low - top)).normalized()
    up = Vector((0, down.z, -down.y))
    for i in range(n):
        x = -1 + (i + 0.5) * 2 / n
        colour = "accent" if i % 2 else "cloth"
        part.beams(colour, [((x, -0.3, top), (x, -out, low), 2 / n, 0.015, up), ((x, -out, low + 0.01), (x, -out, low - 0.17), 2 / n, 0.012, Y)])
        part.hull(colour, [(x + s / n, y, low - 0.165) for s in (-1, 1) for y in (-out - 0.006, -out + 0.006)] + [(x, y, low - 0.25) for y in (-out - 0.006, -out + 0.006)], 0)
    part.beams("iron", [((s * 0.96, -0.02, low - 0.05), (s * 0.96, -out, low), 0.025, 0.025) for s in (-1, 1)] + [((-1, -out + 0.03, low), (1, -out + 0.03, low), 0.03, 0.03)])


@kit("garage-door")
def garage_door(part):
    """A 3 m roller shutter, half open on a workshop."""
    panel(part, "room", 0, 0, 2.9, 2.8, 0.012)
    bars(part, "zinc", [(-1.45, 1.75 + i * 0.13, 1.45, 1.75 + i * 0.13, 0.11, 0.07, 0.05) for i in range(9)])
    frame(part, "accent", 0, 0, 2.9, 2.85, 0.15, 0.26)
    # What is seen under it: a bench, a stack of tyres, tools on the wall.
    part.box("shelf", (0.65, -0.12, 0.75), (1.3, 0.2, 0.08), 0)
    part.beams("shelf", [((x, -0.12, 0), (x, -0.12, 0.72), 0.08, 0.12) for x in (0.08, 1.22)])
    for i in range(4):
        part.lathe("dark", (-0.85, -0.2, 0.02 + i * 0.19), Z, [(0, 0.27), (0.04, 0.33), (0.14, 0.33), (0.18, 0.27)], 14)
    part.box("red", (0.4, -0.12, 0.93), (0.4, 0.16, 0.26), 0)
    part.box("blue", (0.98, -0.12, 0.89), (0.26, 0.16, 0.19), 0)
    part.beams("zinc", [((-0.2 + i * 0.16, -0.035, 1.15), (-0.2 + i * 0.16, -0.035, 1.42 + 0.06 * (i % 3)), 0.035, 0.02) for i in range(8)])


def bracket(part, big=1.0):
    part.beams("iron", [((0, 0, 0.12), (0, -0.98 * big, 0.12), 0.03, 0.03), ((0, 0, -0.32), (0, -0.62 * big, 0.12), 0.022, 0.022), ((0, 0, -0.4), (0, 0, 0.24), 0.05, 0.03)])
    part.beams("iron", [((0, -d * big, 0.1), (0, -d * big, 0.0), 0.014, 0.014) for d in (0.32, 0.8)])


def board(part, back, r=0.3, at=-0.56, big=1.0):
    """A round sign hung across the street, the same from both sides."""
    c = Vector((-0.022, at * big, -r * big))
    part.lathe(back, c, X, [(0, r * big), (0.044, r * big)], 20)
    part.ring("gold", (0, at * big, -r * big), X, r * big, 0.022 * big, 20, 5)
    return c + Vector((0.022, 0, 0))


def shapes(part, surface, c, polygons, big=1.0):
    """Flat shapes on both faces of a sign: convex outlines of (y, z)."""
    for outline in polygons:
        for s in (-1, 1):
            part.hull(surface, [(s * t, c.y + y * big, c.z + z * big) for y, z in outline for t in (0.02, 0.036)], 0)


def bar(a, b, w):
    a, b = Vector(a), Vector(b)
    n = (b - a).normalized().orthogonal() * w / 2 if False else Vector((-(b - a).y, (b - a).x)).normalized() * w / 2
    return [tuple(a + n), tuple(b + n), tuple(b - n), tuple(a - n)]


def circle(y, z, r, n=12, start=0.0, turn=math.tau):
    return [(y + r * math.cos(start + turn * i / n), z + r * math.sin(start + turn * i / n)) for i in range(n + (turn < 6))]


def ring_of(r, w, n=16, y=0.0, z=0.0, start=0.0, turn=math.tau):
    line = [(y + r * math.cos(start + turn * i / n), z + r * math.sin(start + turn * i / n)) for i in range(n + 1)]
    return [bar(a, b, w) for a, b in zip(line, line[1:])]


SIGNS = {
    "cup": ("accent", [[(-0.13, 0.07), (0.09, 0.07), (0.05, -0.12), (-0.09, -0.12)], bar((-0.17, -0.16), (0.13, -0.16), 0.03), *ring_of(0.05, 0.025, 6, 0.1, 0.0, -1.5, 3.0), bar((-0.06, 0.11), (-0.04, 0.18), 0.02), bar((0.02, 0.11), (0.04, 0.18), 0.02)]),
    "book": ("accent", [[(-0.02, -0.1), (-0.02, 0.11), (-0.18, 0.15), (-0.18, -0.06)], [(0.02, -0.1), (0.02, 0.11), (0.18, 0.15), (0.18, -0.06)]]),
    "key": ("accent", [*ring_of(0.075, 0.04, 10, -0.1, 0.0), bar((-0.03, 0), (0.2, 0), 0.04), bar((0.12, 0), (0.12, -0.09), 0.035), bar((0.18, 0), (0.18, -0.07), 0.035)]),
    "fish": ("accent", [[(-0.18, 0), (-0.08, 0.08), (0.04, 0.07), (0.12, 0), (0.04, -0.07), (-0.08, -0.08)], [(0.09, 0), (0.2, 0.09), (0.2, -0.09)]]),
    "pretzel": ("accent", [*ring_of(0.07, 0.035, 9, -0.07, 0.02), *ring_of(0.07, 0.035, 9, 0.07, 0.02), *ring_of(0.15, 0.035, 10, 0, 0.02, 3.4, 2.6)]),
}
TRADES = {
    "gunsmith": ("red", [*ring_of(0.17, 0.035, 20), *[bar((c * 0.08, s * 0.08), (c * 0.25, s * 0.25), 0.035) for c, s in ((1, 0), (-1, 0), (0, 1), (0, -1))], circle(0, 0, 0.03, 8)]),
    "outfitter": ("blue", [*ring_of(0.12, 0.07, 16), *[bar((math.cos(a) * 0.13, math.sin(a) * 0.13), (math.cos(a) * 0.22, math.sin(a) * 0.22), 0.07) for a in [math.tau * i / 8 for i in range(8)]]]),
    "garage": ("green", [bar((-0.14, -0.14), (0.1, 0.1), 0.065), *ring_of(0.075, 0.05, 8, 0.14, 0.14, 1.4, 4.9), *ring_of(0.06, 0.045, 8, -0.16, -0.16, 0, math.tau)]),
}


def hang(name, back, polygons, big):
    @kit(f"sign-{name}", wall=False)
    def build(part):
        bracket(part, big)
        shapes(part, "gold" if big == 1 else "white", board(part, back, big=big), polygons, big)


for key, (back, polygons) in SIGNS.items():
    hang(key, back, polygons, 1.0)
for key, (back, polygons) in TRADES.items():
    hang(key, back, polygons, 1.7)


@kit("cornice")
def cornice(part):
    """1 m of moulding under the eaves, its top at the origin."""
    bars(part, "trim", [(-0.5, -0.09, 0.5, -0.09, 0.18, 0.3), (-0.5, -0.24, 0.5, -0.24, 0.14, 0.18), (-0.5, -0.42, 0.5, -0.42, 0.06, 0.08)])
    bars(part, "trim", [(x, -0.3, x, -0.18, 0.12, 0.25) for x in (-0.25, 0.25)])


@kit("band")
def band(part):
    bars(part, "trim", [(-0.5, 0, 0.5, 0, 0.16, 0.07), (-0.5, 0.1, 0.5, 0.1, 0.05, 0.11)])


@kit("quoins")
def quoins(part):
    """1.2 m of corner stones, long and short, beside the corner at x = 0."""
    for i, wide in enumerate((0.55, 0.36, 0.55, 0.36)):
        part.box("trim", (wide / 2, 0.0, 0.15 + i * 0.3), (wide, 0.09, 0.28), 0)


@kit("gutter", wall=False)
def gutter(part):
    """1 m of gutter along an eave."""
    part.beams("zinc", [((-0.5, 0, -0.06), (0.5, 0, -0.06), 0.13, 0.02), ((-0.5, -0.065, 0), (0.5, -0.065, 0), 0.02, 0.13), ((-0.5, 0.065, 0), (0.5, 0.065, 0), 0.02, 0.13)])


@kit("downpipe")
def downpipe(part):
    """1 m of pipe down a wall."""
    part.rods("zinc", [((0, -0.1, 0), (0, -0.1, 1), 0.05)], 7)


@kit("dormer", wall=False)
def dormer(part):
    """A window in the roof, its face at the origin and its body running back
    2.4 m into the slope."""
    w, h, back = 0.78, 1.5, 2.4
    part.hull("wall", [(s * w, y, z) for s in (-1, 1) for y in (0, back) for z in (-0.7, h)] + [(0, y, h + 0.52) for y in (0, back)], 0)
    glazing(part, 0.95, 1.2, 2, (0.6,), z=0.15, curtains=1, off=0.0)
    frame(part, "trim", 0, 0.15, 0.95, 1.2, 0.1, 0.07)
    bars(part, "trim", [(-0.7, 0.0, 0.7, 0.0, 0.09, 0.16)])
    for s in (-1, 1):
        rise = Vector((s * 0.66, 0, 1.0)).normalized()
        part.beams("roof", [((s * (w + 0.2), (back - 0.22) / 2, h - 0.1), (0, (back - 0.22) / 2, h + 0.57), back + 0.22, 0.07, rise)])
        part.beams("trim", [((s * (w + 0.2), -0.23, h - 0.14), (0, -0.23, h + 0.53), 0.05, 0.13, rise)])


@kit("chimney", wall=False)
def chimney(part):
    """Its foot 1.2 m down inside the roof."""
    part.box("wall", (0, 0, 1.05), (1.15, 0.62, 2.1), 0)
    part.box("trim", (0, 0, 2.06), (1.32, 0.8, 0.14), 0)
    part.box("trim", (0, 0, 1.9), (1.22, 0.7, 0.1), 0)
    for i, x in enumerate((-0.32, 0.0, 0.32)):
        part.lathe("clay", (x, 0, 2.12), Z, [(0, 0.13), (0.34 + 0.08 * (i % 2), 0.1), (0.36 + 0.08 * (i % 2), 0.13), (0.42 + 0.08 * (i % 2), 0.13), (0.42 + 0.08 * (i % 2), 0)], 8)


@kit("roof-kit", wall=False)
def roof_kit(part):
    """What stands on a flat roof: a stair hut, a water tank, vents."""
    part.box("wall", (-1.6, 0.4, 1.15), (2.4, 2.0, 2.5), 0)
    part.box("trim", (-1.6, 0.4, 2.46), (2.7, 2.3, 0.14), 0)
    panel(part, "wood", -1.6, 0.0, 0.9, 1.95, 0.62, 0.05)
    part.lathe("zinc", (1.5, 0.3, 0.45), Z, [(0, 0.75), (1.35, 0.75), (1.6, 0.1), (1.6, 0)], 16)
    part.beams("iron", [((1.5 + a * 0.5, 0.3 + b * 0.5, -0.1), (1.5 + a * 0.5, 0.3 + b * 0.5, 0.45), 0.08, 0.08) for a in (-1, 1) for b in (-1, 1)])
    for x, y in ((0.2, -1.1), (0.7, -0.9), (2.6, -0.9)):
        part.lathe("zinc", (x, y, -0.1), Z, [(0, 0.1), (0.7, 0.1), (0.72, 0.18), (0.85, 0.05), (0.85, 0)], 8)


# A church.


def pointed(part, surface, wide, tall, out, thick=0.02, z=0.0):
    """A pointed-arch panel."""
    w, spring = wide / 2, tall - wide * 0.8
    arc = [(w - (1 - math.cos(a)) * w * 1.0, spring + math.sin(a) * wide * 0.8) for a in (0.0, 0.45, 0.9, 1.25, math.pi / 2)]
    outline = [(w, 0), *arc, *[(-x, h) for x, h in reversed(arc[:-1])], (-w, 0)]
    part.hull(surface, [(x, -out + t, z + h) for x, h in outline for t in (0, thick)], 0)
    return [(x, z + h) for x, h in outline]


@kit("church-window")
def church_window(part):
    """1.6 m wide and 5 m tall."""
    outline = pointed(part, "glass", 1.5, 4.9, 0.02)
    bars(part, "stone", [(*a, *b, 0.2, 0.16) for a, b in zip(outline, outline[1:])] + [(-0.95, -0.08, 0.95, -0.08, 0.18, 0.3)])
    bars(part, "stone", [(0, 0, 0, 3.9, 0.09, 0.1), (0, 3.9, 0.42, 4.35, 0.08, 0.09), (0, 3.9, -0.42, 4.35, 0.08, 0.09)])
    colours = ("blue", "red", "gold", "green")
    for i in range(6):
        for s in (-1, 1):
            panel(part, colours[(i + (s > 0)) % 4], s * 0.36, 0.25 + i * 0.6, 0.34, 0.38, 0.026, 0.006)
    bars(part, "iron", [(-0.72, 0.6 * i + 0.1, 0.72, 0.6 * i + 0.1, 0.03, 0.035) for i in range(1, 7)])


@kit("church-door")
def church_door(part):
    pointed(part, "wood", 2.4, 4.2, 0.05, 0.05)
    bars(part, "iron", [(s * 0.1, z, s * 1.0, z, 0.07, 0.02, 0.05) for s in (-1, 1) for z in (0.6, 1.5, 2.4)] + [(0, 0, 0, 3.9, 0.03, 0.02, 0.05)])
    for i, (wide, out) in enumerate(((2.5, 0.2), (2.95, 0.34), (3.4, 0.5))):
        w, spring = wide / 2, 4.2 - 2.4 * 0.8
        arc = [(w - (1 - math.cos(a)) * w, spring + math.sin(a) * (wide * 0.8)) for a in (0.0, 0.3, 0.6, 0.9, 1.2, math.pi / 2)]
        line = [(w, -0.3), *arc, *[(-x, h) for x, h in reversed(arc[:-1])], (-w, -0.3)]
        bars(part, "stone", [(*a, *b, 0.24, out) for a, b in zip(line, line[1:])])
    part.box("stone", (0, -0.6, -0.22), (4.2, 1.2, 0.4), 0)
    part.box("stone", (0, -0.85, -0.38), (4.8, 1.7, 0.4), 0)


@kit("buttress")
def buttress(part):
    """10 m tall, to be stretched."""
    part.box("wall", (0, -0.55, 2.6), (0.9, 1.1, 6.0), 0)
    part.box("wall", (0, -0.35, 6.6), (0.8, 0.7, 4.4), 0)
    for z, deep, wide in ((5.6, 1.2, 1.0), (8.8, 0.8, 0.9)):
        part.hull("trim", [(s * wide / 2, y, h) for s in (-1, 1) for y, h in ((0, z), (-deep, z), (0, z + deep * 0.9))], 0)


@kit("belfry")
def belfry(part):
    """A louvred opening 1.4 m wide and 3.6 m tall."""
    pointed(part, "dark", 1.4, 3.6, 0.02)
    outline = pointed(part, "dark", 1.4, 3.6, 0.021)
    bars(part, "stone", [(*a, *b, 0.2, 0.2) for a, b in zip(outline, outline[1:])] + [(-0.9, -0.08, 0.9, -0.08, 0.16, 0.3)])
    part.beams("wood", [((-0.62, -0.07, 0.2 + i * 0.27), (0.62, -0.07, 0.2 + i * 0.27), 0.2, 0.025, (0, -0.6, 0.8)) for i in range(10)])


@kit("clock")
def clock(part):
    """A clock face 2 m across, its middle at the origin."""
    part.lathe("white", (0, 0, 0), (0, -1, 0), [(0, 0.95), (0.06, 0.95), (0.06, 0)], 28)
    part.ring("gold", (0, -0.07, 0), Y, 0.97, 0.06, 28, 6)
    marks = [(0.72 * math.sin(a), 0.72 * math.cos(a), 0.86 * math.sin(a), 0.86 * math.cos(a), 0.07 if i % 3 == 0 else 0.04, 0.015, 0.06) for i, a in enumerate(math.tau * i / 12 for i in range(12))]
    bars(part, "dark", [*marks, (0, -0.1, 0.33, 0.36, 0.07, 0.015, 0.075), (0.02, -0.14, -0.2, 0.68, 0.045, 0.015, 0.09)])


@kit("finial", wall=False)
def finial(part):
    """A gilt ball and cross for the top of a spire."""
    part.rods("iron", [((0, 0, -0.6), (0, 0, 0.4), 0.07)], 8)
    part.ball("gold", (0, 0, 0.45), 0.28, 6, 12)
    part.beams("gold", [((0, 0, 0.6), (0, 0, 2.3), 0.1, 0.1), ((-0.5, 0, 1.75), (0.5, 0, 1.75), 0.1, 0.1)])


@kit("lantern-turret", wall=False)
def lantern_turret(part):
    """The clock turret on a town hall's ridge."""
    part.box("wall", (0, 0, 0.9), (2.4, 2.4, 3.4), 0)
    part.box("trim", (0, 0, 2.6), (2.8, 2.8, 0.2), 0)
    for i in range(8):
        a = math.tau * (i + 0.5) / 8
        part.beams("trim", [((math.cos(a) * 0.95, math.sin(a) * 0.95, 2.7), (math.cos(a) * 0.95, math.sin(a) * 0.95, 4.4), 0.18, 0.18)])
    part.lathe("trim", (0, 0, 4.35), Z, [(0, 1.2), (0.18, 1.3), (0.2, 0)], 16)
    part.lathe("zinc", (0, 0, 4.5), Z, [(0, 1.2), (0.5, 1.12), (1.0, 0.8), (1.35, 0.35), (1.7, 0.16), (2.5, 0.05), (2.5, 0)], 16, smooth=60)
    part.ball("gold", (0, 0, 7.05), 0.16, 5, 10)
    part.lathe("gold", (0, 0, 3.0), Z, [(0, 0.42), (0.1, 0.36), (0.5, 0.26), (0.7, 0.1), (0.7, 0)], 12)


# The market place.


@kit("fountain", wall=False)
def fountain(part):
    """5 m across: a basin, two bowls and falling water."""
    r = 2.45
    part.lathe("stone", (0, 0, -0.8), Z, [(0, r + 0.45), (1.0, r + 0.45), (1.0, r + 0.05), (1.45, r - 0.02), (1.5, r + 0.12), (1.66, r + 0.12), (1.7, r + 0.02), (1.7, r - 0.32), (0.9, r - 0.36), (0.9, 0)], 32)
    part.lathe("water", (0, 0, 0.62), Z, [(0, r - 0.3), (0.04, 0)], 32)
    part.lathe("stone", (0, 0, 0.0), Z, [(0, 0.75), (0.5, 0.72), (0.62, 0.45), (1.0, 0.3), (1.6, 0.26), (1.75, 0.5), (1.95, 1.15), (2.08, 1.3), (2.14, 1.26), (2.05, 1.08), (2.0, 0.3), (2.3, 0.2), (2.7, 0.16), (2.8, 0.3), (2.95, 0.62), (3.02, 0.62), (2.97, 0.45), (2.95, 0.15), (3.15, 0.12), (3.35, 0.2), (3.55, 0.1), (3.6, 0)], 24)
    part.lathe("water", (0, 0, 2.06), Z, [(0, 1.18), (0.02, 0)], 24)
    part.lathe("water", (0, 0, 2.96), Z, [(0, 0.55), (0.02, 0)], 16)
    for ring, high, low, out, n in ((1.27, 2.1, 0.64, 0.35, 12), (0.6, 2.98, 2.08, 0.22, 8)):
        for i in range(n):
            a = math.tau * (i + 0.5) / n
            way = Vector((math.cos(a), math.sin(a), 0))
            pts = [way * (ring + out * t) + Vector((0, 0, high + (low - high) * t * t + 0.06 * math.sin(t * 3))) for t in (0, 0.35, 0.7, 1)]
            part.rods("water", [(p, q, 0.028) for p, q in zip(pts, pts[1:])], 5)


def stall(part, wares):
    """3.4 m by 2.2 m: posts, a striped canopy, and a counter of wares."""
    part.beams("wood", [((x, y, -0.5), (x, y, 2.35 + (0.35 if y > 0 else 0)), 0.09, 0.09) for x in (-1.6, 1.6) for y in (-1.0, 1.0)])
    n = 10
    slope = Vector((0, 0.13, 1))
    for i in range(n):
        x = -1.8 + (i + 0.5) * 3.6 / n
        colour = "accent" if i % 2 else "cloth"
        part.beams(colour, [((x, -1.45, 2.22), (x, 1.2, 2.72), 3.6 / n, 0.02, slope), ((x, -1.45, 2.23), (x, -1.45, 2.0), 3.6 / n, 0.015, Y)])
        part.hull(colour, [(x + s * 1.8 / n, y, 2.0) for s in (-1, 1) for y in (-1.443, -1.457)] + [(x, y, 1.9) for y in (-1.443, -1.457)], 0)
    part.beams("wood", [((-1.6, -0.55, 0.86), (1.6, -0.55, 0.86), 1.1, 0.06), ((-1.6, -1.07, 0.45), (1.6, -1.07, 0.45), 0.03, 0.78)])
    part.beams("wood", [((-1.6, 0.75, 1.25), (1.6, 0.75, 1.25), 0.45, 0.05), ((-1.6, 0.95, 0.4), (1.6, 0.95, 0.4), 0.04, 1.5)])
    rnd = part.random
    for i in range(5):
        x = -1.28 + i * 0.64
        colour = wares[i % len(wares)]
        # Tilted crates heaped with fruit, or rolls of cloth and pots.
        part.beams("shelf", [((x - 0.28, -0.72, 0.97), (x + 0.28, -0.72, 0.97), 0.62, 0.14, (0, -0.25, 1))])
        for k in range(11):
            part.ball(colour, (x + rnd.uniform(-0.2, 0.2), -0.74 + rnd.uniform(-0.22, 0.22), 1.07 + rnd.uniform(-0.01, 0.06)), 0.075, 3, 6)
        part.box(wares[(i + 2) % len(wares)], (x, 0.75, 1.38), (0.36, 0.3, rnd.uniform(0.16, 0.34)), 0)
    for x in (-1.15, 0.1, 1.2):
        part.box("shelf", (x, -1.42, 0.12), (0.52, 0.38, 0.32), 0)
        for k in range(6):
            part.ball(wares[int(x * 3) % len(wares)], (x + rnd.uniform(-0.17, 0.17), -1.42 + rnd.uniform(-0.1, 0.1), 0.31), 0.085, 3, 6)


kit("stall-0", wall=False)(lambda part: stall(part, ("red", "orange", "green", "yellow")))
kit("stall-1", wall=False)(lambda part: stall(part, ("blue", "white", "pink", "gold")))
kit("stall-2", wall=False)(lambda part: stall(part, ("green", "leaf", "orange", "red")))


@kit("parapet-post", wall=False)
def parapet_post(part):
    part.box("stone", (0, 0, 0.3), (0.72, 0.72, 1.7), 0)
    part.box("stone", (0, 0, 1.18), (0.86, 0.86, 0.12), 0)
    part.ball("stone", (0, 0, 1.42), 0.24, 5, 10)


def finish(name, build, wall):
    part = Part(name, PALETTE)
    part.vary = 0.06
    build(part)
    obj = part.join()
    mesh = obj.data
    if wall:
        bm = bmesh.new()
        bm.from_mesh(mesh)
        # Nothing behind the wall's face, or turned to it, is ever seen.
        hidden = [f for f in bm.faces if f.normal.y > 0.95 or all(v.co.y > -0.003 for v in f.verts)]
        if name.startswith("window"):
            # A town has thousands: no ends of bars, nor edges of panes.
            panes = [i for i, n in enumerate(part.names) if n in ("glass", "curtain")]
            hidden = {*hidden, *(f for f in bm.faces if f.calc_area() < 0.003 or (f.material_index in panes and abs(f.normal.y) < 0.5))}
        bmesh.ops.delete(bm, geom=list(hidden), context="FACES")
        bm.to_mesh(mesh)
        bm.free()
    shade(mesh, 0.45, None)
    layer = mesh.color_attributes["shade"].data
    names = part.names
    colours = {n: _linear(OWN[n][1]) if n in OWN else (1, 1, 1) for n in names}
    for face in mesh.polygons:
        colour = colours[names[face.material_index]]
        for loop in face.loop_indices:
            level = layer[loop].color[0]
            layer[loop].color = (*(level * float(c) for c in colour), 1)
    # One material per surface and role.
    slots = sorted({PALETTE[names[f.material_index]].texture for f in mesh.polygons})
    indices = [slots.index(PALETTE[names[f.material_index]].texture) for f in mesh.polygons]
    mesh.materials.clear()
    for slot in slots:
        mesh.materials.append(bpy.data.materials.get(slot) or bpy.data.materials.new(slot))
    mesh.polygons.foreach_set("material_index", indices)
    return obj


def preview(objects, target):
    """A contact sheet of every part in its vertex colours."""
    scene = bpy.context.scene
    x = z = 0.0
    tall = 0.0
    for obj in objects:
        low = [min(v.co[i] for v in obj.data.vertices) for i in range(3)]
        high = [max(v.co[i] for v in obj.data.vertices) for i in range(3)]
        if x + high[0] - low[0] > 32:
            x, z, tall = 0.0, z - tall - 0.8, 0.0
        obj.location = (x - low[0], 0, z - high[2])
        x += high[0] - low[0] + 0.7
        tall = max(tall, high[2] - low[2])
    z -= tall
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = 38
    camera.location, camera.rotation_euler = (24, -40, z / 2 + 14), (math.radians(72), 0, math.radians(12))
    camera.location = Vector((16, 0, z / 2)) - camera.rotation_euler.to_matrix() @ Vector((0, 0, -60))
    scene.camera = camera
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "STUDIO"
    scene.display.shading.color_type = "VERTEX"
    scene.display.shading.show_cavity = True
    scene.render.resolution_x, scene.render.resolution_y = 2000, 1500
    scene.render.filepath = str(Path(target).resolve())
    bpy.ops.render.render(write_still=True)
    for obj in objects:
        obj.location = (0, 0, 0)


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    reset()
    objects = [finish(name, *how) for name, how in PARTS.items()]
    for obj in objects:
        print(f"  {obj.data.name}: {sum(len(p.vertices) - 2 for p in obj.data.polygons)} triangles")
    if args:
        preview(objects, args[0])

    export(OUT, objects)


main()
