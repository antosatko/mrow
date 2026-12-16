"""Builds assets/vehicles/<model>.glb from mint.gg car models (CC0).

The source models are one textured mesh with the wheels fused in. This
script finds each wheel by its flat hub disc, fits a circle to its tread, and
cuts everything inside that cylinder, tyre and rim, out of the body. One
wheel becomes mesh 1 (radius 1, hub facing +X); the rest of the car becomes
mesh 0, fitted so its wheel arches sit over the game's wheel mounts at rest.
Material 0 is the model's own paint; material 1, added after export, is the
same texture darkened for enemy cars. `car/visual.rs` reads this layout.

Usage (Blender 4.x or later, from the repository root):
    blender -b -P tools/blender_cars.py -- <folder with the downloads>
"""

import json
import math
import struct
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

OUT = Path(__file__).resolve().parent.parent / "assets" / "vehicles"
# model: (mint.gg file, body half size, roof mount height, half track, wheel
# radius), all but the file as in `vehicle.rs`.
VEHICLES = {
    "hatchback": ("1980s-hot-hatch.glb", (0.85, 0.35, 1.9), 0.76, 0.73, 0.31),
    "rally": ("group-b-rally-car.glb", (0.92, 0.36, 2.1), 0.77, 0.87, 0.32),
    "truck": ("lifted-pickup-truck.glb", (1.05, 0.5, 2.5), 0.91, 0.92, 0.38),
}
# Height of the game's wheel mounts (car.rs `wheel_mounts`) and the rest
# drop below them.
MOUNT_Y = -0.2
REST_DROP = 0.3
ROOF_GAP = 0.03
ENEMY_TINT = [0.32, 0.3, 0.3, 1.0]


def bounds(obj):
    pts = [obj.matrix_world @ v.co for v in obj.data.vertices]
    lo = Vector([min(p[i] for p in pts) for i in range(3)])
    hi = Vector([max(p[i] for p in pts) for i in range(3)])
    return lo, hi


def find_wheels(parts):
    """Each corner's wheel (centre, radius) from its largest flat outward
    disc: thin in X, as tall as it is long, below the body's middle."""
    best = {}
    for obj, (lo, hi) in parts.items():
        size = hi - lo
        centre = (lo + hi) / 2
        if size.x > 0.05 or size.z < 0.15 or abs(centre.x) < 0.25 or centre.z > 0:
            continue
        if abs(size.y - size.z) > 0.25 * size.z:
            continue
        corner = (centre.x > 0, centre.y > 0)
        # Outermost disc wins: the tyre's sidewall, not a brake or arch.
        key = (abs(centre.x), size.z)
        if corner not in best or key > best[corner][0]:
            best[corner] = (key, centre, size.z / 2)
    if len(best) != 4:
        sys.exit(f"found {len(best)} wheels, expected 4")
    return {corner: (c, r) for corner, (_, c, r) in best.items()}


def fit_tyre(points, centre, radius):
    """The tyre round a hub: its axle (y, z), radius, and inner and outer x,
    from the lower half of the tread, which stands clear of the body."""
    side = 1 if centre.x > 0 else -1
    outline = {}
    for p in points:
        y, z = p.y - centre.y, p.z - centre.z
        reach = math.hypot(y, z)
        angle = math.degrees(math.atan2(z, y))
        if p.x * side > 0.25 and 0.8 < reach / radius < 1.2 and -150 < angle < -30:
            key = int(angle // 10)
            if key not in outline or reach > outline[key][0]:
                outline[key] = (reach, p.y, p.z)
    # Least squares circle: y² + z² = a y + b z + c.
    rows = [(Vector((y, z, 1)), y * y + z * z) for _, y, z in outline.values()]
    lhs = Matrix(((0,) * 3,) * 3)
    rhs = Vector((0, 0, 0))
    for row, value in rows:
        lhs += Matrix([[a * b for b in row] for a in row])
        rhs += row * value
    a, b, c = lhs.inverted() @ rhs
    y, z = a / 2, b / 2
    size = math.sqrt(c + y * y + z * z)
    tread = [
        abs(p.x)
        for p in points
        if p.x * side > 0.25 and abs(p.y - y) < size * 0.4 and p.z < z and math.hypot(p.y - y, p.z - z) < size * 1.05
    ]
    return y, z, size, min(tread), max(tread)


def close_cut(bm, open_before, rubber):
    """Fills the holes a cut left, in the texture's tyre black at `rubber`."""
    edges = [e for e in bm.edges if e.is_boundary and e not in open_before]
    uv = bm.loops.layers.uv.active
    for face in bmesh.ops.holes_fill(bm, edges=edges, sides=0)["faces"]:
        for loop in face.loops:
            loop[uv].uv = rubber


def cut_wheels(mesh, tyres):
    """Splits each corner's wheel off `mesh`, which keeps the body."""
    cut = {}
    for corner, (y, z, size, inner, _) in tyres.items():
        side = 1 if corner[0] else -1
        bm = bmesh.new()
        bm.from_mesh(mesh.data)
        inside = {
            v for v in bm.verts if v.co.x * side > inner - 0.01 and math.hypot(v.co.y - y, v.co.z - z) < size * 1.04
        }
        wheel = [f for f in bm.faces if all(v in inside for v in f.verts)]
        bm.faces.index_update()
        bm.edges.index_update()
        taken = {f.index for f in wheel}
        tread = min((v for f in wheel for v in f.verts), key=lambda v: v.co.z)
        rubber = tread.link_loops[0][bm.loops.layers.uv.active].uv.copy()
        rest = bm.copy()
        rest_open = {e for e in rest.edges if e.is_boundary}
        wheel_open = {e for e in bm.edges if e.is_boundary}
        bmesh.ops.delete(rest, geom=[f for f in rest.faces if f.index in taken], context="FACES")
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in taken], context="FACES")
        close_cut(rest, rest_open, rubber)
        close_cut(bm, wheel_open, rubber)
        part = mesh.copy()
        part.data = mesh.data.copy()
        bpy.context.scene.collection.objects.link(part)
        bm.to_mesh(part.data)
        rest.to_mesh(mesh.data)
        bm.free()
        rest.free()
        cut[corner] = part
    return cut


def join(objects, name):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    if len(objects) > 1:
        bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = obj.data.name = name
    return obj


def apply(obj, matrix):
    obj.data.transform(matrix)
    obj.data.update()


def build(folder: Path, name: str, source: str, half, roof, half_track, wheel_radius):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(folder / source))
    mesh = next(o for o in bpy.context.scene.objects if o.type == "MESH")
    bpy.ops.object.select_all(action="DESELECT")
    mesh.select_set(True)
    bpy.context.view_layer.objects.active = mesh
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    whole = mesh.copy()
    whole.data = mesh.data.copy()
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.separate(type="LOOSE")
    bpy.ops.object.mode_set(mode="OBJECT")

    parts = {o: bounds(o) for o in bpy.context.scene.objects if o.type == "MESH"}
    hubs = find_wheels(parts)
    for obj in parts:
        bpy.data.objects.remove(obj)
    # Weld the texture seams, which split the mesh into loose patches.
    bpy.context.scene.collection.objects.link(whole)
    bm = bmesh.new()
    bm.from_mesh(whole.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bm.to_mesh(whole.data)
    bm.free()
    points = [v.co.copy() for v in whole.data.vertices]
    tyres = {corner: fit_tyre(points, c, r) for corner, (c, r) in hubs.items()}
    cut = cut_wheels(whole, tyres)
    body = join([whole], "body")
    # Keep one left wheel: after the turn below it sits on the right, hub
    # facing +X as the game expects.
    wheel = join([cut.pop((False, True))], "wheel")
    for obj in cut.values():
        bpy.data.objects.remove(obj)

    # Blender +Y is glTF -Z, the game's forward. The models' fronts face
    # Blender -Y, so turn them round.
    turn = Matrix.Rotation(3.14159265, 4, "Z")
    for obj in (body, wheel):
        apply(obj, turn)
    wheels = {
        corner: (turn @ Vector(((inner + outer) / 2 * (1 if corner[0] else -1), y, z)), r)
        for corner, (y, z, r, inner, outer) in tyres.items()
    }

    # Fit the body to the collider's length and width and put its roof
    # under the roof mount with the wheels at rest. The game then places
    # the wheels by the printed values (`vehicle.rs`).
    # The width includes the tyres, which are the truck's widest part.
    lo, hi = bounds(body)
    width = max(p.x for p in points) - min(p.x for p in points)
    centres = [c for c, _ in wheels.values()]
    middle = sum(c.y for c in centres) / 4
    hub = sum(c.z for c in centres) / 4
    sx = 2 * half[0] / width
    sy = 2 * half[2] / (hi.y - lo.y)
    rest = MOUNT_Y - REST_DROP
    sz = (roof - ROOF_GAP - rest) / (hi.z - hub)
    fit = Matrix.Translation((0, -middle * sy, rest - hub * sz)) @ Matrix.Diagonal((sx, sy, sz, 1))
    apply(body, fit)
    track = sum(abs(c.x) for c in centres) / 4 * sx
    axle = sum(abs(c.y - middle) for c in centres) / 4 * sy

    # Wheel: centred on its axle, radius 1. The mounts' half track is wider
    # than the tyres', so the tyre sits inward of the mesh's origin.
    centre, radius = wheels[(False, True)]
    inward = (track - half_track) / wheel_radius
    apply(
        wheel,
        Matrix.Translation((inward, 0, 0)) @ Matrix.Diagonal((1 / radius,) * 3 + (1,)) @ Matrix.Translation(-centre),
    )
    for obj in (body, wheel):
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.shade_smooth_by_angle()

    target = OUT / f"{name}.glb"
    bpy.ops.export_scene.gltf(filepath=str(target), export_format="GLB", export_yup=True)
    add_enemy_paint(target)
    print(
        f"wrote {target.name}: tyre half track {track:.2f}, half wheelbase {axle:.2f}, wheel radius {radius * sz:.2f}, "
        f"scale {sx:.2f} {sy:.2f} {sz:.2f}"
    )


def add_enemy_paint(path: Path):
    """Appends material 1: material 0 darkened, for enemy cars."""
    data = path.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20 : 20 + length])
    # The exporter's mesh order varies; put the body first.
    names = [m["name"] for m in doc["meshes"]]
    if sorted(names) != ["body", "wheel"]:
        sys.exit(f"{path.name}: meshes are {names}, expected body and wheel")
    if names[0] != "body":
        doc["meshes"].reverse()
        for node in doc["nodes"]:
            if "mesh" in node:
                node["mesh"] = 1 - node["mesh"]
    enemy = json.loads(json.dumps(doc["materials"][0]))
    enemy["name"] = "enemy"
    enemy.setdefault("pbrMetallicRoughness", {})["baseColorFactor"] = ENEMY_TINT
    doc["materials"] = doc["materials"][:1] + [enemy]
    for m in doc["meshes"]:
        for p in m["primitives"]:
            p["material"] = 0
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    binary = data[20 + length :]
    out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(text) + len(binary))
    out += struct.pack("<II", len(text), 0x4E4F534A) + text + binary
    path.write_bytes(out)


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if len(args) != 1:
        sys.exit(__doc__)
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (source, *fit) in VEHICLES.items():
        build(Path(args[0]), name, source, *fit)


main()
