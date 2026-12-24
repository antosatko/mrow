"""Soviet tank turrets of the first years of the war: the T-34's of 1941 and the
KV-1's, as `blender_armoured_train.py` and `blender_hunters.py` mount them.

Each is a drum that turns about its upright axis, standing on its ring at
height 0 with the front to +Y, and the gun with its mantlet, which tilts about
X at `PIVOT` of the drum and ends `MUZZLE` metres ahead of it.
"""

import math

import bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from blender_ships import X, Y, Z, girdle, painted, rivets
from blender_surfaces import Surface
from blender_yard import SEGMENTS

# How far ahead of its pivot a gun's muzzle is.
MUZZLE = 2.5
PIVOT = {"t34": Vector((0, 0.72, 0.37)), "kv": Vector((0, 0.98, 0.42))}

# Factory green gone dull, with rust where it is rubbed off.
GREEN = painted((0.215, 0.24, 0.135), tile=1.9, wear=0.55, grime=1.4, chips=0.05, bare=(0.3, 0.23, 0.17))
LOOKS = {
    "green": GREEN,
    "olive": painted((0.16, 0.18, 0.105), tile=1.1, wear=0.7, grime=1.4, bare=(0.32, 0.25, 0.2)),
    "number": Surface("paint", (0.72, 0.71, 0.66), 2.6, rough=4.0, chips=0.03, contrast=0.35),
}


class Walls:
    """The leaning walls over an outline of (x, y) points, given at the foot
    and at the roof for the right-hand side, from front to back."""

    def __init__(self, foot, roof, low, high):
        self.foot, self.roof, self.low, self.high = foot, roof, low, high

    def points(self):
        return [(s * x, y, z) for ring, z in ((self.foot, self.low), (self.roof, self.high)) for x, y in ring for s in (-1, 1)]

    def skin(self):
        """Their corners and faces, as the convex hull that `Part.hull` makes."""
        shape = bmesh.new()
        for point in self.points():
            shape.verts.new(point)
        bmesh.ops.convex_hull(shape, input=shape.verts)
        shape.verts.index_update()
        found = [v.co.copy() for v in shape.verts], [[v.index for v in f.verts] for f in shape.faces]
        shape.free()
        return found

    def on(self, face, along, up, side=1):
        """A place on a wall, how the wall runs back there, and the way it faces."""
        def ring(points, z):
            (ax, ay), (bx, by) = points[face], points[face + 1]
            return Vector((side * (ax + (bx - ax) * along), ay + (by - ay) * along, z))

        low, high = ring(self.foot, self.low), ring(self.roof, self.high)
        a, b = (Vector((side * x, y, 0)) for x, y in self.foot[face : face + 2])
        way = (b - a).normalized()
        out = way.cross(high - low).normalized()
        out = out if out.x * side > 0 else -out
        return low.lerp(high, up), way, out


def grab(part, a, b, out, off=0.055):
    """A handrail for riders."""
    a, b = Vector(a), Vector(b)
    part.rods("olive", [(a + out * off, b + out * off, 0.014), (a, a + out * off, 0.014), (b, b + out * off, 0.014)], 7)


def slot(part, at, way, out, wide=0.2):
    """A sight slit with a pistol port under it."""
    up = out.cross(way)
    up = up if up.z > 0 else -up
    part.beams("olive", [(at - way * (wide / 2 + 0.03), at + way * (wide / 2 + 0.03), 0.1, 0.035, out)])
    part.beams("black", [(at - way * wide / 2 + out * 0.012, at + way * wide / 2 + out * 0.012, 0.022, 0.02, out)])
    part.lathe("olive", at - up * 0.17 - out * 0.01, out, [(0, 0.06), (0.03, 0.055), (0.045, 0.03), (0.045, 0)], 12)


def number(part, text, at, way, out, size, walls=None):
    """Digits painted flat on a leaning wall that runs back along `way`. A wall
    whose corners are not in one plane bends: `walls` keeps the paint on it."""
    skin = walls and BVHTree.FromPolygons(*walls.skin())
    up = Vector(out).cross(way)
    up = up if up.z > 0 else -up
    right = up.cross(out)
    ends = {"a": ((0, 1), (1, 1)), "b": ((1, 1), (1, 0.5)), "c": ((1, 0.5), (1, 0)), "d": ((0, 0), (1, 0)), "e": ((0, 0), (0, 0.5)), "f": ((0, 0.5), (0, 1)), "g": ((0, 0.5), (1, 0.5))}
    strokes = []
    for i, char in enumerate(text):
        x = size * 0.78 * (i - (len(text) - 1) / 2)
        for k, segment in enumerate(SEGMENTS[char]):
            a, b = (at + right * (x + (u - 0.5) * size * 0.5) + up * (v - 0.5) * size + out * (0.003 + 0.0004 * k) for u, v in ends[segment])
            if skin:
                a, b = (p + out * (0.007 + 0.0004 * k - skin.ray_cast(p + out, -out)[3] + 1.0) for p in (a, b))
            grow = (b - a).normalized() * size * 0.065
            strokes.append((a - grow, b + grow, size * 0.13, 0.004, out))
    part.beams("number", strokes)


def dome(part, at, radius=0.15, tall=0.1):
    """The cap over a fan."""
    part.lathe("olive", at, Z, [(0, radius), (tall * 0.45, radius), (tall * 0.85, radius * 0.72), (tall, 0)], 18)
    part.bolts("olive", Vector(at) + Z * 0.004, Z, radius + 0.028, 8, 0.012)


def periscope(part, at):
    part.lathe("olive", at, Z, [(0, 0.1), (0.05, 0.095), (0.06, 0.065), (0.2, 0.06), (0.22, 0)], 14)
    part.box("pane", Vector(at) + Vector((0, 0.058, 0.155)), (0.07, 0.02, 0.05), 0.004)


def hook(part, at, out):
    """An eye to lift the turret by."""
    part.ring("olive", Vector(at) + Vector(out) * 0.045, Vector(out).cross(Z), 0.045, 0.014, 12, 6)


def barrel(part, start, radius=0.066):
    """A 76 mm gun from `start` ahead of the pivot to its muzzle."""
    part.lathe("gun", (0, start, 0), Y, [(0, radius * 1.32), (0.32, radius * 1.26), (0.34, radius * 1.06), (MUZZLE - start - 0.05, radius * 0.84), (MUZZLE - start - 0.045, radius * 0.95), (MUZZLE - start, radius * 0.95), (MUZZLE - start, 0.038), (MUZZLE - start - 0.6, 0.038)], 20)


def coaxial(part, x, y, z=0.0):
    part.lathe("olive", (x, y - 0.05, z), Y, [(0, 0.06), (0.06, 0.055), (0.07, 0.03)], 12)
    part.lathe("gun", (x, y, z), Y, [(0, 0.022), (0.2, 0.022), (0.2, 0.009), (0.12, 0.009)], 10)


def t34(new, looks, digits):
    """The low cast turret of 1941, with one wide hatch over both men."""
    part = new("turret", looks)
    walls = Walls([(0.46, 0.94), (0.86, 0.42), (0.94, -0.12), (0.78, -0.82), (0.5, -1.2)], [(0.36, 0.62), (0.6, 0.28), (0.63, -0.14), (0.54, -0.76), (0.38, -1.06)], 0.05, 0.72)
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.86), (0.05, 0.86), (0.05, 0)], 32)
    part.hull("green", walls.points(), 0.045)
    # The gun's cheeks.
    part.hull("green", [(s * 0.3, y, z) for s in (-1, 1) for y, z in ((0.6, 0.1), (0.96, 0.12), (0.9, 0.56), (0.55, 0.66))], 0.04)
    part.bolts("olive", (0, 0.955, 0.35), Y, 0.24, 8, 0.016)
    # The hatch, hinged at its front, with a port in its middle.
    part.hull("green", [(s * x, y, z) for s in (-1, 1) for x, y in ((0.41, -0.04), (0.45, -0.3), (0.39, -0.68)) for z in (0.71, 0.758)], 0.014)
    part.rods("olive", [((s * 0.3 - 0.09, -0.01, 0.75), (s * 0.3 + 0.09, -0.01, 0.75), 0.03) for s in (-1, 1)] + [((-0.12, -0.58, 0.8), (0.12, -0.58, 0.8), 0.013), ((-0.12, -0.58, 0.75), (-0.12, -0.58, 0.8), 0.013), ((0.12, -0.58, 0.75), (0.12, -0.58, 0.8), 0.013)], 8)
    part.lathe("olive", (0, -0.33, 0.755), Z, [(0, 0.11), (0.022, 0.1), (0.03, 0)], 16)
    periscope(part, (-0.26, 0.2, 0.71))
    dome(part, (0.24, 0.2, 0.71), 0.13, 0.09)
    for s in (-1, 1):
        at, way, out = walls.on(1, 0.7, 0.56, s)
        slot(part, at, way, out)
        a, _, out = walls.on(2, 0.15, 0.66, s)
        b, _, _ = walls.on(2, 0.85, 0.66, s)
        grab(part, a, b, out)
        for face, along in ((1, 0.12), (3, 0.3)):
            at, _, out = walls.on(face, along, 0.9, s)
            hook(part, at, out)
        at, way, out = walls.on(2, 0.5, 0.36, s)
        number(part, digits, at, way, out, 0.28, walls)
    # The plate at the back that lets the gun out, and its bolts.
    part.hull("green", [(s * 0.3, y, z) for s in (-1, 1) for y, z in ((-1.13, 0.14), (-1.235, 0.14), (-1.115, 0.6), (-1.05, 0.6))], 0.012)
    rivets(part, "olive", [(Vector((s * 0.25, -1.222 + 0.22 * (z - 0.14), z)), -Y) for s in (-1, 1) for z in (0.19, 0.31, 0.43, 0.55)], 0.018)

    guns = new("guns", looks)
    # The mantlet: a rounded shield, and the snout over the recoil gear.
    guns.lathe("green", (-0.25, 0.1, 0), X, [(0, 0.17), (0.03, 0.2), (0.47, 0.2), (0.5, 0.17)], 20, 0.012)
    guns.hull("green", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.17, 0.12, -0.17), (0.17, 0.12, 0.15), (0.125, 0.62, -0.15), (0.125, 0.62, 0.085), (0.08, 0.7, -0.11), (0.08, 0.7, 0.07))], 0.03)
    barrel(guns, 0.62)
    coaxial(guns, 0.205, 0.31, 0.02)
    guns.rod("black", (-0.2, 0.27, 0.03), (-0.2, 0.31, 0.03), 0.026, sides=10)
    return part, guns


def kv(new, looks, digits):
    """The tall welded turret of the KV-1, bent round at the front."""
    part = new("turret", looks)
    walls = Walls([(0.52, 1.12), (0.86, 0.88), (1.03, 0.42), (1.03, -0.78), (0.84, -1.22), (0.5, -1.44)], [(0.44, 0.95), (0.7, 0.74), (0.84, 0.34), (0.84, -0.72), (0.68, -1.1), (0.4, -1.28)], 0.06, 0.9)
    part.lathe("iron", (0, 0, 0), Z, [(0, 0.96), (0.06, 0.96), (0.06, 0)], 36)
    part.hull("green", walls.points(), 0.022)
    # Seams of the welded plates, and the frame bolted round the gun.
    for s in (-1, 1):
        for face in (2, 3):
            foot, _, out = walls.on(face, 0, 0.02, s)
            top, _, _ = walls.on(face, 0, 0.98, s)
            part.beams("olive", [(foot + out * 0.006, top + out * 0.006, 0.05, 0.02, out)])
    part.hull("green", [(s * 0.45, y, z) for s in (-1, 1) for y, z in ((0.9, 0.1), (1.2, 0.1), (1.08, 0.82), (0.85, 0.82))], 0.02)
    rivets(part, "olive", [(Vector((s * 0.4, 1.206 - 0.166 * (z - 0.1), z)), Y) for s in (-1, 1) for z in (0.17, 0.3, 0.43, 0.56, 0.69, 0.78)], 0.022)
    # The commander's hatch, the loader's periscopes, the fan.
    part.lathe("green", (0.36, -0.62, 0.89), Z, [(0, 0.33), (0.035, 0.33), (0.045, 0.29), (0.085, 0.28), (0.09, 0)], 28)
    girdle(part, "olive", (0.36, -0.62, 0.925), 0.305, 14, 0.014)
    part.rods("olive", [((0.27, -0.3, 0.95), (0.45, -0.3, 0.95), 0.03), ((0.28, -0.8, 1.01), (0.44, -0.8, 1.01), 0.013)], 8)
    periscope(part, (-0.42, 0.42, 0.89))
    periscope(part, (0.42, 0.42, 0.89))
    dome(part, (0, 0.05, 0.89), 0.17, 0.11)
    for s in (-1, 1):
        # Prisms under armoured hoods along the roof's edge.
        for y in (0.02, -1.02):
            part.hull("olive", [(s * x, y + e * 0.09, z) for e in (-1, 1) for x, z in ((0.58, 0.89), (0.78, 0.89), (0.62, 0.965), (0.72, 0.965))], 0.01)
            part.box("pane", (s * 0.752, y, 0.93), (0.016, 0.11, 0.03), 0.003)
        at, way, out = walls.on(2, 0.32, 0.62, s)
        slot(part, at, way, out)
        a, _, out = walls.on(2, 0.56, 0.8, s)
        b, _, _ = walls.on(2, 0.96, 0.8, s)
        grab(part, a, b, out)
        for along in (0.03, 0.97):
            at, _, out = walls.on(2, along, 0.93, s)
            hook(part, at, out)
        at, way, out = walls.on(2, 0.72, 0.4, s)
        number(part, digits, at, way, out, 0.32)
    # The machine gun in the back wall.
    back = Vector((-0.12, -1.3, 0.5))
    part.lathe("olive", back, -Y, [(0, 0.2), (0.05, 0.19), (0.07, 0.13), (0.11, 0.1), (0.13, 0)], 18)
    part.lathe("gun", back - Y * 0.12, -Y, [(0, 0.022), (0.24, 0.022), (0.24, 0.009), (0.12, 0.009)], 10)

    guns = new("guns", looks)
    guns.lathe("green", (-0.35, 0.12, 0), X, [(0, 0.22), (0.02, 0.25), (0.68, 0.25), (0.7, 0.22)], 24, 0.01)
    guns.hull("green", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.17, 0.2, -0.2), (0.17, 0.2, 0.16), (0.15, 0.66, -0.17), (0.15, 0.66, 0.1))], 0.022)
    rivets(guns, "olive", [(Vector((s * 0.163, y, z)), X * s) for s in (-1, 1) for y in (0.42, 0.52, 0.62) for z in (-0.12, 0.06)], 0.016)
    barrel(guns, 0.62, 0.07)
    coaxial(guns, 0.26, 0.36, 0.02)
    guns.rod("black", (-0.26, 0.34, 0.04), (-0.26, 0.375, 0.04), 0.028, sides=10)
    return part, guns


TURRETS = {"t34": t34, "kv": kv}
