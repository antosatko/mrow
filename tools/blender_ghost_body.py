"""The shape of the ghost car for `blender_ghost.py`, a fastback coupe of the
late thirties, in car space: +Y forward, origin at the middle of the
collider, resting wheels' centres at `HUB`. Every panel that can be missing
is cut from the same skin as the body, so it fits the hole it leaves."""

import math

import bmesh
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

from blender_bodywork import Shell, curve, disc
from blender_kit import solid
from blender_wheels import dish, tyre

X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
HUB = -0.5
AXLE = (0.72, 1.32)  # half track, half wheelbase
RADIUS = 0.34
LAMP = (0.53, 1.62, 0.07)  # middle of a headlight's rim, on the right
SHEET = 0.028  # thickness of the bodywork

# The cabin and tail in plan, from the sill to the roof: height, front, rear,
# half width.
CABIN = [
    (-0.56, 0.8, -1.9, 0.6), (-0.48, 0.84, -2.02, 0.655), (-0.3, 0.86, -2.1, 0.685), (-0.08, 0.86, -2.1, 0.7), (0.05, 0.85, -2.05, 0.695), (0.11, 0.84, -1.99, 0.68),
    (0.14, 0.8, -1.94, 0.655), (0.25, 0.7, -1.79, 0.625), (0.4, 0.57, -1.54, 0.585), (0.52, 0.455, -1.29, 0.55), (0.6, 0.355, -1.08, 0.51), (0.66, 0.22, -0.85, 0.44), (0.7, 0.02, -0.6, 0.31), (0.715, -0.15, -0.4, 0.13),
]
# The nose along the car: position, half width, top, bottom.
NOSE = [(0.6, 0.655, 0.12, -0.5), (0.86, 0.64, 0.155, -0.5), (1.2, 0.545, 0.14, -0.5), (1.5, 0.445, 0.1, -0.5), (1.74, 0.345, 0.035, -0.48), (1.87, 0.26, -0.03, -0.45), (1.93, 0.15, -0.12, -0.38)]
# Fenders: position, middle, half width, top, bottom.
FRONT = [(1.99, 0.62, 0.09, -0.3, -0.42), (1.94, 0.63, 0.15, -0.2, -0.5), (1.8, 0.655, 0.185, -0.06, -0.56), (1.6, 0.67, 0.195, 0.02, -0.58), (1.35, 0.675, 0.195, 0.045, -0.58), (1.1, 0.675, 0.195, 0.01, -0.58), (0.86, 0.675, 0.19, -0.12, -0.58), (0.7, 0.68, 0.175, -0.3, -0.58), (0.57, 0.685, 0.155, -0.46, -0.58), (0.48, 0.69, 0.13, -0.53, -0.58)]
REAR = [(-0.6, 0.69, 0.13, -0.52, -0.58), (-0.72, 0.685, 0.155, -0.4, -0.58), (-0.9, 0.68, 0.18, -0.18, -0.58), (-1.12, 0.675, 0.19, -0.03, -0.58), (-1.36, 0.67, 0.195, 0.03, -0.58), (-1.62, 0.655, 0.19, -0.03, -0.57), (-1.88, 0.625, 0.17, -0.17, -0.55), (-2.08, 0.585, 0.13, -0.32, -0.52), (-2.17, 0.56, 0.07, -0.4, -0.48)]

# Openings, as (y, z) or (x, z) points.
DOOR = [(0.58, 0.12), (0.36, 0.585), (-0.5, 0.585), (-0.5, -0.45), (0.44, -0.45), (0.58, -0.22)]
DOOR_WINDOW = [(0.49, 0.17), (0.315, 0.535), (-0.44, 0.535), (-0.44, 0.17)]
QUARTER_WINDOW = [(-0.57, 0.17), (-1.14, 0.17), (-1.06, 0.33), (-0.9, 0.47), (-0.57, 0.535)]
WINDSCREEN = [(0.022, 0.175), (0.54, 0.175), (0.455, 0.53), (0.022, 0.55)]
BACKLIGHT = [(0.02, 0.27), (0.25, 0.27), (0.2, 0.45), (0.02, 0.47)]
BOOT = [(-0.4, -0.28), (0.4, -0.28), (0.4, 0.1), (0.3, 0.215), (-0.3, 0.215), (-0.4, 0.1)]
BONNET = (0.88, 1.76, -0.07)  # rear, front and lower edge


def power(value, exponent):
    return math.copysign(abs(value) ** exponent, value)


def lofted(rings):
    """A closed bmesh through rings of as many points each."""
    bm = bmesh.new()
    rows = [[bm.verts.new(p) for p in ring] for ring in rings]
    for a, b in zip(rows, rows[1:]):
        for i in range(len(a)):
            j = (i + 1) % len(a)
            bm.faces.new((a[i], a[j], b[j], b[i]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def refined(rows, step):
    """Rows of numbers with more put between, smoothly, about `step` apart."""
    out = []
    for i in range(len(rows) - 1):
        a, b, c, d = (rows[min(max(k, 0), len(rows) - 1)] for k in range(i - 1, i + 3))
        count = max(round(math.dist(b[:2], c[:2]) / step), 1)
        for s in range(count):
            t = s / count
            out.append(tuple(0.5 * (2 * q + (r - p) * t + (2 * p - 5 * q + 4 * r - s_) * t * t + (3 * q - p - 3 * r + s_) * t**3) for p, q, r, s_ in zip(a, b, c, d)))
    return [*out, rows[-1]]


def cabin(inset=0.0, low=-9.0, high=9.0, rear=-9.0, sides=48):
    """The cabin's skin, or what is `inset` inside it between two heights and
    ahead of `rear`."""
    spots = {k: curve([(row[0], row[k]) for row in CABIN]) for k in (1, 2, 3)}
    if inset:
        low, high = max(low, CABIN[0][0]), min(high, CABIN[-2][0] - inset)
    heights = [row[0] for row in CABIN if low < row[0] < high]
    if inset:
        heights = [low, *heights, high]
    rings = []
    for z in heights:
        # The widest place, the same whether or not the rear is cut short.
        middle = spots[2](z) + (spots[1](z) - spots[2](z)) * 0.52
        front, back, half = spots[1](z) - inset, max(spots[2](z) + inset, rear), spots[3](z) - inset
        ring = []
        for i in range(sides):
            a = math.tau * (i + 0.5) / sides
            c, s = math.cos(a), math.sin(a)
            n = 6.0 if c > 0 or back == rear else 2.9
            ring.append((half * power(s, 2 / n), middle + (front - middle if c > 0 else middle - back) * power(c, 2 / n), z))
        rings.append(ring)
    return lofted(rings)


def nose(inset=0.0, front=9.0, sides=32):
    rings = []
    for y, half, top, bottom in refined(NOSE, 0.12):
        if y > front:
            break
        half, top, bottom = half - inset, top - inset, bottom + inset
        mid, tall = (top + bottom) / 2, (top - bottom) / 2
        rings.append([(half * power(math.cos(a), 0.66), y, mid + tall * power(math.sin(a), 0.72)) for a in (math.tau * (i + 0.5) / sides for i in range(sides))])
    return lofted(rings)


def fender(table, side, sides=22):
    rings = []
    for y, x, half, top, bottom in refined(table, 0.13):
        mid, tall = (top + bottom) / 2, (top - bottom) / 2
        rings.append([(side * (x + half * power(math.cos(a), 0.8)), y, mid + tall * power(math.sin(a), 0.72)) for a in (math.tau * (i + 0.5) / sides for i in range(sides))])
    return lofted(rings)


class Skin(Shell):
    """A whole skin to lay seams, trims and glass on, before it is cut."""

    def __init__(self, part, bm):
        self.part = part
        self.tree = BVHTree.FromBMesh(bm)
        bm.free()


def arches():
    return [disc(s * AXLE[1], HUB + 0.03, RADIUS + 0.06, *sorted((t * 0.44, t * 1.1))) for s in (-1, 1) for t in (-1, 1)]


def windows():
    flip = lambda outline: [(-x, z) for x, z in outline]
    cuts = [solid(QUARTER_WINDOW, 0, *sorted((s * 0.3, s * 1.0))) for s in (-1, 1)]
    cuts.append(solid(DOOR_WINDOW, 0, 0.3, 1.0))
    for outline in (WINDSCREEN, flip(WINDSCREEN)):
        cuts.append(solid(outline, 1, 0.2, 1.3))
    for outline in (BACKLIGHT, flip(BACKLIGHT)):
        cuts.append(solid(outline, 1, -2.6, -0.95))
    return cuts


def shards(part, skin, outline, way, pieces):
    """What is left of a window's glass: triangles in its corners. Each piece
    is (corner, share towards the next corner, share towards the one
    before)."""
    axis = max(range(3), key=lambda i: abs(way[i]))
    solids = []
    for corner, ahead, back in pieces:
        a, b, c = (Vector(outline[(corner + d) % len(outline)]) for d in (0, 1, -1))
        points = []
        for flat in (a, a.lerp(b, ahead), a.lerp((b + c) / 2, min(ahead, back) * 0.55), a.lerp(c, back)):
            co = [*flat]
            co.insert(axis, 0)
            at, normal = skin.hit(co, way)
            if at is None:
                break
            points.append(at - normal * SHEET * 0.5)
        if len(points) == 4:
            uvs = [(0, 0), (0.2, 0), (0.2, 0.2), (0, 0.2)]
            solids.append((points, [(0, 1, 2, 3), (3, 2, 1, 0)], uvs * 2))
    if solids:
        part._batch("glass", solids, False)


def bent_bar(part, surface, path, tall, deep):
    """A flat bar through `path`, standing `tall`."""
    path = [Vector(p) for p in path]
    for a, b in zip(path, path[1:]):
        out = Vector((b - a).cross(Vector(Z))).normalized() * deep / 2
        part.hull(surface, [p + out * s + Vector((0, 0, h * tall / 2 * (0.6 if s > 0 else 1))) for p in (a, b) for s in (-1, 1) for h in (-1, 1)], 0.0)


def body(part, open_boot=False):
    """The car without its left door, bonnet, left headlight, engine and
    wheels."""
    skin, prow = Skin(part, cabin()), Skin(part, nose())
    cuts = [cabin(SHEET, -0.47, 0.12, -0.95), cabin(SHEET, 0.09, 9.0), *windows(), solid(DOOR, 0, -1.0, -0.3), *arches()]
    if open_boot:
        cuts += [solid(BOOT, 1, -3.0, -1.5), solid([(-0.44, -2.0), (0.44, -2.0), (0.44, -1.0), (-0.44, -1.0)], 2, -0.36, 0.14)]
    part._add(cabin(), "paint", smooth=30, cuts=cuts)
    rear, front, edge = BONNET
    bay = nose(SHEET, 1.8)
    bay_back = solid([(-0.9, 0.0), (0.9, 0.0), (0.9, 0.9), (-0.9, 0.9)], 2, -1, 1)
    lid = solid([(-0.9, rear), (0.9, rear), (0.9, front), (-0.9, front)], 2, edge, 1)
    part._add(nose(), "paint", smooth=30, cuts=[bay, bay_back, lid, *arches()])
    part._add(nose(SHEET * 0.5), "rust", within=solid([(-0.9, rear - 0.015), (0.9, rear - 0.015), (0.9, rear + 0.005), (-0.9, rear + 0.005)], 2, -1, 1))
    for side in (-1, 1):
        for table in (FRONT, REAR):
            part._add(fender(table, side), "paint", smooth=40, cuts=arches())
        # Running boards, their ribbed rubber gone in places.
        part.box("paint", (side * 0.74, -0.06, -0.55), (0.24, 1.16, 0.045), 0.012)
        for i in range(4):
            if side > 0 or i != 2:
                part.box("rubber", (side * (0.665 + i * 0.045), -0.06, -0.525), (0.022, 1.05, 0.012), 0.003)
        # Hubs, which show where a wheel is missing.
        for y in (-1, 1):
            at = Vector((side * 0.5, y * AXLE[1], HUB))
            part.lathe("rust", at, (side, 0, 0), [(0, 0.135), (0.1, 0.135), (0.11, 0.12), (0.11, 0.05), (0.16, 0.045), (0.165, 0)], 20)
            part.bolts("iron", at + Vector((side * 0.11, 0, 0)), (side, 0, 0), 0.085, 5, 0.012)
        # Tail lamps on the rear fenders: their cases.
        part.lathe("chrome", (side * 0.6, -1.9, -0.09), (0, -1, -0.12), [(-0.12, 0), (-0.05, 0.03), (0.02, 0.042), (0.05, 0.042), (0.05, 0)], 12, smooth=50)
    for y in (-1, 1):
        part.rod("iron", (-0.5, y * AXLE[1], HUB), (0.5, y * AXLE[1], HUB), 0.04, sides=10)
    for x in (-0.32, 0.32):
        part.box("iron", (x, 0, -0.53), (0.07, 3.7, 0.09), 0.0)

    # Seams, handles and trims. The left door leaves a hole instead.
    skin.line("dark", [(0, y, z) for y, z in DOOR], (-1, 0, 0), width=0.01, lift=0.0025, closed=True)
    part.box("chrome", (0.705, -0.38, 0.0), (0.02, 0.12, 0.022), 0.005)
    skin.line("chrome", [(0, 0.6, 0.085), (0, -1.75, 0.085)], (-1, 0, 0), width=0.018, thick=0.006)
    for a, b in ((0.74, 0.6), (-0.52, -1.75)):
        skin.line("chrome", [(0, a, 0.085), (0, b, 0.085)], (1, 0, 0), width=0.018, thick=0.006)
    if open_boot:
        boot_lid(part)
    else:
        skin.line("dark", [(x, 0, z) for x, z in BOOT], (0, 1, 0), width=0.01, lift=0.0025, closed=True)
        part.box("chrome", (0, -2.09, -0.2), (0.12, 0.03, 0.03), 0.006)
    # A thin spine down the tail, between the split rear windows.
    skin.line("chrome", [(0, -1.15, 0.9), (0, -1.75, 0.9)], (0, 0, -1), width=0.016, thick=0.008)
    for sign, pieces in ((1, ((1, 0.3, 0.45), (3, 0.12, 0.3))), (-1, ((0, 0.22, 0.3), (1, 0.5, 0.2), (2, 0.2, 0.25)))):
        shards(part, skin, [(sign * x, z) for x, z in WINDSCREEN], (0, -1, 0), pieces)
    shards(part, skin, DOOR_WINDOW, (-1, 0, 0), ((3, 0.35, 0.5), (2, 0.2, 0.15)))
    shards(part, skin, QUARTER_WINDOW, (1, 0, 0), ((0, 0.4, 0.45), (4, 0.25, 0.2)))
    shards(part, skin, [(-x, z) for x, z in BACKLIGHT], (0, 1, 0), ((0, 0.6, 0.5), (2, 0.3, 0.3)))

    # The grille: a waterfall of bars down the nose, a few lost.
    for i in range(-6, 7):
        prow.line("dark", [(i * 0.034, 0, -0.07), (i * 0.034, 0, -0.37)], (0, -1, 0), width=0.036, lift=0.0025)
        if i not in (-4, 3):
            x = i * 0.034
            reach = 0.02 + 0.05 * (abs(i) / 6) ** 2
            prow.line("chrome", [(x, 0, -0.06 - reach), (x, 0, -0.38 + reach)], (0, -1, 0), width=0.014, thick=0.016)
    prow.line("dark", [(x * s, 0, z) for s, z in ((1, -0.07), (1, -0.37), (-1, -0.37), (-1, -0.07)) for x in (0.215,)], (0, -1, 0), width=0.014, closed=True)
    # Bumpers: one end of the front one is bent down.
    front_bar = [(-0.8, 1.86, -0.52), (-0.6, 2.05, -0.46), (-0.3, 2.13, -0.41), (0.0, 2.15, -0.4), (0.3, 2.13, -0.4), (0.62, 2.07, -0.4), (0.84, 1.9, -0.4)]
    rear_bar = [(0.82, -2.06, -0.4), (0.6, -2.22, -0.4), (0.3, -2.28, -0.4), (0, -2.29, -0.4), (-0.3, -2.28, -0.4), (-0.6, -2.22, -0.41), (-0.82, -2.06, -0.43)]
    for bar, way in ((front_bar, 1), (rear_bar, -1)):
        bent_bar(part, "chrome", bar, 0.095, 0.03)
        for x in (-0.3, 0.3):
            part.box("chrome", (x, way * (2.14 if way > 0 else 2.29), -0.39), (0.035, 0.04, 0.16), 0.01)
            part.box("iron", (x, way * (1.95 if way > 0 else 2.1), -0.44), (0.04, 0.34, 0.03), 0.0)
    # The empty bracket and torn wires of the left headlight.
    x, y, z = LAMP
    part.rod("iron", (-x + 0.02, y - 0.07, z - 0.24), (-x, y - 0.07, z - 0.1), 0.022, sides=8)
    for lean in (-0.05, 0.02, 0.06):
        part.cable("wire", [(-x, y - 0.07, z - 0.11), (-x + lean * 0.4, y - 0.04, z - 0.05), (-x + lean, y + 0.04, z - 0.07 + lean * 0.5)], 0.005, 5, 3)
    interior(part)


def interior(part):
    part.box("paint", (0, 0.63, 0.07), (1.14, 0.14, 0.17), 0.03)
    for x, r in ((-0.38, 0.05), (-0.25, 0.05), (0.02, 0.035)):
        part.lathe("chrome", (x, 0.56, 0.085), (0, -1, 0.1), [(0, r), (0.012, r), (0.012, r * 0.8), (0.004, r * 0.8), (0.004, 0)], 14)
    wheel_ = Vector((-0.32, 0.36, 0.08))
    way = Vector((0, -0.86, 0.5)).normalized()
    part.ring("dark", wheel_, way, 0.185, 0.012, 24, 6)
    part.rod("iron", wheel_, wheel_ - way * 0.32, 0.016, sides=8)
    for a in (0, 2.1, 4.2):
        spoke = way.orthogonal().normalized()
        spoke.rotate(Matrix.Rotation(a, 3, way))
        part.rod("chrome", wheel_, wheel_ + spoke * 0.18, 0.006, sides=5)
    for x in (-0.3, 0.3):
        part.box("hide", (x, -0.08, -0.32), (0.5, 0.5, 0.16), 0.04)
        part.box("hide", (x, -0.38, -0.05), (0.5, 0.13, 0.56), 0.05, turn=(0.16, 0, 0))
    part.box("hide", (0, -0.8, -0.27), (1.0, 0.36, 0.2), 0.04)
    part.cable("iron", [(0, 0.5, -0.46), (0.0, 0.42, -0.3), (-0.02, 0.3, -0.14)], 0.01, 6, 3)
    part.ball("dark", (-0.02, 0.295, -0.125), 0.026, 5, 8)


def boot_lid(part):
    """The boot's lid, thrown up about its upper edge."""
    lid = part._add(cabin(), "paint", smooth=30, within=solid(BOOT, 1, -3.0, -1.4), cuts=[cabin(SHEET, -0.5, 0.4)])
    hinge = Vector((0, -1.84, 0.215))
    lid.data.transform(Matrix.Translation(hinge) @ Matrix.Rotation(-1.15, 4, "X") @ Matrix.Translation(-hinge))
    # Inside: a holed floor, a blanket roll and a box, as if someone may
    # have left something.
    part.box("hide", (0.12, -1.5, -0.28), (0.4, 0.22, 0.16), 0.06, turn=(0, 0, 0.3))
    part.box("rust", (-0.22, -1.6, -0.27), (0.24, 0.32, 0.18), 0.01, turn=(0, 0, -0.2))


def door(part):
    """The left door with its handle, trim and what is left of its glass."""
    skin = Skin(part, cabin())
    gap = 0.006
    middle = Vector((0.0, 0.05))
    outline = [tuple(Vector(p) + (middle - Vector(p)).normalized() * gap) for p in DOOR]
    part._add(cabin(), "paint", smooth=30, within=solid(outline, 0, -1.0, -0.3), cuts=[cabin(SHEET * 1.3, -0.5, 0.64), solid(DOOR_WINDOW, 0, -1.0, 0.0)])
    part.box("chrome", (-0.712, -0.38, 0.0), (0.024, 0.13, 0.024), 0.006)
    part.rod("chrome", (-0.69, -0.33, 0.0), (-0.715, -0.33, 0.0), 0.014, sides=8)
    skin.line("chrome", [(0, 0.56, 0.085), (0, -0.48, 0.085)], (1, 0, 0), width=0.018, thick=0.006)
    # Inner board, crank and hinges.
    part.box("hide", (-0.65, -0.06, -0.12), (0.022, 0.78, 0.42), 0.008)
    part.rod("chrome", (-0.65, 0.14, -0.06), (-0.62, 0.14, -0.06), 0.016, sides=8)
    part.rod("chrome", (-0.625, 0.14, -0.06), (-0.62, 0.2, -0.12), 0.007, sides=6)
    for z in (-0.02, -0.3):
        part.box("iron", (-0.61, 0.55 if z > -0.1 else 0.5, z), (0.03, 0.05, 0.06), 0.004)
    shards(part, skin, DOOR_WINDOW, (1, 0, 0), ((0, 0.25, 0.3), (3, 0.3, 0.55), (2, 0.15, 0.2)))


def bonnet(part):
    """One piece, hinged at the windscreen, with louvres and a mascot."""
    rear, front, edge = BONNET
    skin = Skin(part, nose())
    gap = 0.006
    keep = solid([(-0.9, rear + gap), (0.9, rear + gap), (0.9, front - gap), (-0.9, front - gap)], 2, edge + gap, 1)
    part._add(nose(), "paint", smooth=30, within=keep, cuts=[nose(SHEET * 0.7)])
    skin.line("chrome", [(0, rear + 0.02, 0), (0, front - 0.02, 0)], (0, 0, -1), width=0.022, thick=0.012)
    for side in (-1, 1):
        for i in range(9):
            y = 1.0 + i * 0.065
            skin.line("paint", [(0, y, 0.055), (0, y + 0.012, -0.035)], (-side, 0, 0), width=0.022, thick=0.012)
    # The mascot: a swallow with its wings back.
    top = skin.hit((0, 1.68, 0), (0, 0, -1))[0]
    part.rod("chrome", top, top + Vector((0, 0, 0.035)), 0.012, 0.007, sides=8)
    part.hull("chrome", [top + Vector(p) for p in ((0, 0.075, 0.045), (0.012, 0.03, 0.045), (-0.012, 0.03, 0.045), (0, 0.02, 0.06), (0, -0.09, 0.05), (0, 0.0, 0.03))], 0.0)
    for side in (-1, 1):
        part.hull("chrome", [top + Vector((side * x, y, z)) for x, y, z in ((0.0, 0.035, 0.047), (0.0, -0.015, 0.047), (0.085, -0.1, 0.085), (0.05, -0.02, 0.07), (0.0, 0.01, 0.052))], 0.0)


def lamp_frame(side):
    return Vector((side * LAMP[0], LAMP[1], LAMP[2]))


def headlight(part, side):
    """A bullet-shaped headlight on its foot; `lens` is its glass."""
    at = lamp_frame(side)
    part.lathe("paint", at, Y, [(-0.3, 0), (-0.27, 0.03), (-0.2, 0.066), (-0.1, 0.1), (-0.02, 0.112), (0.0, 0.112)], 24, smooth=60)
    part.lathe("chrome", at, Y, [(-0.012, 0.108), (-0.008, 0.12), (0.014, 0.12), (0.02, 0.112), (0.014, 0.1), (-0.012, 0.1), (-0.012, 0.108)], 24, smooth=50)
    part.rod("paint", at + Vector((-side * 0.02, -0.07, -0.24)), at + Vector((0, -0.07, -0.08)), 0.045, 0.036, sides=12)


def lens(part, surface, side):
    part.lathe(surface, lamp_frame(side), Y, [(0.002, 0.101), (0.012, 0.09), (0.024, 0.05), (0.028, 0)], 24, smooth=70)


def lamps(part):
    """What still shines: the right headlight, the tail lamps and dials."""
    lens(part, "lens", 1)
    for side in (-1, 1):
        part.lathe("lens", (side * 0.6, -1.95, -0.096), (0, -1, -0.12), [(0.0, 0.037), (0.014, 0.03), (0.022, 0)], 12, smooth=60)
    for x in (-0.38, -0.25):
        part.lathe("lens", (x, 0.557, 0.085), (0, -1, 0.1), [(0.002, 0.04), (0.005, 0)], 14)


def wheel(part, worn=False):
    """A tall, narrow wheel at its true size, its hub facing +X; a `worn` one
    has lost its tread."""
    tyre(part, (0, 0, 0), 1, RADIUS, 0.15, 0.215, 0 if worn else 44, 3, 0.009)
    dish(part, (0, 0, 0), 1, 0.215, 0.14, "paint", 5, "iron", 0.3, 10)
    part.lathe("chrome", (0.028 + 0.017, 0, 0), X, [(0, 0.085), (0.018, 0.08), (0.032, 0.05), (0.036, 0)], 20, smooth=60)


def engine(part):
    """A flat-headed four with its gearbox, in the bay."""
    y0 = 1.27
    part.box("iron", (0, y0, -0.24), (0.26, 0.56, 0.24), 0.012)
    part.box("rust", (0, y0, -0.1), (0.24, 0.54, 0.055), 0.008)
    part.hull("rust", [(sx * x, y0 + y, z) for sx in (-1, 1) for x, y, z in ((0.1, 0.24, -0.45), (0.1, -0.24, -0.45), (0.14, 0.27, -0.35), (0.14, -0.27, -0.35))], 0.012)
    for i in range(4):
        y = y0 - 0.195 + i * 0.13
        part.lathe("chrome", (0.03, y, -0.075), Z, [(0, 0.014), (0.02, 0.014), (0.02, 0.008), (0.05, 0.008), (0.05, 0)], 8)
        part.cable("wire", [(0.03, y, -0.03), (0.07, y * 0.6 + y0 * 0.4, 0.02), (0.1, y0, -0.03)], 0.006, 5, 3)
        part.rods("rust", [((-0.12, y, -0.16), (-0.19, y, -0.18), 0.022)], 8)
        for x in (-0.095, 0.095):
            part.lathe("iron", (x, y + 0.06, -0.075), Z, [(0, 0.012), (0.01, 0.012), (0.01, 0)], 6)
    part.lathe("dark", (0.1, y0, -0.12), Z, [(0, 0.035), (0.07, 0.035), (0.1, 0.025), (0.1, 0)], 12)
    # Manifold and its downpipe, carburettor with a round filter, dynamo.
    part.rod("rust", (-0.2, y0 - 0.22, -0.18), (-0.2, y0 + 0.22, -0.18), 0.03, sides=10)
    part.cable("rust", [(-0.2, y0 - 0.2, -0.18), (-0.21, y0 - 0.28, -0.26), (-0.2, y0 - 0.3, -0.42)], 0.024, 8, 4)
    part.box("iron", (-0.17, y0 + 0.02, -0.09), (0.07, 0.08, 0.09), 0.01)
    part.lathe("paint", (-0.15, y0 + 0.02, -0.045), Z, [(0, 0.085), (0.008, 0.095), (0.05, 0.095), (0.06, 0.08), (0.06, 0)], 20, 0.003)
    part.lathe("iron", (0.19, y0 + 0.02, -0.24), Y, [(0, 0.05), (0.2, 0.05), (0.21, 0.03), (0.21, 0)], 14)
    # Fan, pulley and belt ahead; flywheel housing and gearbox behind.
    part.rod("iron", (0, y0 + 0.27, -0.16), (0, y0 + 0.34, -0.16), 0.03, sides=10)
    for i in range(4):
        a = math.tau * i / 4 + 0.4
        out = Vector((math.cos(a), 0, math.sin(a)))
        part.beams("rust", [(Vector((0, y0 + 0.335, -0.16)), Vector((0, y0 + 0.335, -0.16)) + out * 0.17, 0.05, 0.005, (0.4, 1, 0.3))])
    part.lathe("iron", (0, y0 + 0.28, -0.33), Y, [(0, 0.065), (0.03, 0.065), (0.03, 0)], 16)
    part.cable("rubber", [(-0.03, y0 + 0.3, -0.15), (0, y0 + 0.3, -0.125), (0.03, y0 + 0.3, -0.15), (0.065, y0 + 0.3, -0.33), (0, y0 + 0.3, -0.398), (-0.065, y0 + 0.3, -0.33), (-0.03, y0 + 0.3, -0.15)], 0.008, 5, 4)
    part.lathe("iron", (0, y0 - 0.28, -0.27), (0, -1, 0), [(0, 0.16), (0.05, 0.16), (0.1, 0.1), (0.13, 0.085), (0.13, 0)], 18, smooth=40)


def dent(part, centre, radius, push):
    """Pushes in what is near `centre`."""
    centre, push = Vector(centre), Vector(push)
    for piece in part.pieces:
        for vertex in piece.data.vertices:
            near = 1 - (vertex.co - centre).length / radius
            if near > 0:
                vertex.co += push * near * near * (3 - 2 * near)
        piece.data.update()
