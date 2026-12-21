"""Builds the roadside, farm, landmark and ground cover props in assets/props/ from CC0 downloads.

Each model is joined into one mesh, decimated to a game budget, turned so
its length runs along X, stood on the origin, scaled to its real size, its
textures cut to 1024 px, and exported as one binary glTF.

Usage (Blender 4.x or later, from the repository root):
    blender -b -P tools/blender_props.py -- <download folder> [name,name,...]

The folder holds mint.gg downloads as mint/<model>.glb and Poly Haven 1k
glTF downloads unpacked as ph/<asset>/<asset>_1k.gltf. Sources and licences
are listed in assets/props/CREDITS.md.
"""

import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

OUT = Path(__file__).resolve().parent.parent / "assets" / "props"
TEXTURE = 1024

# output name: (source, triangles, size, turn in degrees about the up axis,
# options). The source is "mint/<model>" or "ph/<asset>". The size is
# ("height", metres), ("length", metres along X) or None to keep the scan's
# own. Options: "texture" caps its texture size, "only" keeps the objects
# whose names start with it, and "axis" names the object whose middle
# becomes the origin.
PROPS = {
    # Roads. Both poles carry their wires at the same three points
    # (`terrain/fixtures.rs`, `WIRE_ATTACH`).
    "pole": ("ph/modular_electricity_poles", 4000, None, 0, {"only": "preset_02_", "axis": "preset_02_pole", "texture": 512}),
    "pole-1": ("ph/modular_electricity_poles", 4000, None, 0, {"only": "preset_01_", "axis": "preset_01_pole", "texture": 512}),
    "utility-box": ("ph/utility_box_01", 1200, None, 0, {"texture": 512}),
    "utility-box-1": ("ph/utility_box_02", 1500, None, 0, {"texture": 512}),
    "barrier": ("ph/concrete_road_barrier", 1500, None, 0, {"texture": 512}),
    "barrier-1": ("ph/concrete_road_barrier_02", 1500, None, 0, {"texture": 512}),
    "tyre": ("ph/old_tyre", 1500, None, 0, {"texture": 512}),
    # Farms.
    "tractor": ("mint/vintage-farm-tractor", 6000, ("length", 3.4), 90, {}),
    "trailer": ("mint/farm-tipping-trailer", 5000, ("length", 5.6), 90, {}),
    "hay-wagon": ("mint/hay-wagon-trailer", 5000, ("length", 4.6), 90, {}),
    "silo": ("mint/grain-silo", 4000, ("height", 8.5), 0, {}),
    "windmill": ("mint/metal-farm-windmill", 5000, ("height", 9.0), 0, {}),
    "farm-stand": ("mint/roadside-farm-stand", 5000, ("height", 2.9), 0, {}),
    "barrel": ("ph/Barrel_01", 1500, None, 0, {"texture": 512}),
    "crate": ("ph/wooden_crate_01", 1200, None, 0, {"texture": 512}),
    "crate-1": ("ph/wooden_crate_02", 1200, None, 0, {"texture": 512}),
    "sacks": ("ph/compost_bags", 2000, None, 0, {"texture": 512}),
    "gas-bottle": ("ph/propane_tank", 1200, None, 0, {"texture": 512}),
    "generator": ("ph/portable_generator", 2500, None, 0, {"texture": 512}),
    "jerrycan": ("ph/metal_jerrycan", 800, None, 0, {"texture": 512}),
    # Landmarks (`terrain/landmarks.rs`). A lodge's door faces +Z.
    "lodge": ("mint/wooden-log-cabin", 9000, ("length", 9.0), 0, {}),
    "fire-pit": ("ph/stone_fire_pit", 2500, None, 0, {"texture": 512}),
    "stump": ("ph/tree_stump_01", 2500, None, 0, {"texture": 512}),
    "log": ("ph/dead_tree_trunk", 4000, None, 0, {"texture": 512}),
    "radio-mast": ("mint/cell-phone-tower", 20000, ("height", 24.0), 0, {}),
    "hunting-stand": ("mint/low-poly-wooden-watchtower", 9000, ("height", 4.6), 0, {}),
    "lookout": ("mint/low-poly-wooden-watchtower", 9000, ("height", 12.0), 0, {}),
    # Ground cover (`terrain/cover.rs`): one plant, rock or branch of each
    # Poly Haven set per model.
    "fern": ("ph/fern_02", 1500, ("height", 0.75), 0, {"only": "fern_02_b", "axis": "fern_02_b", "texture": 512}),
    "fern-1": ("ph/fern_02", 1500, ("height", 0.65), 0, {"only": "fern_02_c", "axis": "fern_02_c", "texture": 512}),
    "fern-2": ("ph/fern_02", 1500, ("height", 0.5), 0, {"only": "fern_02_a", "axis": "fern_02_a", "texture": 512}),
    "fern-3": ("ph/fern_02", 1500, ("height", 0.4), 0, {"only": "fern_02_d", "axis": "fern_02_d", "texture": 512}),
    "weeds": ("ph/shrub_02", 2500, ("height", 1.2), 0, {"only": "shrub_02_a", "axis": "shrub_02_a", "texture": 512}),
    "weeds-1": ("ph/shrub_02", 2500, ("height", 1.0), 0, {"only": "shrub_02_b", "axis": "shrub_02_b", "texture": 512}),
    "weeds-2": ("ph/shrub_02", 2500, ("height", 1.3), 0, {"only": "shrub_02_c", "axis": "shrub_02_c", "texture": 512}),
    "weeds-3": ("ph/shrub_02", 2500, ("height", 1.0), 0, {"only": "shrub_02_d", "axis": "shrub_02_d", "texture": 512}),
    "flowers": ("ph/shrub_03", 1500, ("height", 0.55), 0, {"only": "shrub_03_a", "axis": "shrub_03_a", "texture": 512}),
    "flowers-1": ("ph/shrub_03", 1500, ("height", 0.5), 0, {"only": "shrub_03_b", "axis": "shrub_03_b", "texture": 512}),
    "flowers-2": ("ph/shrub_03", 1500, ("height", 0.45), 0, {"only": "shrub_03_c", "axis": "shrub_03_c", "texture": 512}),
    "flowers-3": ("ph/shrub_03", 1500, ("height", 0.4), 0, {"only": "shrub_03_d", "axis": "shrub_03_d", "texture": 512}),
    "branches": ("ph/dry_branches_medium_01", 1000, None, 0, {"only": "dry_branches_medium_01_a", "axis": "dry_branches_medium_01_a", "texture": 512}),
    "branches-1": ("ph/dry_branches_medium_01", 1000, None, 0, {"only": "dry_branches_medium_01_b", "axis": "dry_branches_medium_01_b", "texture": 512}),
    "branches-2": ("ph/dry_branches_medium_01", 1000, None, 0, {"only": "dry_branches_medium_01_c", "axis": "dry_branches_medium_01_c", "texture": 512}),
    "moss-rock": ("ph/rock_moss_set_02", 1500, None, 0, {"only": "rock_moss_set_02_rock08", "axis": "rock_moss_set_02_rock08", "texture": 512}),
    "moss-rock-1": ("ph/rock_moss_set_02", 1500, None, 0, {"only": "rock_moss_set_02_rock09", "axis": "rock_moss_set_02_rock09", "texture": 512}),
    "moss-rock-2": ("ph/rock_moss_set_02", 1500, None, 0, {"only": "rock_moss_set_02_rock12", "axis": "rock_moss_set_02_rock12", "texture": 512}),
    "moss-rock-3": ("ph/rock_moss_set_02", 1500, None, 0, {"only": "rock_moss_set_02_rock10", "axis": "rock_moss_set_02_rock10", "texture": 512}),
    "moss-rock-4": ("ph/rock_moss_set_02", 1500, None, 0, {"only": "rock_moss_set_02_rock11", "axis": "rock_moss_set_02_rock11", "texture": 512}),
}


def source_path(folder: Path, source: str) -> Path:
    kind, name = source.split("/")
    if kind == "mint":
        return folder / "mint" / f"{name}.glb"
    return folder / "ph" / name / f"{name}_1k.gltf"


def bounds(objects):
    corners = [o.matrix_world @ Vector(c) for o in objects for c in o.bound_box]
    low = Vector([min(c[i] for c in corners) for i in range(3)])
    high = Vector([max(c[i] for c in corners) for i in range(3)])
    return low, high


def build(folder: Path, name: str, source: str, budget: int, size, turn: float, options):
    limit = options.get("texture", TEXTURE)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(source_path(folder, source)))
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    if "only" in options:
        keep = [o for o in meshes if o.name.startswith(options["only"])]
        for obj in meshes:
            if obj not in keep:
                bpy.data.objects.remove(obj)
        meshes = keep
    # The middle of the axis object (a pole), else of the whole model.
    axis = [o for o in meshes if o.name == options.get("axis")] or meshes
    low, high = bounds(axis)
    middle = Vector(((low.x + high.x) / 2, (low.y + high.y) / 2, bounds(meshes)[0].z))

    bpy.ops.object.select_all(action="DESELECT")
    for obj in meshes:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.join()
    prop = bpy.context.view_layer.objects.active
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    prop.data.transform(Matrix.Translation(-middle))
    prop.data.transform(Matrix.Rotation(turn * 3.14159265 / 180, 4, "Z"))

    # One collapse can stop short on meshes with many UV seams; repeat it.
    for _ in range(4):
        faces = sum(len(p.vertices) - 2 for p in prop.data.polygons)
        if faces <= budget * 1.1:
            break
        decimate = prop.modifiers.new("decimate", "DECIMATE")
        decimate.ratio = budget / faces
        bpy.ops.object.modifier_apply(modifier=decimate.name)

    if size is not None:
        low, high = bounds([prop])
        measure, metres = size
        extent = high.z - low.z if measure == "height" else high.x - low.x
        prop.data.transform(Matrix.Scale(metres / extent, 4))
    prop.data.update()

    for image in bpy.data.images:
        width, tall = image.size
        if max(width, tall) > limit:
            factor = limit / max(width, tall)
            image.scale(int(width * factor), int(tall * factor))

    target = OUT / f"{name}.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(target),
        export_format="GLB",
        use_selection=False,
        export_apply=True,
        export_yup=True,
        export_image_format="JPEG",
        export_jpeg_quality=75,
    )
    tris = sum(len(p.vertices) - 2 for p in prop.data.polygons)
    low, high = bounds([prop])
    dims = ", ".join(f"{v:.2f}" for v in (high - low))
    print(f"wrote {target.name}: {tris} triangles, {dims} m, {target.stat().st_size // 1024} KiB")


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if len(args) not in (1, 2):
        sys.exit(__doc__)
    only = args[1].split(",") if len(args) == 2 else None
    for name, entry in PROPS.items():
        if only is None or name in only:
            build(Path(args[0]), name, *entry)


main()
