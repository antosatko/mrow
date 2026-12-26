"""What the game's tanks have in common, for the scripts that build them on
plates out of Sprocket (`blender_t17.py`, `blender_mu6.py`): their paint, the
plates themselves, in camouflage or rounded as castings, and what a tank that
hides in the woods wears.
"""

import math
import random

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from blender_battle import strike
from blender_hunters import LOOKS as SHARED, bough
from blender_ships import X, Y, Z
from blender_surfaces import Surface

RUST = (0.29, 0.19, 0.13)
LOOKS = {
    **SHARED,
    # Three colours of the last war, brushed on in hard-edged patches; what is
    # "cast-" on the lumpy skin of a casting.
    **{kind + name: Surface("armour", tint, 1.6, rough=1.5, contrast=1.1, bump=1.8, wear=0.9, bare=(0.36, 0.3, 0.26), bare_metal=0.6, grime=1.1, peel=peel, scratches=0.55, cast=lumpy, mud=mud) for name, tint in (("green", (0.235, 0.26, 0.155)), ("earth", (0.27, 0.2, 0.135)), ("ochre", (0.44, 0.375, 0.235))) for kind, peel, lumpy, mud in (("", 0.4, 0.0, 0.78), ("cast-", 0.32, 0.5, None))},
    "olive": Surface("armour", (0.21, 0.225, 0.135), 1.2, rough=1.5, contrast=1.1, bump=1.5, wear=1.0, bare=(0.36, 0.3, 0.26), bare_metal=0.6, grime=1.2, peel=0.55),
    "wheel": Surface("armour", (0.21, 0.23, 0.14), 1.2, rough=1.5, contrast=1.1, bump=1.5, wear=1.0, bare=(0.36, 0.3, 0.26), bare_metal=0.6, grime=1.2, peel=0.6, caked=0.75),
    "rubber": Surface("rubber", (0.085, 0.082, 0.078), 0.5, grime=1.2, caked=0.6),
    "track": Surface("corroded", (0.2, 0.165, 0.14), 0.7, 0.45, 1.1, contrast=1.3, bump=1.5, wear=0.9, bare=(0.52, 0.5, 0.47), grime=1.0, caked=0.6),
    "gun": Surface("armour", (0.17, 0.175, 0.15), 1.2, rough=1.4, contrast=1.1, bump=1.4, wear=0.9, bare=(0.4, 0.37, 0.34), bare_metal=0.7, grime=1.0, peel=0.1, scratches=0.5),
    "patch": Surface("corroded", None, 0.8, bump=1.4, wear=0.5, bare=(0.42, 0.36, 0.31), grime=1.2),
    "weld": Surface("steel", (0.23, 0.2, 0.18), 0.4, 0.5, 1.5, contrast=1.8),
    "primer": Surface("armour", (0.33, 0.14, 0.1), 1.2, rough=1.5, contrast=1.1, bump=1.5, wear=0.9, bare=RUST, bare_metal=0.2, grime=1.3, peel=0.6),
    "faded": Surface("paint", (0.66, 0.64, 0.58), 0.55, rough=3.0, chips=1.0, contrast=0.9),
    # Glass gone milky.
    "lens": Surface("concrete", (0.6, 0.66, 0.63), 0.35, rough=0.35, contrast=1.1, bump=0.15),
    "red-lens": Surface("concrete", (0.5, 0.045, 0.035), 0.35, rough=0.3, contrast=1.1, bump=0.15),
    "sawn": Surface("timber", (0.5, 0.37, 0.23), 0.5, contrast=1.1, rough=0.95, grime=1.2),
    "net": Surface("canvas", (0.2, 0.2, 0.125), 0.2, contrast=1.4, rough=1.1),
}


def rounded(plate, levels=2):
    """A plate as a casting: its facets made one curved skin, which still goes
    through the corners that shape it. Open and sharp rims stay as they are."""
    shape = bmesh.new()
    spots = [shape.verts.new(p) for p in plate["points"]]
    for face in plate["faces"]:
        face = list(dict.fromkeys(face))
        if len(face) > 2 and not shape.faces.get([spots[i] for i in face]):
            shape.faces.new([spots[i] for i in face])
    bmesh.ops.remove_doubles(shape, verts=shape.verts, dist=0.002)
    bmesh.ops.delete(shape, geom=[v for v in shape.verts if not v.link_faces], context="VERTS")
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    bmesh.ops.join_triangles(shape, faces=[f for f in shape.faces if len(f.verts) == 3], angle_face_threshold=0.5, angle_shape_threshold=0.9)
    crease = shape.edges.layers.float.new("crease_edge")
    for edge in shape.edges:
        if len(edge.link_faces) != 2 or edge.calc_face_angle(0) > math.radians(62):
            edge[crease] = 1.0
    mesh = bpy.data.meshes.new("cast")
    shape.to_mesh(mesh)
    shape.free()
    obj = bpy.data.objects.new("cast", mesh)
    bpy.context.scene.collection.objects.link(obj)
    mod = obj.modifiers.new("round", "SUBSURF")
    mod.levels = levels
    # Rounding draws the corners in, so they are pushed out by as much.
    wanted = [v.co.copy() for v in mesh.vertices]
    for _ in range(5):
        found = obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).data
        for v, goal, now in zip(mesh.vertices, wanted, [found.vertices[i].co.copy() for i in range(len(wanted))]):
            v.co += (goal - now) * 0.7
        mesh.update()
        bpy.context.view_layer.update()
    found = obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).data
    made = {"points": [tuple(v.co) for v in found.vertices], "faces": [list(f.vertices) for f in found.polygons], "smooth": 50}
    bpy.data.objects.remove(obj)
    return made


class Skin:
    """The plates of a node, to set things on."""

    def __init__(self, shapes, up=0.0):
        points, faces = [], []
        for plate in shapes:
            faces += [[i + len(points) for i in face] for face in plate["faces"]]
            points += [Vector(p) + Z * up for p in plate["points"]]
        self.tree = BVHTree.FromPolygons(points, faces)

    def cast(self, start, way):
        """Where a line meets them, and the way the plate faces there."""
        start, way = Vector(start), Vector(way).normalized()
        at, out, *_ = self.tree.ray_cast(start, way)
        assert at, f"nothing from {start} along {way}"
        return at, out if out.dot(way) < 0 else -out

    def top(self, x, y):
        return self.cast((x, y, 5), -Z)

    def flank(self, side, y, z):
        return self.cast((side * 5, y, z), -X * side)


def plates(part, shapes, up=0.0, seed=1, hits=(), kind=""):
    """The blueprint's plates, in patches of three colours, struck by `hits`.
    `kind` goes before the colours' names, and is "cast-" for castings."""
    lots = random.Random(seed)
    lines = []
    for _ in range(6):
        a, lean = lots.uniform(0, math.tau), lots.uniform(-0.5, 0.5)
        way = Vector((math.cos(a), math.sin(a), lean)).normalized()
        lines.append((way * lots.uniform(-1.0, 1.0) + Z * lots.uniform(0, 0.5), way))
    tints = [lots.choice(("green", "earth", "green", "ochre", "green")) for _ in range(64)]
    for plate in shapes:
        whole = bmesh.new()
        spots = [whole.verts.new(Vector(p) + Z * up) for p in plate["points"]]
        for face in plate["faces"]:
            if len(set(face)) > 2 and not whole.faces.get([spots[i] for i in face]):
                whole.faces.new([spots[i] for i in dict.fromkeys(face)])
        bmesh.ops.delete(whole, geom=[v for v in whole.verts if not v.link_faces], context="VERTS")
        bmesh.ops.remove_doubles(whole, verts=whole.verts, dist=0.0005)
        for loose in apart(whole):
            size = [max(v.co[i] for v in loose.verts) - min(v.co[i] for v in loose.verts) for i in range(3)]
            big = max(size) > 0.8 and sorted(size)[1] > 0.4
            if big:
                for at, way in lines:
                    bmesh.ops.bisect_plane(loose, geom=[*loose.verts, *loose.edges, *loose.faces], plane_co=at, plane_no=way)
            bevel = max(0.0, min(0.012, sorted(size)[0] * 0.2))
            # Louvres are many and thin: a bevel would only cost triangles.
            made = part._add(loose, kind + "green", bevel if sorted(size)[0] > 0.03 else 0.0, 2, max(plate["smooth"], 25))
            if big:
                for face in made.data.polygons:
                    key = sum(1 << i for i, (at, way) in enumerate(lines) if (face.center - at).dot(way) > 0)
                    face.material_index = part.names.index(kind + tints[key])
                strike(made, hits, 50 if kind == "cast-" else 35, seed)
        whole.free()


def apart(whole):
    """Each loose piece of a mesh as one of its own."""
    left = set(whole.faces)
    while left:
        piece, edge = set(), [left.pop()]
        while edge:
            face = edge.pop()
            piece.add(face)
            for line in face.edges:
                for other in line.link_faces:
                    if other in left:
                        left.discard(other)
                        edge.append(other)
        found = bmesh.new()
        spots = {}
        for face in piece:
            for v in face.verts:
                if v not in spots:
                    spots[v] = found.verts.new(v.co)
            found.faces.new([spots[v] for v in face.verts])
        yield found


def across(out, along=Y):
    """Two ways along a plate that faces `out`, the first nearest `along`."""
    a = (Vector(along) - out * out.dot(along)).normalized()
    return a, out.cross(a)


def patch(part, skin, start, way, wide, tall, turn=0.0, surface="patch"):
    """A plate welded over a hole, askew, with a lumpy seam round it."""
    at, out = skin.cast(start, way)
    a, b = across(out)
    a, b = a * math.cos(turn) + b * math.sin(turn), b * math.cos(turn) - a * math.sin(turn)
    lots = part.random
    ring = [(s * wide / 2 * lots.uniform(0.85, 1.05), t * tall / 2 * lots.uniform(0.85, 1.05)) for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    corners = [at + a * u + b * v for u, v in ring]
    part.hull(surface, [p + out * o for p in corners for o in (-0.02, 0.022)], 0.005)
    beads = []
    for p, q in zip(corners, corners[1:] + corners[:1]):
        count = max(3, int((q - p).length / 0.03))
        for k in range(count):
            m = p.lerp(q, (k + 0.5) / count) + out * 0.012
            beads.append((m - (q - p).normalized() * 0.014, m + (q - p).normalized() * 0.014, 0.013 * lots.uniform(0.8, 1.3)))
    part.rods("weld", beads, 6)


def glass(part, at, way, radius, cracks, surface="lens"):
    """A pane in a round sight, clouded, with cracks from where it was hit."""
    way = Vector(way).normalized()
    part.lathe(surface, at, way, [(0, radius), (0.006, radius), (0.012, radius * 0.6), (0.014, 0)], 22, smooth=80)
    up, right = across(way, Z)
    lots = part.random
    hit = at + (up * 0.25 - right * 0.3) * radius + way * 0.0135
    lines = []
    for i in range(cracks):
        turn = math.tau * (i + lots.uniform(-0.25, 0.25)) / max(cracks, 1)
        p = hit
        for _ in range(3):
            turn += lots.uniform(-0.5, 0.5)
            q = p + (up * math.cos(turn) + right * math.sin(turn)) * radius * lots.uniform(0.25, 0.45)
            flat = q - at - way * way.dot(q - at)
            if flat.length > radius * 0.96:
                break
            q = at + flat + way * (0.0145 - 0.008 * (flat.length / radius) ** 2)
            lines.append((p, q, 0.004, 0.003, way))
            p = q
    if lines:
        part.beams("black", lines)


def trunk(part, middle, long, radius):
    """A felled trunk lying along X: crooked, knotty, sawn off at both ends, and
    held down on cradles by steel bands."""
    lots = part.random
    sides, rows = 18, 15
    bark = bmesh.new()
    rings = []
    ridges = [lots.uniform(-0.035, 0.05) for _ in range(sides)]

    def core(t):
        return middle + Vector(((t - 0.5) * long, 0.022 * math.sin(t * 5.1), 0.016 * math.sin(t * 7.3 + 1))), radius * (1.08 - 0.17 * t)

    for i in range(rows):
        at, r = core(i / (rows - 1))
        rings.append([bark.verts.new(at + Vector((lots.uniform(-0.01, 0.01) if 0 < i < rows - 1 else 0, math.cos(math.tau * k / sides), math.sin(math.tau * k / sides))) * r * (1 + ridges[k] + lots.uniform(-0.035, 0.035))) for k in range(sides)])
    for a, b in zip(rings, rings[1:]):
        for k in range(sides):
            bark.faces.new((a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]))
    bark.faces.new(rings[0])
    bark.faces.new(rings[-1])
    part._add(bark, "log", smooth=50)
    for t, s in ((0, -1), (1, 1)):
        at, r = core(t)
        part.lathe("sawn", at + X * s * 0.001, X * s, [(0, r * 0.93), (0.008, r * 0.91), (0.008, 0)], 18)
    # Stubs of its branches.
    for t, turn, size in ((0.12, 1.9, 0.034), (0.4, 0.7, 0.042), (0.63, 2.4, 0.03), (0.9, 1.2, 0.036)):
        at, r = core(t)
        way = Vector((0.35, math.cos(turn), math.sin(turn))).normalized()
        part.rod("log", at + way * r * 0.7, at + way * (r + 0.06), size * 1.25, size, 9)
        part.rod("sawn", at + way * (r + 0.058), at + way * (r + 0.063), size * 0.85, size * 0.8, 9)
    for t in (0.2, 0.78):
        at, r = core(t)
        part.hull("olive", [at + Vector((s * 0.05, y, z - r)) for s in (-1, 1) for y, z in ((-r * 1.25, 0.09), (-r * 1.25, -0.045), (r * 1.25, 0.09), (r * 1.25, -0.045), (0, -0.045))], 0.006)
        part.lathe("dark", at - X * 0.03, X, [(0, r * 1.07), (0, r * 1.12), (0.06, r * 1.12), (0.06, r * 1.07), (0, r * 1.07)], 22)
        part.box("iron", at + Vector((0, 0, r * 1.12 + 0.015)), (0.05, 0.09, 0.045), 0.005)
        part.rod("iron", at + Vector((0, -0.06, r * 1.12 + 0.02)), at + Vector((0, 0.06, r * 1.12 + 0.02)), 0.011, sides=8)


def boughs(part, skin, spots, long=(0.8, 1.25)):
    """Fir boughs stuck on: (x, y, the way they hang)."""
    lots = part.random
    for x, y, way in spots:
        at, out = skin.top(x, y)
        for _ in range(2):
            shift = Vector((lots.uniform(-0.35, 0.35), lots.uniform(-0.35, 0.35), 0))
            bough(part, at + out * 0.05, Vector(way) + shift, lots.uniform(*long))


def net(part, skin, spots, mesh=0.075):
    """A scrap of netting over the plates, from (x, y) in `spots`' box."""
    (x0, x1), (y0, y1) = spots
    lots = part.random
    nx, ny = int((x1 - x0) / mesh), int((y1 - y0) / mesh)
    knots = {}
    for i in range(nx + 1):
        for k in range(ny + 1):
            at, out = skin.top(x0 + (x1 - x0) * i / nx, y0 + (y1 - y0) * k / ny)
            knots[i, k] = at + out * lots.uniform(0.012, 0.03)
    cords, rags = [], []
    for (i, k), p in knots.items():
        for step in ((1, 1), (-1, 1)):
            q = knots.get((i + step[0], k + step[1]))
            if q and lots.random() > 0.06:
                cords.append((p, q, 0.0045))
        if lots.random() < 0.3:
            way = Vector((lots.uniform(-1, 1), lots.uniform(-1, 1), -0.1)).normalized()
            rags.append((p - way * 0.05, p + way * lots.uniform(0.04, 0.1) + Z * 0.015, 0.035, 0.005))
    part.rods("net", cords, 4)
    part.beams("needles", rags[::2])
    part.beams("net", rags[1::2])
