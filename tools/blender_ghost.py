"""Builds the ghost of the swamps from scratch: an old fastback coupe that
was run off the road (assets/vehicles/ghost.glb), the parts it lost
(assets/props/ghost-parts.glb) and its wreck in the mud
(assets/props/ghost-wreck.glb). `blender_ghost_body.py` holds the car's shape,
which all three share.

- `ghost` is laid out as `blender_vehicles.py` lays out a vehicle: mesh 0 the
  body in car space, mesh 1 a wheel of radius 1, material 0 its paint and
  material 1 the one computer-driven cars get, here the same paint faintly
  shining. `AXLE` and `RADIUS` are its `axle` and `wheel_radius`. The body
  lacks the left door, the bonnet, the left headlight and the engine: these
  are meshes 2 to 5, in car space too, to be drawn once the car has them.
  Meshes 6 and 7 shine: the lamps it still has, and the left headlight's.
- `ghost-parts` has the five parts as they lie on the ground, each at its own
  origin on the ground: `wheel`, `door`, `headlight`, `bonnet`, `engine`.
- `ghost-wreck` is one mesh, nose down in the mud, whose surface is height 0;
  the car's front is towards +Y (the game's -Z). Its boot stands open.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_ghost.py -- <texture folder> [ghost,ghost-parts,ghost-wreck]
"""

import json
import math
import sys
from dataclasses import replace
from pathlib import Path

import bmesh
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_ghost_body as car  # noqa: E402
from blender_fields import blade  # noqa: E402
from blender_ghost_body import AXLE, HUB, RADIUS  # noqa: E402
from blender_kit import Part, arguments, export, finish_baked, finish_glow, reset  # noqa: E402
from blender_surfaces import Surface  # noqa: E402

ASSETS = Path(__file__).resolve().parent.parent / "assets"
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
LIGHT = ((0.8, 0.95, 1.0), (0.62, 0.88, 1.0), 2.5)  # colour, light, strength
# The faint light of the paint itself, in material 1.
SHEEN = [0.1, 0.17, 0.2]

PALETTE = {
    # A pale duck-egg green, flaking to rust.
    "paint": Surface("chipped", (0.62, 0.69, 0.65), 1.5, 0.0, 0.85, contrast=0.5, chips=0.55, bump=0.7, wear=0.6, bare=(0.36, 0.21, 0.13), bare_metal=0.1, grime=0.7, streaks=0.5, mud=-0.55),
    "rust": Surface("rust", (0.32, 0.2, 0.13), 0.8, 0.3, 1.1, contrast=0.7, grime=0.6, mud=-0.55),
    "chrome": Surface("steel", (0.66, 0.67, 0.66), 0.8, 0.9, 0.8, contrast=1.0, wear=0.6, bare=(0.38, 0.25, 0.17), bare_metal=0.3, grime=0.7),
    "iron": Surface("steel", (0.2, 0.19, 0.18), 0.6, 0.6, 1.6, contrast=1.6, wear=0.6, bare=(0.38, 0.24, 0.16), bare_metal=0.2, grime=0.8),
    "hide": Surface("leather", (0.36, 0.25, 0.17), 0.6, 0.0, 1.1, contrast=1.3, bump=1.2, wear=0.4, bare=(0.55, 0.48, 0.38), bare_metal=0.0, grime=0.8),
    "rubber": Surface("rubber", (0.1, 0.098, 0.094), 0.3, 0.0, 1.2, grime=0.9),
    "dark": Surface("rubber", (0.05, 0.048, 0.045), 0.4, 0.0, 1.1, grime=0.5),
    "glass": Surface("steel", (0.4, 0.47, 0.47), 1.0, 0.0, 0.3, contrast=0.8, bump=0.1, grime=0.7),
    "lens": Surface("steel", (0.7, 0.74, 0.74), 0.6, 0.4, 0.4, contrast=0.6, bump=0.1, grime=0.4),
    "wire": Surface("canvas", (0.3, 0.22, 0.15), 0.1, grime=0.6),
}


def weathered(chips, moss, mud, **extra):
    """The palette after years in the swamp."""
    look = {name: replace(surface, moss=moss, mud=mud, grime=min(surface.grime + 0.15, 1)) for name, surface in PALETTE.items()}
    look["paint"] = replace(look["paint"], chips=chips, tint=(0.36, 0.42, 0.36), rough=1.25, contrast=1.0, streaks=0.95, wear=1.0)
    look["chrome"] = replace(look["chrome"], tint=(0.42, 0.38, 0.33), metallic=0.5, rough=1.4)
    look["earth"] = Surface("grain", (0.13, 0.1, 0.065), 0.6, contrast=1.3, bump=2.0, moss=0.45)
    look["leaf"] = Surface("canvas", (0.24, 0.31, 0.11), 0.3, contrast=0.9, bump=0.5, grime=0.4)
    look["dry"] = Surface("canvas", (0.46, 0.4, 0.23), 0.3, contrast=0.9, bump=0.5, grime=0.4)
    return look


def spectral(document):
    """Puts the shining paint of computer-driven cars at material 1."""
    ghost = json.loads(json.dumps(document["materials"][0]))
    ghost["name"] = "spectral"
    ghost["emissiveFactor"] = SHEEN
    ghost["emissiveTexture"] = dict(ghost["pbrMetallicRoughness"]["baseColorTexture"])
    document["materials"].insert(1, ghost)
    for mesh in document["meshes"]:
        for primitive in mesh["primitives"]:
            primitive["material"] += primitive["material"] > 0


def ghost(folder):
    names = ("body", "wheel", "door", "bonnet", "headlight", "engine", "glow", "headlight-glow")
    part = {name: Part(name, PALETTE) for name in names}
    car.body(part["body"])
    car.wheel(part["wheel"])
    car.door(part["door"])
    car.bonnet(part["bonnet"])
    car.headlight(part["headlight"], -1)
    car.headlight(part["body"], 1)
    car.engine(part["engine"])
    car.lamps(part["glow"])
    car.lens(part["headlight-glow"], "lens", -1)
    shiny = ("glow", "headlight-glow")
    objects = finish_baked([part[name] for name in names if name not in shiny], folder, 2048, 0.2)
    objects[1].data.transform(Matrix.Scale(1 / RADIUS, 4))
    objects += [finish_glow(part[name], *LIGHT) for name in shiny]
    export(ASSETS / "vehicles" / "ghost.glb", objects, spectral)


# How each lost part lies: its middle in car space, how it is turned, and how
# far its middle is above the ground.
LYING = {
    "wheel": ((0, 0, 0), Matrix.Rotation(0.16, 4, "X") @ Matrix.Rotation(-1.45, 4, "Y"), 0.07),
    "door": ((-0.66, 0.04, 0.02), Matrix.Rotation(0.07, 4, "X") @ Matrix.Rotation(1.42, 4, "Y"), 0.07),
    "headlight": ((-car.LAMP[0], car.LAMP[1], car.LAMP[2]), Matrix.Rotation(0.5, 4, "Z") @ Matrix.Rotation(0.42, 4, "X"), 0.09),
    "bonnet": ((0, 1.3, 0.04), Matrix.Rotation(0.1, 4, "Y") @ Matrix.Rotation(0.06, 4, "X"), 0.08),
    "engine": ((0, 1.27, -0.2), Matrix.Rotation(0.3, 4, "Y") @ Matrix.Rotation(-0.12, 4, "X"), 0.2),
}


def move(part, matrix):
    for piece in part.pieces:
        piece.data.transform(matrix)


def ghost_parts(folder):
    look = weathered(0.8, 0.4, 0.03)
    parts = []
    for name, (middle, turn, height) in LYING.items():
        part = Part(name, look)
        if name == "headlight":
            car.headlight(part, -1)
            car.lens(part, "lens", -1)
        else:
            getattr(car, name)(part)
        move(part, Matrix.Translation((0, 0, height)) @ turn @ Matrix.Translation(-Vector(middle)))
        parts.append(part)

    def name_nodes(document):
        for node in document["nodes"]:
            node["name"] = document["meshes"][node["mesh"]]["name"]

    export(ASSETS / "props" / "ghost-parts.glb", finish_baked(parts, folder, 1024, 0.12), name_nodes)


def ghost_wreck(folder):
    look = weathered(1.0, 0.75, 0.06)
    part = Part("ghost-wreck", look)
    car.body(part, open_boot=True)
    car.headlight(part, 1)
    car.lens(part, "lens", 1)
    for side, y in ((1, 1), (1, -1), (-1, -1)):
        # Flat tyres, a front one steered to the lock.
        spare = Part("wheel", look)
        car.wheel(spare, worn=True)
        turn = Matrix.Rotation(-0.45 if y > 0 else 0, 4, "Z") @ Matrix.Rotation(0 if side > 0 else math.pi, 4, "Z")
        move(spare, Matrix.Translation((side * AXLE[0], y * AXLE[1], HUB + 0.06)) @ turn)
        part.pieces += spare.pieces
    # It hit something with its left front corner, and a tree fell on its roof.
    car.dent(part, (-0.75, 2.0, -0.2), 0.75, (0.1, -0.3, -0.02))
    car.dent(part, (0.35, -0.35, 0.72), 0.6, (-0.02, 0.0, -0.13))
    car.dent(part, (0.85, -0.2, -0.2), 0.5, (-0.08, 0, 0))
    pose = Matrix.Translation((0, 0, 0.36)) @ Matrix.Rotation(-0.13, 4, "X") @ Matrix.Rotation(-0.17, 4, "Y")
    move(part, pose)
    for piece in part.pieces:
        # What is deep in the mud is never seen.
        bm = bmesh.new()
        bm.from_mesh(piece.data)
        bmesh.ops.bisect_plane(bm, geom=[*bm.verts, *bm.edges, *bm.faces], plane_co=(0, 0, -0.22), plane_no=Z, clear_inner=False, clear_outer=False)
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.calc_center_median().z < -0.22], context="FACES")
        bm.to_mesh(piece.data)
        bm.free()
    part.pieces = [piece for piece in part.pieces if len(piece.data.polygons)]
    overgrow(part, pose)
    export(ASSETS / "props" / "ghost-wreck.glb", finish_baked([part], folder, 2048, 0.2))


def overgrow(part, pose):
    """Mud pushed up round the car and what has grown through it."""
    rnd = part.random
    # A bank of mud ahead of the nose and along the low side.
    for x, y, size, flat in ((-0.4, 1.95, 0.7, 0.17), (0.4, 2.0, 0.6, 0.15), (-0.9, 1.4, 0.6, 0.16), (-1.0, 0.4, 0.5, 0.12), (0.95, 1.2, 0.55, 0.13), (-0.95, -1.3, 0.6, 0.14), (0.8, -1.9, 0.5, 0.12)):
        part.ball("earth", (x, y, -0.05), size, 8, 16, flat)
        for vertex in part.pieces[-1].data.vertices:
            vertex.co += Vector((rnd.uniform(-1, 1), rnd.uniform(-1, 1), rnd.uniform(-1, 1))) * 0.035
    leaves = {"leaf": [], "dry": []}

    def tuft(at, count, spread, tall):
        for i in range(count):
            a = i * 2.4 + rnd.uniform(-0.4, 0.4)
            out = Vector((math.cos(a), math.sin(a), 0))
            side = Vector((-out.y, out.x, 0))
            solid = blade(Vector(at) + out * spread * math.sqrt(rnd.random()), out, side, tall * rnd.uniform(0.6, 1.15), rnd.uniform(0.1, 0.45), rnd.uniform(0.008, 0.014) * (1 + tall))
            leaves["dry" if rnd.random() < 0.3 else "leaf"].append(solid)

    # Reeds up through the engine bay, grass along the sills and in the boot.
    tuft(pose @ Vector((0.05, 1.35, -0.35)), 22, 0.26, 1.25)
    for x, y, count, tall in ((-1.0, 1.75, 16, 0.6), (0.95, 1.75, 14, 0.7), (-1.05, 0.9, 12, 0.4), (1.0, 0.3, 14, 0.45), (-0.98, -0.75, 12, 0.4), (0.98, -0.9, 12, 0.5), (-0.6, -2.25, 14, 0.55), (0.7, -2.2, 12, 0.45)):
        tuft((x, y, -0.02), count, 0.2, tall)
    tuft(pose @ Vector((-0.35, 0.2, -0.45)), 10, 0.2, 0.5)
    for surface, solids in leaves.items():
        part._batch(surface, solids, True)


BUILDS = {"ghost": ghost, "ghost-parts": ghost_parts, "ghost-wreck": ghost_wreck}


def main():
    folder, only = arguments(__doc__)
    for name, build in BUILDS.items():
        if only is None or name in only:
            reset()
            build(folder)


if __name__ == "__main__":
    main()
