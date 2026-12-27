"""Renders the pictures of the website (`website/img/`) from the game's own
models: side views for the drive on its front page, the garage's turntables,
and lit scenes. Every picture that exists already is left alone, so delete
one to make it again.

Usage (from the repository root, slow, so run it under `nice`):
    blender -b --factory-startup -P tools/blender_website.py -- [draft] [name ...]

Names are `sprites`, `turntable` and the scenes in `SCENES`. `draft` renders
small and rough into `website/img/draft/` (not for shipping).
"""

import json
import math
import random
import sys
from pathlib import Path

import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Matrix, Vector, noise

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
ARGS = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
DRAFT = "draft" in ARGS
ONLY = [a for a in ARGS if a != "draft"]
OUT = ROOT / "website" / "img" / ("draft" if DRAFT else "")

# Half track, half wheelbase, wheel radius, as in `VehicleSpec`.
CARS = {
    "hatchback": (0.73, 1.16, 0.31),
    "rally": (0.87, 1.18, 0.32),
    "truck": (0.92, 1.6, 0.38),
    "buggy": (0.86, 1.22, 0.4),
    "ghost": (0.72, 1.32, 0.34),
}
WHEEL_Y = -0.55

# File, metres of the frame's width and height, height of its lower edge.
SPRITES = {
    "tree": ("props/tree", 8, 8), "ash": ("props/tree-1", 9, 9), "pine": ("props/tree-7", 9, 12),
    "birch": ("props/tree-8", 8, 10.5), "willow": ("props/tree-10", 9.5, 10.5), "dead": ("props/dead_tree", 5, 7.5),
    "barn": ("props/barn", 16, 11), "silo": ("props/tall-silo", 9, 20), "windmill": ("props/windmill", 5, 10),
    "lighthouse": ("props/lighthouse", 12, 26), "mast": ("props/radio-mast", 14, 44),
    "lodge": ("props/lodge", 16, 12), "stand": ("props/hunting-stand", 5, 8), "haystack": ("props/haystack", 6, 5),
    "reeds": ("props/reeds", 2.4, 2.2), "engine": ("props/train-engine", 20, 5.4), "coach": ("props/train-coach", 24, 5.4),
    "machine-gun": ("weapons/machine-gun", 2.6, 1.3), "cannon": ("weapons/cannon", 5, 1.8),
    "scattergun": ("weapons/scattergun", 2.6, 1.3), "railgun": ("weapons/railgun", 4.2, 1.8), "mortar": ("weapons/mortar", 2.6, 1.8),
    "barrel": ("props/barrel", 1, 1.1), "crate": ("props/crate", 1.6, 1.3),
}

# Where a gun's pitching part hangs, as `gun_frame` in `weapons/model.rs`, and
# how far it points up.
PIVOTS = {"machine-gun": (0.32, 0, 0), "cannon": (0.22, -0.35, 0), "scattergun": (0.32, 0, 0), "railgun": (0.3, -0.05, 0), "mortar": (0.14, 0.15, 48)}

scene = None


def reset():
    global scene
    bpy.ops.wm.read_factory_settings(use_empty=True)
    CACHE.clear()
    POSES.clear()
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    c = scene.cycles
    c.device = "CPU"
    c.use_denoising = True
    c.denoiser = "OPENIMAGEDENOISE"
    c.max_bounces, c.diffuse_bounces, c.glossy_bounces = 6, 2, 3
    c.transparent_max_bounces = 24
    c.volume_bounces = 0
    c.sample_clamp_indirect = 4
    c.use_adaptive_sampling, c.adaptive_threshold = True, 0.05
    scene.render.threads_mode, scene.render.threads = "FIXED", 4
    scene.render.use_persistent_data = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"


CACHE = {}
POSES = {}


def load(path):
    """The objects of a model, hidden, read once per scene."""
    if path not in CACHE:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(ASSETS / f"{path}.glb"))
        CACHE[path] = [o for o in bpy.data.objects if o not in before]
        bpy.context.view_layer.update()
        for o in CACHE[path]:
            o.hide_render = True
    return CACHE[path]


def pose(o, matrix):
    """Sets an object's matrix under its parent. Blender's `matrix_local` reads
    stale until the scene is updated, so `POSES` remembers it."""
    o.matrix_local = matrix
    POSES[o] = matrix


def game(x, y, z):
    """The game's axes (-Z forward, +Y up) in Blender's."""
    return Vector((x, -z, y))


def place(path, at=(0, 0, 0), turn=0.0, scale=1.0, tilt=None, only=None, skip=()):
    """A copy of a model that shares its meshes; `turn` in degrees."""
    root = bpy.data.objects.new("root", None)
    scene.collection.objects.link(root)
    rotation = tilt or Matrix.Rotation(math.radians(turn), 4, "Z")
    root.matrix_world = Matrix.Translation(at) @ rotation @ Matrix.Scale(scale, 4)
    bpy.context.view_layer.update()
    made = []
    for o in load(path):
        name = o.name.split(".")[0]
        if o.type != "MESH" or (only and name not in only) or name in skip:
            continue
        copy = bpy.data.objects.new(o.name, o.data)
        scene.collection.objects.link(copy)
        copy.parent = root
        pose(copy, o.matrix_world.copy())
        made.append(copy)
    return root, made


def car(name, at=(0, 0, 0), turn=0.0, tilt=None, wheels=True, steer=0.0, droop=0.0, skip=()):
    """A car standing with its tyres at `at`."""
    x, z, radius = CARS[name]
    root, made = place(f"vehicles/{name}", at, turn, tilt=tilt, only=None, skip=("1-wheel", *skip))
    lift = Matrix.Translation((0, 0, radius - WHEEL_Y))
    for o in made:
        pose(o, lift @ POSES[o])
    if wheels:
        wheel = next(o for o in load(f"vehicles/{name}") if "1-wheel" in o.name)
        for sx, sz in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
            if (sx, sz) in skip:
                continue
            copy = bpy.data.objects.new("wheel", wheel.data)
            scene.collection.objects.link(copy)
            copy.parent = root
            spin = Matrix.Rotation(math.pi if sx < 0 else 0, 4, "Z")
            yaw = Matrix.Rotation(math.radians(steer if sz < 0 else 0), 4, "Z")
            copy.matrix_local = lift @ Matrix.Translation(game(sx * x, WHEEL_Y - droop, sz * z)) @ yaw @ spin @ Matrix.Scale(radius, 4) @ wheel.matrix_world
    return root


def camera(at, to, lens=35, ortho=None, focus=None, stop=2.8):
    data = bpy.data.cameras.new("camera")
    data.lens, data.clip_end = lens, 4000
    if ortho:
        data.type, data.ortho_scale = "ORTHO", ortho
    if focus is not None:
        data.dof.use_dof, data.dof.focus_distance, data.dof.aperture_fstop = True, focus, stop
    o = bpy.data.objects.new("camera", data)
    scene.collection.objects.link(o)
    o.location = at
    o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.camera = o
    return o


def light(kind, at, to=None, power=100, colour=(1, 1, 1), size=1.0, angle=50):
    data = bpy.data.lights.new(kind, kind)
    data.energy, data.color = power, colour
    if kind == "AREA":
        data.size = size
    elif kind == "SUN":
        data.angle = math.radians(size)
    else:
        data.shadow_soft_size = size
    if kind == "SPOT":
        data.spot_size, data.spot_blend = math.radians(angle), 0.6
    o = bpy.data.objects.new(kind, data)
    scene.collection.objects.link(o)
    o.location = at
    o.visible_glossy = o.visible_camera = False
    if to is not None:
        o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    return o


def nodes(material):
    material.use_nodes = True
    tree = material.node_tree
    return tree.nodes, tree.links


def sky(horizon, zenith, strength=1.0, clouds=0.0, cloud=(1, 1, 1), glow=None):
    """A graded sky with drifts of cloud and, with `glow` (direction, colour),
    a brighter side."""
    world = bpy.data.worlds.new("sky")
    scene.world = world
    n, l = nodes(world)
    out = n["Background"] if "Background" in n else n.new("ShaderNodeBackground")
    if "World Output" not in n:
        l.new(out.outputs[0], n.new("ShaderNodeOutputWorld").inputs[0])
    out.inputs[1].default_value = strength
    at = n.new("ShaderNodeTexCoord")
    split = n.new("ShaderNodeSeparateXYZ")
    l.new(at.outputs["Generated"], split.inputs[0])
    ramp = n.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*horizon, 1)
    ramp.color_ramp.elements[1].color = (*zenith, 1)
    ramp.color_ramp.elements[1].position = 0.55
    l.new(split.outputs[2], ramp.inputs[0])
    colour = ramp.outputs[0]

    def mix(fac, a, b):
        m = n.new("ShaderNodeMix")
        m.data_type = "RGBA"
        l.new(fac, m.inputs[0])
        l.new(a, m.inputs[6])
        m.inputs[7].default_value = (*b, 1)
        return m.outputs[2]

    if glow:
        dot = n.new("ShaderNodeVectorMath")
        dot.operation = "DOT_PRODUCT"
        l.new(at.outputs["Generated"], dot.inputs[0])
        dot.inputs[1].default_value = Vector(glow[0]).normalized()
        shape = n.new("ShaderNodeMapRange")
        shape.interpolation_type = "SMOOTHERSTEP"
        shape.inputs[1].default_value = 0.55
        l.new(dot.outputs["Value"], shape.inputs[0])
        colour = mix(shape.outputs[0], colour, glow[1])
    if clouds:
        stretch = n.new("ShaderNodeMapping")
        stretch.inputs["Scale"].default_value = (1.6, 1.6, 7)
        l.new(at.outputs["Generated"], stretch.inputs[0])
        tex = n.new("ShaderNodeTexNoise")
        tex.inputs["Scale"].default_value, tex.inputs["Detail"].default_value = 2.2, 8
        l.new(stretch.outputs[0], tex.inputs["Vector"])
        shape = n.new("ShaderNodeMapRange")
        shape.inputs[1].default_value, shape.inputs[2].default_value = 0.48, 0.72
        shape.inputs[4].default_value = clouds
        l.new(tex.outputs[0], shape.inputs[0])
        colour = mix(shape.outputs[0], colour, cloud)
    l.new(colour, out.inputs[0])


def ground(height, half=60, step=0.5, at=(0, 0), colours=((0.05, 0.07, 0.02), (0.12, 0.10, 0.05)), scale=0.3, rough=0.95, name="ground"):
    """A sheet of land whose height at x, y is `height(x, y)`."""
    n = int(half * 2 / step)
    points = []
    for j in range(n + 1):
        for i in range(n + 1):
            x, y = at[0] - half + i * step, at[1] - half + j * step
            points.append((x, y, height(x, y)))
    faces = [(j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i) for j in range(n) for i in range(n)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    mesh.shade_smooth()
    material = bpy.data.materials.new(name)
    k, l = nodes(material)
    shade = k["Principled BSDF"]
    shade.inputs["Roughness"].default_value = rough
    where = k.new("ShaderNodeTexCoord")
    big, fine = k.new("ShaderNodeTexNoise"), k.new("ShaderNodeTexNoise")
    for tex, size, detail in ((big, scale, 10), (fine, scale * 28, 12)):
        tex.inputs["Scale"].default_value, tex.inputs["Detail"].default_value = size, detail
        tex.inputs["Roughness"].default_value = 0.7
        l.new(where.outputs["Object"], tex.inputs["Vector"])
    ramp = k.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = 0.38, 0.62
    ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (*colours[0], 1), (*colours[1], 1)
    l.new(big.outputs[0], ramp.inputs[0])
    dark = k.new("ShaderNodeMix")
    dark.data_type, dark.blend_type = "RGBA", "MULTIPLY"
    dark.inputs[0].default_value = 0.85
    l.new(ramp.outputs[0], dark.inputs[6])
    l.new(fine.outputs[0], dark.inputs[7])
    gain = k.new("ShaderNodeBrightContrast")
    gain.inputs[1].default_value = 0.02
    l.new(dark.outputs[2], gain.inputs[0])
    l.new(gain.outputs[0], shade.inputs["Base Color"])
    bump = k.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.9, 0.08
    l.new(fine.outputs[0], bump.inputs["Height"])
    l.new(bump.outputs[0], shade.inputs["Normal"])
    mesh.materials.append(material)
    o = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(o)
    return o


def water(level, half, colour=(0.012, 0.016, 0.01), waves=0.02, scale=1.2, swell=0.0, at=(0, 0), step=1.0):
    def height(x, y):
        return level + swell * (noise.fractal((x * 0.09, y * 0.16, 3), 0.9, 2.1, 5))

    o = ground(height, half, step, at, name="water")
    material = bpy.data.materials.new("water")
    k, l = nodes(material)
    shade = k["Principled BSDF"]
    shade.inputs["Base Color"].default_value = (*colour, 1)
    shade.inputs["Roughness"].default_value = 0.06
    where, tex, bump = k.new("ShaderNodeTexCoord"), k.new("ShaderNodeTexNoise"), k.new("ShaderNodeBump")
    tex.inputs["Scale"].default_value, tex.inputs["Detail"].default_value = scale, 5
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.6, waves
    l.new(where.outputs["Object"], tex.inputs["Vector"])
    l.new(tex.outputs[0], bump.inputs["Height"])
    l.new(bump.outputs[0], shade.inputs["Normal"])
    o.data.materials[0] = material
    return o


def plain(name, colour, rough=0.6, metal=0.0, shine=0.0):
    material = bpy.data.materials.new(name)
    k, _ = nodes(material)
    shade = k["Principled BSDF"]
    shade.inputs["Base Color"].default_value = (*colour, 1)
    shade.inputs["Roughness"].default_value, shade.inputs["Metallic"].default_value = rough, metal
    if shine:
        shade.inputs["Emission Color"].default_value = (*colour, 1)
        shade.inputs["Emission Strength"].default_value = shine
    return material


def box(size, at, material):
    bpy.ops.mesh.primitive_cube_add(size=1, location=at)
    o = bpy.context.object
    o.scale = size
    o.data.materials.append(material)
    return o


def mist(size, at, density, colour=(0.8, 0.9, 0.85)):
    material = bpy.data.materials.new("mist")
    k, l = nodes(material)
    k.remove(k["Principled BSDF"])
    fog = k.new("ShaderNodeVolumeScatter")
    fog.inputs["Color"].default_value = (*colour, 1)
    fog.inputs["Density"].default_value = density
    fog.inputs["Anisotropy"].default_value = 0.35
    l.new(fog.outputs[0], next(x for x in k if x.type == "OUTPUT_MATERIAL").inputs["Volume"])
    return box(size, at, material)


def scatter(paths, count, area, height, seed=1, size=(0.7, 1.3), keep=lambda x, y: True, sink=0.03):
    rng = random.Random(seed)
    for _ in range(count):
        x, y = rng.uniform(area[0], area[1]), rng.uniform(area[2], area[3])
        if keep(x, y):
            place(rng.choice(paths), (x, y, height(x, y) - sink), rng.uniform(0, 360), rng.uniform(*size))


def render(name, width, height, samples, alpha=False, quality=82):
    path = OUT / f"{name}.webp"
    if path.exists():
        return
    r = scene.render
    scale = 0.3 if DRAFT else 1
    r.resolution_x, r.resolution_y = round(width * scale), round(height * scale)
    r.film_transparent = alpha
    scene.cycles.samples = 8 if DRAFT else samples
    r.image_settings.file_format = "WEBP"
    r.image_settings.color_mode = "RGBA" if alpha else "RGB"
    r.image_settings.quality = quality
    r.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    print("MADE", name, flush=True)


# Side views


def sprites():
    def studio():
        sky((0.75, 0.8, 0.85), (0.5, 0.62, 0.85), 0.7)
        light("SUN", (0, 0, 0), (0.55, 0.75, -0.9), 3.4, (1, 0.94, 0.84), 4)

    def shoot(name, wide, high, low, scale):
        width = min(1100, round(wide * scale))
        # Seen from the game's +X side turned so that forward points right.
        camera((0, -300, low + high / 2), (0, 0, low + high / 2), ortho=max(wide, high))
        render(f"side/{name}", width, round(width * high / wide), 40, alpha=True, quality=80)

    for name in CARS:
        if not (OUT / f"side/{name}.webp").exists():
            reset()
            studio()
            car(name, turn=-90, wheels=False)
            shoot(name, 5.6, 2.6, 0, 100)
        if not (OUT / f"side/{name}-wheel.webp").exists():
            reset()
            studio()
            wheel = next(o for o in load(f"vehicles/{name}") if "1-wheel" in o.name)
            wheel.hide_render = False
            wheel.matrix_world = Matrix.Rotation(-math.pi / 2, 4, "Z") @ wheel.matrix_world
            shoot(f"{name}-wheel", 2, 2, -1, 45)
    for name, (path, wide, high) in SPRITES.items():
        if (OUT / f"side/{name}.webp").exists():
            continue
        reset()
        studio()
        _, made = place(path, turn=-90 if path.startswith(("weapons", "props/train")) else 25 if path.startswith("props/barn") else 0)
        if name in PIVOTS:
            up, back, pitch = PIVOTS[name]
            for o in made:
                if not o.name.startswith("0"):
                    pose(o, Matrix.Translation(game(0, up, back)) @ Matrix.Rotation(math.radians(pitch), 4, "X") @ POSES[o])
        shoot(name, wide, high, -0.1, 210 if path.startswith("weapons") else 90 if wide < 3 else 45 if high < 15 else 24)


# The garage


def turntable():
    for name in ("hatchback", "rally", "truck", "buggy"):
        reset()
        sky((0.5, 0.5, 0.5), (0.9, 0.95, 1), 0.55)
        light("AREA", (-3, -5, 5), (0, 0, 0.5), 520, (1, 0.95, 0.88), 3)
        light("AREA", (5, 1, 3), (0, 0, 0.6), 260, (0.75, 0.88, 1), 2)
        light("AREA", (0, 6, 3.5), (0, 0, 0.8), 380, (1, 0.98, 0.95), 4)
        bpy.ops.mesh.primitive_plane_add(size=30)
        bpy.context.object.is_shadow_catcher = True
        root = car(name, steer=14)
        camera((0, -9.4, 2.5), (0, 0, 0.72), lens=62)
        for frame in range(0, 24, 6 if DRAFT else 1):
            root.rotation_euler = (0, 0, math.radians(45 + frame * 15))
            render(f"garage/{name}-{frame:02}", 880, 495, 20, alpha=True, quality=78)


# Scenes


def swamp(mode):
    """One view of the wreck under the fireflies, by day, at night, and with
    company. Also writes where the page's cables start."""
    reset()
    wreck = Vector((0.6, 0, 0.1))

    def height(x, y):
        bank = 0.42 * math.exp(-((x - 0.6) ** 2 / 26 + (y - 0.6) ** 2 / 20))
        lumps = 0.34 * noise.fractal((x * 0.16, y * 0.16, 7), 0.9, 2, 4)
        far = max(0, (math.hypot(x, y) - 22) * 0.035)
        return bank + lumps + far - 0.16

    ground(height, 60, 0.4, (0, 30), ((0.03, 0.032, 0.012), (0.075, 0.06, 0.035)), 0.4, 0.75)
    water(-0.06, 60, at=(0, 30), step=6)
    place("props/ghost-wreck", (wreck.x, wreck.y, height(*wreck.xy) + 0.02), 128)
    rng = random.Random(4)
    clear = lambda x, y: math.hypot(x - 0.6, y) > 3.4 and not (abs(x - 0.6 * y / 10) < 2.6 + y * 0.1 and y < 1)
    scatter(["props/reeds", "props/reeds-1", "props/reeds-2"], 300, (-17, 17, -5.5, 24), height, 2, (0.7, 1.15), lambda x, y: clear(x, y) and height(x, y) < 0.06, 0.05)
    scatter(["props/fern", "props/fern-1", "props/weeds", "props/weeds-2"], 190, (-14, 14, -5, 18), height, 5, (0.6, 1.2), lambda x, y: clear(x, y) and height(x, y) > 0.02)
    trees = [("dead_tree", -6.2, 5.5, 1.2), ("dead_tree-1", 7.2, 6.5, 1.25), ("dead_tree-2", -10.5, 13, 1.4), ("dead_tree-3", 11.5, 15, 1.4), ("dead_tree", 2.5, 19, 1.3), ("tree-10", -15, 21, 1.3), ("tree-11", 17, 24, 1.4), ("tree-10", 5, 31, 1.4), ("tree-11", -7, 34, 1.5), ("tree-10", 25, 36, 1.5), ("tree-11", -27, 33, 1.5)]
    for name, x, y, size in trees:
        place(f"props/{name}", (x, y, height(x, y) - 0.1), rng.uniform(0, 360), size)
    for name, x, y, size in (("glow-mushrooms", -2.9, -1.7, 0.9), ("glow-mushrooms-1", 3.9, -1.6, 0.9), ("glow-mushrooms-3", -4.6, 1.6, 1), ("glow-mushrooms-2", 4.6, 2.4, 1), ("glow-mushrooms-1", -1.6, 3.3, 1), ("glow-mushrooms-2", -6.6, 4.4, 1.2)):
        _, made = place(f"props/{name}", (x, y, height(x, y) - 0.02), rng.uniform(0, 360), size)
        if mode == "day":
            # By day the caps are pale flesh and do not shine.
            for o in made:
                if o.name.startswith("glow"):
                    o.data = o.data.copy()
                    o.data.materials.clear()
                    o.data.materials.append(plain("cap", (0.42, 0.55, 0.48), 0.5))
        else:
            light("POINT", (x, y, height(x, y) + 0.55), power=5, colour=(0.2, 1, 0.75), size=0.25)
    turrets = [(-4.3, -1.0), (5.3, -0.6), (-5.2, 5.2), (5.6, 5.6)]
    for x, y in turrets:
        aim = math.degrees(math.atan2(-(0 - x), -4 - y))
        place("weapons/hook-turret", (x, y, height(x, y)), aim, 1.15, skip=("glow",) if mode != "ghost" else ())
        cover = "hook-cover" if x < 0 else "hook-cover-1"
        place(f"props/{cover}", (x, y + 0.5, height(x, y) - 0.05), aim, 0.85)
    eye = camera((0, -9.6, 1.35), (0.15, 0, 1.55), lens=27)
    if mode == "day":
        sky((0.62, 0.68, 0.6), (0.36, 0.46, 0.52), 0.8, 0.7, (0.75, 0.78, 0.74))
        light("SUN", (0, 0, 0), (0.7, -0.5, -0.8), 2.2, (1, 0.93, 0.78), 8)
        mist((90, 80, 7), (0, 32, 3), 0.012)
    else:
        sky((0.028, 0.06, 0.066), (0.004, 0.009, 0.018), 0.8, 0.5, (0.02, 0.035, 0.04), ((-0.4, 1, 0.12), (0.06, 0.13, 0.12)))
        light("SUN", (0, 0, 0), (0.75, -0.75, -0.7), 0.33, (0.6, 0.82, 1), 3)
        light("POINT", (0.4, -0.6, 2.9), power=95, colour=(0.8, 0.95, 0.5), size=0.6)
        light("AREA", (-3.5, -4.5, 3.2), (0.6, 0, 0.5), 60, (0.55, 0.85, 1), 2)
        mist((90, 80, 7), (0, 32, 3), 0.022, (0.7, 0.95, 0.88))
        scene.view_settings.exposure = 1.0
    if mode == "ghost":
        x, y = -3.0, 7.2
        nose = Vector((0.5, -9.6, 0)) - Vector((x, y, 0))
        turn = math.degrees(math.atan2(-nose.x, nose.y))
        root = car("ghost", (x, y, height(x, y) + 0.5), turn, skip=("5-engine",))
        ahead = nose.normalized()
        side = Vector((-ahead.y, ahead.x, 0))
        for s in (-0.62, 0.62):
            lamp = Vector((x, y, height(x, y) + 1.4)) + ahead * 2.35 + side * s
            light("SPOT", lamp, lamp + ahead * 10 + Vector((0, 0, -0.6)), 900, (0.62, 0.9, 1), 0.08, 38)
        light("POINT", (x, y, 1.9), power=120, colour=(0.35, 0.85, 1), size=0.5)
        light("POINT", (x - 1, y - 3.4, 2.4), power=70, colour=(0.4, 0.85, 1), size=0.6)
        light("POINT", (x, y, 0.35), power=80, colour=(0.3, 0.85, 1), size=0.6)
    render(f"swamp-{mode}", 1600, 900, 44)
    bpy.context.view_layer.update()
    spots = [world_to_camera_view(scene, eye, Vector((x, y, height(x, y) + 0.82))) for x, y in turrets]
    print("SPOTS", json.dumps([[round(p.x, 4), round(1 - p.y, 4)] for p in spots]), flush=True)


def tank_at(at, turn, look):
    """The tank with its tracks laid round the wheels."""
    path = "hunters/tank"
    root, made = place(path, at, turn, skip=("link",))
    link = next(o for o in load(path) if o.name.split(".")[0] == "link")
    for o in made:
        if o.name.startswith("turret"):
            pose(o, POSES[o] @ Matrix.Rotation(math.radians(look), 4, "Z"))
        elif o.name.startswith("guns"):
            o.matrix_local = Matrix.Translation(game(0, 1.772, 0.186)) @ Matrix.Rotation(math.radians(look), 4, "Z") @ Matrix.Translation(game(0, 0.332, -1.338))
    circles = [(2.313, 0.848, 0.335), (-2.754, 0.665, 0.36)] + [(y, 0.47, 0.47) for y in (1.545, 0.391, -0.763, -1.917)]
    points = [(y + r * math.cos(a), z + r * math.sin(a)) for y, z, r in circles for a in (math.tau * i / 48 for i in range(48))]
    points = sorted(set(points))

    def half(row):
        hull = []
        for p in row:
            while len(hull) > 1 and (hull[-1][0] - hull[-2][0]) * (p[1] - hull[-2][1]) - (hull[-1][1] - hull[-2][1]) * (p[0] - hull[-2][0]) <= 0:
                hull.pop()
            hull.append(p)
        return hull[:-1]

    ring = half(points) + half(points[::-1])
    lengths = [math.dist(ring[i], ring[(i + 1) % len(ring)]) for i in range(len(ring))]
    pitch = sum(lengths) / 74
    travelled, k = 0.0, 0
    for i, length in enumerate(lengths):
        (y0, z0), (y1, z1) = ring[i], ring[(i + 1) % len(ring)]
        while k * pitch < travelled + length:
            t = (k * pitch - travelled) / length
            along = math.atan2(z1 - z0, y1 - y0)
            for x in (-1.07, 1.07):
                copy = bpy.data.objects.new("shoe", link.data)
                scene.collection.objects.link(copy)
                copy.parent = root
                copy.matrix_local = Matrix.Translation((x, y0 + (y1 - y0) * t, z0 + (z1 - z0) * t)) @ Matrix.Rotation(along, 4, "X") @ link.matrix_world.to_3x3().to_4x4()
            k += 1
        travelled += length
    return root


def tank():
    reset()

    def height(x, y):
        return 0.22 * noise.fractal((x * 0.12, y * 0.12, 2), 0.9, 2, 5) + max(0, y - 9) * 0.06

    ground(height, 45, 0.35, (0, 20), ((0.022, 0.028, 0.01), (0.075, 0.055, 0.03)), 0.35)
    tank_at((0.7, 2.6, 0.02), 150, 14)
    rng = random.Random(11)
    pines = ["props/tree-2", "props/tree-4", "props/tree-7"]
    for x, y in ((-7, 4), (8.4, 5), (-4.2, 9), (4.6, 10), (-10, 11), (12, 12), (0, 14), (-6.5, 16), (7, 17), (-14, 17), (15, 19), (2.5, 21), (-2.5, 24), (-10, 24), (10, 25), (-18, 25), (19, 27), (5, 29), (-6, 31), (13, 33), (-14, 33)):
        place(rng.choice(pines), (x, y, height(x, y) - 0.1), rng.uniform(0, 360), rng.uniform(0.95, 1.35))
    scatter(["props/fern", "props/fern-1", "props/fern-2", "props/branches", "props/weeds"], 260, (-13, 13, -5, 20), height, 3, (0.7, 1.3), lambda x, y: not (abs(x - 0.7) < 2.6 and -1.6 < y < 6.5))
    place("props/log", (-3.6, -0.6, height(-3.6, -0.6)), 65, 1.1)
    place("props/moss-rock-2", (3.8, -1.4, height(3.8, -1.4)), 20, 1.6)
    sky((0.3, 0.34, 0.36), (0.16, 0.22, 0.3), 0.55)
    light("SUN", (0, 0, 0), (0.75, 0.45, -0.6), 4.2, (1, 0.78, 0.54), 2)
    mist((80, 60, 16), (0, 26, 7), 0.02, (0.95, 0.92, 0.85))
    camera((-2.6, -7.2, 1.15), (0.55, 2.4, 1.55), lens=33, focus=8.6, stop=2)
    scene.view_settings.exposure = 0.95
    render("tank", 1440, 810, 44)


def heli():
    reset()

    def height(x, y):
        return 26 * noise.fractal((x * 0.008, y * 0.008, 5), 1, 2, 7) - 20 + max(0, y - 120) * 0.12

    ground(height, 330, 3.5, (0, 300), ((0.02, 0.03, 0.012), (0.09, 0.07, 0.04)), 0.03)
    pines = ["props/tree-2", "props/tree-7"]
    scatter(pines, 420, (-110, 110, 25, 190), height, 8, (0.9, 1.5))
    tilt = Matrix.Rotation(math.radians(152), 4, "Z") @ Matrix.Rotation(math.radians(-13), 4, "X") @ Matrix.Rotation(math.radians(-12), 4, "Y")
    place("hunters/heli", (1.5, 21, 5.2), tilt=tilt)
    nose = Matrix.Translation((1.5, 21, 5.2)) @ tilt
    lamp = nose @ Vector((0, 6.6, -0.6))
    light("SPOT", lamp, (-6, -4, -9), 26000, (1, 0.93, 0.78), 0.12, 21)
    sky((0.85, 0.36, 0.16), (0.09, 0.13, 0.26), 0.75, 0.75, (0.16, 0.13, 0.19), ((0.25, 1, 0.03), (1.5, 0.62, 0.22)))
    light("SUN", (0, 0, 0), (-0.35, -1, -0.16), 4, (1, 0.55, 0.28), 1.5)
    mist((320, 260, 70), (0, 118, -2), 0.0035, (1, 0.85, 0.75))
    camera((0, 0, 0.4), (0.6, 21, 4.7), lens=30)
    scene.view_settings.exposure = 0.4
    render("heli", 1440, 810, 44)


def train():
    reset()

    def height(x, y):
        # The line runs along Y at x = 0.
        off = max(0, abs(x) - 2.6)
        return -min(off * 0.55, 1.1) + 0.5 * noise.fractal((x * 0.06, y * 0.06, 4), 1, 2, 5) * min(1, off * 0.3) + (max(0, abs(x) - 14) * 0.12)

    ground(height, 90, 0.6, (0, 60), ((0.055, 0.06, 0.02), (0.13, 0.1, 0.05)), 0.14)
    steel, wood, stone = plain("rail", (0.3, 0.27, 0.25), 0.3, 0.9), plain("sleeper", (0.07, 0.05, 0.035), 0.9), None
    for x in (-0.75, 0.75):
        box((0.075, 180, 0.15), (x, 60, 0.19), steel)
    tie = box((2.5, 0.24, 0.16), (0, -12, 0.06), wood)
    for i in range(1, 150):
        copy = bpy.data.objects.new("tie", tie.data)
        scene.collection.objects.link(copy)
        copy.scale, copy.location = tie.scale, (0, -12 + i * 0.62, 0.06)
    # Front to back; a vehicle's length comes from its hull.
    y = 6.0
    for name in ("armoured-turret-car", "armoured-engine", "armoured-assault-car", "armoured-turret-car-kv"):
        hull = [o for o in load(f"trains/{name}") if o.type == "MESH"]
        ys = [(o.matrix_world @ Vector(c)).y for o in hull if "gun" not in o.name and "turret" not in o.name for c in o.bound_box]
        front, back = max(ys), min(ys)
        root, _ = place(f"trains/{name}", (0, y + front, 0.265), 180)
        y += front - back + 0.35
    scatter(["props/weeds", "props/weeds-1", "props/weeds-3", "props/fern-2"], 420, (-9, 11, -3, 50), height, 6, (0.6, 1.2), lambda x, y: abs(x) > 2.1)
    rng = random.Random(3)
    for i in range(34):
        side = -1 if i % 2 else 1
        x, yy = side * rng.uniform(13, 34), rng.uniform(14, 105)
        place(rng.choice(["props/tree-3", "props/tree-8", "props/tree", "props/tree-7"]), (x, yy, height(x, yy) - 0.1), rng.uniform(0, 360), rng.uniform(1, 1.6))
    lamp = Vector((0, 5.6, 2.2))
    light("SPOT", lamp, (-2.4, -8, 0.4), 2600, (1, 0.88, 0.66), 0.1, 44)
    sky((0.42, 0.5, 0.58), (0.13, 0.2, 0.33), 0.6, 0.8, (0.6, 0.55, 0.55), ((0.6, 1, 0.06), (1.0, 0.7, 0.5)))
    light("SUN", (0, 0, 0), (0.85, 0.5, -0.4), 4.2, (1, 0.72, 0.5), 2)
    mist((180, 150, 24), (0, 68, 9), 0.0045, (0.9, 0.92, 1))
    camera((-5.4, -2.6, 1.0), (0.9, 9, 2.7), lens=27)
    scene.view_settings.exposure = 0.45
    render("train", 1440, 810, 44)


def wreck():
    reset()
    water(0, 170, (0.008, 0.03, 0.034), 0.12, 0.9, 0.95, (0, 130), 0.9)
    tilt = Matrix.Rotation(math.radians(118), 4, "Z") @ Matrix.Rotation(math.radians(9), 4, "Y") @ Matrix.Rotation(math.radians(4), 4, "X")
    place("ships/river-monitor-wreck", (3, 46, 0.2), tilt=tilt)
    tilt = Matrix.Rotation(math.radians(60), 4, "Z") @ Matrix.Rotation(math.radians(-7), 4, "Y")
    place("ships/omd-wreck", (-34, 92, 0.1), tilt=tilt)

    def height(x, y):
        inland = (x - 26) * 0.9 + (y - 95) * 0.8
        cliff = 13 / (1 + math.exp(-inland * 0.42)) - 4
        return cliff + 2.4 * noise.fractal((x * 0.09, y * 0.09, 1), 0.8, 2.2, 7)

    ground(height, 95, 1.0, (75, 140), ((0.05, 0.05, 0.045), (0.11, 0.1, 0.085)), 0.2)
    base = height(52, 118)
    place("props/lighthouse", (52, 118, base), 200, 1.25)
    lamp = Vector((52, 118, base + 25))
    light("SPOT", lamp, lamp + Vector((-60, -42, -5)), 900000, (1, 0.9, 0.68), 0.6, 9)
    light("POINT", lamp, power=9000, colour=(1, 0.86, 0.6), size=0.9)
    rng = random.Random(9)
    for x, y, s in ((-7, 19, 1.5), (13, 24, 2.2), (17, 26, 1.7), (-19, 38, 3), (29, 66, 5), (22, 75, 4)):
        place(rng.choice(["props/rock", "props/rock-1", "props/rock-3"]), (x, y, -0.5 * s * 0.6), rng.uniform(0, 360), s)
    sky((0.2, 0.28, 0.33), (0.045, 0.07, 0.11), 0.75, 0.85, (0.09, 0.115, 0.14), ((-0.6, 1, 0.1), (0.55, 0.5, 0.4)))
    light("SUN", (0, 0, 0), (0.75, 0.6, -0.3), 4.5, (1, 0.74, 0.5), 2)
    mist((330, 250, 50), (0, 140, 20), 0.0032, (0.8, 0.92, 1))
    camera((-3, 6, 3.4), (6.5, 46, 5.6), lens=30)
    scene.view_settings.exposure = 0.75
    render("wreck", 1440, 810, 44)


def cover():
    """The buggy off the top of a hill, late in the day."""
    reset()

    def height(x, y):
        hill = -0.055 * max(0, x + 3) ** 1.35 - 0.02 * max(0, -x - 6) ** 1.3
        return hill + 0.3 * noise.fractal((x * 0.12, y * 0.12, 9), 1, 2, 5) + max(0, y - 34) * 0.11 + (9 * noise.fractal((x * 0.012, y * 0.012, 2), 1, 2, 4) + 3) * min(1, max(0, (y - 26) / 60))

    ground(height, 170, 1.0, (0, 150), ((0.05, 0.075, 0.015), (0.15, 0.13, 0.05)), 0.09)
    ground(lambda x, y: height(x, y) + 0.01, 14, 0.12, (0, 4), ((0.045, 0.065, 0.014), (0.13, 0.1, 0.045)), 0.5, name="near")
    tilt = Matrix.Rotation(math.radians(148), 4, "Z") @ Matrix.Rotation(math.radians(13), 4, "X") @ Matrix.Rotation(math.radians(-9), 4, "Y")
    car("buggy", (0.4, 4.6, 1.15), tilt=tilt, steer=-12, droop=0.1)
    grass = ["props/weeds", "props/weeds-1", "props/weeds-2", "props/flowers", "props/flowers-2", "props/fern-3"]
    scatter(grass, 520, (-12, 14, 0.5, 26), height, 6, (0.5, 1.05), lambda x, y: math.hypot(x, y - 4.6) > 1.6)
    place("props/barn", (-25, 62, height(-25, 62)), 30)
    place("props/tall-silo", (-14, 66, height(-14, 66)), 0)
    place("props/windmill", (17, 48, height(17, 48)), 160, 1.4)
    scatter(["props/tree", "props/tree-3", "props/tree-8", "props/tree-1", "props/tree-7"], 170, (-90, 95, 50, 190), height, 12, (1, 1.7))
    sky((0.95, 0.62, 0.36), (0.13, 0.27, 0.46), 0.8, 0.7, (1.0, 0.62, 0.42), ((-0.5, 1, 0.08), (1.6, 0.95, 0.45)))
    light("SUN", (0, 0, 0), (0.95, 0.22, -0.34), 5.5, (1, 0.7, 0.42), 1)
    light("AREA", (3, -5, 2), (0.4, 4.6, 1.5), 700, (0.75, 0.87, 1), 5)
    mist((260, 220, 40), (0, 125, 8), 0.003, (1, 0.9, 0.78))
    camera((-2.0, -4.6, 0.7), (1.5, 4.6, 2.2), lens=38, focus=9.3, stop=4)
    scene.view_settings.exposure = 0.35
    render("cover", 1600, 900, 44)


SCENES = {
    "swamp-night": lambda: swamp("night"),
    "swamp-ghost": lambda: swamp("ghost"),
    "swamp-day": lambda: swamp("day"),
    "cover": cover,
    "tank": tank,
    "heli": heli,
    "train": train,
    "wreck": wreck,
}

if __name__ == "__main__":
    (OUT / "side").mkdir(parents=True, exist_ok=True)
    (OUT / "garage").mkdir(parents=True, exist_ok=True)
    JOBS = {"sprites": sprites, "turntable": turntable, **SCENES}
    for job in ONLY or JOBS:
        if job in SCENES and (OUT / f"{job}.webp").exists() and "swamp" not in job:
            continue
        JOBS[job]()
