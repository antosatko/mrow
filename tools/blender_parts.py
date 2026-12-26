"""Builds the car editor's parts, assets/parts/<slot>-<key>.glb, and their
pictures, assets/parts/icons/<slot>-<key>.png.

Each file has the meshes `paint` and `trim` under one baked material. The
rules every part keeps to are in docs/design/car-parts.md.

Usage (Blender 5.x, from the repository root, with the textures of
`tools/fetch_textures.py`):
    blender -b --factory-startup -P tools/blender_parts.py -- <texture folder> [name,name,...]
where a name is a slot ("rims") or a part ("rims-mesh").
"""

import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_kit import arguments, export, reset  # noqa: E402
from blender_parts_cabins import CABINS  # noqa: E402
from blender_parts_kit import finish  # noqa: E402
from blender_parts_noses import NOSES  # noqa: E402
from blender_parts_tails import SIDES, TAILS  # noqa: E402
from blender_parts_trims import ARCHES, ARMOUR, ENGINES, FRONTS, REARS, SKIRTS, WINGS  # noqa: E402
from blender_parts_wheels import INWARD, RADIUS, RIMS, TYRES  # noqa: E402

FOLDER = Path(__file__).resolve().parent.parent / "assets" / "parts"
AHEAD, BEHIND = (1.0, 1.5, 0.7), (1.0, -1.5, 0.7)
# slot: (builders by key, texture size, where its picture is taken from).
SLOTS = {
    "cabin": (CABINS, 1024, AHEAD),
    "nose": (NOSES, 1024, AHEAD),
    "sides": (SIDES, 1024, (1.5, 1.0, 0.6)),
    "tail": (TAILS, 1024, BEHIND),
    "front-bumper": (FRONTS, 512, AHEAD),
    "rear-bumper": (REARS, 512, BEHIND),
    "arches": (ARCHES, 512, AHEAD),
    "skirts": (SKIRTS, 512, AHEAD),
    "wing": (WINGS, 512, BEHIND),
    "engine": (ENGINES, 512, BEHIND),
    "armour": (ARMOUR, 512, (1.5, 1.0, 0.6)),
    "rims": (RIMS, 512, (1.6, 0.9, 0.35)),
    "tyres": (TYRES, 512, (1.2, 1.3, 0.35)),
}
WHEELS = ("rims", "tyres")


def posed(objects):
    """What of a part its picture shows: not a mesh that is only there to
    fill its place, and one side of what has nothing in the middle."""
    shown = [obj for obj in objects if len(obj.data.polygons) > 1]
    for obj in objects:
        obj.hide_render = obj not in shown
    spans = [[obj.data.vertices[v].co.x for v in face.vertices] for obj in shown for face in obj.data.polygons]
    sides = {-1 if max(xs) < -0.3 else 1 if min(xs) > 0.3 else 0 for xs in spans}
    if sides == {-1, 1}:
        for obj in shown:
            bm = bmesh.new()
            bm.from_mesh(obj.data)
            bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.co.x < 0], context="VERTS")
            bm.to_mesh(obj.data)
            bm.free()
    return shown


def brightness(path):
    """The mean of a picture's own light, where there is something on it."""
    image = bpy.data.images.load(str(path))
    pixels = np.empty(len(image.pixels), np.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    pixels = pixels.reshape(-1, 4)
    seen = pixels[pixels[:, 3] > 0.9]
    return float(seen[:, :3].mean())


def picture(objects, way, target, size=(256, 160)):
    """Renders `objects` alone on nothing, seen from along `way`."""
    scene = bpy.context.scene
    objects = posed(objects)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.angle = math.radians(24)
    camera.data.clip_end = 200
    turn = Vector(way).to_track_quat("Z", "Y")
    camera.rotation_mode, camera.rotation_quaternion = "QUATERNION", turn
    points = [turn.inverted() @ v.co for obj in objects for v in obj.data.vertices]
    half = math.tan(camera.data.angle / 2) * 0.95
    tall = half * size[1] / size[0]
    at = Vector((0, 0, 0))
    # Close in until the picture is just filled.
    for _ in range(12):
        sides = []
        for axis, reach in ((0, half), (1, tall)):
            low = max(-p[axis] / reach + p.z for p in points)
            high = max(p[axis] / reach + p.z for p in points)
            at[axis] = (high - low) / 2 * reach
            sides.append((high + low) / 2)
        at.z = max(sides)
    camera.location = turn @ at
    for way, power, wide in (((-0.6, 0.5, 1), 2.0, 0.6), ((1, 0.1, 0.4), 0.9, 0.8), ((0.2, 0.9, -0.7), 0.4, 1.0)):
        light = bpy.data.objects.new("light", bpy.data.lights.new("light", "SUN"))
        light.data.energy, light.data.angle = power, wide
        light.rotation_mode, light.rotation_quaternion = "QUATERNION", (turn @ Vector(way)).to_track_quat("Z", "Y")
        scene.collection.objects.link(light)
    scene.world = bpy.data.worlds.new("sky")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.8, 0.88, 1, 1)
    scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0.4
    scene.cycles.samples, scene.cycles.use_denoising = 48, True
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.filepath = str(target)
    target.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.render.render(write_still=True)
    # Black parts would vanish on the editor's dark panel.
    light = brightness(target)
    if light < 0.3:
        scene.view_settings.exposure = min(2.2 * math.log2(0.3 / light), 1.8)
        bpy.ops.render.render(write_still=True)


def main():
    folder, only = arguments(__doc__)
    for slot, (builders, size, way) in SLOTS.items():
        for key, build in builders.items():
            name = f"{slot}-{key}"
            if only is not None and slot not in only and name not in only:
                continue
            reset()
            part = build()
            wheel = slot in WHEELS
            objects = finish(part, folder, size, 0.1, (0, 0, RADIUS * 0.75) if wheel else None)
            for obj in objects if wheel else ():
                obj.data.transform(Matrix.Scale(1 / RADIUS, 4) @ Matrix.Translation((-INWARD, 0, 0)))
            export(FOLDER / f"{name}.glb", objects)
            picture(objects, way, FOLDER / "icons" / f"{name}.png")
            if part.notes:
                print(f"notes {name}: {json.dumps(part.notes)}")


if __name__ == "__main__":
    main()
