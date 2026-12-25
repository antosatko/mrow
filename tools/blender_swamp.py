"""Builds what the swamps hide, from scratch: a hook turret and its grapnel
(assets/weapons/), the bush or reeds it hides in and glowing mushrooms
(assets/props/). All at real size; +Y here is the game's -Z, where the turret
fires. Meshes named "glow" have a shining material of their own.

- `hook-turret`: `base`, standing on the ground, fixed; `mount`, which turns,
  and `gun`, which also tilts, with `glow`, the cable on its drum. All but the
  base have their origin on the turning axis at the trunnions, `TRUNNION` up.
  The gun clears the rest from 40 degrees down to 40 up, whichever way it is
  turned; beyond that its counterweight hits the base.
- `grapnel`: `hook` and `glow`, points forward, the origin in the eye its
  cable is tied to. Loaded, that eye is at `NOCK` in the gun's frame.
- `hook-cover`: a willow bush, made from `bush-3.glb`, and `hook-cover-1`,
  reeds, both hollow so that the turret can turn in them.
- `glow-mushrooms` and variants: `foot`, what does not shine, and `glow`.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_swamp.py -- <texture folder> [name,name,...]
"""

import math
import random
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_fields import reeds, tube  # noqa: E402
from blender_kit import Part, arguments, export, finish_baked, finish_glow, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

ASSETS = Path(__file__).resolve().parent.parent / "assets"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
TRUNNION = 0.7
NOCK = (0, 0.1, 0.062)
CABLE = ((0.75, 0.95, 1.0), (0.42, 0.85, 1.0), 1.7)  # colour, light, strength
FUNGUS = ((0.5, 0.75, 0.68), (0.2, 0.95, 0.72), 2.0)

PALETTE = {
    "paint": Surface("chipped", (0.27, 0.33, 0.29), 0.7, 0.0, 1.2, contrast=0.6, chips=0.9, grime=0.9, moss=0.35, mud=0.22),
    "rust": Surface("rust", (0.3, 0.19, 0.12), 0.7, 0.3, 1.1, contrast=0.7, grime=0.7, moss=0.3, mud=0.22),
    "iron": Surface("steel", (0.2, 0.19, 0.18), 0.5, 0.6, 1.5, contrast=1.4, wear=0.7, bare=(0.45, 0.33, 0.24), bare_metal=0.4, grime=0.8, mud=0.2),
    "steel": Surface("scratched", (0.46, 0.44, 0.42), 0.3, 0.9, 1.1, wear=0.5, bare=(0.7, 0.68, 0.66), grime=0.8, across=True),
    "wood": Surface("timber", (0.33, 0.26, 0.19), 0.6, contrast=1.5, bump=1.6, grime=0.8, moss=0.5, mud=0.25),
    "rope": Surface("canvas", (0.34, 0.3, 0.22), 0.1, contrast=1.3, grime=0.7),
    "rubber": Surface("rubber", (0.09, 0.088, 0.085), 0.3, 0.0, 1.2, grime=0.9, mud=0.2),
    "mud": Surface("grain", (0.16, 0.12, 0.08), 0.5, contrast=1.3, bump=2.0, moss=0.5),
    "bark": Surface("bark", (0.36, 0.33, 0.28), 0.8, contrast=1.5, bump=2.0, grime=0.7, moss=0.6),
    "heart": Surface("timber", (0.5, 0.42, 0.31), 0.5, contrast=1.5, bump=1.5, moss=0.3),
    "stem": Surface("leather", (0.6, 0.66, 0.58), 0.3, 0.0, 1.0, contrast=0.6, bump=0.6, grime=0.4),
    "leaf": Surface("canvas", (0.2, 0.27, 0.1), 0.3, contrast=0.9, bump=0.5, grime=0.4),
    "dark": Surface("rubber", (0.03, 0.03, 0.03), 0.3, grime=0.3),
}


def polar(r, a, z=0.0):
    return Vector((r * math.cos(a), r * math.sin(a), z))


def around(count, start=0.0):
    return [start + math.tau * i / count for i in range(count)]


# The turret


def base():
    """Three stakes of angle iron driven into the mud, lashed to an old brake
    drum, with a heap of mud and moss about their feet."""
    part = Part("base", PALETTE)
    rnd = part.random
    for i, a in enumerate(around(3, math.pi / 6)):
        foot, top = polar(0.4, a, -0.25), polar(0.1, a, 0.46)
        out = polar(1, a)
        part.beams("paint" if i else "rust", [(foot, top, 0.055, 0.01, out)])
        side = Vector((-out.y, out.x, 0))
        part.beams("rust", [(foot + side * 0.024 - out * 0.02, top + side * 0.024 - out * 0.02, 0.01, 0.05, out)])
        # Wire and a cross brace between the legs.
        at = foot.lerp(top, 0.62)
        for k in range(3):
            part.ring("rope", at + Vector((0, 0, k * 0.016)), top - foot, 0.036, 0.008, 10, 5)
        after = a + math.tau / 3
        part.rod("iron", at, polar(0.4, after, -0.25).lerp(polar(0.1, after, 0.46), 0.62), 0.009, sides=6)
        part.ball("mud", polar(0.31, a, -0.01), rnd.uniform(0.15, 0.2), 5, 11, 0.32)
    # The drum they carry, and the pin the mount turns on.
    part.lathe("rust", (0, 0, 0.4), Z, [(0, 0.1), (0.0, 0.15), (0.085, 0.155), (0.085, 0.17), (0.105, 0.17), (0.105, 0.06), (0.15, 0.055), (0.15, 0)], 24, 0.003)
    part.bolts("iron", (0, 0, 0.505), Z, 0.115, 5, 0.013)
    # Broken reeds and grass caught on it.
    blades = []
    for i in range(16):
        a = i * 2.4
        foot = polar(rnd.uniform(0.2, 0.42), a, -0.03)
        blades.append((foot, foot + polar(rnd.uniform(0.02, 0.16), a + rnd.uniform(-1, 1), rnd.uniform(0.1, 0.3)), 0.006, 0.002))
    part.rods("leaf", blades, 3)
    return part


def mount():
    """A fork cut from a car's bumper bracket, turning on the drum."""
    part = Part("mount", PALETTE)
    low = 0.545 - TRUNNION
    part.lathe("iron", (0, 0, low), Z, [(0, 0.085), (0.018, 0.085), (0.018, 0)], 20, 0.003)
    for s in (-1, 1):
        part.side("paint" if s > 0 else "rust", [(-0.055, low + 0.012), (0.055, low + 0.012), (0.036, 0.028), (0.0, 0.045), (-0.036, 0.028)], *sorted((s * 0.082, s * 0.094)), 0.003)
        part.lathe("iron", (s * 0.092, 0, 0), (s, 0, 0), [(0, 0.026), (0.012, 0.026), (0.012, 0.014), (0.026, 0.014), (0.026, 0)], 6)
    part.box("paint", (0, 0, low + 0.022), (0.188, 0.11, 0.012), 0.003)
    return part


def gun():
    """A crossbow of scrap: a car's leaf spring for a bow, on a stock with a
    channel for the hook and a cable drum behind."""
    part = Part("gun", PALETTE)
    part.rod("steel", (-0.1, 0, 0), (0.1, 0, 0), 0.013, sides=12)
    # Stock: two old planks with the channel between them, strapped.
    for s in (-1, 1):
        part.box("wood", (s * 0.033, 0.06, 0.012), (0.034, 0.72, 0.07), 0.006, turn=(0, 0, s * 0.006))
    part.box("rust", (0, 0.06, 0.0), (0.036, 0.7, 0.03), 0.002)
    for y in (-0.2, 0.06, 0.3):
        part.box("rust", (0, y, 0.012), (0.112, 0.03, 0.082), 0.004)
        part.bolts("iron", (0.056, y, 0.012), X, 0.0, 1, 0.011)
    # The bow: three leaves of a spring, bent back, clamped over the nose.
    for k, (reach, y) in enumerate(((0.4, 0.385), (0.29, 0.371), (0.19, 0.357))):
        points = [(reach * t, y - 0.13 * (reach * t / 0.4) ** 2, 0.02) for t in (-1, -0.75, -0.5, -0.25, 0, 0.25, 0.5, 0.75, 1)]
        for a, b in zip(points, points[1:]):
            part.beams("rust" if k else "paint", [(a, b, 0.05, 0.011, (0, 1, 0))])
    part.box("iron", (0, 0.37, 0.02), (0.075, 0.075, 0.105), 0.006)
    part.bolts("steel", (0, 0.41, 0.02), Y, 0.034, 4, 0.009, math.pi / 4)
    # Its string, drawn back to the catch.
    for s in (-1, 1):
        part.ring("iron", (s * 0.4, 0.255, 0.02), Z, 0.016, 0.006, 10, 5)
        part.cable("rope", [(s * 0.395, 0.25, 0.024), (s * 0.2, 0.15, 0.05), (0, 0.055, 0.062)], 0.007, 6, 3)
    part.box("steel", (0, 0.03, 0.055), (0.03, 0.04, 0.03), 0.004)
    # Two rollers before the bow, where the cable runs out.
    for z in (0.03, 0.105):
        part.rod("steel", (-0.045, 0.45, z), (0.045, 0.45, z), 0.012, sides=10)
    for s in (-1, 1):
        part.box("rust", (s * 0.05, 0.435, 0.062), (0.01, 0.055, 0.125), 0.003)
    # The cable drum in its cheeks at the back, with a crank and a pawl.
    part.lathe("dark", (-0.055, -0.24, 0.1), X, [(0, 0.04), (0.11, 0.04)], 14)
    for s in (-1, 1):
        part.lathe("rust", (s * 0.055, -0.24, 0.1), (s, 0, 0), [(0, 0.098), (0.008, 0.098), (0.008, 0.02), (0.022, 0.02), (0.022, 0)], 20, 0.002)
        part.beams("iron", [((s * 0.056, -0.24, 0.1), (s * 0.052, -0.17, 0.02), 0.012, 0.03, (0, 1, 0)), ((s * 0.056, -0.24, 0.1), (s * 0.052, -0.29, 0.02), 0.012, 0.03, (0, 1, 0))])
    part.rod("iron", (0.075, -0.24, 0.1), (0.1, -0.24, 0.1), 0.01, sides=8)
    part.beams("iron", [((0.1, -0.24, 0.1), (0.1, -0.31, 0.15), 0.01, 0.022, (0, 1, 1))])
    part.rod("wood", (0.1, -0.31, 0.15), (0.155, -0.31, 0.15), 0.014, sides=8)
    # A counterweight, so that it swings easily: a bag of sand.
    part.ball("rope", (0, -0.35, -0.045), 0.062, 6, 10, 1.15)
    part.ring("rubber", (0, -0.35, 0.012), Z, 0.03, 0.008, 12, 5)
    return part


def turret_glow():
    """The cable wound on the drum and led to the rollers."""
    part = Part("glow", PALETTE)
    for i in range(8):
        part.ring("rope", (-0.042 + i * 0.012, -0.24, 0.1), X, 0.066 + 0.007 * math.sin(i * 2.3), 0.0085, 18, 5)
    part.cable("rope", [(0.01, -0.21, 0.165), (0.008, -0.08, 0.105), (0.0, 0.1, 0.072), (0, 0.45, 0.066)], 0.0075, 6, 4)
    return part


def grapnel():
    """Four flukes forged from reinforcing bar, wired to a shaft."""
    hook, glow = Part("hook", PALETTE), Part("glow", PALETTE)
    hook.ring("iron", (0, 0, 0), X, 0.026, 0.009, 14, 6)
    hook.rod("iron", (0, 0.024, 0), (0, 0.44, 0), 0.0135, sides=10)
    hook.lathe("rust", (0, 0.36, 0), Y, [(0, 0.016), (0.012, 0.027), (0.05, 0.027), (0.07, 0.016)], 12)
    hook.lathe("steel", (0, 0.43, 0), Y, [(0, 0.018), (0.02, 0.018), (0.075, 0)], 8)
    for a in around(4, math.pi / 4):
        way = Vector((math.cos(a), 0, math.sin(a)))
        path = [way * r + Vector((0, y, 0)) for r, y in ((0.015, 0.3), (0.02, 0.4), (0.06, 0.465), (0.115, 0.455), (0.15, 0.4), (0.162, 0.325))]
        hook.cable("iron", path, 0.0105, 7, 3)
        # A barbed point.
        tip = path[-1]
        side = way.cross(Vector(Y))
        hook.hull("steel", [tip + way * w + side * s + Vector((0, y, 0)) for w, s, y in ((0.013, 0, 0.02), (-0.03, 0, 0.035), (0, 0.013, 0.02), (0, -0.013, 0.02), (0.006, 0, -0.07))], 0.001)
    for k in range(3):
        hook.ring("rope", (0, 0.31 + k * 0.014, 0), Y, 0.029, 0.007, 12, 5)
    # The cable's end, tied through the eye and served along the shaft.
    for k in range(7):
        glow.ring("rope", (0, 0.045 + k * 0.0165, 0), Y, 0.0165, 0.0085, 12, 5)
    glow.ring("rope", (0, 0.005, 0), (0, 0.4, 1), 0.024, 0.0085, 14, 5)
    return hook, glow


# Its cover


def bush_cover(name):
    """Four small willow bushes round the turret, with fewer leaves so that
    together they cost little more than one; nothing in the turret's way."""
    chance = random.Random(name)
    bpy.ops.import_scene.gltf(filepath=str(ASSETS / "props" / "bush-3.glb"))
    source = next(o for o in bpy.context.scene.objects if o.type == "MESH")
    source.data.transform(source.matrix_world)
    copies = []
    for i, a in enumerate(around(4, 0.95)):
        copy = source.copy()
        copy.data = source.data.copy()
        bpy.context.scene.collection.objects.link(copy)
        copy.parent, copy.matrix_world = None, Matrix.Identity(4)
        size = (0.62, 0.55, 0.6, 0.52)[i]
        lean = Matrix.Rotation(0.16, 4, polar(1, a + math.pi / 2))
        copy.data.transform(Matrix.Translation(polar(0.56, a, -0.03)) @ lean @ Matrix.Rotation(chance.uniform(0, math.tau), 4, "Z") @ Matrix.Diagonal((size, size, size, 1)))
        copies.append(copy)
        bm = bmesh.new()
        bm.from_mesh(copy.data)
        left, doomed = set(bm.faces), []
        while left:
            # One leaf card or limb at a time.
            piece, edge = [], [left.pop()]
            while edge:
                face = edge.pop()
                piece.append(face)
                for other in {f for v in face.verts for f in v.link_faces} & left:
                    left.discard(other)
                    edge.append(other)
            spots = [v.co for f in piece for v in f.verts]
            leaf = piece[0].material_index == 1
            near = min(Vector((p.x, p.y)).length for p in spots)
            thin = chance.random() < (0.79 if leaf else 0.72)
            if thin or (near < (0.4 if leaf else 0.3) and max(p.z for p in spots) > 0.3):
                doomed += piece
        bmesh.ops.delete(bm, geom=doomed, context="FACES")
        bm.to_mesh(copy.data)
        bm.free()
    bpy.ops.object.select_all(action="DESELECT")
    for copy in copies:
        copy.select_set(True)
    bpy.context.view_layer.objects.active = copies[0]
    bpy.ops.object.join()
    copies[0].data.name = name
    return copies[0]


# Mushrooms


def cap_light():
    """The light of a cap from its crown (v 0) over the rim (0.55) to the
    stem (1): dim above with pale spots, brightest at the rim, ribbed below."""
    tall = wide = 256
    v, u = np.mgrid[0:tall, 0:wide].astype(np.float32)
    v, u = v / tall, u / wide
    top = 0.16 + 0.84 * np.clip(v / 0.55, 0, 1) ** 2.6
    ribs = 0.5 + 0.5 * np.cos(u * math.tau * 32)
    under = 0.42 + 0.5 * ribs * np.clip((1.05 - v) / 0.45, 0, 1)
    light = np.where(v < 0.55, top * (0.86 + 0.14 * ribs * np.clip(v / 0.4, 0, 1)), under)
    chance = np.random.default_rng(5)
    for _ in range(26):
        cv, cu, r = chance.uniform(0.08, 0.44), chance.uniform(0, 1), chance.uniform(0.01, 0.022)
        far = np.hypot((v - cv) * 0.6, ((u - cu + 0.5) % 1 - 0.5) * (0.25 + cv))
        light = np.maximum(light, 0.95 * np.clip((r - far) / r * 3, 0, 1))
    return np.repeat(light[..., None], 3, axis=2)[::-1]


def cap(foot, glow, base, height, radius, tall, lean, stalk, rnd):
    """One mushroom: a bent stalk and a cap of `radius`, `tall` from rim to
    crown, both leaning along `lean`."""
    base, lean = Vector(base), Vector(lean)
    path = [base + lean * t**2 * height + Vector((0, 0, height * t - 0.04 * (1 - t))) for t in (0, 0.25, 0.5, 0.75, 1)]
    swell = lambda t, a: stalk * (1.5 - 0.75 * t**0.5)
    foot._batch("stem", [tube(path, swell, 7, 0.3)], True)
    sides = 24 if radius > 0.1 else 16 if radius > 0.05 else 11
    frame = Matrix.Translation(path[-1]) @ (lean * 1.3 + Vector((0, 0, 1))).to_track_quat("Z", "Y").to_matrix().to_4x4()
    waves = [(rnd.uniform(0, math.tau), n, rnd.uniform(0.02, 0.06)) for n in (2, 3, 5)]
    rows = []
    # (share of the texture, radius, height) from the crown to the stalk.
    for v, r, z in ((0.0, 0.0, 1.0), (0.1, 0.24, 0.96), (0.25, 0.55, 0.78), (0.4, 0.82, 0.43), (0.5, 0.97, 0.1), (0.55, 1.0, -0.04), (0.6, 0.93, 0.0), (0.8, 0.5, 0.16), (1.0, 0.0, 0.2)):
        rows.append((v, [frame @ Vector((radius * r * math.cos(a) * w, radius * r * math.sin(a) * w, tall * z + radius * 0.5 * (w - 1) * r)) for a in around(sides) for w in (1 + sum(d * math.sin(n * a + s) for s, n, d in waves),)]))
    points = [p for _, row in rows for p in row]
    faces, uvs = [], []
    for i, ((v0, _), (v1, _)) in enumerate(zip(rows, rows[1:])):
        for k in range(sides):
            n = (k + 1) % sides
            corners = [(i * sides + k, k, v0), ((i + 1) * sides + k, k, v1), ((i + 1) * sides + n, k + 1, v1), (i * sides + n, k + 1, v0)]
            if i == 0:
                corners = corners[:3]
            elif i == len(rows) - 2:
                corners = [corners[0], corners[1], corners[3]]
            faces.append([c[0] for c in corners])
            uvs += [(c[1] / sides, 1 - c[2]) for c in corners]
    glow.caps.append((points, faces, uvs))


def caps_mesh(glow):
    """The caps gathered in `glow` as its only piece, keeping their UVs."""
    points, faces, uvs = [], [], []
    for own, own_faces, own_uvs in glow.caps:
        faces += [[i + len(points) for i in face] for face in own_faces]
        points += own
        uvs += [c for uv in own_uvs for c in uv]
    mesh = bpy.data.meshes.new("glow")
    mesh.from_pydata(points, [], faces)
    for _ in glow.names:
        mesh.materials.append(None)
    mesh.polygons.foreach_set("use_smooth", [True] * len(faces))
    mesh.uv_layers.new(name="tile").data.foreach_set("uv", uvs)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0001)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new("glow", mesh)
    bpy.context.scene.collection.objects.link(obj)
    glow.pieces.append(obj)


def tussock(foot, radius, rnd, blades=26):
    """A low cushion of mud and moss with grass, which hides the ground's
    slope."""
    foot.lathe("mud", (0, 0, -0.14), Z, [(0, radius * 1.05), (0.1, radius), (0.15, radius * 0.75), (0.185, radius * 0.4), (0.195, 0)], 16, smooth=70)
    grass = []
    for i in range(blades):
        a = i * 2.4 + rnd.uniform(-0.3, 0.3)
        at = polar(radius * rnd.uniform(0.55, 1.0), a, -0.02)
        grass.append((at, at + polar(rnd.uniform(0.02, 0.1), a, rnd.uniform(0.08, 0.2)), 0.006, 0.0015))
    foot.rods("leaf", grass, 3)


def bells(foot, glow, rnd):
    """Tall, slender stalks with bell caps."""
    tussock(foot, 0.36, rnd)
    for i in range(11):
        a, out = i * 2.4, 0.25 * math.sqrt((i + 0.3) / 11)
        size = rnd.uniform(0.75, 1.1) * (1 - 0.45 * i / 11)
        cap(foot, glow, polar(out, a, 0.03), 0.56 * size, 0.078 * size, 0.105 * size, polar(rnd.uniform(0.15, 0.4), a), 0.013 * size, rnd)


def parasols(foot, glow, rnd):
    """A few broad, flat caps over small ones."""
    tussock(foot, 0.42, rnd)
    for x, y, height, radius in ((0.0, 0.03, 0.44, 0.21), (0.24, -0.1, 0.29, 0.155), (-0.2, -0.16, 0.33, 0.14), (-0.21, 0.2, 0.2, 0.11), (0.12, 0.27, 0.17, 0.085), (0.05, -0.27, 0.13, 0.07), (0.33, 0.12, 0.1, 0.055), (-0.34, 0.02, 0.09, 0.05)):
        a = math.atan2(y, x)
        cap(foot, glow, (x, y, 0.02), height, radius, radius * 0.42, polar(rnd.uniform(0.1, 0.3), a), radius * 0.15 + 0.004, rnd)


def stump(foot, glow, rnd):
    """A rotten stump with caps growing up one side and on its top."""
    ring = [0.17 * rnd.uniform(0.86, 1.14) for _ in range(12)]
    shape = lambda t, a: ring[round(a / math.tau * 12) % 12] * (1 + 0.75 * max(0, 1 - t * 2.4) ** 2 * (1 + 0.4 * math.cos(5 * a)))
    foot._batch("bark", [tube([(0, 0, -0.16), (0, 0, 0.0), (0.01, 0, 0.12), (0.02, 0.01, 0.28), (0.02, 0.02, 0.44)], shape, 12, 0.8, [rnd.uniform(-0.07, 0.12) for _ in range(12)])], True)
    foot.lathe("heart", (0.02, 0.02, 0.36), Z, [(0, 0.16), (0.05, 0.14), (0.03, 0.05), (0.03, 0)], 12)
    tussock(foot, 0.34, rnd, 18)
    for i in range(12):
        a, up = -0.5 + i * 0.31 + rnd.uniform(-0.12, 0.12), 0.07 + 0.31 * ((i * 0.618) % 1)
        size = rnd.uniform(0.7, 1.15)
        cap(foot, glow, polar(0.17, a, up), 0.09 * size, 0.07 * size, 0.045 * size, polar(1.1, a), 0.012 * size, rnd)
    for x, y, size in ((0.03, 0.05, 1.2), (-0.06, -0.02, 0.85), (0.09, -0.05, 0.7)):
        cap(foot, glow, (x, y, 0.4), 0.17 * size, 0.075 * size, 0.07 * size, (x * 2, y * 2, 0), 0.012 * size, rnd)


def fairy_ring(foot, glow, rnd):
    """A broken ring 1.7 m across, to stand round what lies on the ground."""
    count = 23
    for i, a in enumerate(around(count)):
        if i in (4, 5, 13):
            continue
        r, size = 0.85 * rnd.uniform(0.92, 1.1), rnd.uniform(0.6, 1.25)
        at = polar(r, a + rnd.uniform(-0.07, 0.07), 0.0)
        if i % 3 == 0:
            foot.ball("mud", at - Vector((0, 0, 0.03)), 0.075 * size, 4, 8, 0.6)
        flat = rnd.random() < 0.5
        cap(foot, glow, at, (0.13 if flat else 0.2) * size, (0.065 if flat else 0.042) * size, (0.032 if flat else 0.055) * size, polar(rnd.uniform(-0.15, 0.3), a), 0.0085 * size, rnd)


MUSHROOMS = {"glow-mushrooms": bells, "glow-mushrooms-1": parasols, "glow-mushrooms-2": stump, "glow-mushrooms-3": fairy_ring}


def mushrooms(name, folder):
    foot, glow = Part("foot", PALETTE), Part("glow", PALETTE)
    foot.vary, glow.caps = 0.15, []
    MUSHROOMS[name](foot, glow, random.Random(name))
    caps_mesh(glow)
    export(ASSETS / "props" / f"{name}.glb", [*finish_baked([foot], folder, 512, 0.08), finish_glow(glow, *FUNGUS, cap_light())], name_nodes)


def name_nodes(document):
    """Names each node after its mesh, without the order prefix."""
    for node in document["nodes"]:
        node["name"] = document["meshes"][node["mesh"]]["name"]


def hook_turret(folder):
    objects = finish_baked([base(), mount(), gun()], folder, 1024, 0.1)
    objects.append(finish_glow(turret_glow(), *CABLE))
    for obj in objects[1:]:
        obj.location.z = TRUNNION
    export(ASSETS / "weapons" / "hook-turret.glb", objects, name_nodes)


def main():
    folder, only = arguments(__doc__)
    wanted = lambda name: only is None or name in only
    if wanted("hook-turret"):
        reset()
        hook_turret(folder)
    if wanted("grapnel"):
        reset()
        hook, glow = grapnel()
        export(ASSETS / "weapons" / "grapnel.glb", [*finish_baked([hook], folder, 512, 0.05), finish_glow(glow, *CABLE)], name_nodes)
    if wanted("hook-cover"):
        reset()
        export(ASSETS / "props" / "hook-cover.glb", [bush_cover("hook-cover")])
    if wanted("hook-cover-1"):
        reset()
        part = reeds("hook-cover-1", 27, 62, 9, 0.25, clear=0.45)()
        export(ASSETS / "props" / "hook-cover-1.glb", finish_baked([part], folder, 512, 0.08))
    for name in MUSHROOMS:
        if wanted(name):
            reset()
            mushrooms(name, folder)


if __name__ == "__main__":
    main()
