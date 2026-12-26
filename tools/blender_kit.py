"""Shared modelling kit for the models this project builds from scratch
(`blender_guns.py`, `blender_farm.py`, `blender_landmarks.py`,
`blender_buildings.py`, `blender_places.py`, `blender_vehicles.py`,
`blender_buggy.py`, `blender_gadgets.py`).

A `Part` collects bevelled solids, each of one named `Surface`
(`blender_surfaces.py`), and becomes one mesh: `finish_baked` gives a model
one baked texture set, `finish_tiled` repeating textures shaded by vertex
colours. Units are metres; +Y is forward and +Z up, which glTF export turns
into the game's -Z forward and +Y up.
"""

import json
import math
import random
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

import blender_surfaces as surfaces


def _frame(axis):
    """A rotation taking +Z to `axis`."""
    return Vector(axis).normalized().to_track_quat("Z", "Y").to_matrix().to_4x4()


class Part:
    def __init__(self, name, palette):
        self.name = name
        self.palette = palette
        self.names = list(palette)
        self.pieces = []
        self.random = random.Random(name)
        # How much lighter or darker one piece may be than the next.
        self.vary = 0.0

    def take(self, palette):
        """Paints it from another palette, which has all the names it uses."""
        names = list(palette)
        for piece in self.pieces if names != self.names else ():
            mesh = piece.data
            slots = [names.index(self.names[face.material_index]) for face in mesh.polygons]
            mesh.materials.clear()
            for _ in names:
                mesh.materials.append(None)
            mesh.polygons.foreach_set("material_index", slots)
        self.palette, self.names = palette, names

    def _add(self, bm, surface, bevel=0.0, segments=2, smooth=40, matrix=None, round_=None, cuts=(), within=None):
        """Takes `bm` as one solid. `round_` is its radius if it is turned
        about Z, which wraps its texture round it. `cuts` are solids (bmesh,
        in the same frame) taken out of it before bevelling, leaving "dark"
        walls, and only what lies `within` another such solid is kept."""
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        mesh = bpy.data.meshes.new(self.name)
        bm.to_mesh(mesh)
        bm.free()
        obj = bpy.data.objects.new(self.name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        for _ in self.names:
            mesh.materials.append(None)
        for face in mesh.polygons:
            face.material_index = self.names.index(surface)
        bpy.context.view_layer.objects.active = obj
        obj.select_set(True)
        if within is not None:
            carve(obj, within, self.names.index("dark"), "INTERSECT")
        for cut in cuts:
            carve(obj, cut, self.names.index("dark"))
        if bevel > 0:
            mod = obj.modifiers.new("bevel", "BEVEL")
            mod.width, mod.segments = bevel, segments
            mod.limit_method, mod.angle_limit = "ANGLE", math.radians(35)
            mod.use_clamp_overlap = True
            bpy.ops.object.modifier_apply(modifier=mod.name)
            if not cuts and within is None:
                # In tight corners it makes faces without a surface.
                for face in obj.data.polygons:
                    face.material_index = self.names.index(surface)
        bpy.ops.object.shade_smooth_by_angle(angle=math.radians(smooth))
        mod = obj.modifiers.new("normals", "WEIGHTED_NORMAL")
        mod.keep_sharp = True
        bpy.ops.object.modifier_apply(modifier=mod.name)
        self._wrap(obj.data, self.palette[surface], round_)
        if matrix is not None:
            obj.data.transform(matrix)
        level = self._level()
        obj.data.attributes.new("level", "FLOAT", "FACE").data.foreach_set("value", [level] * len(obj.data.polygons))
        obj.select_set(False)
        self.pieces.append(obj)
        return obj

    def _level(self):
        return 1 + self.random.uniform(-self.vary, self.vary * 0.6)

    def _batch(self, surface, solids, smooth):
        """Many simple solids as one piece. Each is (points, faces, uvs): faces
        index points, and uvs holds a (u, v) in metres per face corner."""
        points, faces, corners, levels = [], [], [], []
        look = self.palette[surface]
        for own, own_faces, own_uvs in solids:
            shift, level = (self.random.random(), self.random.random()), self._level()
            faces += [[i + len(points) for i in face] for face in own_faces]
            points += own
            levels += [level] * len(own_faces)
            for u, v in own_uvs:
                u, v = (v, u) if look.across else (u, v)
                corners += (u / look.tile + shift[0], v / look.tile + shift[1])
        mesh = bpy.data.meshes.new(self.name)
        mesh.from_pydata(points, [], faces)
        for _ in self.names:
            mesh.materials.append(None)
        mesh.polygons.foreach_set("material_index", [self.names.index(surface)] * len(faces))
        mesh.polygons.foreach_set("use_smooth", [smooth] * len(faces))
        mesh.uv_layers.new(name="tile").data.foreach_set("uv", corners)
        mesh.attributes.new("level", "FLOAT", "FACE").data.foreach_set("value", levels)
        obj = bpy.data.objects.new(self.name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        if smooth:
            bpy.context.view_layer.objects.active = obj
            obj.select_set(True)
            bpy.ops.object.shade_smooth_by_angle(angle=math.radians(40))
            obj.select_set(False)
        self.pieces.append(obj)

    def beams(self, surface, items):
        """Square timbers, unbevelled: (from, to, width, thickness[, up]),
        with the thickness along `up`."""
        solids = []
        for a, b, width, thick, *up in items:
            a, b = Vector(a), Vector(b)
            along = (b - a).normalized()
            up = Vector(up[0]) if up else Vector((0, 0, 1))
            if abs(along.dot(up.normalized())) > 0.98:
                up = Vector((0, 1, 0))
            side = along.cross(up).normalized() * width / 2
            top = side.cross(along).normalized() * thick / 2
            length = (b - a).length
            points = [e + s * side + t * top for e in (a, b) for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            faces = [(0, 1, 2, 3), (7, 6, 5, 4)]
            uvs = [(0, 0), (width, 0), (width, thick), (0, thick)] * 2
            at = 0
            for i, breadth in enumerate((width, thick, width, thick)):
                j = (i + 1) % 4
                faces.append((j, i, i + 4, j + 4))
                uvs += [(at + breadth, 0), (at, 0), (at, length), (at + breadth, length)]
                at += breadth
            solids.append((points, faces, uvs))
        self._batch(surface, solids, False)

    def rods(self, surface, items, sides=8):
        """Round bars or logs: (from, to, radius[, radius at the end])."""
        solids = []
        for a, b, radius, *end in items:
            a, b = Vector(a), Vector(b)
            frame = _frame(b - a).to_3x3()
            length = (b - a).length
            points = []
            for e, r in ((a, radius), (b, end[0] if end else radius)):
                points += [e + frame @ Vector((r * math.cos(math.tau * i / sides), r * math.sin(math.tau * i / sides), 0)) for i in range(sides)]
            faces = [tuple(range(sides))[::-1], tuple(range(sides, 2 * sides))]
            flat = [(radius * math.cos(math.tau * i / sides), radius * math.sin(math.tau * i / sides)) for i in range(sides)]
            uvs = flat[::-1] + flat
            step = math.tau * radius / sides
            for i in range(sides):
                j = (i + 1) % sides
                faces.append((i, j, j + sides, i + sides))
                uvs += [(i * step, 0), ((i + 1) * step, 0), ((i + 1) * step, length), (i * step, length)]
            solids.append((points, faces, uvs))
        self._batch(surface, solids, True)

    def ball(self, surface, centre, size, rings=6, sides=10, squash=1.0):
        """A rounded lump of radius `size`, flattened by `squash`."""
        profile = [(0, 0)] + [(size * squash * (1 - math.cos(math.pi * i / rings)), size * math.sin(math.pi * i / rings)) for i in range(1, rings)] + [(2 * size * squash, 0)]
        self.lathe(surface, Vector(centre) - Vector((0, 0, size * squash)), (0, 0, 1), profile, sides, smooth=80)

    def _wrap(self, mesh, surface, round_):
        """Lays the surface's texture on, its grain along the longest side."""
        uv = mesh.uv_layers.new(name="tile")
        if not mesh.vertices:
            return
        size = [max(v.co[i] for v in mesh.vertices) - min(v.co[i] for v in mesh.vertices) for i in range(3)]
        long = 2 if round_ else max(range(3), key=lambda i: size[i])
        shift = (self.random.random(), self.random.random())
        for face in mesh.polygons:
            facing = max(range(3), key=lambda i: abs(face.normal[i]))
            middle = math.atan2(face.center.y, face.center.x)
            for loop in face.loop_indices:
                co = mesh.vertices[mesh.loops[loop].vertex_index].co
                if round_ and facing != 2:
                    turn = math.atan2(co.y, co.x) - middle
                    turn = (turn + math.pi) % math.tau - math.pi
                    u, v = (middle + turn) * round_, co.z
                elif facing == long:
                    u, v = (co[i] for i in range(3) if i != facing)
                else:
                    u, v = co[3 - facing - long], co[long]
                if surface.across:
                    u, v = v, u
                uv.data[loop].uv = (u / surface.tile + shift[0], v / surface.tile + shift[1])

    def box(self, surface, centre, size, bevel=0.006, turn=(0, 0, 0), taper=1.0, segments=2):
        """A box; `taper` scales its top."""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            if v.co.z > 0:
                v.co.x *= taper
                v.co.y *= taper
            v.co = Vector(a * b for a, b in zip(v.co, size))
        turned = Matrix.Rotation(turn[2], 4, "Z") @ Matrix.Rotation(turn[1], 4, "Y") @ Matrix.Rotation(turn[0], 4, "X")
        self._add(bm, surface, bevel, segments, matrix=Matrix.Translation(centre) @ turned)

    def lathe(self, surface, start, axis, profile, sides=24, bevel=0.0, smooth=40):
        """A solid of revolution from `start` along `axis`: `profile` lists
        (distance, radius); a radius of 0 closes to a point. A profile that
        turns back on itself makes a bore, and one that ends where it began a
        ring, open in the middle."""
        bm = bmesh.new()
        rings = []
        loop = profile[0] == profile[-1]
        for along, radius in profile[:-1] if loop else profile:
            if radius <= 0:
                rings.append([bm.verts.new((0, 0, along))])
            else:
                rings.append([
                    bm.verts.new((radius * math.cos(math.tau * i / sides), radius * math.sin(math.tau * i / sides), along))
                    for i in range(sides)
                ])
        for a, b in zip(rings, (rings[1:] + rings[:1]) if loop else rings[1:]):
            for i in range(sides):
                j = (i + 1) % sides
                corners = [a[i % len(a)], a[j % len(a)], b[j % len(b)], b[i % len(b)]]
                corners = list(dict.fromkeys(corners))
                if len(corners) > 2:
                    bm.faces.new(corners)
        for ring in () if loop else (rings[0], rings[-1]):
            if len(ring) > 2:
                bm.faces.new(ring)
        return self._add(bm, surface, bevel, 2, smooth, Matrix.Translation(start) @ _frame(axis), max(r for _, r in profile))

    def rod(self, surface, a, b, radius, end=None, sides=12, bevel=0.0):
        """A round bar from `a` to `b`, of radius `end` at `b`."""
        a, b = Vector(a), Vector(b)
        self.lathe(surface, a, b - a, [(0, radius), ((b - a).length, end or radius)], sides, bevel)

    def tube(self, surface, a, b, outer, inner, sides=16, depth=None):
        """A rod bored out from its `b` end."""
        a, b = Vector(a), Vector(b)
        length = (b - a).length
        depth = depth or length * 0.9
        self.lathe(surface, a, b - a, [(0, outer), (length, outer), (length, inner), (length - depth, inner)], sides)

    def ring(self, surface, centre, axis, major, minor, sides=24, round_=8):
        profile = [
            (minor * math.sin(math.tau * i / round_), major + minor * math.cos(math.tau * i / round_))
            for i in range(round_ + 1)
        ]
        bm = bmesh.new()
        rows = [[bm.verts.new((r * math.cos(math.tau * k / sides), r * math.sin(math.tau * k / sides), h)) for k in range(sides)] for h, r in profile[:-1]]
        for i, row in enumerate(rows):
            after = rows[(i + 1) % len(rows)]
            for k in range(sides):
                n = (k + 1) % sides
                bm.faces.new((row[k], row[n], after[n], after[k]))
        self._add(bm, surface, smooth=60, matrix=Matrix.Translation(centre) @ _frame(axis))

    def side(self, surface, outline, x0, x1, bevel=0.006, segments=2):
        """A side profile of (y, z) points extruded from `x0` to `x1`."""
        bm = bmesh.new()
        left = [bm.verts.new((x0, y, z)) for y, z in outline]
        right = [bm.verts.new((x1, y, z)) for y, z in outline]
        bm.faces.new(left)
        bm.faces.new(right[::-1])
        for i in range(len(outline)):
            j = (i + 1) % len(outline)
            bm.faces.new((left[i], right[i], right[j], left[j]))
        self._add(bm, surface, bevel, segments)

    def hull(self, surface, points, bevel=0.012):
        """The convex hull of `points`."""
        bm = bmesh.new()
        for point in points:
            bm.verts.new(point)
        out = bmesh.ops.convex_hull(bm, input=bm.verts)
        loose = [e for e in out["geom_interior"] + out["geom_unused"] if isinstance(e, bmesh.types.BMVert)]
        bmesh.ops.delete(bm, geom=list(set(loose)), context="VERTS")
        bmesh.ops.dissolve_limit(bm, angle_limit=0.02, verts=bm.verts, edges=bm.edges)
        self._add(bm, surface, bevel)

    def cable(self, surface, points, radius, sides=8, steps=6):
        """A smooth hose through `points`."""
        pts = [Vector(p) for p in points]
        pts = [2 * pts[0] - pts[1], *pts, 2 * pts[-1] - pts[-2]]
        path = []
        for i in range(1, len(pts) - 2):
            a, b, c, d = pts[i - 1 : i + 3]
            for s in range(steps):
                t = s / steps
                path.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3))
        path.append(pts[-2])
        bm = bmesh.new()
        rows, side = [], None
        for i, p in enumerate(path):
            along = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
            side = (side - along * side.dot(along)).normalized() if side else along.orthogonal().normalized()
            up = along.cross(side)
            rows.append([bm.verts.new(p + radius * (side * math.cos(math.tau * k / sides) + up * math.sin(math.tau * k / sides))) for k in range(sides)])
        for a, b in zip(rows, rows[1:]):
            for k in range(sides):
                n = (k + 1) % sides
                bm.faces.new((a[k], a[n], b[n], b[k]))
        bm.faces.new(rows[0])
        bm.faces.new(rows[-1])
        self._add(bm, surface, smooth=60)

    def bolts(self, surface, centre, axis, radius, count, size=0.012, start=0.0):
        """Hexagonal bolt heads in a circle round `axis`."""
        frame = Matrix.Translation(centre) @ _frame(axis)
        for i in range(count):
            angle = start + math.tau * i / count
            at = frame @ Vector((radius * math.cos(angle), radius * math.sin(angle), 0))
            self.lathe(surface, at, axis, [(0, size), (size * 0.8, size), (size * 0.8, 0)], 6)

    def join(self):
        """The pieces as one object."""
        bpy.ops.object.select_all(action="DESELECT")
        for piece in self.pieces:
            piece.select_set(True)
        obj = self.pieces[0]
        # Joining matches slots by material, so each needs one of its own.
        for index, name in enumerate(self.names):
            mat = bpy.data.materials.get(f"slot-{name}") or bpy.data.materials.new(f"slot-{name}")
            for piece in self.pieces:
                piece.data.materials[index] = mat
        bpy.context.view_layer.objects.active = obj
        if len(self.pieces) > 1:
            bpy.ops.object.join()
        obj.name = obj.data.name = self.name
        obj.select_set(False)
        return obj


def solid(outline, axis, low, high):
    """A bmesh prism: `outline`, points in the two other axes in order,
    extruded along `axis` (0 to 2) from `low` to `high`."""
    bm = bmesh.new()

    def at(point, along):
        co = list(point)
        co.insert(axis, along)
        return bm.verts.new(co)

    ends = [[at(p, along) for p in outline] for along in (low, high)]
    bm.faces.new(ends[0])
    bm.faces.new(ends[1][::-1])
    for i in range(len(outline)):
        j = (i + 1) % len(outline)
        bm.faces.new((ends[0][i], ends[1][i], ends[1][j], ends[0][j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def carve(obj, cut, slot, operation="DIFFERENCE"):
    """Takes the bmesh `cut` out of `obj`, the active object, or keeps only
    what is inside it. The walls it leaves take the material of `slot`."""
    walls = BVHTree.FromBMesh(cut)
    mesh = bpy.data.meshes.new("cut")
    cut.to_mesh(mesh)
    cut.free()
    tool = bpy.data.objects.new("cut", mesh)
    bpy.context.scene.collection.objects.link(tool)
    # Empty slots would be merged into one.
    for index, held in enumerate(obj.data.materials):
        if held is None:
            name = f"cut-{index}"
            obj.data.materials[index] = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mod = obj.modifiers.new("cut", "BOOLEAN")
    mod.operation, mod.solver, mod.object = operation, "EXACT", tool
    bpy.ops.object.modifier_apply(modifier=mod.name)
    bpy.data.objects.remove(tool)
    for face in obj.data.polygons:
        near = walls.find_nearest(face.center, 0.0005)
        if near[0] is not None and abs(near[1].dot(face.normal)) > 0.99:
            face.material_index = slot


def finish_baked(parts, folder, size=1024, reach=0.12):
    """The parts as objects sharing one baked material."""
    objects = [part.join() for part in parts]
    surfaces.bake(objects, parts[0].palette, folder, size, reach)
    return objects


def finish_tiled(part, folder, size=512, occlusion=0.8, ground=0.0):
    """The part as an object with a repeating material per surface."""
    obj = part.join()
    used = {face.material_index for face in obj.data.polygons}
    for index, name in enumerate(part.names):
        if index in used:
            obj.data.materials[index] = surfaces.tiled(name, part.palette[name], folder, size)
    shade(obj.data, occlusion, ground)
    return obj


def finish_glow(part, colour, emission, strength, image=None):
    """The part as an object that shines by itself; `emission` is its light's
    colour (sRGB), and `image` as in `surfaces.glowing`."""
    obj = part.join()
    mesh = obj.data
    mesh.materials.clear()
    mesh.materials.append(surfaces.glowing("glow", colour, emission, strength, image))
    mesh.polygons.foreach_set("material_index", [0] * len(mesh.polygons))
    return obj


def shade(mesh, reach, ground):
    """Writes ambient occlusion within `reach` metres to vertex colours, with
    the ground at height `ground` as an occluder if given."""
    tree = BVHTree.FromPolygons([v.co for v in mesh.vertices], [p.vertices for p in mesh.polygons])
    golden = math.pi * (3 - math.sqrt(5))
    count = 40
    rays = []
    for i in range(count):
        z = math.sqrt((i + 0.5) / count)
        r = math.sqrt(1 - z * z)
        rays.append(Vector((r * math.cos(i * golden), r * math.sin(i * golden), z)))
    layer = mesh.color_attributes.new("shade", "FLOAT_COLOR", "CORNER")
    levels = mesh.attributes["level"].data
    seen = {}

    def light(at, turn, normal):
        """The share of the sky seen from `at`."""
        at = at + normal * 0.002
        blocked = 0.0
        for ray in rays:
            way = turn @ ray
            far = tree.ray_cast(at, way, reach)[3]
            if ground is not None and way.z < 0:
                drop = max(at.z - ground, 0) / -way.z
                far = min(far if far is not None else reach, drop)
            if far is not None and far < reach:
                blocked += 1 - far / reach
        return (1 - 0.72 * min(blocked / count * 1.25, 1)) ** 1.25

    for face in mesh.polygons:
        turn = face.normal.to_track_quat("Z", "Y")
        # A wide face whose corners are tucked behind other parts would come
        # out dark all over, so points inside it limit how dark they get.
        floor = 0
        if face.area > reach * reach * 0.1:
            corners = [mesh.vertices[v].co for v in face.vertices][:: max(len(face.vertices) // 6, 1)]
            inside = [corner.lerp(face.center, t) for corner in corners for t in (0.35, 0.5)]
            floor = 0.8 * max(light(at, turn, face.normal) for at in inside)
        for loop in face.loop_indices:
            vertex = mesh.loops[loop].vertex_index
            key = (vertex, tuple(round(c, 1) for c in face.normal))
            if key not in seen:
                # A little inside the face, so its own corner does not hide it.
                seen[key] = light(mesh.vertices[vertex].co.lerp(face.center, 0.03), turn, face.normal)
            level = max(seen[key], floor) * levels[face.index].value
            layer.data[loop].color = (level, level, level, 1)
    mesh.color_attributes.active_color = layer
    mesh.color_attributes.render_color_index = mesh.color_attributes.find("shade")


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def export(target: Path, objects, extra=None):
    """Writes `objects` as meshes 0, 1, ... of one binary glTF. `extra` may
    change the glTF document before it is written."""
    for index, obj in enumerate(objects):
        # The exporter orders meshes by object name.
        obj.name = f"{index}-{obj.data.name}"
    keep = set(objects)
    for obj in list(bpy.context.scene.objects):
        if obj not in keep:
            bpy.data.objects.remove(obj)
    target.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(target),
        export_format="GLB",
        export_yup=True,
        export_image_format="JPEG",
        export_image_quality=88,
        export_vertex_color="ACTIVE",
    )
    raw = target.read_bytes()
    length = struct.unpack_from("<I", raw, 12)[0]
    document = json.loads(raw[20 : 20 + length])
    names = [mesh["name"] for mesh in document["meshes"]]
    wanted = [obj.data.name for obj in objects]
    assert names == wanted, f"{target.name}: meshes {names}, wanted {wanted}"
    # Occlusion is baked into the red of the roughness texture.
    for material in document["materials"]:
        packed = material.get("pbrMetallicRoughness", {}).get("metallicRoughnessTexture")
        if packed and material["name"] == "baked":
            material["occlusionTexture"] = dict(packed)
    if extra:
        extra(document)
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    rest = raw[20 + length :]
    head = struct.pack("<III", 0x46546C67, 2, 20 + len(text) + len(rest))
    target.write_bytes(head + struct.pack("<II", len(text), 0x4E4F534A) + text + rest)
    tris = sum(len(p.vertices) - 2 for o in objects for p in o.data.polygons)
    print(f"wrote {target.name}: {names}, {tris} triangles, {target.stat().st_size // 1024} KiB")


def arguments(doc):
    """The texture folder and the names asked for, from the command line."""
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if len(args) not in (1, 2):
        sys.exit(doc)
    return Path(args[0]).resolve(), args[1].split(",") if len(args) == 2 else None
