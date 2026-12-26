"""What every shot of the fairytale trailer stands on: Cycles, noise, meshes, shaders, air and sky."""

import math
from pathlib import Path

import bpy
import numpy as np
from mathutils import Euler, Matrix, Quaternion, Vector

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"
FPS = 24
# Towards the sun: ahead and to the left, low, so that edges catch it.
SUN = Vector((-0.42, 1.0, 0.235)).normalized()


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
    # Smoke is many thin cards behind each other.
    c.transmission_bounces, c.transparent_max_bounces = 6, 128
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


FOG = {"density": 0.0030, "height": 20.0, "gold": rgba(1.0, 0.56, 0.24), "cool": rgba(0.17, 0.27, 0.40), "bright": 1.25, "base": 0.34}
SKY = {
    # The air low and high, away from the sun and towards it.
    "low": (rgba(0.17, 0.23, 0.33), rgba(1.0, 0.50, 0.20)), "high": (rgba(0.06, 0.10, 0.18), rgba(0.12, 0.26, 0.48)),
    # Clouds, lit and in shade, away from the sun and towards it; how much sky they leave.
    "lit": (rgba(0.09, 0.11, 0.16), rgba(1.15, 0.42, 0.20)), "shade": (rgba(0.030, 0.038, 0.058), rgba(0.26, 0.13, 0.13)), "clear": 0.56,
    "sun": (7.5, (1.0, 0.60, 0.32)), "halo": rgba(1.0, 0.62, 0.30),
}


def mood(sun=None, fog=None, sky=None):
    """Changes the hour and the air. Call it before anything is built."""
    if sun:
        SUN[:] = Vector(sun).normalized()
    FOG.update(fog or {})
    SKY.update(sky or {})



def fog_colour(n, direction):
    """The light the air sends back from that way: gold towards the sun."""
    to_sun = n.math("MAXIMUM", n.vec("DOT_PRODUCT", direction, tuple(SUN), out=1), 0.0)
    wide = n.math("MULTIPLY", n.math("POWER", to_sun, 3.0), 0.62)
    near = n.math("MULTIPLY", n.math("POWER", to_sun, 40.0), 0.9)
    colour = n.mix(n.math("MINIMUM", n.math("ADD", wide, near), 1.0), FOG["cool"], FOG["gold"])
    power = n.math("ADD", FOG["base"], n.math("MULTIPLY", n.math("ADD", wide, n.math("MULTIPLY", near, 1.3)), FOG["bright"]))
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
    low = n.mix(ahead, *SKY["low"])
    high = n.mix(ahead, *SKY["high"])
    air = n.mix(n.ramp(z, 0.0, 0.42), low, high)
    # Clouds on a flat layer, seen in perspective.
    flat = n.add("ShaderNodeCombineXYZ")
    xyz = n.add("ShaderNodeSeparateXYZ", {0: way})
    depth = n.math("ADD", z, 0.10)
    n.set(flat.inputs[0], n.math("DIVIDE", xyz.outputs[0], depth))
    n.set(flat.inputs[1], n.math("DIVIDE", xyz.outputs[1], depth))
    body = n.noise(flat.outputs[0], 0.75, 9.0, 0.60, 0.5)
    cover = n.math("SUBTRACT", SKY["clear"], n.math("MULTIPLY", n.math("SUBTRACT", 1.0, ahead), 0.12))
    thick = n.ramp(n.math("SUBTRACT", body, cover), -0.06, 0.16)
    rim = n.math("MULTIPLY", thick, n.math("SUBTRACT", 1.0, thick))
    lit = n.mix(n.math("POWER", to_sun, 2.0), *SKY["lit"])
    dark = n.mix(n.math("POWER", to_sun, 2.0), *SKY["shade"])
    cloud = n.mix(n.math("MULTIPLY", rim, 3.6, clamp=True), dark, lit)
    seen = n.mix(n.math("MULTIPLY", thick, n.ramp(z, 0.0, 0.10)), air, cloud)
    halo = n.math("ADD", n.math("MULTIPLY", n.math("POWER", to_sun, 24.0), 1.1), n.math("MULTIPLY", n.math("POWER", to_sun, 900.0), 9.0))
    glow = n.add("ShaderNodeMix", {0: 1.0, 6: seen, 7: n.mix(halo, rgba(0, 0, 0), SKY["halo"])}, data_type="RGBA", blend_type="ADD", clamp_factor=False)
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
    data.energy, data.color, data.angle = *SKY["sun"], math.radians(1.2)
    o = link(bpy.data.objects.new("sun", data))
    o.rotation_euler = SUN.to_track_quat("Z", "Y").to_euler()


def ease_out(o):
    """Even speed between the keys of `o`, an object or a node tree."""
    if not o.animation_data:
        return
    action = o.animation_data.action
    curves = action.layers[0].strips[0].channelbag(o.animation_data.action_slot).fcurves
    for c in curves:
        for k in c.keyframe_points:
            k.interpolation = "LINEAR"
