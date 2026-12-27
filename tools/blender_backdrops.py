"""Renders the pictures behind the menus (`assets/ui/backdrops/`) from the
game's own models: low sun, warm haze, and room for text where each screen
has it.

Usage (from the repository root, Blender 5.x; uses the graphics card if it can):
    blender -b --factory-startup -P tools/blender_backdrops.py -- [draft=FOLDER] [name ...]

Names are the keys of `SCENES`; without any, all are made. `draft` renders
small and rough into a folder of its own.

Every scene looks along +Y. The land is one fan of ground around the camera
that reaches the horizon, so it has no edges, and is flat under the road.

The mode cards fade out from the middle of their pictures down, so what they
show stands in the upper half, and near the middle, as tall cards crop the
sides.
"""

import math
import random
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_website as web  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
ARGS = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
DRAFT = next((a.split("=", 1)[1] for a in ARGS if a.startswith("draft=")), None)
OUT = Path(DRAFT) if DRAFT else ROOT / "assets" / "ui" / "backdrops"

# Layers of `ground_albedo.webp` and `ground_normal.webp`.
GRASS, DIRT, ASPHALT = 0, 1, 5
LAYER = 1024
# Half the width of the game's roads.
ROAD = 3.5

# Lenses as in `car/lights.rs`: head and tail lamps, x, y, z, width, height.
LAMPS = {
    "hatchback": ([(0.565, -0.09, -1.85, 0.22, 0.11)], [(0.64, -0.01, 1.882, 0.22, 0.085)]),
    "rally": ([(0.485, -0.12, -2.06, 0.12, 0.11), (0.65, -0.12, -2.06, 0.12, 0.11)], [(0.58, 0.02, 2.082, 0.2, 0.11)]),
    "truck": ([(0.545, 0.08, -2.412, 0.1, 0.1), (0.715, 0.08, -2.412, 0.1, 0.1)], [(0.835, 0.23, 2.49, 0.075, 0.11)]),
}


def start():
    """An empty scene on the graphics card, else on four threads."""
    web.reset()
    layers.clear()
    preferences = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "METAL", "ONEAPI"):
        try:
            preferences.compute_device_type = kind
        except TypeError:
            continue
        preferences.get_devices()
        if any(d.type == kind for d in preferences.devices):
            for d in preferences.devices:
                d.use = d.type == kind
            web.scene.cycles.device = "GPU"
            break
    web.scene.cycles.adaptive_threshold = 0.02
    web.scene.view_settings.exposure = -0.4
    web.scene.view_settings.look = "AgX - Medium High Contrast"


layers = {}


def layer(strip, index, data):
    """One layer of the game's ground textures as an image of its own."""
    key = (strip, index)
    if key not in layers:
        whole = layers.get(strip)
        if whole is None:
            image = bpy.data.images.load(str(ROOT / "assets/textures" / f"{strip}.webp"))
            image.alpha_mode = "CHANNEL_PACKED"
            whole = np.empty(len(image.pixels), np.float32)
            image.pixels.foreach_get(whole)
            whole = layers[strip] = whole.reshape(image.size[1], image.size[0], 4)
        # Rows run from the bottom.
        low = whole.shape[0] - (index + 1) * LAYER
        part = whole[low : low + LAYER].copy()
        part[..., 3] = 1
        image = bpy.data.images.new(f"{strip}-{index}", LAYER, LAYER, is_data=data)
        image.pixels.foreach_set(part.ravel())
        image.pack()
        layers[key] = image
    return layers[key]


def land_material(tint, soil):
    """Grass and bare earth in patches, and the road where `across` is less
    than its half width."""
    material = bpy.data.materials.new("land")
    n, l = web.nodes(material)
    shade = n["Principled BSDF"]
    where = n.new("ShaderNodeTexCoord").outputs["Object"]

    def math_node(kind, a, b):
        m = n.new("ShaderNodeMath")
        m.operation = kind
        for i, v in enumerate((a, b)):
            if isinstance(v, (int, float)):
                m.inputs[i].default_value = v
            else:
                l.new(v, m.inputs[i])
        return m.outputs[0]

    def cloud(scale, detail=6):
        t = n.new("ShaderNodeTexNoise")
        t.inputs["Scale"].default_value, t.inputs["Detail"].default_value = scale, detail
        l.new(where, t.inputs["Vector"])
        return t.outputs[0]

    def ramp(value, low, high, a=0.0, b=1.0):
        r = n.new("ShaderNodeMapRange")
        r.interpolation_type = "SMOOTHSTEP"
        for i, v in enumerate((low, high, a, b), 1):
            r.inputs[i].default_value = v
        l.new(value, r.inputs[0])
        return r.outputs[0]

    def picture(strip, index, size, data):
        m = n.new("ShaderNodeMapping")
        m.inputs["Scale"].default_value = (1 / size, 1 / size, 1)
        l.new(where, m.inputs[0])
        t = n.new("ShaderNodeTexImage")
        t.image = layer(strip, index, data)
        l.new(m.outputs[0], t.inputs[0])
        return t.outputs[0]

    def mix(fac, a, b, kind="MIX"):
        m = n.new("ShaderNodeMix")
        m.data_type, m.blend_type = "RGBA", kind
        for i, v in ((0, fac), (6, a), (7, b)):
            if isinstance(v, bpy.types.NodeSocket):
                l.new(v, m.inputs[i])
            else:
                m.inputs[i].default_value = v if i == 0 else (*v, 1)
        return m.outputs[2]

    across = n.new("ShaderNodeAttribute")
    across.attribute_name = "across"
    ragged = math_node("ADD", across.outputs["Fac"], math_node("MULTIPLY", math_node("SUBTRACT", cloud(1.7), 0.5), 0.5))
    road = ramp(ragged, ROAD - 0.06, ROAD + 0.06, 1, 0)
    verge = ramp(ragged, ROAD + 0.3, ROAD + 1.5, 1, 0)
    bare = math_node("MAXIMUM", verge, ramp(cloud(0.11), 0.56, 0.68, 0, 0.8))

    grass = mix(1.0, picture("ground_albedo", GRASS, 3.1, False), tint, "MULTIPLY")
    earth = mix(1.0, picture("ground_albedo", DIRT, 3.7, False), soil, "MULTIPLY")
    grass = mix(ramp(cloud(0.03), 0.35, 0.65, 0, 0.6), grass, mix(1.0, grass, (0.55, 0.5, 0.45), "MULTIPLY"))
    tar = mix(1.0, picture("ground_albedo", ASPHALT, 3.3, False), (0.62, 0.58, 0.55), "MULTIPLY")
    # The lanes where tyres run are smoother and darker.
    lane = math_node("ABSOLUTE", math_node("SUBTRACT", across.outputs["Fac"], 2.1), 0)
    worn = ramp(lane, 0.2, 1.3, 1, 0)
    tar = mix(math_node("MULTIPLY", worn, 0.35), tar, mix(1.0, tar, (0.6, 0.6, 0.6), "MULTIPLY"))
    l.new(mix(road, mix(bare, grass, earth), tar), shade.inputs["Base Color"])
    rough = n.new("ShaderNodeMapRange")
    rough.inputs[3].default_value, rough.inputs[4].default_value = 0.95, 0.5
    l.new(road, rough.inputs[0])
    l.new(rough.outputs[0], shade.inputs["Roughness"])

    # The strip keeps roughness in the blue channel, so blue is made up.
    split = n.new("ShaderNodeSeparateColor")
    join = n.new("ShaderNodeCombineColor")
    l.new(mix(road, picture("ground_normal", DIRT, 3.7, True), picture("ground_normal", ASPHALT, 3.3, True)), split.inputs[0])
    l.new(split.outputs[0], join.inputs[0])
    l.new(split.outputs[1], join.inputs[1])
    join.inputs[2].default_value = 0.95
    bump = n.new("ShaderNodeNormalMap")
    bump.inputs["Strength"].default_value = 0.8
    l.new(join.outputs[0], bump.inputs["Color"])
    l.new(bump.outputs[0], shade.inputs["Normal"])
    return material


class Land:
    """Ground of height `shape(x, y)` with a road along `course(y)`, which
    gives the road's x and, with `level(y)`, its height."""

    def __init__(self, shape, course=None, level=None, blend=14.0, end=400):
        self.shape, self.course, self.blend, self.end = shape, course, blend, end
        self.level = level or (lambda y: shape(course(y), y))

    def across(self, x, y):
        if not self.course or y > self.end:
            return 1000.0
        slope = (self.course(y + 0.5) - self.course(y - 0.5)) / 1.0
        return abs(x - self.course(y)) / math.sqrt(1 + slope * slope)

    def height(self, x, y):
        off = self.across(x, y) - ROAD - 0.6
        if off >= self.blend:
            return self.shape(x, y)
        level = self.level(y)
        if off <= 0:
            return level
        t = off / self.blend
        t = t * t * (3 - 2 * t)
        return level + (self.shape(x, y) - level) * t

    def heading(self, y):
        """Degrees a car turns to drive up the road (towards +Y)."""
        return -math.degrees(math.atan(self.course(y + 0.5) - self.course(y - 0.5)))

    def build(self, eye, material, spread=75, rows=520, columns=560, near=0.4, far=5200):
        points, across, faces = [], [], []
        for j in range(rows + 1):
            r = near * (far / near) ** (j / rows)
            for i in range(columns + 1):
                a = math.radians(-spread + 2 * spread * i / columns)
                x, y = eye[0] + r * math.sin(a), eye[1] + r * math.cos(a) - 0.5
                points.append((x, y, self.height(x, y)))
                across.append(self.across(x, y))
        for j in range(rows):
            for i in range(columns):
                a = j * (columns + 1) + i
                faces.append((a, a + 1, a + columns + 2, a + columns + 1))
        mesh = bpy.data.meshes.new("land")
        mesh.from_pydata(points, [], faces)
        mesh.shade_smooth()
        mesh.attributes.new("across", "FLOAT", "POINT").data.foreach_set("value", across)
        mesh.materials.append(material)
        o = bpy.data.objects.new("land", mesh)
        web.scene.collection.objects.link(o)
        return o


def tuft(seed, blades, reach, tall):
    """A clump of grass blades, about `tall` high."""
    rng = random.Random(seed)
    points, faces = [], []
    for _ in range(blades):
        a, r = rng.uniform(0, math.tau), reach * math.sqrt(rng.random())
        x, y = r * math.cos(a), r * math.sin(a)
        h = tall * rng.uniform(0.45, 1.0)
        lean = rng.uniform(0.1, 0.65) * h
        b = rng.uniform(0, math.tau)
        dx, dy = math.cos(b), math.sin(b)
        wide = rng.uniform(0.003, 0.006)
        k = len(points)
        for t in (0, 0.4, 0.75):
            w = wide * (1 - t * 0.55)
            cx, cy = x + dx * lean * t * t, y + dy * lean * t * t
            points += [(cx - dy * w, cy + dx * w, h * t - 0.02), (cx + dy * w, cy - dx * w, h * t - 0.02)]
        points.append((x + dx * lean, y + dy * lean, h * (1 - 0.2 * lean / h)))
        faces += [(k, k + 1, k + 3, k + 2), (k + 2, k + 3, k + 5, k + 4), (k + 4, k + 5, k + 6)]
    mesh = bpy.data.meshes.new("tuft")
    mesh.from_pydata(points, [], faces)
    return mesh


def blade_material(colours):
    material = bpy.data.materials.new("grass")
    n, l = web.nodes(material)
    n.remove(n["Principled BSDF"])
    ramp = n.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*colours[0], 1)
    ramp.color_ramp.elements[1].color = (*colours[1], 1)
    l.new(n.new("ShaderNodeObjectInfo").outputs["Random"], ramp.inputs[0])
    solid, through, both = n.new("ShaderNodeBsdfDiffuse"), n.new("ShaderNodeBsdfTranslucent"), n.new("ShaderNodeMixShader")
    both.inputs[0].default_value = 0.5
    for s in (solid, through):
        l.new(ramp.outputs[0], s.inputs[0])
    l.new(solid.outputs[0], both.inputs[1])
    l.new(through.outputs[0], both.inputs[2])
    l.new(both.outputs[0], next(x for x in n if x.type == "OUTPUT_MATERIAL").inputs["Surface"])
    return material


def strew(mesh, spots):
    """Copies of `mesh` at `spots` (place, turn, size) as one instancer."""
    points, faces = [], []
    for at, turn, size in spots:
        k = len(points)
        c, s = math.cos(turn) * size / 2, math.sin(turn) * size / 2
        points += [(at[0] + u * c - v * s, at[1] + u * s + v * c, at[2]) for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        faces.append((k, k + 1, k + 2, k + 3))
    carrier = bpy.data.meshes.new("spots")
    carrier.from_pydata(points, [], faces)
    parent = bpy.data.objects.new("spots", carrier)
    child = bpy.data.objects.new("strewn", mesh)
    for o in (parent, child):
        web.scene.collection.objects.link(o)
    child.parent = parent
    parent.instance_type = "FACES"
    parent.use_instance_faces_scale = True
    parent.show_instancer_for_render = False


def meadow(land, eye, colours, count=60000, reach=140, spread=38, seed=5, tall=0.42, keep=lambda x, y: True, near=1.2):
    """Grass that thins out with the distance, where there is no road."""
    if DRAFT:
        count //= 2
    rng = random.Random(seed)
    material = blade_material(colours)
    spots = [[], [], []]
    while count > 0:
        count -= 1
        r = near + (reach - near) * rng.random() ** 1.7
        a = math.radians(rng.uniform(-spread, spread))
        x, y = eye[0] + r * math.sin(a), eye[1] + r * math.cos(a)
        off = land.across(x, y) - ROAD
        patch = noise.noise((x * 0.13, y * 0.13, 3.0)) + 0.5 * noise.noise((x * 0.6, y * 0.6, 8.0))
        if off < 0.35 + rng.random() ** 2 * 1.4 or patch < -0.42 or not keep(x, y):
            continue
        size = (0.6 + 0.5 * rng.random() + 0.35 * patch) * (1 + r / reach * 0.9) * min(1, 0.45 + off * 0.22)
        spots[rng.randrange(3)].append(((x, y, land.height(x, y)), rng.uniform(0, math.tau), size))
    for i, group in enumerate(spots):
        mesh = tuft(i + 1, 46, 0.34, tall)
        mesh.materials.append(material)
        strew(mesh, group)


def grow(paths, land, spots, seed=2, size=(0.9, 1.35)):
    """Trees and the like at `spots`, x and y."""
    rng = random.Random(seed)
    for x, y in spots:
        web.place(rng.choice(paths), (x, y, land.height(x, y) - 0.15), rng.uniform(0, 360), rng.uniform(*size))


def spread_out(count, area, seed, keep=lambda x, y: True):
    rng = random.Random(seed)
    found = ((rng.uniform(*area[0]), rng.uniform(*area[1])) for _ in range(count))
    return [p for p in found if keep(*p)]


def drive(name, land, x, y, turn, head=0.0, tail=0.0, steer=0.0):
    """A car on the ground at x, y, tilted as the ground is, its lamps lit."""
    rx, rz, radius = web.CARS[name]
    face = Matrix.Rotation(math.radians(turn), 4, "Z")
    ahead, right = face @ Vector((0, 1, 0)), face @ Vector((1, 0, 0))
    under = lambda s, t: Vector((x, y, 0)) + right * s * rx + ahead * t * rz
    feet = {(s, t): (lambda p: Vector((p.x, p.y, land.height(p.x, p.y))))(under(s, t)) for s in (-1, 1) for t in (-1, 1)}
    middle = sum(feet.values(), Vector()) / 4
    long = (feet[-1, 1] + feet[1, 1] - feet[-1, -1] - feet[1, -1]).normalized()
    wide = (feet[1, 1] + feet[1, -1] - feet[-1, 1] - feet[-1, -1]).normalized()
    up = wide.cross(long).normalized()
    wide = long.cross(up)
    tilt = Matrix((wide, long, up)).transposed().to_4x4()
    root = web.car(name, middle, tilt=tilt, steer=steer)
    frame = Matrix.Translation(middle) @ tilt @ Matrix.Translation((0, 0, radius - web.WHEEL_Y))
    lamps = [(lens, head, (1, 0.86, 0.62), 1) for lens in LAMPS[name][0]] + [(lens, tail, (1, 0.09, 0.03), -1) for lens in LAMPS[name][1]]
    for (lx, ly, lz, w, h), power, colour, way in lamps:
        if not power:
            continue
        glass = web.plain("lens", colour, shine=power)
        for side in (-1, 1):
            at = web.game(side * lx, ly, lz) + Vector((0, 0.02 * way, 0))
            lens = web.box((1, 1, 1), (0, 0, 0), glass)
            lens.matrix_world = frame @ Matrix.Translation(at) @ Matrix.Diagonal((w * 0.8, 0.02, h * 0.8, 1))
            if way > 0:
                a = frame @ (at + Vector((0, 0.1, 0)))
                web.light("SPOT", a, frame @ (at + Vector((0, 12, -0.75))), power * 60, colour, 0.06, 42)
            else:
                web.light("POINT", frame @ (at - Vector((0, 0.25, 0))), power=power * 0.8, colour=colour, size=0.08)
    return root


def sunset(sun, low, high, glow, strength=1.0, disc=0.012, shine=14.0, beam=3.2, clouds=0.35, cloud=(0.25, 0.1, 0.06), top=0.42):
    """A sky from `low` at the horizon to `high`, with the sun's disc towards
    `sun` and a glow around it, and its light."""
    world = bpy.data.worlds.new("sunset")
    web.scene.world = world
    n, l = web.nodes(world)
    out = n.get("Background") or n.new("ShaderNodeBackground")
    if not any(x.type == "OUTPUT_WORLD" for x in n):
        l.new(out.outputs[0], n.new("ShaderNodeOutputWorld").inputs[0])
    out.inputs[1].default_value = strength
    ray = n.new("ShaderNodeTexCoord").outputs["Generated"]
    split = n.new("ShaderNodeSeparateXYZ")
    l.new(ray, split.inputs[0])
    ramp = n.new("ShaderNodeValToRGB")
    ramp.color_ramp.interpolation = "EASE"
    e = ramp.color_ramp.elements
    e[0].color, e[1].color, e[1].position = (*low, 1), (*high, 1), top
    l.new(split.outputs[2], ramp.inputs[0])
    colour = ramp.outputs[0]
    towards = Vector(sun).normalized()
    dot = n.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    l.new(ray, dot.inputs[0])
    dot.inputs[1].default_value = towards

    def halo(edge, core, tone, kind="ADD", fac=1.0):
        nonlocal colour
        r = n.new("ShaderNodeMapRange")
        r.interpolation_type = "SMOOTHERSTEP"
        r.inputs[1].default_value, r.inputs[2].default_value = edge, core
        r.inputs[4].default_value = fac
        l.new(dot.outputs["Value"], r.inputs[0])
        m = n.new("ShaderNodeMix")
        m.data_type, m.blend_type, m.clamp_factor = "RGBA", kind, False
        l.new(r.outputs[0], m.inputs[0])
        l.new(colour, m.inputs[6])
        m.inputs[7].default_value = (*tone, 1)
        colour = m.outputs[2]

    if clouds:
        stretch = n.new("ShaderNodeMapping")
        stretch.inputs["Scale"].default_value = (1.2, 1.2, 13)
        l.new(ray, stretch.inputs[0])
        t = n.new("ShaderNodeTexNoise")
        t.inputs["Scale"].default_value, t.inputs["Detail"].default_value = 1.9, 7
        l.new(stretch.outputs[0], t.inputs["Vector"])
        r = n.new("ShaderNodeMapRange")
        r.interpolation_type = "SMOOTHSTEP"
        r.inputs[1].default_value, r.inputs[2].default_value, r.inputs[4].default_value = 0.46, 0.75, clouds
        l.new(t.outputs[0], r.inputs[0])
        m = n.new("ShaderNodeMix")
        m.data_type = "RGBA"
        l.new(r.outputs[0], m.inputs[0])
        l.new(colour, m.inputs[6])
        m.inputs[7].default_value = (*cloud, 1)
        colour = m.outputs[2]
    halo(0.72, 1.0, tuple(v * 0.45 for v in glow))
    halo(0.965, 1.0, glow)
    if disc:
        halo(math.cos(disc * 1.12), math.cos(disc), tuple(v * shine for v in (1, 0.72, 0.4)))
    l.new(colour, out.inputs[0])
    lamp = web.light("SUN", (0, 0, 0), -towards, beam, (1, 0.5, 0.22), 1.2)
    # The sky must not light the haze as a second sun would.
    world.cycles.sampling_method = "AUTOMATIC"
    return lamp


def haze(density, tone=(1, 0.86, 0.74), top=90):
    """Haze over the whole land that scatters `tone` but dims every colour
    alike, so that the sun behind it does not turn blue. It reaches far past
    the land: the sun would light up its near side."""
    o = web.mist((60000, 60000, top + 60), (0, 0, top / 2 - 30), density, tone)
    n, l = web.nodes(o.active_material)
    take, both = n.new("ShaderNodeVolumeAbsorption"), n.new("ShaderNodeAddShader")
    take.inputs["Color"].default_value = (*tone, 1)
    take.inputs["Density"].default_value = density
    fog = next(x for x in n if x.type == "VOLUME_SCATTER")
    fog.inputs["Anisotropy"].default_value = 0.6
    l.new(fog.outputs[0], both.inputs[0])
    l.new(take.outputs[0], both.inputs[1])
    l.new(both.outputs[0], next(x for x in n if x.type == "OUTPUT_MATERIAL").inputs["Volume"])


def hills(x, y, height, scale, seed, start, over):
    """Ridges that rise from `start` metres away on, full height `over` on."""
    d = math.hypot(x, y)
    if d <= start:
        return 0.0
    t = min(1.0, (d - start) / over)
    t = t * t * (3 - 2 * t)
    v = noise.fractal((x / scale, y / scale, seed), 0.9, 2.1, 6)
    return t * height * (0.55 + v)


def shot(name, width, height, samples=220):
    r = web.scene.render
    scale = 0.45 if DRAFT else 1
    r.resolution_x, r.resolution_y = round(width * scale), round(height * scale)
    web.scene.cycles.samples = 48 if DRAFT else samples
    r.dither_intensity = 1.5
    r.image_settings.file_format = "PNG" if DRAFT else "WEBP"
    r.image_settings.color_mode = "RGB"
    if not DRAFT:
        r.image_settings.quality = 90
    OUT.mkdir(parents=True, exist_ok=True)
    r.filepath = str(OUT / f"{name}.{'png' if DRAFT else 'webp'}")
    bpy.ops.render.render(write_still=True)
    print("MADE", name, flush=True)


DRY = ((0.10, 0.075, 0.02), (0.26, 0.19, 0.07))
TINT, SOIL = (0.95, 0.78, 0.5), (0.8, 0.66, 0.52)
PINES = ["props/tree-2", "props/tree-4", "props/tree-7"]


def menu():
    """The hatchback on a road over open land, stopped before the sunset. It
    stands in the right 40 %, which is all the docked screens leave."""
    start()

    def shape(x, y):
        return 0.9 * noise.fractal((x * 0.03, y * 0.03, 4), 1, 2, 5) + hills(x, y, 62, 420, 3.0, 160, 1300)

    land = Land(shape, lambda y: 6.6 - 0.0075 * (y - 30) ** 2 * (1 if y < 30 else -0.5), lambda y: 0.35 + 0.0 * y)
    eye = (0, 0, 1.75)
    land.build(eye, land_material(TINT, SOIL))
    meadow(land, eye, DRY)
    y = 21
    drive("hatchback", land, land.course(y) + 1.9, y, land.heading(y), tail=9, head=20)
    sun = (0.33, 1, 0.1)
    sunset(sun, (0.62, 0.17, 0.05), (0.052, 0.034, 0.03), (0.75, 0.22, 0.05))
    haze(0.0009)
    web.camera(eye, (0, 30, 3.6), lens=32)
    shot("menu", 2560, 1440)


def loading():
    """A road that runs away through a valley, seen from a rise."""
    start()

    def course(y):
        return 15 * math.sin(y / 74 + 0.4) + 0.02 * y

    def shape(x, y):
        side = max(0, abs(x - course(y)) - 26)
        return -7 + min(34, side * 0.17) + 3.5 * noise.fractal((x * 0.012, y * 0.012, 9), 1, 2, 5) + hills(x, y, 90, 520, 8.0, 420, 1500)

    land = Land(shape, course, lambda y: -7 + 2.2 * math.sin(y / 60), 20)
    eye = (0, 0, 7.5)
    land.build(eye, land_material(TINT, SOIL))
    meadow(land, eye, DRY, reach=220, tall=0.5)
    grow(PINES, land, spread_out(900, ((-230, 230), (45, 520)), 4, lambda x, y: land.across(x, y) > 17 and noise.noise((x * 0.02, y * 0.02, 1)) > -0.05))
    for i in range(1, 12):
        y = 26 + i * 34
        x = course(y) - 8.5
        web.place("props/pole", (x, y, land.height(x, y) - 0.1), land.heading(y), 1.25)
    y = 92
    drive("hatchback", land, course(y) + 1.9, y, land.heading(y), tail=14, head=60)
    sunset((0.1, 1, 0.105), (0.62, 0.17, 0.05), (0.052, 0.034, 0.03), (0.75, 0.22, 0.05))
    haze(0.001)
    web.camera(eye, (0, 60, 5.2), lens=34)
    shot("loading", 2560, 1440)


def adventure():
    """The car runs from a helicopter that searches the road behind it."""
    start()

    def course(y):
        return 0.0045 * (y - 9) ** 2 + 0.4

    def shape(x, y):
        return 1.6 * noise.fractal((x * 0.025, y * 0.025, 6), 1, 2, 5) + hills(x, y, 55, 330, 5.0, 90, 900)

    land = Land(shape, course, lambda y: 0.3)
    eye = (-1.6, 0, 0.95)
    land.build(eye, land_material(TINT, SOIL))
    meadow(land, eye, DRY, reach=110, tall=0.4)
    grow(PINES, land, spread_out(420, ((-130, 150), (40, 260)), 7, lambda x, y: land.across(x, y) > 14))
    y = 13
    drive("hatchback", land, course(y) - 1.6, y, land.heading(y) + 180, head=16, steer=5)
    at = Vector((3.6, 42, 14.5))
    tilt = Matrix.Rotation(math.radians(168), 4, "Z") @ Matrix.Rotation(math.radians(-12), 4, "X") @ Matrix.Rotation(math.radians(-9), 4, "Y")
    web.place("hunters/heli", at, tilt=tilt)
    lamp = at + tilt @ Vector((0, 5.2, -1.9))
    web.light("SPOT", lamp, (course(27), 27, 0), 60000, (1, 0.86, 0.62), 0.15, 17)
    sunset((-0.3, 1, 0.12), (0.6, 0.165, 0.05), (0.052, 0.034, 0.03), (0.7, 0.2, 0.05))
    haze(0.0024, top=60)
    web.camera(eye, (0.6, 20, 1.45), lens=33)
    shot("adventure", 1200, 1200)


def racing():
    """Three cars come through a gate, their dust lit from behind."""
    start()

    def shape(x, y):
        return 1.1 * noise.fractal((x * 0.03, y * 0.03, 2), 1, 2, 5) + hills(x, y, 50, 330, 11.0, 120, 1000)

    land = Land(shape, lambda y: 0.0025 * (y - 14) ** 2, lambda y: 0.3)
    eye = (-3.4, 0, 1.15)
    land.build(eye, land_material(TINT, SOIL))
    meadow(land, eye, DRY, reach=110)
    grow(PINES, land, spread_out(200, ((-130, 150), (60, 260)), 3, lambda x, y: land.across(x, y) > 20))
    gate(land, 25, finish=True)
    for name, side, y, steer in (("rally", 0.9, 13, 4), ("hatchback", -2.6, 19.5, 0), ("truck", 2.2, 27, 0)):
        drive(name, land, land.course(y) + side, y, land.heading(y) + 180, head=14, steer=steer)
    sunset((0.09, 1, 0.115), (0.62, 0.17, 0.05), (0.052, 0.034, 0.03), (0.75, 0.22, 0.05))
    haze(0.002, top=60)
    web.camera(eye, (0.1, 20, 0.5), lens=35)
    shot("racing", 1200, 1200)


def gate(land, y, finish, reach=7.0):
    """A race gate over the road, put together as `raise_model` does."""
    x = land.course(y)
    frame = Matrix.Translation((x, y, land.level(y))) @ Matrix.Rotation(math.radians(land.heading(y)), 4, "Z")
    glow = web.plain("gate-light", (1, 0.42, 0.1), shine=1.6)

    def part(names, at, turn=0, wide=1.0):
        _, made = web.place("props/race-gate", only=names)
        for o in made:
            o.matrix_world = frame @ Matrix.Translation(at) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Diagonal((wide, 1, 1, 1)) @ web.POSES[o]
            if "light" in o.name:
                o.material_slots[0].link = "OBJECT"
                o.material_slots[0].material = glow

    for side, turn in ((-reach, 0), (reach, math.pi)):
        part(("0-post", "1-post-light"), (side, 0, 0), turn)
    count = round(reach * 2 / 2.7)
    long = reach * 2 / count
    for i in range(count):
        part(("2-span", "4-banner" if finish else "3-span-light"), (long * (i + 0.5) - reach, 0, 0), 0, long / 2.7)


def zen():
    """The car alone by a tree in open land."""
    start()

    def shape(x, y):
        rise = 3.2 * math.exp(-(((x - 5) / 26) ** 2 + ((y - 44) / 20) ** 2))
        return rise + 0.7 * noise.fractal((x * 0.03, y * 0.03, 12), 1, 2, 5) + hills(x, y, 52, 420, 2.0, 200, 1300)

    land = Land(shape)
    eye = (0, 0, 1.5)
    land.build(eye, land_material(TINT, SOIL))
    meadow(land, eye, DRY, count=90000)
    web.place("props/tree", (8.5, 43, land.height(8.5, 43) - 0.1), 40, 1.25)
    drive("hatchback", land, 1.5, 39, -62)
    sunset((-0.13, 1, 0.1), (0.62, 0.18, 0.055), (0.06, 0.038, 0.033), (0.7, 0.22, 0.055))
    haze(0.001)
    web.camera(eye, (2.6, 40, 2.4), lens=44)
    shot("zen", 1200, 1200)


SCENES = {"menu": menu, "loading": loading, "adventure": adventure, "racing": racing, "zen": zen}

if __name__ == "__main__":
    for job in [a for a in ARGS if "=" not in a] or SCENES:
        SCENES[job]()
