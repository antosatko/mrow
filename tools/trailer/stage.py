"""The stage of the trailer: land, sky, water, cars and cameras for EEVEE."""

import math
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"
CACHE = Path.home() / ".cache" / "mrow-trailer"
FPS = 30
WIDTH, HEIGHT = 1920, 804
MODELS = {}


def scene():
    return bpy.context.scene


def reset(samples=16, volume=False, trace=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MODELS.clear()
    s = scene()
    r, e = s.render, s.eevee
    r.engine = "BLENDER_EEVEE"
    r.resolution_x, r.resolution_y, r.fps = WIDTH, HEIGHT, FPS
    r.image_settings.file_format, r.image_settings.color_mode = "PNG", "RGB"
    r.image_settings.compression = 10
    r.dither_intensity = 1.0
    r.use_motion_blur, r.motion_blur_shutter = True, 0.5
    r.threads_mode, r.threads = "FIXED", 4
    r.use_persistent_data = True
    e.taa_render_samples = samples
    e.motion_blur_steps, e.motion_blur_max = 1, 48
    e.use_raytracing = trace
    if trace:
        e.ray_tracing_options.resolution_scale = "2"
    e.shadow_ray_count, e.shadow_step_count = 1, 4
    e.shadow_resolution_scale = 0.6
    e.volumetric_tile_size, e.volumetric_samples = "8", 48
    e.use_volumetric_shadows = volume
    s.view_settings.view_transform = "AgX"
    s.view_settings.look = "AgX - Medium High Contrast"
    return s


# Noise


def _hash(ix, iy, seed):
    n = (ix.astype(np.int64) * 374761393 + iy.astype(np.int64) * 668265263 + seed * 1442695041) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def value(x, y, seed=0):
    x, y = np.asarray(x, float), np.asarray(y, float)
    ix, iy = np.floor(x), np.floor(y)
    fx, fy = x - ix, y - iy
    ux, uy = fx**3 * (fx * (fx * 6 - 15) + 10), fy**3 * (fy * (fy * 6 - 15) + 10)
    a, b = _hash(ix, iy, seed), _hash(ix + 1, iy, seed)
    c, d = _hash(ix, iy + 1, seed), _hash(ix + 1, iy + 1, seed)
    return (a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy) * 2 - 1


def fbm(x, y, size, octaves=5, seed=0, gain=0.5):
    """Noise of -1 to 1 whose widest hills are `size` metres."""
    x, y = np.asarray(x, float) / size, np.asarray(y, float) / size
    total, high, norm = 0, 1.0, 0
    for i in range(octaves):
        total = total + high * value(x, y, seed + i)
        norm += high
        x, y = x * 1.6 + y * 1.2 + 17.3, y * 1.6 - x * 1.2 + 5.1
        high *= gain
    return total / norm


def smooth(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def wobble(t, seed, speed=1.0):
    """Smooth noise over time, -1 to 1."""
    return float(value(t * speed, seed * 7.7 + 0.5, 91) * 0.7 + value(t * speed * 2.3, seed * 3.1 + 0.5, 92) * 0.3)


# Materials


def nodes(material):
    material.use_nodes = True
    return material.node_tree.nodes, material.node_tree.links


class Graph:
    """Short hands for shader nodes."""

    def __init__(self, tree):
        self.n, self.l = tree.nodes, tree.links

    def node(self, kind, inputs=None, **settings):
        x = self.n.new("ShaderNode" + kind)
        for k, v in settings.items():
            setattr(x, k, v)
        for k, v in (inputs or {}).items():
            self.put(x.inputs[k], v)
        return x

    def put(self, socket, v):
        if isinstance(v, bpy.types.NodeSocket):
            self.l.new(v, socket)
        elif isinstance(v, bpy.types.Node):
            self.l.new(v.outputs[0], socket)
        else:
            socket.default_value = v

    def math(self, op, a, b=0.0, c=None, clamp=False):
        x = self.node("Math", {0: a, 1: b}, operation=op, use_clamp=clamp)
        if c is not None:
            self.put(x.inputs[2], c)
        return x.outputs[0]

    def vec(self, op, a, b=None, scale=None):
        x = self.node("VectorMath", {0: a}, operation=op)
        if b is not None:
            self.put(x.inputs[1], b)
        if scale is not None:
            self.put(x.inputs["Scale"], scale)
        return x.outputs["Value"] if op in ("DOT_PRODUCT", "LENGTH") else x.outputs[0]

    def mix(self, fac, a, b, mode="MIX"):
        x = self.node("Mix", data_type="RGBA", blend_type=mode)
        for i, v in ((0, fac), (6, a), (7, b)):
            if isinstance(v, tuple) and len(v) == 3:
                v = (*v, 1)
            self.put(x.inputs[i], v)
        return x.outputs[2]

    def step(self, x, a, b, lo=0.0, hi=1.0):
        return self.node("MapRange", {0: x, 1: a, 2: b, 3: lo, 4: hi}, interpolation_type="SMOOTHSTEP").outputs[0]

    def noise(self, at, scale, detail=4, rough=0.55):
        return self.node("TexNoise", {"Vector": at, "Scale": scale, "Detail": detail, "Roughness": rough}).outputs[0]

    def image(self, path, at, data=False, extension="REPEAT"):
        img = bpy.data.images.load(str(path), check_existing=True)
        if data:
            img.colorspace_settings.name = "Non-Color"
        x = self.node("TexImage", {"Vector": at}, extension=extension)
        x.image = img
        return x


def plain(name, colour, rough=0.6, metal=0.0, shine=0.0):
    material = bpy.data.materials.new(name)
    n, _ = nodes(material)
    p = n["Principled BSDF"]
    p.inputs["Base Color"].default_value = (*colour, 1)
    p.inputs["Roughness"].default_value, p.inputs["Metallic"].default_value = rough, metal
    if shine:
        p.inputs["Emission Color"].default_value = (*colour, 1)
        p.inputs["Emission Strength"].default_value = shine
    return material


def tex(name):
    return CACHE / "tex" / f"{name}.png"


def land_material(tint=(1, 1, 1), wet=0.0, top="grass", bare="dirt", snow=False, dry=0.4, rock_slope=(0.72, 0.86)):
    """Grass, bare earth and rock by slope and by the `path` attribute."""
    material = bpy.data.materials.new("land")
    n, _ = nodes(material)
    g = Graph(material.node_tree)
    at = g.node("TexCoord").outputs["Object"]
    away = g.node("CameraData").outputs["View Distance"]
    far = g.vec("SCALE", at, scale=0.045)
    near = g.vec("SCALE", at, scale=0.31)

    def layer(name, coord=near):
        a = g.image(tex(name), coord).outputs[0]
        b = g.image(tex(name), far).outputs[0]
        c = g.image(tex(name), g.vec("SCALE", at, scale=0.0071)).outputs[0]
        return g.mix(g.step(away, 60, 400), g.mix(0.42, a, b), c), g.mix(g.step(away, 50, 220), g.image(tex(name + "_n"), coord, True).outputs[0], (0.5, 0.5, 1.0))

    big = g.noise(g.vec("SCALE", at, scale=0.018), 1.0, 6)
    mid = g.noise(g.vec("SCALE", at, scale=0.35), 1.0, 5)
    grass, grass_n = layer(top)
    if top == "grass":
        grass = g.mix(g.step(big, 0.36, 0.64), g.mix(1.0, grass, (0.42, 0.52, 0.2), "MULTIPLY"), g.mix(1.0, grass, (0.75 + dry * 0.5, 0.68 + dry * 0.25, 0.3), "MULTIPLY"))
    dirt, dirt_n = layer(bare)
    rock, rock_n = layer("rock", g.vec("SCALE", at, scale=0.14))
    up = g.node("SeparateXYZ", {0: g.node("NewGeometry").outputs["Normal"]}).outputs[2]
    steep = g.math("SUBTRACT", 1.0, g.step(g.math("ADD", up, g.math("MULTIPLY", g.math("SUBTRACT", mid, 0.5), 0.12)), *rock_slope))
    path = g.node("Attribute", attribute_name="path").outputs["Fac"]
    worn = g.step(g.math("ADD", path, g.math("MULTIPLY", g.math("SUBTRACT", mid, 0.5), 0.9)), 0.35, 0.65)
    colour = g.mix(steep, g.mix(worn, grass, g.mix(1.0, dirt, (1.15, 1.0, 0.85), "MULTIPLY")), g.mix(1.0, rock, (1.5, 1.4, 1.25), "MULTIPLY"))
    colour = g.mix(1.0, colour, tint, "MULTIPLY")
    colour = g.mix(0.6, colour, g.node("ValToRGB", {0: mid}), "MULTIPLY")
    bumps = g.mix(steep, g.mix(worn, grass_n, dirt_n), rock_n)
    p = n["Principled BSDF"]
    g.put(p.inputs["Base Color"], colour)
    g.put(p.inputs["Normal"], g.node("NormalMap", {"Strength": 1.2, "Color": bumps}))
    if wet:
        g.put(p.inputs["Roughness"], g.step(mid, 0.45, 0.6, 0.95 - 0.8 * wet, 0.95 - 0.35 * wet))
    else:
        p.inputs["Roughness"].default_value = 0.93
    p.inputs["Specular IOR Level"].default_value = 0.5 if wet else 0.2
    return material


# Land


def mesh_object(name, verts, faces, material=None, shade=True):
    mesh = bpy.data.meshes.new(name)
    verts = np.asarray(verts, np.float32)
    faces = np.asarray(faces, np.int32)
    mesh.vertices.add(len(verts))
    mesh.vertices.foreach_set("co", verts.ravel())
    mesh.loops.add(faces.size)
    mesh.loops.foreach_set("vertex_index", faces.ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, faces.size, faces.shape[1], dtype=np.int32))
    mesh.update(calc_edges=True)
    if shade:
        mesh.shade_smooth()
    if material:
        mesh.materials.append(material)
    o = bpy.data.objects.new(name, mesh)
    scene().collection.objects.link(o)
    return o


def grid(nx, ny):
    i, j = np.meshgrid(np.arange(nx - 1), np.arange(ny - 1))
    a = (j * nx + i).ravel()
    return np.stack([a, a + 1, a + nx + 1, a + nx], 1)


def axis(centre, near, far, n, fine):
    """Coordinates that stand `fine` apart within `near` and then spread out to `far`."""
    core = np.arange(0, near + fine, fine)
    rest = max(n // 2 - len(core), 20)
    ratio = (far / near) ** (1 / rest)
    half = np.concatenate([core, near * ratio ** np.arange(1, rest + 1)])
    return centre + np.concatenate([-half[:0:-1], half])


def land(height, material, centre=(0, 0), near=(45, 45), far=1500, n=(420, 420), fine=0.35, path=None):
    xs, ys = axis(centre[0], near[0], far, n[0], fine), axis(centre[1], near[1], far, n[1], fine)
    x, y = np.meshgrid(xs, ys)
    z = height(x, y)
    o = mesh_object("land", np.stack([x, y, z], -1).reshape(-1, 3), grid(len(xs), len(ys)), material)
    worn = np.zeros(x.size, np.float32) if path is None else np.asarray(path(x, y), np.float32).ravel()
    o.data.attributes.new("path", "FLOAT", "POINT").data.foreach_set("value", worn)
    return o


def ribbon(line, half, material, lift=0.03, cross=6):
    """A road along `line` (n x 3 points) with its UV in metres."""
    line = np.asarray(line, float)
    along = np.gradient(line[:, :2], axis=0)
    along /= np.linalg.norm(along, axis=1, keepdims=True)
    side = np.stack([along[:, 1], -along[:, 0]], 1)
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line[:, :2], axis=0), axis=1))])
    w = np.linspace(-half, half, cross + 1)
    xy = line[:, None, :2] + side[:, None, :] * w[None, :, None]
    z = line[:, 2:3] + lift - 0.02 * (w[None] / half) ** 2
    v = np.concatenate([xy, z[..., None]], -1).reshape(-1, 3)
    faces = grid(cross + 1, len(line))
    o = mesh_object("road", v, faces, material)
    uv = np.stack([np.broadcast_to(w, z.shape), np.broadcast_to(s[:, None], z.shape)], -1).reshape(-1, 2)
    o.data.uv_layers.new(name="m").data.foreach_set("uv", uv[faces.ravel()].astype(np.float32).ravel())
    return o


def asphalt(half, wet=0.0, dashes=True):
    material = bpy.data.materials.new("asphalt")
    n, _ = nodes(material)
    g = Graph(material.node_tree)
    uv = g.node("UVMap", uv_map="m").outputs[0]
    x = g.node("SeparateXYZ", {0: uv})
    at = g.vec("SCALE", uv, scale=0.28)
    grime = g.noise(uv, 0.35, 8, 0.65)
    base = g.mix(1.0, g.image(tex("asphalt"), at).outputs[0], (0.62, 0.61, 0.6), "MULTIPLY")
    base = g.mix(0.75, base, g.node("ValToRGB", {0: g.step(grime, 0.2, 0.75)}), "MULTIPLY")
    away = g.math("ABSOLUTE", x.outputs[0])
    worn = g.step(g.noise(uv, 5.0, 4), 0.36, 0.5)
    mark = g.step(away, 0.08, 0.06)
    if dashes:
        mark = g.math("MULTIPLY", mark, g.math("LESS_THAN", g.math("MODULO", x.outputs[1], 9.0), 3.2))
    edge = g.step(g.math("ABSOLUTE", g.math("SUBTRACT", away, half - 0.35)), 0.07, 0.05)
    mark = g.math("MULTIPLY", g.math("MAXIMUM", mark, edge), worn)
    p = n["Principled BSDF"]
    g.put(p.inputs["Base Color"], g.mix(mark, base, (0.55, 0.53, 0.47)))
    g.put(p.inputs["Roughness"], g.step(grime, 0.42, 0.58, 0.85 - 0.8 * wet, 0.85 - 0.25 * wet))
    g.put(p.inputs["Normal"], g.node("NormalMap", {"Strength": 0.8 * (1 - 0.7 * wet), "Color": g.image(tex("asphalt_n"), at, True).outputs[0]}))
    # The edge crumbles away.
    gone = g.math("GREATER_THAN", g.math("ADD", away, g.math("MULTIPLY", g.noise(uv, 3.5, 5, 0.7), 0.3)), half + 0.1)
    out = next(q for q in n if q.type == "OUTPUT_MATERIAL")
    g.put(out.inputs[0], g.node("MixShader", {0: gone, 1: p, 2: g.node("BsdfTransparent")}))
    return material


# Models


def load(path):
    if path not in MODELS:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(ASSETS / f"{path}.glb"))
        MODELS[path] = [o for o in bpy.data.objects if o not in before]
        bpy.context.view_layer.update()
        for o in MODELS[path]:
            o.hide_render = o.hide_viewport = True
            for m in o.data.materials if o.type == "MESH" else ():
                if m:
                    m.surface_render_method = "DITHERED"
    return MODELS[path]


def empty(name="root", parent=None):
    o = bpy.data.objects.new(name, None)
    scene().collection.objects.link(o)
    o.rotation_mode = "QUATERNION"
    o.parent = parent
    return o


def put(o, m):
    """Sets a matrix, in the parent's frame."""
    o.rotation_mode = "QUATERNION"
    o.location, o.rotation_quaternion, o.scale = m.decompose()


def rot(axis_, degrees):
    return Matrix.Rotation(math.radians(degrees), 4, axis_)


def place(path, at=(0, 0, 0), turn=0.0, scale=1.0, tilt=None, skip=(), only=None):
    """A copy of a model: its root, and its nodes by name."""
    source = load(path)
    root = empty()
    put(root, Matrix.Translation(at) @ (tilt or rot("Z", turn)) @ Matrix.Scale(scale, 4))
    made = {}
    for o in source:
        name = o.name.split(".")[0]
        if o.type != "MESH" or name in skip or (only and name not in only):
            continue
        c = bpy.data.objects.new(name, o.data)
        scene().collection.objects.link(c)
        c.parent = root
        put(c, o.matrix_world)
        made[name] = c
    return root, made


def hang(child, parent):
    """Hangs a placed node on another placed node of the same model."""
    a = Matrix.LocRotScale(parent.location, parent.rotation_quaternion, parent.scale)
    b = Matrix.LocRotScale(child.location, child.rotation_quaternion, child.scale)
    child.parent = parent
    put(child, a.inverted() @ b)


def bake(o, mats, start=1):
    """Keys a matrix on every frame."""
    o.rotation_mode = "QUATERNION"
    parts = [m.decompose() for m in mats]
    q = [p[1] for p in parts]
    for i in range(1, len(q)):
        if q[i].dot(q[i - 1]) < 0:
            q[i] = -q[i]
    rows = {"location": np.array([p[0][:] for p in parts]), "rotation_quaternion": np.array([x[:] for x in q]), "scale": np.array([p[2][:] for p in parts])}
    for path, v in rows.items():
        if path == "scale" and np.ptp(v, 0).max() < 1e-5:
            o.scale = v[0]
            continue
        curve(o, path, v, start)


def curve(o, path, values, start=1):
    values = np.asarray(values, float)
    if values.ndim == 1:
        values = values[:, None]
        indexes = [None]
    else:
        indexes = range(values.shape[1])
    owner = o.animation_data or o.animation_data_create()
    if owner.action is None:
        owner.action = bpy.data.actions.new(o.name)
    frames = np.arange(start, start + len(values), dtype=float)
    for k, i in enumerate(indexes):
        f = owner.action.fcurve_ensure_for_datablock(o, path, index=i or 0)
        f.keyframe_points.clear()
        f.keyframe_points.add(len(values))
        f.keyframe_points.foreach_set("co", np.stack([frames, values[:, k]], 1).ravel())
        f.keyframe_points.foreach_set("interpolation", np.ones(len(values), np.int32))
        f.update()


def above(eye, height, gap=0.35):
    """Keeps a camera's path out of the ground."""
    eye = np.array(eye, float)
    eye[:, 2] = np.maximum(eye[:, 2], height(eye[:, 0], eye[:, 1]) + gap)
    return eye


def ease(a, b, n, power=1.0, soft=True):
    """`n` points from `a` to `b`."""
    t = np.linspace(0, 1, n)
    if soft:
        t = t * t * (3 - 2 * t) * power + t * (1 - power)
    a, b = np.asarray(a, float), np.asarray(b, float)
    return a + (b - a) * (t[:, None] if a.ndim else t)
