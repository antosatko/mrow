"""What the ship models share: hulls lofted from their lines, rails, cowls, lifebuoys, flags, lettering, and a file of named nodes.

Places along a ship are given as `d`, metres aft of the stem; the waterline
is at height 0, the bow points to +Y and starboard is +X.
"""

import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_surfaces as surfaces  # noqa: E402
from blender_kit import Part  # noqa: E402
from blender_surfaces import Surface  # noqa: E402
from blender_weather import LENGTHS, LONG, MADE, SPAN  # noqa: E402

SHIPS = Path(__file__).resolve().parent.parent / "assets" / "ships"
X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))


def painted(tint, **options):
    """Steel under old paint, rusty where it is rubbed off."""
    return Surface("paint", tint, **{"tile": 2.3, "rough": 1.9, "chips": 0.03, "contrast": 0.16, "bump": 0.45, "wear": 0.7, "bare": (0.33, 0.2, 0.13), "bare_metal": 0.1, "grime": 1.0, **options})


def metal(tint, **options):
    return Surface("concrete", tint, 0.8, **{"rough": 0.8, "contrast": 1.6, "bump": 0.7, "wear": 0.6, "bare": (0.5, 0.49, 0.47), "grime": 0.6, **options})


PALETTE = {
    "side": Surface("hull-steel", (0.6, 0.61, 0.59)),
    "deck": Surface("deck-steel", (0.34, 0.095, 0.075)),
    "grey": painted((0.54, 0.555, 0.54)),
    "boot": painted((0.46, 0.06, 0.05)),
    "dark": painted((0.17, 0.175, 0.18), bare=(0.36, 0.25, 0.18)),
    "black": painted((0.075, 0.075, 0.075), bare=(0.3, 0.2, 0.15)),
    "gun": metal((0.2, 0.205, 0.21), metallic=0.7),
    "brass": metal((0.55, 0.42, 0.22), metallic=0.9, rough=0.7),
    "wood": Surface("timber", (0.36, 0.28, 0.205), 0.9, contrast=1.0, rough=0.9, wear=0.4, bare=(0.55, 0.47, 0.38), bare_metal=0.0),
    "canvas": Surface("canvas", (0.6, 0.585, 0.52), 0.6, contrast=1.2, grime=1.0),
    "rope": Surface("canvas", (0.45, 0.37, 0.26), 0.12, contrast=1.3),
    "white": painted((0.78, 0.77, 0.71)),
    "red": painted((0.5, 0.075, 0.06)),
    "green": painted((0.06, 0.32, 0.16)),
    "pane": Surface("concrete", (0.05, 0.07, 0.08), 0.5, rough=0.15, contrast=0.2, bump=0.05),
}
# Small or shiny things that keep repeating textures; what else is worked as
# a solid, not in batches, is baked with worn edges and grime.
PLAIN = ("side", "deck", "planks", "laid", "brass", "pane", "rope", "lens")
LENS = {"lens": Surface("concrete", (0.95, 0.93, 0.82), 0.5, rough=0.3, contrast=0.3, bump=0.1)}


def flag_cloth(folder, size=512):
    """The Czechoslovak flag: white over red, a blue wedge at the hoist."""
    weave = surfaces._read(Path(folder) / "canvas" / "color.jpg", size).mean(axis=2)
    at = (np.arange(size) + 0.5) / size
    u, v = np.meshgrid(at, at)
    colour = np.where((v > 0.5)[..., None], (0.86, 0.86, 0.84), (0.72, 0.03, 0.04))
    colour = np.where((u < 0.5 - np.abs(v - 0.5))[..., None], (0.02, 0.09, 0.32), colour)
    colour = colour * (0.8 + 0.2 * weave / weave.mean())[..., None]
    flat = np.ones((size, size, 3), np.float32)
    normal = surfaces._read(Path(folder) / "canvas" / "normal.jpg", size)
    return surfaces._write("flag-color", surfaces._srgb(colour), False), surfaces._write("flag-orm", flat * (1, 0.9, 0), True), surfaces._write("flag-normal", normal, True)


def curve(points):
    """A smooth function through (d, value) points that does not overshoot."""
    at, value = (np.array(c, float) for c in zip(*points))
    slope = np.diff(value) / np.diff(at)
    lean = np.zeros_like(value)
    for i in range(1, len(at) - 1):
        if slope[i - 1] * slope[i] > 0:
            lean[i] = 2 / (1 / slope[i - 1] + 1 / slope[i])
    lean[0], lean[-1] = slope[0], slope[-1]

    def read(d):
        d = min(max(d, at[0]), at[-1])
        i = min(int(np.searchsorted(at, d, "right")) - 1, len(at) - 2)
        h = at[i + 1] - at[i]
        t = (d - at[i]) / h
        a, b = value[i], value[i + 1]
        return float(a + (b - a) * t * t * (3 - 2 * t) + h * t * (1 - t) * (lean[i] * (1 - t) - lean[i + 1] * t))

    return read


class Hull:
    """A hull's lines: half its breadth at the deck and the waterline, and the
    heights of keel, deck and the bulwark's top, each over `d`."""

    def __init__(self, length, deck_half, water_half, keel, deck, rail):
        self.length = length
        self.deck_half, self.water_half = curve(deck_half), curve(water_half)
        self.keel, self.deck, self.rail = curve(keel), curve(deck), curve(rail)

    def y(self, d):
        return self.length / 2 - d

    def half(self, d, z):
        """Half the breadth at height `z`."""
        keel, water = self.keel(d), self.water_half(d)
        if z < 0:
            s = min(max((z - keel) / -keel, 0), 1)
            return water * (0.78 + 0.22 * math.sqrt(1 - (1 - s) ** 2))
        return water + (self.deck_half(d) - water) * z / self.deck(d)

    def skin(self, d, z, side, out=0.0):
        """A point on the side, `out` metres off it."""
        return Vector((side * (self.half(d, z) + out), self.y(d), z))

    def on(self, d, x, z=0.0):
        """A point `z` over the deck."""
        return Vector((x, self.y(d), self.deck(d) + z))

    def loft(self, part, d0, d1, looks=("side", "deck", "dark"), step=0.5):
        """The hull between two places, closed at both ends."""
        side, floor, cap = looks
        count = math.ceil((d1 - d0) / step)
        stations = [d0 + (d1 - d0) * i / count for i in range(count + 1)]
        bm = bmesh.new()
        rows, kinds = [], []
        for d in stations:
            keel, deck, rail = self.keel(d), self.deck(d), max(self.rail(d), self.deck(d) + 0.05)
            heights = [keel, keel * 0.93, keel * 0.75, keel * 0.45, 0.0, deck * 0.55, deck, rail]
            outline = [(self.half(d, z), z) for z in heights]
            inner = max(outline[-1][0] - 0.07, 0.01)
            outline += [(inner, rail), (max(min(inner, outline[6][0] - 0.07), 0.01), deck)]
            ring = [(x, z) for x, z in outline] + [(-x, z) for x, z in reversed(outline)]
            rows.append([bm.verts.new((x, self.y(d), z)) for x, z in ring])
        n = len(rows[0])
        half = n // 2
        for a, b in zip(rows, rows[1:]):
            for i in range(n):
                j = (i + 1) % n
                bm.faces.new((a[i], a[j], b[j], b[i]))
                level = i if i < half else n - 2 - i
                kinds.append(floor if i == half - 1 else cap if level == 7 else side)
        for row in (rows[0], rows[-1]):
            bm.faces.new(row)
            kinds.append(side)
        obj = part._add(bm, side, smooth=35)
        uv = obj.data.uv_layers["tile"].data
        for face, kind in zip(obj.data.polygons, kinds):
            face.material_index = part.names.index(kind)
            look = part.palette[kind].texture
            if look not in SPAN:
                continue
            (low, high), long = SPAN[look], LENGTHS.get(look, LONG)
            end = abs(face.normal.y) > 0.9
            for loop in face.loop_indices:
                co = obj.data.vertices[obj.data.loops[loop].vertex_index].co
                uv[loop].uv = ((co.x if end else co.y) / long, ((co.x if kind == floor else co.z) - low) / high)
        return obj

    def letter(self, part, surface, text, size, d, z, side, out=0.012, font_spacing=1.0):
        """Painted letters on the side, the middle of the text at (d, z)."""
        data = bpy.data.curves.new("text", "FONT")
        data.body, data.size, data.extrude = text, size, 0.006
        data.align_x, data.align_y, data.space_character = "CENTER", "CENTER", font_spacing
        data.resolution_u = 4
        obj = bpy.data.objects.new("text", data)
        bpy.context.scene.collection.objects.link(obj)
        bpy.context.view_layer.update()
        mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        bpy.data.objects.remove(obj)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0005)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        for vert in bm.verts:
            x, y, up = vert.co
            vert.co = self.skin(d - side * x, z + y, side, out + up)
        # Flat paint, with no edges to wear.
        part._add(bm, surface).name = "batch"


def block(part, surface, outline, low, high, centre=(0, 0), taper=1.0, bevel=0.015):
    """An upright solid over an outline of (x, y) points."""
    x, y = centre
    part.hull(surface, [(x + px * s, y + py * s, z) for z, s in ((low, 1.0), (high, taper)) for px, py in outline], bevel)


def sweep(part, surface, path, radii, sides=14):
    """A pipe of changing width along a path."""
    path = [Vector(p) for p in path]
    bm, rows, side = bmesh.new(), [], None
    for i, p in enumerate(path):
        along = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        side = (side - along * side.dot(along)).normalized() if side else along.orthogonal().normalized()
        up = along.cross(side)
        rows.append([bm.verts.new(p + radii[i] * (side * math.cos(math.tau * k / sides) + up * math.sin(math.tau * k / sides))) for k in range(sides)])
    for a, b in zip(rows, rows[1:]):
        for k in range(sides):
            bm.faces.new((a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    part._add(bm, surface, smooth=50)


def cowl(part, foot, way, height, radius):
    """A ventilator whose mouth looks along `way`."""
    foot, way = Vector(foot), Vector(way).normalized()
    path, radii = [foot], [radius * 0.72]
    middle = foot + Z * (height - radius) + way * radius * 0.75
    for i in range(8):
        a = math.pi / 2 * i / 7
        path.append(middle - way * math.cos(a) * radius * 0.75 + Z * math.sin(a) * radius * 0.75)
        radii.append(radius * (0.72 + 0.28 * i / 7))
    path.append(path[-1] + way * radius * 0.35)
    radii.append(radius)
    sweep(part, "grey", path, radii, 18)
    mouth = path[-1]
    part.ring("grey", mouth, way, radius, radius * 0.06, 18, 6)
    part.lathe("black", mouth - way * 0.002, way, [(0, radius * 0.93), (0.006, radius * 0.93)], 18)
    part.lathe("grey", foot, Z, [(0, radius * 0.86), (0.05, radius * 0.86), (0.05, radius * 0.72)], 18)


def buoy(part, centre, axis, radius=0.36):
    """A lifebuoy, white with four red bands."""
    part.ring("white", centre, axis, radius, 0.062, 24, 8)
    turn = Vector(axis).to_track_quat("Z", "Y").to_matrix()
    for i in range(4):
        a = [math.tau * (i / 4 + s / 48) for s in (-2, -0.7, 0.7, 2)]
        part.cable("red", [Vector(centre) + turn @ Vector((math.cos(t), math.sin(t), 0)) * radius for t in a], 0.068, 8, 2)


def rail(part, points, height=0.95, chains=(0.92, 0.5), braces=False):
    """Stanchions at `points` with sagging chains between them."""
    rods, links = [], []
    for p in points:
        rods.append((p, p + Z * height, 0.02, 0.014))
        rods.append((p + Z * (height - 0.025), p + Z * (height + 0.025), 0.03))
    for a, b in zip(points, points[1:]):
        for level in chains:
            spots = [a.lerp(b, t) + Z * (level - 0.24 * t * (1 - t)) for t in (0, 0.25, 0.5, 0.75, 1)]
            links += [(p, q, 0.011) for p, q in zip(spots, spots[1:])]
    if braces:
        for a, b in ((points[0], points[1]), (points[-1], points[-2])):
            rods.append((a + Z * height * 0.9, a + (b - a).normalized() * 0.45, 0.014))
    part.rods("grey", rods, 6)
    part.rods("dark", links, 5)


def rivets(part, surface, spots, size=0.016):
    """Heads at (point, outward way)."""
    part.rods(surface, [(p, p + way * size * 0.7, size, size * 0.6) for p, way in spots], 6)


def girdle(part, surface, centre, radius, count, size=0.016):
    """A ring of rivets round an upright drum."""
    ways = [Vector((math.cos(math.tau * i / count), math.sin(math.tau * i / count), 0)) for i in range(count)]
    rivets(part, surface, [(Vector(centre) + way * radius, way) for way in ways], size)


def port(part, at, way, radius=0.11):
    """A round window in a brass frame."""
    part.ring("brass", at, way, radius, radius * 0.22, 16, 6)
    part.lathe("pane", Vector(at) - Vector(way) * 0.01, way, [(0, radius), (0.016, radius)], 14)


def bollards(part, at, way=Y):
    way = Vector(way)
    part.beams("black", [(at - way * 0.42 + Z * 0.04, at + way * 0.42 + Z * 0.04, 0.26, 0.08)])
    for s in (-1, 1):
        part.lathe("black", at + way * 0.22 * s + Z * 0.05, Z, [(0, 0.085), (0.24, 0.075), (0.26, 0.12), (0.33, 0.11), (0.35, 0)], 12)


def reel(part, at, axis=X):
    """A drum of wire on its stand."""
    axis = Vector(axis)
    middle = at + Z * 0.34
    part.lathe("black", middle - axis * 0.24, axis, [(0, 0.3), (0.025, 0.3), (0.025, 0.2), (0.455, 0.2), (0.455, 0.3), (0.48, 0.3)], 16)
    across = Z.cross(axis)
    part.beams("dark", [(at + axis * s * 0.28 + across * t * 0.24, middle + axis * s * 0.28, 0.05, 0.04) for s in (-1, 1) for t in (-1, 1)])


def ladder(part, foot, top, width=0.42, across=X):
    across = Vector(across) * width / 2
    foot, top = Vector(foot), Vector(top)
    rods = [(foot + across * s, top + across * s, 0.018) for s in (-1, 1)]
    count = max(2, round((top - foot).length / 0.3))
    rods += [(foot.lerp(top, (i + 0.5) / count) - across, foot.lerp(top, (i + 0.5) / count) + across, 0.013) for i in range(count)]
    part.rods("grey", rods, 6)


def wires(part, runs, radius=0.011, surface="dark"):
    part.rods(surface, [(Vector(a), Vector(b), radius) for a, b in runs], 5)


def flag(name="flag", width=1.6):
    """A flag that flies aft of its hoist, which runs up from the origin."""
    high, across, up = width / 1.5, 14, 6
    bm = bmesh.new()
    grid = []
    for i in range(across + 1):
        t = i / across
        grid.append([bm.verts.new((0.13 * width * t * math.sin(t * 8.5 + 0.5 * j / up), -width * t * 0.96, high * j / up - 0.12 * width * t * t)) for j in range(up + 1)])
    uvs = []
    for i in range(across):
        for j in range(up):
            bm.faces.new((grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]))
            uvs += [(i / across, j / up), ((i + 1) / across, j / up), ((i + 1) / across, (j + 1) / up), (i / across, (j + 1) / up)]
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    layer = mesh.uv_layers.new(name="tile").data
    for loop, uv in enumerate(uvs):
        layer[loop].uv = uv
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


class Fleet:
    """The nodes of one file, sharing a material for each surface."""

    def __init__(self, folder):
        self.folder, self.looks, self.nodes = folder, {}, []

    def look(self, name, surface):
        if name not in self.looks:
            if name == "flag":
                made = flag_cloth(self.folder)
            elif surface.texture in MADE:
                made = MADE[surface.texture](self.folder, surface.tint)
            else:
                made = surfaces.images(surface, self.folder, 512)
            self.looks[name] = surfaces._standard(name, *made)
        return self.looks[name]

    def meshes(self, parts, size, reach=0.3, samples=12):
        """The parts as objects without vertex colours. Their solids share one
        baked texture of `size`; what lies in batches repeats. All are
        painted from the first one's palette."""
        plain, solid = [], []
        for part in parts:
            part.take(parts[0].palette)
            pieces = part.pieces
            first = [p for p in pieces if p.name.startswith("batch") or part.names[p.data.polygons[0].material_index] in PLAIN]
            for held, into in ((first, plain), ([p for p in pieces if p not in first], solid)):
                part.pieces = held
                into.append(part.join() if held else None)
        for index, obj in enumerate(plain):
            if obj:
                # The first part's own hull shades it; others stand apart.
                obj.hide_render = index > 0
        worn = [obj for obj in solid if obj]
        if worn:
            surfaces.bake(worn, parts[0].palette, self.folder, size, reach, samples)
        made = []
        for part, flat, baked in zip(parts, plain, solid):
            if flat:
                flat.hide_render = False
                used = {face.material_index for face in flat.data.polygons}
                for index, name in enumerate(part.names):
                    if index in used:
                        flat.data.materials[index] = self.look(name, part.palette[name])
                # An empty slot would swallow another when joined.
                bpy.context.view_layer.objects.active = flat
                bpy.ops.object.material_slot_remove_unused()
            if baked:
                baked.data.uv_layers[0].name = "tile"
            if flat and baked:
                bpy.ops.object.select_all(action="DESELECT")
                flat.select_set(True)
                baked.select_set(True)
                bpy.context.view_layer.objects.active = flat
                bpy.ops.object.join()
            obj = flat or baked
            obj.name = obj.data.name = part.name
            obj.data.attributes.remove(obj.data.attributes["level"])
            assert not obj.data.color_attributes, "no vertex colours"
            made.append(obj)
        return made

    def cloth(self, obj):
        obj.data.materials.append(self.look("flag", None))
        return obj

    def node(self, name, source, at=(0, 0, 0), turn=0.0, parent=None, scale=1.0):
        """`source` placed as `name`; used again, it shares its mesh."""
        obj = source if source not in self.nodes else source.copy()
        if obj is not source:
            bpy.context.scene.collection.objects.link(obj)
        obj.name, obj.parent = name, parent
        obj.matrix_parent_inverse = Matrix.Identity(4)
        obj.location, obj.rotation_euler, obj.scale = at, (0, 0, turn), (scale,) * 3
        self.nodes.append(obj)
        return obj

    def write(self, target):
        for obj in list(bpy.context.scene.objects):
            if obj not in self.nodes:
                bpy.data.objects.remove(obj)
        target.parent.mkdir(parents=True, exist_ok=True)
        bpy.ops.export_scene.gltf(filepath=str(target), export_format="GLB", export_yup=True, export_image_format="JPEG", export_image_quality=82, export_vertex_color="NONE")
        count = sum(len(p.vertices) - 2 for o in self.nodes for p in o.data.polygons)
        print(f"wrote {target.name}: {[o.name for o in self.nodes]}, {count} triangles, {target.stat().st_size // 1024} KiB")


class Fitting(Part):
    """A part that marks what it lays in batches."""

    def _batch(self, *args):
        super()._batch(*args)
        self.pieces[-1].name = "batch"


def new(name, palette=PALETTE):
    part = Fitting(name, palette)
    part.vary = 0.0
    return part
