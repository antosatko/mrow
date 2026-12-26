"""What the car part modules (`blender_parts_*.py`) share: the palette, the
body's common outline, skins to lay details on, lamps, and baking of one part
into its `paint` and `trim` meshes. The rules every part keeps to are in
docs/design/car-parts.md."""

import math

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import blender_surfaces as surfaces
from blender_bodywork import Glasshouse, Shell, disc
from blender_kit import Part, solid
from blender_surfaces import Surface
from blender_vehicles import PALETTE as CARS
from blender_vehicles import lacquer, stations

X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
AXLE, HUB, ARCH = 1.16, -0.47, 0.375  # wheel arches: where, how high, how wide
FRONT, BACK = 0.77, -0.46  # the planes that part nose, sides and tail
WIDTH, TOP, SILL, CREASE = 0.815, 0.17, -0.62, -0.06

GREY = (0.8, 0.8, 0.8)
# Surfaces the player's paint covers; they end up in the mesh `paint`.
PAINTED = ("paint", "worn")
PALETTE = {
    **{name: look for name, look in CARS.items() if name not in ("second",)},
    "paint": lacquer(GREY),
    "worn": lacquer(GREY, chips=0.3, wear=0.6, grime=0.6, rough=1.0, bump=0.6),
    "bare": Surface("scratched", (0.62, 0.62, 0.62), 0.4, 0.9, 0.9, contrast=0.7, wear=0.3, bare=(0.75, 0.75, 0.75), grime=0.5),
    "black": Surface("steel", (0.05, 0.05, 0.053), 0.6, 0.3, 0.9, contrast=0.5, wear=0.5, bare=(0.35, 0.34, 0.33), grime=0.6),
    "wood": Surface("walnut", (0.5, 0.3, 0.15), 0.6, 0.0, 0.7, contrast=1.1, wear=0.3, bare=(0.62, 0.46, 0.3), bare_metal=0.0, grime=0.5),
    "ash": Surface("timber", (0.72, 0.53, 0.3), 0.9, 0.0, 0.6, contrast=0.6, bump=0.5, wear=0.3, bare=(0.8, 0.66, 0.45), bare_metal=0.0, grime=0.6),
    "cloth": Surface("canvas", (0.13, 0.135, 0.15), 0.25, 0.0, 1.0, grime=0.4),
    "tan": Surface("leather", (0.42, 0.25, 0.14), 0.3, 0.0, 0.9, contrast=0.6, wear=0.3, bare=(0.6, 0.45, 0.3), bare_metal=0.0, grime=0.5),
    "web": Surface("canvas", (0.62, 0.06, 0.04), 0.1, 0.0, 1.0, grime=0.4),
    "strap": Surface("canvas", (0.72, 0.5, 0.08), 0.1, 0.0, 1.0, grime=0.5),
    "blue": Surface("steel", (0.3, 0.27, 0.45), 0.5, 0.9, 0.6, contrast=0.8, wear=0.3, bare=(0.5, 0.36, 0.2), grime=0.4),
    "white": Surface("rubber", (0.86, 0.85, 0.8), 0.3, 0.0, 1.0, contrast=0.3, grime=0.45),
}


def new(name):
    """An empty part with room for the figures the game needs of it."""
    part = Part(name, PALETTE)
    part.notes = {}
    return part


def both(build):
    for side in (-1, 1):
        build(side)


def pair(part, surface, x, y, z, size, bevel=0.006, turn=(0, 0, 0), **options):
    """A box on each side of the car, its turns mirrored."""
    for s in (-1, 1):
        part.box(surface, (s * x, y, z), size, bevel, (turn[0], s * turn[1], s * turn[2]), **options)


def block(part, surface, corners, bevel=0.012):
    """The hull of `corners` (x, y, z) and their mirror images."""
    part.hull(surface, [(s * x, y, z) for s in (-1, 1) for x, y, z in corners], bevel)


def panel(part, surface, outline, axis, low, high, bevel=0.008, cuts=(), smooth=40):
    """A slab of any outline, its points given in the two other axes, from
    `low` to `high` along `axis`."""
    return part._add(solid(outline, axis, low, high), surface, bevel, 2, smooth, cuts=cuts)


def slab(centre, size):
    """A box to cut with."""
    (x, y, z), (w, d, h) = centre, (v / 2 for v in size)
    return solid([(y - d, z - h), (y + d, z - h), (y + d, z + h), (y - d, z + h)], 0, x - w, x + w)


def flow(points):
    """A smooth function through (x, y) points that never overshoots them."""
    points = sorted(points)
    steps = [(b[1] - a[1]) / (b[0] - a[0]) for a, b in zip(points, points[1:])]
    slopes = [steps[0]] + [0 if a * b <= 0 else 2 * a * b / (a + b) for a, b in zip(steps, steps[1:])] + [steps[-1]]

    def at(x):
        if x <= points[0][0]:
            return points[0][1]
        for i, ((x0, y0), (x1, y1)) in enumerate(zip(points, points[1:])):
            if x <= x1:
                h = x1 - x0
                t = (x - x0) / h
                return (1 + 2 * t) * (1 - t) ** 2 * y0 + t * (1 - t) ** 2 * h * slopes[i] + t * t * (3 - 2 * t) * y1 + t * t * (t - 1) * h * slopes[i + 1]
        return points[-1][1]

    return at


class Skin(Glasshouse, Shell):
    """A solid's surface, to lay panes, gaps and trims on."""

    def __init__(self, part, obj=None):
        self.part = part
        self.object = obj or part.pieces[-1]
        mesh = self.object.data
        self.tree = BVHTree.FromPolygons([v.co for v in mesh.vertices], [p.vertices for p in mesh.polygons])

    def top(self, x, y):
        """Its height at a spot seen from above."""
        return self.hit((x, y, 0), (0, 0, -1))[0].z

    def ribbon(self, surface, points, **options):
        """`line` seen from above."""
        self.line(surface, [(x, y, 0) for x, y in points], (0, 0, -1), **options)


def shell(part, corners, surface="paint", bevel=0.03, cuts=()):
    """A cabin of any shape: the hull of `corners` and their mirror images."""
    bm = bmesh.new()
    for x, y, z in corners:
        for side in (-1, 1) if x else (1,):
            bm.verts.new((side * x, y, z))
    out = bmesh.ops.convex_hull(bm, input=bm.verts)
    loose = {e for e in out["geom_interior"] + out["geom_unused"] if isinstance(e, bmesh.types.BMVert)}
    bmesh.ops.delete(bm, geom=list(loose), context="VERTS")
    bmesh.ops.dissolve_limit(bm, angle_limit=0.03, verts=bm.verts, edges=bm.edges)
    part._add(bm, surface, bevel, 4 if bevel > 0.02 else 2, 30, cuts=cuts)
    hide(part, part.pieces[-1], lambda n, c: n.z < -0.95)
    return Skin(part)


def body(part, low, high, width=None, top=None, sill=None, crease=CREASE, crown=0.03, tuck=0.05, shoulder=0.06, shape=None, cuts=(), extra=(), step=0.14, ease=0.22, hold=0.0, surface="paint"):
    """A slice of the lower body from `low` to `high`. Whatever its styling,
    it takes the outline all slices share where it meets the next one, for
    `hold` metres and easing away over `ease` more. Its hidden ends and underside get little texture."""
    joins = [y for y in (low, high) if y in (FRONT, BACK)]

    def share(y):
        t = min(max(min(abs(y - join) for join in joins) - hold, 0) / ease, 1)
        return t * t * (3 - 2 * t)

    def eased(value, usual):
        value = usual if value is None else value
        return lambda y: usual + ((value(y) if callable(value) else value) - usual) * share(y)

    def shaped(y, half):
        t = share(y)
        return [(x + (u - x) * t, z + (v - z) * t) for (x, z), (u, v) in zip(half, shape(y, list(half)))]

    arches = [disc(s * AXLE, HUB, ARCH, *sorted((t * 0.5, t * 1.1))) for s in (-1, 1) if low < s * AXLE < high for t in (-1, 1)]
    marks = [y for join in joins for s in (-1, 1) for k in (0, 0.33, 0.66, 1) if low < (y := join + s * (hold + ease * k)) < high]
    shell = Shell(
        part, surface, stations(low, high, *marks, *extra, step=step), eased(width, WIDTH), eased(top, TOP), eased(sill, SILL),
        eased(crease, CREASE), eased(crown, 0.03), eased(tuck, 0.05), eased(shoulder, 0.06), cuts=[*arches, *cuts], shape=shaped if shape else None,
    )
    hide(part, shell.object, lambda n, c: (abs(n.y) > 0.99 and any(abs(c.y - y) < 0.002 for y in joins)) or (n.z < -0.93 and c.z < -0.4))
    return Skin(part, shell.object)


def hide(part, obj, hidden):
    """Turns the faces for which `hidden(normal, middle)` holds dark, and
    parts them from the rest, so that `bake` can spare their texture."""
    keep_normals(obj.data)
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    mark = bm.faces.layers.int.new("hidden")
    found = [f for f in bm.faces if hidden(f.normal, f.calc_center_median())]
    for face in found:
        face[mark] = 1
        face.material_index = part.names.index("dark")
    bmesh.ops.split(bm, geom=found)
    bm.to_mesh(obj.data)
    bm.free()
    restore_normals(obj.data)


def keep_normals(mesh):
    """Notes a mesh's normals, since editing it through bmesh turns them."""
    corners = np.empty(len(mesh.loops) * 3, np.float32)
    mesh.corner_normals.foreach_get("vector", corners)
    mesh.attributes.new("facing", "FLOAT_VECTOR", "CORNER").data.foreach_set("vector", corners)


def restore_normals(mesh):
    corners = np.empty(len(mesh.loops) * 3, np.float32)
    mesh.attributes["facing"].data.foreach_get("vector", corners)
    mesh.attributes.remove(mesh.attributes["facing"])
    mesh.normals_split_custom_set(corners.reshape(-1, 3).tolist())


# Lamps. `note` lists a lens for the report the game's lights are set from.


def note(part, kind, side, x, y, z, wide, tall):
    if side > 0:
        part.notes.setdefault(kind, []).append([round(v, 3) for v in (x, y, z, wide, tall)])


def round_lamp(part, side, x, y, z, radius, surface="lens", bezel="chrome", kind=None, facing=1, deep=0.05, dome=0.016, sides=24):
    """A round lamp whose glass stands at `y`, facing forward or back."""
    axis = (0, facing, 0)
    part.lathe(bezel, (side * x, y - facing * deep, z), axis, [(0, radius * 0.92), (deep * 0.7, radius * 1.14), (deep, radius * 1.12), (deep, radius * 0.98), (deep * 0.5, radius * 0.9)], sides)
    part.lathe(surface, (side * x, y - facing * dome, z), axis, [(-0.01, radius), (0, radius), (dome * 0.7, radius * 0.6), (dome, 0)], sides, smooth=60)
    if kind:
        note(part, kind, side, x, y + facing * 0.005, z, radius * 2, radius * 2)


def square_lamp(part, side, x, y, z, wide, tall, surface="lens", bezel="chrome", kind=None, facing=1, bevel=0.012, rim=0.012):
    """A square lamp, likewise."""
    if bezel:
        part.box(bezel, (side * x, y - facing * 0.032, z), (wide + 2 * rim, 0.05, tall + 2 * rim), bevel * 0.8)
    part.box(surface, (side * x, y - facing * 0.018, z), (wide, 0.036, tall), bevel)
    if kind:
        note(part, kind, side, x, y + facing * 0.005, z, wide, tall)


def bolt_row(part, surface, a, b, count, axis, size=0.01):
    a, b = Vector(a), Vector(b)
    for i in range(count):
        at = a.lerp(b, i / max(count - 1, 1))
        part.lathe(surface, at, axis, [(-size * 0.5, size * 1.05), (size * 0.8, size * 0.7)], 6)


def louvres(part, surface, centre, wide, tall, count, facing, lean=0.5):
    """Slats across a dark opening on an upright face looking along `facing`
    (+-X or +-Y); `wide` runs along the car's other level axis."""
    x, y, z = centre
    out = Vector(facing)
    along_y = abs(out.x) > 0.5
    size = (0.012, wide, tall) if along_y else (wide, 0.012, tall)
    part.box("dark", centre, size, 0.003)
    for i in range(count):
        at = Vector((x, y, z - tall / 2 + tall * (i + 0.5) / count)) + out * 0.008
        slat = (0.02, wide * 0.96, 0.006) if along_y else (wide * 0.96, 0.02, 0.006)
        turn = (0, lean * out.x, 0) if along_y else (-lean * out.y, 0, 0)
        part.box(surface, at, slat, 0.0015, turn)


# Baking.


def finish(part, folder, size, reach=0.12, spot=None):
    """The part as its two objects, `paint` and `trim`, under one baked
    material. They are baked as one, so that each shades the other. A mesh
    with nothing in it hides its one triangle at `spot`."""
    obj = part.join()
    mesh = obj.data
    painted = {part.names.index(name) for name in PAINTED}
    mesh.attributes.new("painted", "INT", "FACE").data.foreach_set("value", [int(f.material_index in painted) for f in mesh.polygons])
    surfaces.bake([obj], part.palette, folder, size, reach, hidden="hidden", packing="CONCAVE" if size < 1024 else "AABB")
    keep_normals(mesh)
    return [_half(obj, name, flag, Vector(spot or _middle(mesh))) for name, flag in (("paint", 1), ("trim", 0))]


def _middle(mesh):
    return sum((v.co for v in mesh.vertices), Vector()) / len(mesh.vertices)


def _half(obj, name, flag, spot):
    """A copy with only the painted or the other faces, or one tiny hidden
    triangle if there are none."""
    mesh = obj.data.copy()
    mesh.name = name
    half = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(half)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    mark = bm.faces.layers.int["painted"]
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f[mark] != flag], context="FACES")
    empty = not bm.faces
    if empty:
        bm.faces.new([bm.verts.new(spot + Vector(d)) for d in ((0, 0, 0), (0.0005, 0, 0), (0, 0.0005, 0))])
    bm.to_mesh(mesh)
    bm.free()
    if not empty:
        restore_normals(mesh)
    for held in ("painted", "facing", "level", "hidden"):
        if held in mesh.attributes:
            mesh.attributes.remove(mesh.attributes[held])
    return half
