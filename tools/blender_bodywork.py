"""Car bodywork for `blender_vehicles.py`: lofted shells, glasshouses with
sealed windows, and seams, trims and badges laid on a shell's surface."""

import math

import bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from blender_kit import solid


def curve(points):
    """A function through (x, y) points, straight between them."""

    def at(x):
        if x <= points[0][0]:
            return points[0][1]
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            if x <= x1:
                return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        return points[-1][1]

    return at


def rounded(points, radius, steps=4):
    """A polygon of 2D points with its corners rounded off."""
    out = []
    count = len(points)
    for i in range(count):
        a, b, c = (Vector(points[(i + d) % count]) for d in (-1, 0, 1))
        r = min(radius, (a - b).length * 0.45, (c - b).length * 0.45)
        start, end = b + (a - b).normalized() * r, b + (c - b).normalized() * r
        for k in range(steps + 1):
            t = k / steps
            out.append(tuple((1 - t) ** 2 * start + 2 * t * (1 - t) * b + t * t * end))
    return out


def disc(y, z, radius, x0, x1, sides=40):
    """A cutter for a wheel arch: a cylinder along X."""
    return solid([(y + radius * math.cos(math.tau * i / sides), z + radius * math.sin(math.tau * i / sides)) for i in range(sides)], 0, x0, x1)


class Shell:
    """The body below the windows, lofted through sections across the car."""

    def __init__(self, part, surface, stations, width, top, sill, crease, crown=0.03, tuck=0.05, shoulder=0.06, cuts=(), paint=None, shape=None):
        """`width`, `top` and `sill` give the half width and the heights at a
        station; `crease` is the height of the widest line. It and the three
        after it may be functions of the station too. `paint` may name
        another surface for a face by its middle, and `shape` change the half
        section at a station: a list of (x, z) from the sill to the crown."""
        bm = bmesh.new()
        rings = []
        for y in stations:
            w, t, s = width(y), top(y), sill(y)
            line, crown_, tuck_, round_ = (v(y) if callable(v) else v for v in (crease, crown, tuck, shoulder))
            c = min(line, t - 0.08)
            half = [(w - tuck_ - 0.03, s), (w - tuck_ * 0.55, s + 0.035), (w - tuck_ * 0.2, s + (c - s) * 0.45), (w, c - 0.012), (w - 0.006, c + 0.006),
                    (w - round_ * 0.35, t - round_ * 0.8), (w - round_ * 0.6, t - round_ * 0.3), (w - round_ * 1.2, t - 0.004), (w * 0.72, t + crown_ * 0.55), (w * 0.36, t + crown_ * 0.9)]
            if shape:
                half = shape(y, half)
            ring = [(x, z) for x, z in half] + [(0, t + crown_)] + [(-x, z) for x, z in reversed(half)]
            rings.append([bm.verts.new((x, y, z)) for x, z in ring])
        for a, b in zip(rings, rings[1:]):
            for i in range(len(a)):
                j = (i + 1) % len(a)
                bm.faces.new((a[i], a[j], b[j], b[i]))
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
        self.part = part
        self.object = part._add(bm, surface, smooth=24, cuts=cuts)
        mesh = self.object.data
        if paint:
            for face in mesh.polygons:
                other = paint(face.center) if face.material_index == part.names.index(surface) else None
                if other:
                    face.material_index = part.names.index(other)
        self.tree = BVHTree.FromPolygons([v.co for v in mesh.vertices], [p.vertices for p in mesh.polygons])

    def hit(self, point, way):
        """Where a ray from outside along `way` meets the shell."""
        way = Vector(way)
        at, normal, *_ = self.tree.ray_cast(Vector(point) - way * 5, way)
        return at, normal

    def line(self, surface, points, way, width=0.007, lift=0.0008, closed=False, thick=0.0):
        """A strip laid along `points` as seen along `way`: a panel gap, or a
        moulding if `thick`."""
        points = [Vector(p) for p in points]
        if closed:
            points.append(points[0])
        path = []
        for a, b in zip(points, points[1:]):
            steps = max(int((b - a).length / 0.05), 1)
            path += [a.lerp(b, i / steps) for i in range(steps)]
        path.append(points[-1])
        spots = [s for s in (self.hit(p, way) for p in path) if s[0] is not None]
        solids = []
        for (a, na), (b, nb) in zip(spots, spots[1:]):
            along = b - a
            if along.length < 1e-4 or along.length > 0.12:
                continue
            quad = []
            for at, normal in ((a, na), (b, nb)):
                side = along.cross(normal).normalized() * width / 2
                quad.append((at - side, at + side, normal))
            (a0, a1, n0), (b0, b1, n1) = quad
            up0, up1 = n0 * (lift + thick), n1 * (lift + thick)
            pts = [a0 + up0, a1 + up0, b1 + up1, b0 + up1]
            faces, uvs = [(0, 1, 2, 3)], [(0, 0), (width, 0), (width, along.length), (0, along.length)]
            if (pts[1] - pts[0]).cross(pts[2] - pts[1]).dot(n0) < 0:
                faces = [(3, 2, 1, 0)]
                uvs = uvs[::-1]
            if thick:
                pts += [a0, a1, b1, b0]
                for i, j in ((0, 3), (2, 1), (1, 0), (3, 2)):
                    face = (i, j, j + 4, i + 4)
                    centre = sum((pts[k] for k in range(8)), Vector()) / 8
                    n = (pts[face[1]] - pts[face[0]]).cross(pts[face[2]] - pts[face[1]])
                    if n.dot(sum((pts[k] for k in face), Vector()) / 4 - centre) < 0:
                        face = face[::-1]
                    faces.append(face)
                    uvs += [(0, 0), (0.01, 0), (0.01, 0.01), (0, 0.01)]
            solids.append((pts, faces, uvs))
        if solids:
            self.part._batch(surface, solids, False)

    def both(self, surface, points, **options):
        """`line` on both flanks, through (y, z) points."""
        for side in (-1, 1):
            self.line(surface, [(0, y, z) for y, z in points], (-side, 0, 0), **options)


class Glasshouse:
    """The cabin above the belt line: `belt` and `roof` are (front y, rear y,
    half width, height front, height rear)."""

    def __init__(self, part, surface, belt, roof, crown=0.03, bevel=0.035):
        self.part, self.belt, self.roof = part, belt, roof
        (bf, br, bw, bz, bzr), (rf, rr, rw, rz, rzr) = belt, roof
        points = [(s * bw, y, z) for s in (-1, 1) for y, z in ((bf, bz), (br, bzr))]
        points += [(s * rw, y, z) for s in (-1, 1) for y, z in ((rf, rz), (rr, rzr))]
        points += [(s * rw * 0.6, y, z + crown) for s in (-1, 1) for y, z in ((rf - 0.12, rz), (rr + 0.12, rzr))]
        # A little bow in the windscreen and tailgate.
        points += [(0, bf + 0.05, bz), (0, br - 0.035, bzr), (0, rf + 0.03, rz), (0, rr - 0.02, rzr)]
        bm = bmesh.new()
        for point in points:
            bm.verts.new(point)
        bmesh.ops.convex_hull(bm, input=bm.verts)
        bmesh.ops.dissolve_limit(bm, angle_limit=0.03, verts=bm.verts, edges=bm.edges)
        obj = part._add(bm, surface, bevel, 4, 30)
        mesh = obj.data
        self.tree = BVHTree.FromPolygons([v.co for v in mesh.vertices], [p.vertices for p in mesh.polygons])

    def pane(self, outline, way, round_=0.03, seal=0.018, glass="glass", frame="dark"):
        """A window laid on the cabin: `outline` as seen along `way`, which is
        an axis; a rubber seal with the glass inside it."""
        axis = max(range(3), key=lambda i: abs(way[i]))
        outline = rounded(outline, round_)
        # Long sides need points along them to follow the curve too.
        dense = []
        for a, b in zip(outline, outline[1:] + outline[:1]):
            a, b = Vector(a), Vector(b)
            steps = max(math.ceil((b - a).length / 0.12), 1)
            dense += [tuple(a.lerp(b, i / steps)) for i in range(steps)]
        outline = dense
        middle = sum((Vector(p) for p in outline), Vector((0, 0))) / len(outline)

        def lay(points, lift, surface):
            """Rings of points shrinking to the middle, each laid on the cabin,
            so the glass follows its curve."""
            count = len(points)
            centre = sum((Vector(p) for p in points), Vector((0, 0))) / count
            pts, normals = [], []
            shares = (1.0, 0.8, 0.6, 0.4, 0.2, 0.0)
            for share in shares:
                for p in points if share else points[:1]:
                    co = list(centre.lerp(Vector(p), share))
                    co.insert(axis, 0)
                    at, normal, *_ = self.tree.ray_cast(Vector(co) - Vector(way) * 5, Vector(way))
                    pts.append(at + normal * lift)
                    normals.append(normal)
            last = len(pts) - 1
            skirt = len(pts)
            pts += [pts[i] - normals[i] * (lift + 0.01) for i in range(count)]
            faces = []
            for i in range(count):
                j = (i + 1) % count
                faces.append(((i, j, skirt + j, skirt + i), (pts[i] + pts[j]) / 2 - pts[last]))
                for ring in range(len(shares) - 2):
                    a, b = ring * count, (ring + 1) * count
                    faces.append(((a + i, a + j, b + j, b + i), normals[a + i]))
                a = (len(shares) - 2) * count
                faces.append(((a + i, a + j, last), normals[last]))
            out, uvs = [], []
            for face, want in faces:
                n = (pts[face[1]] - pts[face[0]]).cross(pts[face[2]] - pts[face[1]])
                face = face if n.dot(want) > 0 else face[::-1]
                out.append(face)
                uvs += [(pts[k][(axis + 1) % 3], pts[k][(axis + 2) % 3]) for k in face]
            self.part._batch(surface, [(pts, out, uvs)], True)

        lay(outline, 0.004, frame)
        inner = []
        count = len(outline)
        for i in range(count):
            a, b, c = (Vector(outline[(i + d) % count]) for d in (-1, 0, 1))
            along = (c - a).normalized()
            inward = Vector((-along.y, along.x))
            inward = inward if inward.dot(middle - b) > 0 else -inward
            inner.append(tuple(b + inward * seal))
        lay(inner, 0.0065, glass)


def flare(part, surface, y, z, inner, outer, x0, x1, start=-8, end=188, bevel=0.008):
    """A wheel arch lip on both sides, from `x0` out to `x1`."""
    arc = [math.radians(start + (end - start) * i / 24) for i in range(25)]
    outline = [(y + outer * math.cos(a), z + outer * math.sin(a)) for a in arc] + [(y + inner * math.cos(a), z + inner * math.sin(a)) for a in reversed(arc)]
    for side in (-1, 1):
        part.side(surface, outline, *sorted((side * x0, side * x1)), bevel)


def alloy(part, radius, width, spokes, surface, hub="iron", deep=0.2):
    """A cast wheel of `spokes` spokes round the origin, its face to +X."""
    face = width / 2
    part.lathe(surface, (0, 0, 0), (1, 0, 0), [
        (-face * 0.9, radius), (-face * 0.9, radius * 0.9), (face * 0.45, radius * 0.87), (face * 0.75, radius * 0.93), (face * 0.88, radius * 0.96), (face * 0.94, radius * 1.02), (face * 0.84, radius * 1.05), (face * 0.7, radius), (-face * 0.9, radius),
    ], 48, smooth=40)
    # The dark well behind the spokes, with a brake disc in it.
    part.lathe("dark", (-face * 0.5, 0, 0), (1, 0, 0), [(0, radius * 0.9), (0.004, radius * 0.9)], 40)
    part.lathe("steel", (-face * 0.45, 0, 0), (1, 0, 0), [(0, radius * 0.68), (0.012, radius * 0.68)], 40, 0.002)
    out = face * (0.75 - deep)
    for i in range(spokes):
        a = math.tau * i / spokes
        points = []
        for r, half, front, back in ((radius * 0.16, radius * 0.13, out + 0.008, out - 0.03), (radius * 0.92, radius * 0.1 * 5 / spokes + radius * 0.03, face * 0.7, face * 0.7 - 0.03)):
            for x, wide in ((front, 0.72), (back, 1.0)):
                for t in (-1, 1):
                    y, z = r, t * half * wide
                    points.append((x, y * math.cos(a) - z * math.sin(a), y * math.sin(a) + z * math.cos(a)))
        part.hull(surface, points, 0.005)
    part.lathe(surface, (out - 0.03, 0, 0), (1, 0, 0), [(0, radius * 0.27), (0.03, radius * 0.27), (0.042, radius * 0.24), (0.042, 0)], 28, 0.002)
    part.lathe(hub, (out + 0.01, 0, 0), (1, 0, 0), [(0, radius * 0.11), (0.012, radius * 0.1), (0.016, 0)], 20, 0.002)
    part.bolts(hub, (out + 0.01, 0, 0), (1, 0, 0), radius * 0.185, 5, radius * 0.035)
