"""Battle damage for the plates of models built from scratch: craters, holes,
gouges and dents pushed into the mesh itself, which is made finer around them.

Each also marks its surroundings in the point attribute "harm", which the baker
(`blender_surfaces.py`) reads: red is how far paint was blown off, green soot.
"""

import math
import random
from dataclasses import dataclass, field

import bmesh
import bpy
from mathutils import Vector
from mathutils.geometry import closest_point_on_tri


@dataclass
class Hit:
    """Something that struck at `at`, on a plate facing `out`."""

    at: Vector
    out: Vector
    size: float  # radius of what it dug
    deep: float  # how far in
    lip: float = 0.0  # how far the metal round it was thrown up
    run: Vector = field(default_factory=Vector)  # from its middle to its end, if it slid
    bare: float = 1.0  # paint lost, out to `spread` times its size
    soot: float = 0.0  # scorched, out to twice that
    spread: float = 1.9
    steep: float = 1.0  # above 1, the floor is flat and the walls are upright

    @property
    def reach(self):
        return self.size * self.spread * 2.2 + self.run.length

    def off(self, p):
        """How far off `p` is along the plate, in sizes, and above it."""
        d = p - self.at
        high = d.dot(self.out)
        d -= self.out * high
        share = 0.0
        if self.run.length > 0:
            share = max(-1.0, min(1.0, d.dot(self.run) / self.run.length_squared))
            d -= self.run * share
        # Shallow and narrow at its ends, and nowhere quite round.
        size = self.size * (1 - 0.55 * share * share)
        a = math.atan2(d.dot(self.out.cross(sideways(self.out))), d.dot(sideways(self.out)))
        k = self.at.x * 91 + self.at.y * 57
        return d.length / (size * (1 + 0.13 * math.sin(3 * a + k) + 0.08 * math.sin(7 * a + 2 * k))), high, 1 - share * share * 0.7


def sideways(out):
    """A way along a plate that faces `out`."""
    way = Vector((1, 0, 0)) if abs(out.x) < 0.7 else Vector((0, 1, 0))
    return (way - out * out.dot(way)).normalized()


def crater(at, out, size, soot=0.45):
    return Hit(at, out, size, size * 0.42, size * 0.2, soot=soot)


def hole(at, out, size):
    """Where a shell went through: too deep to see its floor."""
    return Hit(at, out, size, size * 1.7, size * 0.3, soot=1.0, spread=1.8, steep=4.0)


def gouge(at, out, along, long, size):
    """A shell that glanced off, sliding `along` the plate."""
    along = Vector(along)
    along = (along - out * out.dot(along)).normalized()
    return Hit(at, out, size, size * 0.45, size * 0.22, along * long / 2, soot=0.2, spread=2.0)


def dent(at, out, size, deep):
    """A plate driven in, its paint cracked but mostly there."""
    return Hit(at, out, size, deep, bare=0.3, spread=1.2)


def nearby(face, hits):
    """The hits that may mark a face, judged by the ball round it."""
    middle = face.calc_center_bounds()
    reach = max((v.co - middle).length for v in face.verts)
    return [h for h in hits if (h.at - middle).length < reach + h.reach]


def fine(hit):
    """How long an edge may be in a hit: small ones need fewer."""
    return hit.size * (0.6 if hit.size < 0.026 else 0.36)


def refine(shape, faces, hits):
    """Splits the longest edges of the triangles near `hits` until they are fine
    enough to take the shape of them, and out in the soot to show that."""
    todo = {f: near for f in faces if (near := nearby(f, hits))}
    # Triangulating may bring back an edge that was split: once is enough.
    split = set()
    for _ in range(40):
        edges = {}
        for face, near in todo.items():
            if not face.is_valid:
                continue
            edge = max(face.edges, key=lambda e: e.calc_length())
            long = edge.calc_length()
            place = tuple(round(c, 5) for c in edge.verts[0].co + edge.verts[1].co)
            if place in split:
                continue
            corners = [v.co for v in face.verts]
            facing = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalized()
            for hit in near:
                if long < fine(hit) or facing.dot(hit.out) < 0.15 or not hit.deep:
                    continue
                spots = [hit.at] if hit.run.length == 0 else [hit.at + hit.run * t for t in (-0.8, -0.4, 0, 0.4, 0.8)]
                away, high, _ = min((hit.off(closest_point_on_tri(p, *corners)) for p in spots), key=lambda o: o[0])
                if abs(high) < max(hit.size * 0.8, 0.05) and (away < 1.3 or (away < hit.spread * 2 and long > hit.size * 1.8 and hit.soot > 0.5)):
                    edges[edge] = place
                    break
        if not edges:
            return
        split.update(edges.values())
        touched = {f for e in edges for f in e.link_faces}
        todo = {f: near for f, near in todo.items() if f.is_valid and f not in touched}
        made = bmesh.ops.subdivide_edges(shape, edges=list(edges), cuts=1)
        fresh = {f for e in made["geom_inner"] + made["geom_split"] for f in ([e] if isinstance(e, bmesh.types.BMFace) else e.link_faces)}
        whole = [f for f in fresh if len(f.verts) == 3]
        cut = bmesh.ops.triangulate(shape, faces=[f for f in fresh if len(f.verts) > 3])["faces"]
        todo |= {f: near for f in {*whole, *cut} if (near := nearby(f, hits))}


def strike(obj, hits, smooth=35, seed=1):
    """Hits a finished piece of a `Part`."""
    box = [Vector(c) for c in obj.bound_box]
    low = Vector([min(c[i] for c in box) for i in range(3)])
    high = Vector([max(c[i] for c in box) for i in range(3)])
    hits = [h for h in hits if all(low[i] - h.size <= h.at[i] <= high[i] + h.size for i in range(3))]
    if not hits:
        return
    lots = random.Random(seed)
    mesh = obj.data
    if "custom_normal" in mesh.attributes:
        mesh.attributes.remove(mesh.attributes["custom_normal"])
    shape = bmesh.new()
    shape.from_mesh(mesh)
    # Only what is near is cut up; far faces keep their corners.
    near = [f for f in shape.faces if nearby(f, hits)]
    bmesh.ops.triangulate(shape, faces=near)
    refine(shape, [f for f in shape.faces if len(f.verts) == 3], hits)
    harm = shape.verts.layers.float_color.get("harm") or shape.verts.layers.float_color.new("harm")
    for v in shape.verts:
        moved, bare, soot = Vector(), 0.0, 0.0
        for hit in hits:
            if (v.co - hit.at).length_squared > hit.reach**2:
                continue
            away, above, strength = hit.off(v.co)
            if abs(above) > max(hit.size * 0.8, 0.05) or away > hit.spread * 2.2 or v.normal.dot(hit.out) < 0.15:
                continue
            if away < 1:
                dug = (1 - away**2) ** (2 if hit.lip == 0 else 1)
                dug = min(1.0, dug * hit.steep)
                moved -= hit.out * hit.deep * strength * dug * lots.uniform(0.85, 1.1)
            if hit.lip:
                moved += hit.out * hit.lip * strength * math.exp(-(((away - 1.05) / 0.2) ** 2)) * lots.uniform(0.3, 1.35)
            bare = max(bare, hit.bare * min(1.0, max(0.0, (hit.spread - away) / (hit.spread - 0.9))))
            soot = max(soot, hit.soot * max(0.0, 1 - away / (hit.spread * 2)) ** 0.8)
            if hit.steep > 2 and away < 0.8:
                bare, soot = 0.0, 1.0
        v.co += moved
        v[harm] = (bare, soot, 0, 1)
    bmesh.ops.dissolve_degenerate(shape, edges=shape.edges, dist=0.0002)
    shape.to_mesh(mesh)
    shape.free()
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(smooth))
    mod = obj.modifiers.new("normals", "WEIGHTED_NORMAL")
    mod.keep_sharp = True
    bpy.ops.object.modifier_apply(modifier=mod.name)
    obj.select_set(False)
