"""Builds assets/props/rock*.glb from Poly Haven rock scans (CC0).

Each scan is decimated to a game budget (its 1k colour, normal and
roughness maps keep the detail), set standing on the origin, scaled to the
height below, and exported as one binary glTF with its textures embedded.

Usage (Blender 4.x or later, from the repository root):
    blender -b -P tools/blender_rocks.py -- <folder with the unpacked scans>

The folder holds one subfolder per scan as Poly Haven's 1k glTF download
unpacks: rock_07/rock_07_1k.gltf, ...
"""

import sys
from pathlib import Path

import bpy
from mathutils import Vector

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
# output name: (scan, height in metres)
ROCKS = {
    "rock": ("namaqualand_boulder_02", 1.8),
    "rock-1": ("rock_07", 1.2),
    "rock-2": ("rock_09", 1.4),
    "rock-3": ("namaqualand_boulder_05", 1.5),
}
TRIANGLES = 1800


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def build(folder: Path, name: str, scan: str, height: float):
    clear()
    bpy.ops.import_scene.gltf(filepath=str(folder / scan / f"{scan}_1k.gltf"))
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    bpy.ops.object.select_all(action="DESELECT")
    for obj in meshes:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.join()
    rock = bpy.context.view_layer.objects.active
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)

    # One collapse can stop short on scans with many UV seams; repeat it.
    for _ in range(4):
        faces = sum(len(p.vertices) - 2 for p in rock.data.polygons)
        if faces <= TRIANGLES * 1.1:
            break
        decimate = rock.modifiers.new("decimate", "DECIMATE")
        decimate.ratio = TRIANGLES / faces
        bpy.ops.object.modifier_apply(modifier=decimate.name)

    corners = [rock.matrix_world @ Vector(c) for c in rock.bound_box]
    low = Vector([min(c[i] for c in corners) for i in range(3)])
    high = Vector([max(c[i] for c in corners) for i in range(3)])
    # Blender is Z-up; the glTF exporter turns Z into the game's Y.
    scale = height / (high.z - low.z)
    rock.location -= Vector(((low.x + high.x) / 2, (low.y + high.y) / 2, low.z))
    bpy.ops.object.transform_apply(location=True)
    rock.scale = (scale, scale, scale)
    bpy.ops.object.transform_apply(scale=True)
    bpy.ops.object.shade_smooth()

    target = OUT / f"{name}.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(target),
        export_format="GLB",
        use_selection=False,
        export_apply=True,
        export_yup=True,
    )
    tris = sum(len(p.vertices) - 2 for p in rock.data.polygons)
    print(f"wrote {target.name}: {tris} triangles, {target.stat().st_size // 1024} KiB")


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if len(args) != 1:
        sys.exit(__doc__)
    for name, (scan, height) in ROCKS.items():
        build(Path(args[0]), name, scan, height)


main()
