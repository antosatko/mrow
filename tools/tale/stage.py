"""The world of the fairytale trailer for Cycles: light, fog, rock, sea, the sea road and the hero."""

import math
from pathlib import Path

import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"
FPS = 24
DECK = 3.2  # The road above the sea.
HALF = 3.9  # Half the road's width.
# Towards the sun: ahead and to the left, low, so that edges catch it.
SUN = Vector((-0.42, 1.0, 0.235)).normalized()
RNG = np.random.default_rng(7)


# ---------------------------------------------------------------- noise

def _hash(i, j, k, seed):
    h = (i.astype(np.uint32) * np.uint32(1597334677)) ^ (j.astype(np.uint32) * np.uint32(3812015801)) ^ (k.astype(np.uint32) * np.uint32(2798796415)) ^ np.uint32(seed * 7919 + 13)
    h = (h ^ (h >> np.uint32(16))) * np.uint32(0x7FEB352D)
    h = (h ^ (h >> np.uint32(15))) * np.uint32(0x846CA68B)
    return (h ^ (h >> np.uint32(16))).astype(np.float64) / 4294967295.0


def noise(p, seed=0):
    """Smooth value noise from -1 to 1 at an (n, 3) array."""
    i = np.floor(p).astype(np.int64)
    f = p - i
    u = f * f * f * (f * (f * 6 - 15) + 10)
    out = 0
    for a in (0, 1):
        for b in (0, 1):
            for c in (0, 1):
                w = (u[:, 0] if a else 1 - u[:, 0]) * (u[:, 1] if b else 1 - u[:, 1]) * (u[:, 2] if c else 1 - u[:, 2])
                out = out + w * _hash(i[:, 0] + a, i[:, 1] + b, i[:, 2] + c, seed)
    return out * 2 - 1


def fbm(p, octaves=5, seed=0, gain=0.5, ridged=False):
    out, amp, total = 0, 1.0, 0
    for o in range(octaves):
        n = noise(p * 2.03**o + o * 17.3, seed + o)
        out = out + amp * ((1 - 2 * np.abs(n)) if ridged else n)
        total += amp
        amp *= gain
    return out / total


# ---------------------------------------------------------------- scene

def scene():
    return bpy.context.scene


def reset(width=1920, height=804, samples=96):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = scene()
    s.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    for device in prefs.devices:
        device.use = device.type == "OPTIX"
    c = s.cycles
    c.device, c.samples = "GPU", samples
    c.use_adaptive_sampling, c.adaptive_threshold = True, 0.02
    c.use_denoising, c.denoiser = True, "OPTIX"
    c.max_bounces, c.diffuse_bounces, c.glossy_bounces = 8, 3, 4
    c.transmission_bounces, c.transparent_max_bounces = 6, 24
    c.caustics_reflective = c.caustics_refractive = False
    c.sample_clamp_indirect, c.sample_clamp_direct = 6, 0
    s.render.resolution_x, s.render.resolution_y, s.render.fps = width, height, FPS
    s.render.use_persistent_data = True
    s.render.threads_mode, s.render.threads = "FIXED", 5
    s.render.use_motion_blur, s.render.motion_blur_shutter = True, 0.55
    s.view_settings.view_transform = "AgX"
    s.view_settings.look = "AgX - Punchy"
    s.view_settings.exposure = 1.25
    return s


def link(o):
    scene().collection.objects.link(o)
    return o


def mesh(name, verts, faces, material=None, smooth=True):
    m = bpy.data.meshes.new(name)
    verts, faces = np.asarray(verts, np.float32), np.asarray(faces, np.int32)
    k = faces.shape[1]
    m.vertices.add(len(verts))
    m.vertices.foreach_set("co", verts.ravel())
    m.loops.add(faces.size)
    m.loops.foreach_set("vertex_index", faces.ravel())
    m.polygons.add(len(faces))
    m.polygons.foreach_set("loop_start", np.arange(0, faces.size, k, dtype=np.int32))
    m.update(calc_edges=True)
    m.polygons.foreach_set("use_smooth", np.full(len(faces), smooth))
    if material:
        m.materials.append(material)
    return link(bpy.data.objects.new(name, m))


def grid_faces(rows, cols, wrap=False):
    i, j = np.meshgrid(np.arange(rows - 1), np.arange(cols if wrap else cols - 1), indexing="ij")
    a, b = i * cols + j, i * cols + (j + 1) % cols
    return np.stack([a, b, b + cols, a + cols], -1).reshape(-1, 4)


def load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(ASSETS / path))
    return [o for o in bpy.data.objects if o not in before]


# ---------------------------------------------------------------- shaders

class Nodes:
    """Builds node trees out of short calls."""

    def __init__(self, tree):
        self.t = tree

    def add(self, kind, inputs=None, **props):
        n = self.t.nodes.new(kind)
        for key, value in props.items():
            setattr(n, key, value)
        for key, value in (inputs or {}).items():
            self.set(n.inputs[key], value)
        return n

    def set(self, socket, value):
        if isinstance(value, bpy.types.NodeSocket):
            self.t.links.new(value, socket)
        elif isinstance(value, bpy.types.Node):
            self.t.links.new(value.outputs[0], socket)
        else:
            socket.default_value = value

    def math(self, op, a, b=0.0, c=0.0, clamp=False):
        n = self.t.nodes.new("ShaderNodeMath")
        n.operation, n.use_clamp = op, clamp
        for socket, value in zip(n.inputs, (a, b, c)):
            self.set(socket, value)
        return n.outputs[0]

    def vec(self, op, a, b=(0, 0, 0), out=0):
        n = self.t.nodes.new("ShaderNodeVectorMath")
        n.operation = op
        self.set(n.inputs[0], a)
        self.set(n.inputs[1], b)
        return n.outputs[out]

    def ramp(self, x, lo, hi):
        """0 at `lo` to 1 at `hi`, smoothly."""
        n = self.add("ShaderNodeMapRange", {0: x, 1: lo, 2: hi}, interpolation_type="SMOOTHSTEP")
        return n.outputs[0]

    def mix(self, f, a, b):
        n = self.add("ShaderNodeMix", data_type="RGBA")
        self.set(n.inputs[0], f)
        self.set(n.inputs[6], a)
        self.set(n.inputs[7], b)
        return n.outputs[2]

    def noise(self, at, scale, detail=5.0, rough=0.55, warp=0.0):
        return self.add("ShaderNodeTexNoise", {"Vector": at, "Scale": scale, "Detail": detail, "Roughness": rough, "Distortion": warp}).outputs[0]


def rgba(r, g, b):
    return (r, g, b, 1.0)


FOG = {"density": 0.0030, "height": 20.0, "gold": rgba(1.0, 0.56, 0.24), "cool": rgba(0.17, 0.27, 0.40), "bright": 1.25}


def fog_colour(n, direction):
    """The light the air sends back from that way: gold towards the sun."""
    to_sun = n.math("MAXIMUM", n.vec("DOT_PRODUCT", direction, tuple(SUN), out=1), 0.0)
    wide = n.math("MULTIPLY", n.math("POWER", to_sun, 3.0), 0.62)
    near = n.math("MULTIPLY", n.math("POWER", to_sun, 40.0), 0.9)
    colour = n.mix(n.math("MINIMUM", n.math("ADD", wide, near), 1.0), FOG["cool"], FOG["gold"])
    power = n.math("ADD", 0.34, n.math("MULTIPLY", n.math("ADD", wide, n.math("MULTIPLY", near, 1.3)), FOG["bright"]))
    return colour, power


def fog_group():
    """How thick the air is along the ray that found this point, and its
    colour. Works for reflections too, as it goes by the ray, not the camera."""
    if "Fog" in bpy.data.node_groups:
        return bpy.data.node_groups["Fog"]
    g = bpy.data.node_groups.new("Fog", "ShaderNodeTree")
    g.interface.new_socket("Shader", in_out="INPUT", socket_type="NodeSocketShader")
    g.interface.new_socket("Shader", in_out="OUTPUT", socket_type="NodeSocketShader")
    n = Nodes(g)
    inside, out = n.add("NodeGroupInput"), n.add("NodeGroupOutput")
    geometry, path = n.add("ShaderNodeNewGeometry"), n.add("ShaderNodeLightPath")
    length = path.outputs["Ray Length"]
    back = geometry.outputs["Incoming"]
    z1 = n.add("ShaderNodeSeparateXYZ", {0: geometry.outputs["Position"]}).outputs[2]
    rise = n.math("MULTIPLY", n.add("ShaderNodeSeparateXYZ", {0: back}).outputs[2], length)
    z0 = n.math("ADD", z1, rise)
    q = n.math("DIVIDE", n.math("MULTIPLY", rise, -1.0), FOG["height"])
    q = n.math("ADD", q, 1e-3)
    share = n.math("DIVIDE", n.math("SUBTRACT", 1.0, n.math("EXPONENT", n.math("MULTIPLY", q, -1.0))), q)
    base = n.math("EXPONENT", n.math("DIVIDE", n.math("MULTIPLY", n.math("MAXIMUM", z0, 0.0), -1.0), FOG["height"]))
    # Banks of it: thicker here, thinner there.
    bank = n.noise(n.vec("MULTIPLY", geometry.outputs["Position"], (0.010, 0.010, 0.035)), 1.0, 3.0)
    bank = n.math("ADD", 0.45, n.math("MULTIPLY", bank, 1.1))
    tau = n.math("MULTIPLY", n.math("MULTIPLY", n.math("MULTIPLY", length, FOG["density"]), n.math("MULTIPLY", share, base)), bank)
    amount = n.math("SUBTRACT", 1.0, n.math("EXPONENT", n.math("MULTIPLY", tau, -1.0)), clamp=True)
    colour, power = fog_colour(n, n.vec("MULTIPLY", back, (-1, -1, -1)))
    glow = n.add("ShaderNodeEmission", {0: colour, 1: power})
    mixed = n.add("ShaderNodeMixShader", {0: amount})
    n.set(mixed.inputs[1], inside.outputs[0])
    n.set(mixed.inputs[2], glow.outputs[0])
    n.set(out.inputs[0], mixed.outputs[0])
    return g


def in_fog(material):
    """Puts the air before a finished material."""
    t = material.node_tree
    out = next(x for x in t.nodes if x.type == "OUTPUT_MATERIAL")
    source = out.inputs["Surface"].links[0].from_socket
    group = t.nodes.new("ShaderNodeGroup")
    group.node_tree = fog_group()
    t.links.new(source, group.inputs[0])
    t.links.new(group.outputs[0], out.inputs["Surface"])
    bsdf = next((x for x in t.nodes if x.type == "BSDF_PRINCIPLED"), None)
    if bsdf and bsdf.inputs["Alpha"].links:
        alpha = bsdf.inputs["Alpha"].links[0]
        cut = alpha.from_socket
        t.links.remove(alpha)
        bsdf.inputs["Alpha"].default_value = 1.0
        n = Nodes(t)
        holes = n.add("ShaderNodeMixShader", {0: cut})
        n.set(holes.inputs[1], n.add("ShaderNodeBsdfTransparent").outputs[0])
        n.set(holes.inputs[2], group.outputs[0])
        n.set(out.inputs["Surface"], holes.outputs[0])
    material.cycles.emission_sampling = "NONE"
    return material


def material(name, build, fog=True):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.node_tree.nodes.clear()
    n = Nodes(m.node_tree)
    out = n.add("ShaderNodeOutputMaterial")
    n.set(out.inputs["Surface"], build(n))
    return in_fog(m) if fog else m


def sky():
    """Low sun, torn clouds lit from below, a dark sky behind."""
    w = bpy.data.worlds.new("sky")
    scene().world = w
    w.use_nodes = True
    w.node_tree.nodes.clear()
    n = Nodes(w.node_tree)
    way = n.add("ShaderNodeTexCoord").outputs["Generated"]
    z = n.math("MAXIMUM", n.add("ShaderNodeSeparateXYZ", {0: way}).outputs[2], 0.0)
    to_sun = n.math("MAXIMUM", n.vec("DOT_PRODUCT", way, tuple(SUN), out=1), 0.0)
    ahead = n.ramp(n.vec("DOT_PRODUCT", way, tuple(SUN), out=1), -0.5, 0.95)
    low = n.mix(ahead, rgba(0.17, 0.23, 0.33), rgba(1.0, 0.50, 0.20))
    high = n.mix(ahead, rgba(0.06, 0.10, 0.18), rgba(0.12, 0.26, 0.48))
    air = n.mix(n.ramp(z, 0.0, 0.42), low, high)
    # Clouds on a flat layer, seen in perspective.
    flat = n.add("ShaderNodeCombineXYZ")
    xyz = n.add("ShaderNodeSeparateXYZ", {0: way})
    depth = n.math("ADD", z, 0.10)
    n.set(flat.inputs[0], n.math("DIVIDE", xyz.outputs[0], depth))
    n.set(flat.inputs[1], n.math("DIVIDE", xyz.outputs[1], depth))
    body = n.noise(flat.outputs[0], 0.75, 9.0, 0.60, 0.5)
    cover = n.math("SUBTRACT", 0.56, n.math("MULTIPLY", n.math("SUBTRACT", 1.0, ahead), 0.12))
    thick = n.ramp(n.math("SUBTRACT", body, cover), -0.06, 0.16)
    rim = n.math("MULTIPLY", thick, n.math("SUBTRACT", 1.0, thick))
    lit = n.mix(n.math("POWER", to_sun, 2.0), rgba(0.09, 0.11, 0.16), rgba(1.15, 0.42, 0.20))
    dark = n.mix(n.math("POWER", to_sun, 2.0), rgba(0.030, 0.038, 0.058), rgba(0.26, 0.13, 0.13))
    cloud = n.mix(n.math("MULTIPLY", rim, 3.6, clamp=True), dark, lit)
    seen = n.mix(n.math("MULTIPLY", thick, n.ramp(z, 0.0, 0.10)), air, cloud)
    halo = n.math("ADD", n.math("MULTIPLY", n.math("POWER", to_sun, 24.0), 1.1), n.math("MULTIPLY", n.math("POWER", to_sun, 900.0), 9.0))
    glow = n.add("ShaderNodeMix", {0: 1.0, 6: seen, 7: n.mix(halo, rgba(0, 0, 0), rgba(1.0, 0.62, 0.30))}, data_type="RGBA", blend_type="ADD", clamp_factor=False)
    glow_mix = [x for x in w.node_tree.nodes if x.type == "MIX" and x.blend_type == "MIX"][-1]
    glow_mix.clamp_factor = False
    # The fog lies over the horizon.
    colour, power = fog_colour(n, way)
    fog = n.math("EXPONENT", n.math("MULTIPLY", z, -11.0))
    sky_light = n.add("ShaderNodeBackground", {0: glow.outputs[2], 1: 1.0})
    fog_light = n.add("ShaderNodeBackground", {0: colour, 1: power})
    mixed = n.add("ShaderNodeMixShader", {0: n.math("MULTIPLY", fog, 0.93)})
    n.set(mixed.inputs[1], sky_light.outputs[0])
    n.set(mixed.inputs[2], fog_light.outputs[0])
    n.set(n.add("ShaderNodeOutputWorld").inputs[0], mixed.outputs[0])
    data = bpy.data.lights.new("sun", "SUN")
    data.energy, data.color, data.angle = 7.5, (1.0, 0.60, 0.32), math.radians(1.2)
    o = link(bpy.data.objects.new("sun", data))
    o.rotation_euler = SUN.to_track_quat("Z", "Y").to_euler()


# ---------------------------------------------------------------- the road

def _course():
    s = np.arange(-160, 760, 1.0)
    turn = lambda a, b, by: by * (lambda k: k * k * (3 - 2 * k))(np.clip((s - a) / (b - a), 0, 1))
    heading = turn(150, 300, 0.42) - turn(330, 480, 0.75)  # To the left is positive.
    x, y = np.cumsum(-np.sin(heading)), np.cumsum(np.cos(heading))
    zero = np.searchsorted(s, 0)
    return s, x - x[zero], y - y[zero], heading


COURSE = _course()


def road(s, side=0.0):
    """A point of the road `s` metres on and `side` to the right, with its heading."""
    at, x, y, heading = COURSE
    h = np.interp(s, at, heading)
    return np.interp(s, at, x) + np.cos(h) * side, np.interp(s, at, y) + np.sin(h) * side, h


def stone(n, at, scale=1.0, dark=1.0):
    big = n.noise(at, 0.5 * scale, 6.0, 0.6)
    fine = n.noise(at, 9.0 * scale, 8.0, 0.65)
    colour = n.mix(n.ramp(big, 0.35, 0.68), rgba(0.085 * dark, 0.080 * dark, 0.078 * dark), rgba(0.23 * dark, 0.205 * dark, 0.18 * dark))
    return n.mix(n.ramp(fine, 0.42, 0.70), colour, rgba(0.055 * dark, 0.052 * dark, 0.055 * dark)), fine


def sea_road():
    """Wet setts between low walls, on a bank of boulders, with lanterns."""
    s = np.arange(-155, 750, 0.5)
    across = np.array([-5.6, -4.75, -4.72, -HALF, *np.linspace(-HALF + 0.05, HALF - 0.05, 25), HALF, 4.72, 4.75, 5.6])
    drop = np.array([-5.4, -0.25, 0.02, 0.02, *(0.05 * (1 - (np.linspace(-1, 1, 25)) ** 2)), 0.02, 0.02, -0.25, -5.4])
    S, A = np.meshgrid(s, across, indexing="ij")
    x, y, _ = road(S.ravel(), A.ravel())
    z = DECK + np.tile(drop, len(s))
    uneven = noise(np.c_[x * 0.35, y * 0.35, 0 * x], 3) * 0.018
    v = np.c_[x, y, z + uneven]

    def setts(n):
        at = n.add("ShaderNodeAttribute", attribute_name="along").outputs["Vector"]
        shape = n.vec("MULTIPLY", at, (5.2, 6.6, 1.0))
        edge = n.add("ShaderNodeTexVoronoi", {"Vector": shape, "Scale": 1.0, "Randomness": 0.42}, feature="DISTANCE_TO_EDGE").outputs[0]
        cell = n.add("ShaderNodeTexVoronoi", {"Vector": shape, "Scale": 1.0, "Randomness": 0.42}).outputs["Color"]
        top = n.ramp(edge, 0.02, 0.16)
        each = n.add("ShaderNodeSeparateColor", {0: cell}).outputs[0]
        grain = n.noise(at, 26.0, 6.0)
        colour = n.mix(each, rgba(0.050, 0.052, 0.058), rgba(0.135, 0.125, 0.118))
        colour = n.mix(top, rgba(0.012, 0.012, 0.013), colour)
        pool = n.ramp(n.noise(at, 0.22, 4.0, 0.6), 0.50, 0.60)
        rough = n.math("ADD", n.math("MULTIPLY", n.math("SUBTRACT", 1.0, pool), n.math("ADD", 0.14, n.math("MULTIPLY", grain, 0.26))), 0.035)
        height = n.math("ADD", n.math("MULTIPLY", top, 1.0), n.math("MULTIPLY", grain, 0.22))
        height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, n.math("MULTIPLY", pool, 0.88)))
        bump = n.add("ShaderNodeBump", {"Height": height, "Strength": 0.75, "Distance": 0.03})
        return n.add("ShaderNodeBsdfPrincipled", {"Base Color": colour, "Roughness": rough, "Normal": bump, "Specular IOR Level": 0.6}).outputs[0]

    deck = mesh("road", v, grid_faces(len(s), len(across)), material("setts", setts))
    along = deck.data.attributes.new("along", "FLOAT_VECTOR", "POINT")
    along.data.foreach_set("vector", np.c_[A.ravel(), S.ravel(), 0 * z].astype(np.float32).ravel())

    # The walls: every stone its own block.
    blocks_v, blocks_f, count = [], [], 0
    corner = np.array([[a, b, c] for c in (-1, 1) for b in (-1, 1) for a in (-1, 1)], float) * 0.5
    sides = np.array([[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]])
    for side in (-1, 1):
        for course, (height, size) in enumerate(((0.17, 0.36), (0.50, 0.32), (0.74, 0.16))):
            at = -150 + course * 0.4
            while at < 640:
                long = RNG.uniform(0.62, 1.15) if course < 2 else RNG.uniform(1.0, 1.5)
                broken = noise(np.array([[at * 0.045, side * 9.0, 2.0]]), 5)[0] > (0.60 if course == 0 else 0.40 if course == 1 else 0.28)
                if not broken:
                    x, y, h = road(at + long / 2, side * (HALF + 0.42))
                    turn = np.array([[math.cos(h), -math.sin(h), 0], [math.sin(h), math.cos(h), 0], [0, 0, 1]])
                    wide = 0.50 + 0.10 * (course == 2)
                    c = corner * (wide, long - 0.035, size - 0.02) + RNG.normal(0, 0.014, (8, 3))
                    tilt = np.array(Euler(RNG.normal(0, 0.018, 3)).to_matrix())
                    blocks_v.append(c @ tilt.T @ turn.T + (x, y, DECK + height))
                    blocks_f.append(sides + count)
                    count += 8
                at += long

    def walling(n):
        geometry = n.add("ShaderNodeNewGeometry")
        at = geometry.outputs["Position"]
        colour, fine = stone(n, at, 1.6, 1.25)
        colour = n.mix(n.math("MULTIPLY", geometry.outputs["Random Per Island"], 0.55), colour, rgba(0.05, 0.05, 0.055))
        up = n.add("ShaderNodeSeparateXYZ", {0: geometry.outputs["Normal"]}).outputs[2]
        moss = n.math("MULTIPLY", n.ramp(up, 0.3, 0.9), n.ramp(n.noise(at, 1.3, 6.0), 0.46, 0.60))
        colour = n.mix(moss, colour, rgba(0.055, 0.085, 0.022))
        bump = n.add("ShaderNodeBump", {"Height": fine, "Strength": 0.7, "Distance": 0.03})
        return n.add("ShaderNodeBsdfPrincipled", {"Base Color": colour, "Roughness": 0.42, "Normal": bump}).outputs[0]

    walls = mesh("walls", np.concatenate(blocks_v), np.concatenate(blocks_f), material("walling", walling), smooth=False)
    bevel = walls.modifiers.new("bevel", "BEVEL")
    bevel.width, bevel.segments = 0.03, 2

    # Boulders where the bank meets the sea.
    rocks = [boulder(f"boulder-{i}", i) for i in range(5)]
    for i in range(900):
        s_at, side = RNG.uniform(-150, 560), RNG.choice((-1, 1))
        out = RNG.uniform(5.0, 8.4)
        x, y, _ = road(s_at, side * out)
        o = link(bpy.data.objects.new("rock", rocks[i % 5].data))
        size = RNG.uniform(0.5, 1.5)
        o.location = (x, y, 2.5 - (out - 5.0) * 1.15 + RNG.uniform(-0.3, 0.2))
        o.scale = (size, size * RNG.uniform(0.7, 1.2), size * 0.8)
        o.rotation_euler = RNG.uniform(0, 6.28, 3)
    for r in rocks:
        r.hide_render = True


def rock_material(name="cliff", wet=9.0):
    def build(n):
        geometry = n.add("ShaderNodeNewGeometry")
        at = geometry.outputs["Position"]
        xyz = n.add("ShaderNodeSeparateXYZ", {0: at}).outputs
        tall = n.vec("MULTIPLY", at, (1.0, 1.0, 0.16))
        streak = n.noise(tall, 0.32, 8.0, 0.62, 0.4)
        grain = n.noise(at, 0.9, 12.0, 0.68)
        crack = n.add("ShaderNodeTexVoronoi", {"Vector": n.vec("MULTIPLY", at, (0.34, 0.34, 0.10)), "Scale": 1.0}, feature="DISTANCE_TO_EDGE").outputs[0]
        bed = n.noise(n.vec("MULTIPLY", at, (0.02, 0.02, 0.55)), 1.0, 4.0)
        colour = n.mix(n.ramp(streak, 0.34, 0.66), rgba(0.075, 0.070, 0.070), rgba(0.34, 0.28, 0.225))
        colour = n.mix(n.math("MULTIPLY", n.ramp(bed, 0.52, 0.62), 0.45), colour, rgba(0.30, 0.215, 0.15))
        colour = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, n.ramp(crack, 0.0, 0.07)), 0.75), colour, rgba(0.018, 0.017, 0.018))
        colour = n.mix(n.math("MULTIPLY", n.ramp(grain, 0.40, 0.72), 0.35), colour, rgba(0.08, 0.072, 0.066))
        up = n.add("ShaderNodeSeparateXYZ", {0: geometry.outputs["Normal"]}).outputs[2]
        moss = n.ramp(n.math("ADD", up, n.math("MULTIPLY", n.math("SUBTRACT", n.noise(at, 0.35, 8.0), 0.5), 1.5)), 0.24, 0.52)
        green = n.mix(n.noise(at, 1.7, 4.0), rgba(0.028, 0.050, 0.010), rgba(0.115, 0.135, 0.028))
        colour = n.mix(moss, colour, green)
        dry = n.ramp(n.math("ADD", xyz[2], n.math("MULTIPLY", grain, 4.0)), 2.0, wet)
        colour = n.mix(dry, rgba(0.016, 0.017, 0.017), colour)
        rough = n.math("ADD", 0.22, n.math("MULTIPLY", dry, 0.60))
        height = n.math("ADD", n.math("ADD", grain, n.math("MULTIPLY", streak, 1.4)), n.math("MULTIPLY", n.ramp(crack, 0.0, 0.10), 0.8))
        bump = n.add("ShaderNodeBump", {"Height": height, "Strength": 0.9, "Distance": 0.8})
        return n.add("ShaderNodeBsdfPrincipled", {"Base Color": colour, "Roughness": rough, "Normal": bump}).outputs[0]
    return bpy.data.materials.get(name) or material(name, build)


def boulder(name, seed):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=4, radius=1.0)
    o = bpy.context.object
    o.name = name
    v = np.empty(len(o.data.vertices) * 3, np.float32)
    o.data.vertices.foreach_get("co", v)
    v = v.reshape(-1, 3)
    # Cut flat by a few planes, then roughened.
    rng = np.random.default_rng(seed)
    for _ in range(9):
        d = rng.normal(size=3)
        d /= np.linalg.norm(d)
        over = np.maximum(v @ d - rng.uniform(0.55, 0.85), 0)
        v = v - over[:, None] * d * 0.92
    v = v * (1 + 0.10 * fbm(v * 2.2 + seed * 9, 4)[:, None])
    o.data.vertices.foreach_set("co", v.astype(np.float32).ravel())
    o.data.materials.append(rock_material("shore-rock", 3.4))
    return o


# ---------------------------------------------------------------- the Spires

def spire(at, radius, height, seed, detail=1.0):
    """A pillar of rock: fluted, bedded, narrower at the waist, with ledges."""
    around, up = int(240 * detail), int(300 * detail * max(0.6, height / 100))
    a = np.linspace(0, 2 * np.pi, around, endpoint=False)
    k = np.linspace(0, 1, up)
    K, A = np.meshgrid(k, a, indexing="ij")
    rng = np.random.default_rng(seed)
    lean = rng.normal(0, 0.05, 2) * height
    z = K * height - 6
    flat = np.stack([np.cos(A) * radius, np.sin(A) * radius, z], -1).reshape(-1, 3)
    o = np.array([seed * 31.7, seed * 11.3, 0])
    waist = 1.12 - 0.42 * K + 0.16 * np.sin(K * 5.2 + rng.uniform(0, 6)) * K
    waist = waist * np.clip((1.0 - K) / 0.035, 0, 1) ** 0.42
    big = fbm((flat + o) * (0.030, 0.030, 0.010), 3, seed)
    flute = fbm((flat + o) * (0.13, 0.13, 0.014), 4, seed + 20, ridged=True)
    beds = fbm(np.c_[(flat[:, :2] + o[:2]) * 0.02, flat[:, 2:] * 0.17], 3, seed + 40)
    ledge = np.round(beds * 3.2) / 3.2 * 0.65 + beds * 0.35
    rough = fbm((flat + o) * 0.26, 4, seed + 60)
    grow = 1 + 0.36 * big + 0.17 * flute + 0.13 * ledge + 0.06 * rough
    r = radius * waist.ravel() * np.maximum(grow, 0.12)
    v = np.c_[np.cos(A.ravel()) * r + lean[0] * K.ravel() ** 1.6 + at[0], np.sin(A.ravel()) * r + lean[1] * K.ravel() ** 1.6 + at[1], z.ravel()]
    v[:, 2] += 2.5 * noise((flat + o) * 0.09, seed + 5) * (K.ravel() > 0.05) * K.ravel()
    o = mesh("spire", v, grid_faces(up, around, wrap=True), rock_material())
    return o, v.reshape(up, around, 3)


def spires():
    """The gate the road goes through, its neighbours, and shapes far out."""
    crowns = []
    near = [  # Along the road, to the right, radius, height
        (292, 31, 21, 118), (318, -43, 24, 142), (246, -52, 13, 64), (228, 58, 15, 78), (372, 76, 22, 104),
        (405, -40, 19, 128), (276, 84, 20, 96), (300, -96, 26, 112), (196, -88, 11, 46), (455, 112, 26, 150), (470, -78, 28, 122),
    ]
    for i, (s, side, radius, height) in enumerate(near):
        x, y, _ = road(s, side)
        crowns.append(spire((x, y), radius, height, i + 1, 1.5 if i < 2 else 1.1)[1])
    rng = np.random.default_rng(21)
    placed = 0
    while placed < 46:
        x, y = rng.uniform(-900, 760), rng.uniform(330, 1500)
        if min(math.hypot(x - a, y - b) for a, b in zip(*road(np.arange(200, 740, 20.0))[:2])) < 95:
            continue
        # Room for the sun.
        if abs((x + 10) + 0.42 * y) < 40 + y * 0.03:
            continue
        crowns.append(spire((x, y), rng.uniform(16, 38), rng.uniform(60, 190), 100 + placed, 0.42)[1])
        placed += 1
    # Behind, where the car comes from, only a few low ones.
    for i, (x, y, radius, height) in enumerate(((-190, -330, 26, 48), (240, -420, 38, 70), (120, -640, 50, 86))):
        spire((x, y), radius, height, 300 + i, 0.5)
    return crowns


def waterfalls(crowns):
    """White water off the heads of the near rocks, on the side the road sees."""
    def falling(n):
        at = n.add("ShaderNodeAttribute", attribute_name="fall").outputs["Vector"]
        drop = n.add("ShaderNodeCombineXYZ")
        time = drop.inputs[1]
        time.default_value = 0.0
        time.keyframe_insert("default_value", frame=0)
        time.default_value = 190.0  # Metres fallen in 240 frames.
        time.keyframe_insert("default_value", frame=240)
        ease_out(n.t)
        moved = n.vec("MULTIPLY", n.vec("ADD", at, drop.outputs[0]), (1.0, 0.085, 1.0))
        strands = n.noise(moved, 1.5, 7.0, 0.62, 0.5)
        xyz = n.add("ShaderNodeSeparateXYZ", {0: at}).outputs
        edge = n.math("SUBTRACT", 1.0, n.math("POWER", n.math("ABSOLUTE", xyz[2]), 2.2))
        body = n.math("MULTIPLY", n.ramp(n.math("ADD", strands, n.math("MULTIPLY", edge, 0.32)), 0.52, 0.82), 0.92)
        white = n.add("ShaderNodeBsdfDiffuse", {0: rgba(0.86, 0.90, 0.93)})
        through = n.add("ShaderNodeBsdfTranslucent", {0: rgba(0.86, 0.90, 0.93)})
        water = n.add("ShaderNodeMixShader", {0: 0.5})
        n.set(water.inputs[1], white.outputs[0])
        n.set(water.inputs[2], through.outputs[0])
        fogged = n.add("ShaderNodeGroup")
        fogged.node_tree = fog_group()
        n.set(fogged.inputs[0], water.outputs[0])
        mixed = n.add("ShaderNodeMixShader", {0: body})
        n.set(mixed.inputs[1], n.add("ShaderNodeBsdfTransparent").outputs[0])
        n.set(mixed.inputs[2], fogged.outputs[0])
        return mixed.outputs[0]

    m = material("falls", falling, fog=False)
    # Rock, way it faces (0 is ahead, along the road), share of its height, half width.
    for c, facing, share, half in ((0, 200, 0.86, 2.6), (1, 158, 0.80, 3.4), (3, 205, 0.88, 1.6), (4, 215, 0.9, 2.4), (6, 190, 0.8, 2.0), (7, 160, 0.92, 3.0), (10, 165, 0.86, 3.2)):
        grid = crowns[c]
        up, around, _ = grid.shape
        column = int(((90 - facing) % 360) / 360 * around)
        top = int(up * share)
        line = grid[: top + 1, column][::-1]
        middle = grid[: top + 1].mean(axis=(0, 1))
        out = np.array([line[0, 0] - middle[0], line[0, 1] - middle[1]])
        out /= np.linalg.norm(out)
        # It falls clear of every ledge above it.
        reach = np.maximum.accumulate((line[:, :2] - middle[:2]) @ out) + 0.5
        fall = line[0, 2] - line[:, 2]
        reach += 0.9 * np.sqrt(np.maximum(fall, 0)) * 0.35
        k = np.linspace(-1, 1, 13)
        wide = half * (0.75 + 0.6 * fall / max(fall[-1], 1))
        across = np.array([-out[1], out[0]])
        spot = middle[:2] + out * reach[:, None] + across * ((line[0, :2] - middle[:2]) @ across)
        v = np.concatenate([np.c_[spot + across * (wide * t)[:, None], line[:, 2]] for t in k]).reshape(13, -1, 3).transpose(1, 0, 2)
        o = mesh("fall", v.reshape(-1, 3), grid_faces(len(line), 13), m)
        data = np.stack([np.tile(k, (len(line), 1)) * wide[:, None] + c * 40, np.tile(-fall[:, None], (1, 13)), np.tile(k, (len(line), 1))], -1)
        o.data.attributes.new("fall", "FLOAT_VECTOR", "POINT").data.foreach_set("vector", data.astype(np.float32).ravel())


def forest(crowns):
    """Pines on the heads and ledges of the rocks."""
    kinds = []
    for path in ("props/tree-2.glb", "props/tree-4.glb", "props/tree-7.glb"):
        parts = [o for o in load(path) if o.type == "MESH"]
        for m in {m for o in parts for m in o.data.materials if m}:
            in_fog(m)
        kinds.append(parts[0].data)
        for o in parts:
            bpy.data.objects.remove(o)
    rng = np.random.default_rng(5)
    for c, grid in enumerate(crowns):
        up, around, _ = grid.shape
        # Where the rock is flat enough to hold a tree.
        du, da = grid[2:, :-2] - grid[:-2, :-2], grid[1:-1, 1:-1] - grid[1:-1, :-2]
        normal = np.cross(da, du)
        normal /= np.linalg.norm(normal, axis=-1, keepdims=True) + 1e-9
        flat = np.argwhere((np.abs(normal[..., 2]) > 0.62) & (grid[1:-1, 1:-1, 2] > 18))
        if not len(flat):
            continue
        for i, j in flat[rng.integers(0, len(flat), 26 if c < 11 else 7)]:
            o = link(bpy.data.objects.new("pine", kinds[rng.integers(0, 3)]))
            size = rng.uniform(0.6, 1.25) * (1 if c < 11 else 1.5)
            o.location = grid[i + 1, j + 1] - (0, 0, 0.4)
            o.scale, o.rotation_euler = (size,) * 3, (rng.normal(0, 0.05), rng.normal(0, 0.05), rng.uniform(0, 6.28))


# ---------------------------------------------------------------- the sea

def sea():
    def water(n):
        at = n.add("ShaderNodeNewGeometry").outputs["Position"]
        foam = n.add("ShaderNodeAttribute", attribute_name="foam").outputs["Fac"]
        lace = n.noise(at, 1.1, 9.0, 0.68, 1.2)
        white = n.math("MULTIPLY", n.ramp(foam, 0.02, 0.40), n.ramp(lace, 0.42, 0.62), clamp=True)
        ripple = n.math("ADD", n.noise(at, 1.8, 6.0, 0.6, 0.6), n.math("MULTIPLY", n.noise(at, 0.35, 4.0), 1.5))
        bump = n.add("ShaderNodeBump", {"Height": ripple, "Strength": 0.42, "Distance": 0.22})
        colour = n.mix(white, rgba(0.006, 0.026, 0.034), rgba(0.62, 0.66, 0.67))
        rough = n.math("ADD", 0.055, n.math("MULTIPLY", white, 0.6))
        return n.add("ShaderNodeBsdfPrincipled", {"Base Color": colour, "Roughness": rough, "Normal": bump, "IOR": 1.333, "Specular IOR Level": 0.5}).outputs[0]

    m = material("water", water)
    for repeat, size, resolution, at in ((5, 90, 11, (-180, -190, 0)),):
        bpy.ops.mesh.primitive_plane_add(size=1)
        o = bpy.context.object
        o.name = "sea"
        ocean = o.modifiers.new("ocean", "OCEAN")
        ocean.geometry_mode = "GENERATE"
        ocean.repeat_x, ocean.repeat_y = repeat, repeat + 2
        ocean.spatial_size, ocean.resolution, ocean.viewport_resolution = size, resolution, resolution
        ocean.wave_scale, ocean.choppiness, ocean.wind_velocity = 1.35, 1.25, 11.0
        ocean.wave_scale_min, ocean.wave_alignment, ocean.wave_direction = 0.02, 0.35, math.radians(60)
        ocean.use_foam, ocean.foam_layer_name, ocean.foam_coverage = True, "foam", 0.10
        o.location = at
        o.data.materials.append(m)
        for frame, time in ((0, 0.0), (240, 10.0)):
            ocean.time = time + 4
            ocean.keyframe_insert("time", frame=frame)
        ease_out(o)
    far = mesh("far-sea", [(-9000, -9000, -0.9), (9000, -9000, -0.9), (9000, 9000, -0.9), (-9000, 9000, -0.9)], [[0, 1, 2, 3]], m)
    return far


def ease_out(o):
    """Even speed between the keys of `o`, an object or a node tree."""
    action = o.animation_data.action
    curves = action.layers[0].strips[0].channelbag(o.animation_data.action_slot).fcurves
    for c in curves:
        for k in c.keyframe_points:
            k.interpolation = "LINEAR"


# ---------------------------------------------------------------- the hero

# What the hero wears at each stage of its journey, by slot; every stage keeps
# what the ones before it brought unless it brings something better.
STAGES = [
    {k: "hatch" for k in ("nose", "sides", "tail", "cabin", "front-bumper", "rear-bumper", "arches", "skirts")} | {"rims": "steel", "tyres": "road", "engine": "stock", "wing": "hatch"},
    {"gun": "machine-gun", "front-bumper": "bullbar"},
    {"rims": "beadlock", "tyres": "mud", "arches": "fenders", "skirts": "sliders", "back": None},
    {"nose": "plated", "sides": "plated", "armour": "slat", "gun": "cannon"},
    {"tail": "plated", "engine": "turbine", "rear-bumper": "bar", "armour": "heavy", "arches": "bolted", "wing": None, "back": "rocket-boost"},
]
TEAL, CREAM = rgba(0.010, 0.235, 0.300), rgba(0.78, 0.65, 0.43)


def wearing(stage):
    worn = {}
    for step in STAGES[: stage + 1]:
        worn |= step
    return {slot: key for slot, key in worn.items() if key}


class Hero:
    """The little blue and cream hatchback, at a stage of its journey."""

    AXLE = (0.73, 1.16)
    WHEEL = 0.31
    # From the ground to the model's middle when it stands.
    STANDS = 0.80

    def __init__(self, stage=4, dirt=None):
        self.stage, self.worn = stage, wearing(stage)
        self.dirt = 0.12 + 0.13 * stage if dirt is None else dirt
        self.body = link(bpy.data.objects.new("hero", None))
        self.body.rotation_mode = "QUATERNION"
        big = self.worn["tyres"] == "mud"
        self.radius = self.WHEEL * (1.12 if big else 1.0)
        for slot, key in self.worn.items():
            if slot in ("gun", "rims", "tyres", "back"):
                continue
            path = f"parts/{slot}-{key}.glb"
            if (ASSETS / path).exists():
                for o in self._part(path):
                    o.parent = self.body
                    if slot == "wing":
                        o.location = (0, -1.62, 0.62)
        self.wheels = []
        wheel = [(o, o.data) for slot in ("rims", "tyres") for o in self._part(f"parts/{slot}-{self.worn[slot]}.glb")]
        for i, (side, end) in enumerate(((-1, 1), (1, 1), (-1, -1), (1, -1))):
            hub = link(bpy.data.objects.new(f"hub-{i}", None))
            hub.parent, hub.rotation_mode = self.body, "XYZ"
            hub.location = (side * (self.AXLE[0] + 0.03 * big), end * self.AXLE[1], self.WHEEL - self.STANDS)
            spin = link(bpy.data.objects.new(f"spin-{i}", None))
            spin.parent, spin.rotation_mode = hub, "XYZ"
            for o, data in wheel:
                w = link(bpy.data.objects.new("wheel", data))
                w.parent = spin
                w.rotation_euler, w.scale = (0, 0, math.pi if side < 0 else 0), (self.radius,) * 3
            self.wheels.append((hub, spin, side))
        for o, _ in wheel:
            bpy.data.objects.remove(o)
        self.mount = link(bpy.data.objects.new("mount", None))
        self.mount.parent, self.mount.location = self.body, (0, -0.2, 0.72)
        if "gun" in self.worn:
            for o in self._part(f"weapons/{self.worn['gun']}.glb"):
                if o.data.materials and len(o.data.materials):
                    o.parent = self.mount
                    if not o.name.startswith("0"):
                        o.location = (0, 0, 0.32) if self.worn["gun"] == "machine-gun" else (0, 0.35, 0.22)
                else:
                    bpy.data.objects.remove(o)
        if "back" in self.worn:
            for o in self._part(f"utilities/{self.worn['back']}.glb"):
                o.parent, o.location, o.scale = self.body, (0, -1.93, 0.08), (0.72,) * 3
        self._lamps()

    def _part(self, path):
        parts = [o for o in load(path) if o.type == "MESH"]
        done = {}
        for o in parts:
            o.matrix_world = Matrix.Identity(4)
            painted = "paint" in o.name.lower() and "rims" not in path
            for i, m in enumerate(o.data.materials):
                if (m.name, painted) not in done:
                    done[m.name, painted] = self._finish(m.copy(), painted)
                o.data.materials[i] = done[m.name, painted]
        return parts

    def _finish(self, m, painted):
        """The two colours where there is paint, and the road's dirt over all."""
        n = Nodes(m.node_tree)
        bsdf = next(x for x in m.node_tree.nodes if x.type == "BSDF_PRINCIPLED")
        socket = bsdf.inputs["Base Color"]
        colour = socket.links[0].from_socket if socket.links else tuple(socket.default_value)
        at = n.add("ShaderNodeTexCoord").outputs["Object"]
        z = n.add("ShaderNodeSeparateXYZ", {0: at}).outputs[2]
        if painted:
            coat = n.mix(n.ramp(z, -0.058, -0.052), CREAM, TEAL)
            shade = n.add("ShaderNodeMix", {0: 1.0, 6: colour, 7: rgba(1.66, 1.66, 1.66)}, data_type="RGBA", blend_type="MULTIPLY").outputs[2]
            coated = n.add("ShaderNodeMix", {0: 1.0, 6: coat, 7: shade}, data_type="RGBA", blend_type="MULTIPLY").outputs[2]
            metal = bsdf.inputs["Metallic"].links
            colour = n.mix(metal[0].from_socket, coated, colour) if metal else coated
            bsdf.inputs["Coat Weight"].default_value = 0.6 - 0.09 * self.stage
            bsdf.inputs["Coat Roughness"].default_value = 0.05
        dirt = n.math("MULTIPLY", n.ramp(n.math("ADD", n.noise(at, 3.4, 8.0, 0.66), n.math("MULTIPLY", z, -0.32)), 0.46, 0.80), self.dirt, clamp=True)
        n.set(socket, n.mix(dirt, colour, rgba(0.060, 0.045, 0.032)))
        return in_fog(m)

    def _lamps(self):
        glow = lambda name, colour, power: material(name, lambda n: n.add("ShaderNodeEmission", {0: colour, 1: power}).outputs[0])
        white, red = glow("head-glow", rgba(1.0, 0.86, 0.62), 34.0), glow("tail-glow", rgba(1.0, 0.03, 0.015), 6.0)
        for side in (-1, 1):
            for at, size, m in (((side * 0.60, 1.835, -0.03), (0.100, 0.004, 0.050), white), ((side * 0.66, -1.90, -0.02), (0.085, 0.008, 0.045), red)):
                corner = np.array([[a, b, c] for c in (-1, 1) for b in (-1, 1) for a in (-1, 1)], float) * size
                box = mesh("lamp", corner, [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]], m, smooth=False)
                box.parent, box.location = self.body, at
            data = bpy.data.lights.new("beam", "SPOT")
            data.energy, data.color, data.spot_size, data.spot_blend, data.shadow_soft_size = 700, (1.0, 0.84, 0.60), math.radians(58), 0.8, 0.06
            o = link(bpy.data.objects.new("beam", data))
            o.parent, o.location = self.body, (side * 0.60, 1.95, -0.03)
            o.rotation_euler = (math.radians(84), 0, side * math.radians(-3))


def lanterns():
    """Dragon-headed lanterns by the road, lit."""
    parts = [o for o in load("props/sea-lantern.glb") if o.type == "MESH"]
    glass = lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.50, 0.16), 1: 26.0}).outputs[0]
    for o in parts:
        for i, m in enumerate(o.data.materials):
            if m.name.startswith("glass"):
                o.data.materials[i] = material("lantern-glass", glass)
            else:
                in_fog(m)
    data = parts[0].data
    for o in parts:
        bpy.data.objects.remove(o)
    for i, s in enumerate(np.arange(-140, 420, 21.0)):
        side = -1 if i % 2 else 1
        x, y, h = road(s, side * (HALF + 0.95))
        o = link(bpy.data.objects.new("lantern", data))
        o.location, o.rotation_euler = (x, y, DECK + 0.1), (0, 0, h + (math.pi if side > 0 else 0))
        lamp = bpy.data.lights.new("lantern", "POINT")
        lamp.energy, lamp.color, lamp.shadow_soft_size = 170, (1.0, 0.55, 0.22), 0.12
        l = link(bpy.data.objects.new("lantern-light", lamp))
        x, y, _ = road(s, side * (HALF + 0.05))
        l.location = (x, y, DECK + 2.7)


# ---------------------------------------------------------------- drops

def puffs():
    """The look of one soft puff of spray or smoke on a card. Its corner
    attribute `puff` holds a seed, how solid it is and how much it glows: a
    little for sunlight that has wandered through water, a lot for fire."""
    def build(n):
        uv = n.add("ShaderNodeAttribute", attribute_name="card").outputs["Vector"]
        info = n.add("ShaderNodeSeparateXYZ", {0: n.add("ShaderNodeAttribute", attribute_name="puff").outputs["Vector"]}).outputs
        far = n.vec("LENGTH", uv, out=1)
        shift = n.add("ShaderNodeCombineXYZ")
        n.set(shift.inputs[2], n.math("MULTIPLY", info[0], 91.0))
        at = n.vec("ADD", uv, shift.outputs[0])
        cloud = n.noise(at, 1.5, 7.0, 0.62, 0.35)
        body = n.math("ADD", n.math("SUBTRACT", 1.0, far), n.math("MULTIPLY", n.math("SUBTRACT", cloud, 0.5), 2.3))
        solid = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(body, 0.05, 0.95), n.math("SUBTRACT", 1.0, n.ramp(far, 0.6, 1.0))), info[1])
        white = n.add("ShaderNodeBsdfDiffuse", {0: rgba(0.84, 0.88, 0.91)})
        through = n.add("ShaderNodeBsdfTranslucent", {0: rgba(0.84, 0.88, 0.91)})
        water = n.add("ShaderNodeMixShader", {0: 0.55})
        n.set(water.inputs[1], white.outputs[0])
        n.set(water.inputs[2], through.outputs[0])
        fire = n.add("ShaderNodeEmission", {0: n.mix(n.ramp(info[2], 0.04, 0.12), rgba(1.0, 0.66, 0.36), rgba(1.0, 0.42, 0.10)), 1: n.math("MULTIPLY", info[2], 30.0)})
        lit = n.add("ShaderNodeAddShader")
        n.set(lit.inputs[0], water.outputs[0])
        n.set(lit.inputs[1], fire.outputs[0])
        fogged = n.add("ShaderNodeGroup")
        fogged.node_tree = fog_group()
        n.set(fogged.inputs[0], lit.outputs[0])
        mixed = n.add("ShaderNodeMixShader", {0: solid})
        n.set(mixed.inputs[1], n.add("ShaderNodeBsdfTransparent").outputs[0])
        n.set(mixed.inputs[2], fogged.outputs[0])
        return mixed.outputs[0]
    return bpy.data.materials.get("puff") or material("puff", build, fog=False)


def drops(name, colour=(0.80, 0.86, 0.90)):
    """A cloud of water drops, filled anew each frame with `pour`."""
    def build(n):
        thin = n.add("ShaderNodeBsdfTranslucent", {0: rgba(*colour)})
        body = n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(*colour), "Roughness": 0.18, "IOR": 1.33})
        mixed = n.add("ShaderNodeMixShader", {0: 0.55})
        n.set(mixed.inputs[1], body.outputs[0])
        n.set(mixed.inputs[2], thin.outputs[0])
        return mixed.outputs[0]
    cloud = bpy.data.pointclouds.new(name)
    cloud.materials.append(bpy.data.materials.get("drops") or material("drops", build))
    return link(bpy.data.objects.new(name, cloud))


def pour(o, at, radius, velocity=None):
    """Puts the drops at `at`; `velocity` in m/s blurs them."""
    cloud = o.data
    cloud.resize(len(at))
    if len(at) == 0:
        return
    cloud.attributes["position"].data.foreach_set("vector", at.astype(np.float32).ravel())
    r = cloud.attributes.get("radius") or cloud.attributes.new("radius", "FLOAT", "POINT")
    r.data.foreach_set("value", radius.astype(np.float32))
    if velocity is not None:
        v = cloud.attributes.get("velocity") or cloud.attributes.new("velocity", "FLOAT_VECTOR", "POINT")
        v.data.foreach_set("vector", velocity.astype(np.float32).ravel())
    cloud.update_tag()
