"""The surfaces of the models built from scratch: CC0 textures (downloaded by
`fetch_textures.py`) recoloured into materials, and baking of a whole model's
surfaces, with worn edges and grime, into one texture set.
"""

import math
from dataclasses import dataclass
from functools import cache
from pathlib import Path

import bpy
import numpy as np

SIZE = 1024


@dataclass(frozen=True)
class Surface:
    """A texture set and how to use it. `tint` recolours it (sRGB): a plain
    texture keeps its light and dark, and the painted ones (`paint`,
    `chipped`) keep their bare patches, as much of them as `chips` says."""

    texture: str
    tint: tuple = None
    tile: float = 0.5  # metres one repeat covers
    metallic: float = 0.0
    rough: float = 1.0  # multiplies the texture's roughness
    contrast: float = 1.0  # how much of the texture's light and dark stays
    chips: float = 1.0
    bump: float = 1.0
    wear: float = 0.0  # how far edges are rubbed to `bare`
    bare: tuple = (0.5, 0.5, 0.5)
    bare_metal: float = 1.0
    grime: float = 0.5
    across: bool = False  # the texture's grain runs along U, not V
    streaks: float = 0.0  # how strongly rain has washed dirt down upright sides
    moss: float = 0.0  # how much of what faces up has grown over
    mud: float = None  # height up to which mud is caked on
    peel: float = 0.0  # how much paint has flaked off, down to primer and rust
    cast: float = 0.0  # how lumpy the skin is, as sand leaves a casting
    scratches: float = 0.0  # scuffs from front to back (Y), as branches leave
    caked: float = 0.0  # dried mud in corners and patches, at any height


PAINTED = ("paint", "chipped")


def _linear(c):
    c = np.asarray(c, dtype=np.float32)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def _srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def _read(path, size):
    image = bpy.data.images.load(str(path))
    image.colorspace_settings.name = "Non-Color"
    if image.size[0] != size:
        image.scale(size, size)
    pixels = np.empty(size * size * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    return pixels.reshape(size, size, 4)[..., :3]


def _write(name, pixels, data):
    size = pixels.shape[0]
    image = bpy.data.images.new(name, size, size)
    if data:
        image.colorspace_settings.name = "Non-Color"
    full = np.ones((size, size, 4), dtype=np.float32)
    full[..., :3] = np.clip(pixels, 0, 1)
    image.pixels.foreach_set(full.ravel())
    image.pack()
    return image


def images(surface, folder: Path, size=SIZE):
    """The surface's colour, occlusion-roughness-metal and normal images."""
    source = Path(folder) / surface.texture
    colour = _linear(_read(source / "color.jpg", size))
    rough = _read(source / "rough.jpg", size)[..., :1] * surface.rough
    metal = np.full_like(rough, surface.metallic)
    if surface.texture in PAINTED:
        # Paint is the saturated part of these: red, or green over rust.
        r, g, b = (colour[..., i : i + 1] for i in range(3))
        paint = (r - g) / (r + 1e-4) if surface.texture == "paint" else (g - r) / (g + 1e-4)
        paint = np.clip((paint - 0.15) / 0.35, 0, 1)
        paint = 1 - (1 - paint) * surface.chips
        light = colour.mean(axis=2, keepdims=True)
        light = light / (light[paint > 0.95].mean() + 1e-4)
        light = 1 + (light - 1) * surface.contrast
        colour = _linear(surface.tint) * light * paint + colour * (1 - paint)
        bare = 0.9 if surface.texture == "paint" else 0.1
        metal = surface.metallic * paint + bare * (1 - paint)
    elif surface.tint is not None:
        light = colour.mean(axis=2, keepdims=True)
        light = 1 + (light / light.mean() - 1) * surface.contrast
        colour = _linear(surface.tint) * light
    name = surface.texture
    orm = np.concatenate([np.ones_like(rough), np.clip(rough, 0.04, 1), metal], axis=2)
    normal = _read(source / "normal.jpg", size)
    normal[..., :2] = 0.5 + (normal[..., :2] - 0.5) * surface.bump
    return _write(f"{name}-color", _srgb(colour), False), _write(f"{name}-orm", orm, True), _write(f"{name}-normal", normal, True)


def flaking(folder, size=SIZE):
    """How eaten each spot of the "corroded" sheet is, from its colour."""
    colour = _linear(_read(Path(folder) / "corroded" / "color.jpg", size))
    r, b = colour[..., :1], colour[..., 2:3]
    eaten = np.clip((r - b) / (r + 1e-4), 0, 1)
    low, high = np.percentile(eaten, (4, 96))
    return _write("flaking", np.repeat((eaten - low) / (high - low), 3, axis=2), True)


@cache
def under_paint(folder):
    """What shows through old paint, once for all of a model's paints: rusty
    steel, its relief, and where it flakes."""
    pitted, *_ = images(Surface("corroded"), folder)
    *_, relief = images(Surface("scaly", bump=2.5), folder)
    return pitted, relief, flaking(folder)


def _image_node(tree, image, uv=None):
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    if uv:
        at = tree.nodes.new("ShaderNodeUVMap")
        at.uv_map = uv
        tree.links.new(at.outputs[0], node.inputs[0])
    return node


def _standard(name, colour, orm, normal, uv=None, shade=False):
    """A material the glTF exporter understands."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    link, shader = tree.links.new, tree.nodes["Principled BSDF"]
    out = _image_node(tree, colour, uv).outputs["Color"]
    if shade:
        tint = tree.nodes.new("ShaderNodeVertexColor")
        tint.layer_name = "shade"
        mix = tree.nodes.new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.inputs["Factor"].default_value = 1.0
        link(out, mix.inputs["A"])
        link(tint.outputs["Color"], mix.inputs["B"])
        out = mix.outputs["Result"]
    link(out, shader.inputs["Base Color"])
    split = tree.nodes.new("ShaderNodeSeparateColor")
    link(_image_node(tree, orm, uv).outputs["Color"], split.inputs[0])
    link(split.outputs["Green"], shader.inputs["Roughness"])
    link(split.outputs["Blue"], shader.inputs["Metallic"])
    bump = tree.nodes.new("ShaderNodeNormalMap")
    link(_image_node(tree, normal, uv).outputs["Color"], bump.inputs["Color"])
    link(bump.outputs[0], shader.inputs["Normal"])
    return mat


def tiled(name, surface, folder, size=512):
    """A repeating material, shaded by the mesh's "shade" vertex colours."""
    return _standard(name, *images(surface, folder, size), shade=True)


class _Graph:
    """Shorthand for building the bake shader."""

    def __init__(self, tree):
        self.tree = tree

    def node(self, kind, **inputs):
        node = self.tree.nodes.new(kind)
        for key, value in inputs.items():
            self.set(node.inputs[key.replace("_", " ")], value)
        return node

    def set(self, socket, value):
        if isinstance(value, bpy.types.NodeSocket):
            self.tree.links.new(value, socket)
        else:
            socket.default_value = value

    def math(self, op, a, b=0.0):
        node = self.tree.nodes.new("ShaderNodeMath")
        node.operation = op
        node.use_clamp = op != "POWER"
        self.set(node.inputs[0], a)
        self.set(node.inputs[1], b)
        return node.outputs[0]

    def ramp(self, value, low, high):
        return self.node("ShaderNodeMapRange", Value=value, From_Min=low, From_Max=high).outputs[0]

    def mix(self, factor, a, b):
        node = self.tree.nodes.new("ShaderNodeMix")
        node.data_type = "RGBA"
        self.set(node.inputs["Factor"], factor)
        self.set(node.inputs["A"], a)
        self.set(node.inputs["B"], b)
        return node.outputs["Result"]

    def noise(self, scale, detail=6.0):
        at = self.tree.nodes.new("ShaderNodeTexCoord").outputs["Object"]
        return self.node("ShaderNodeTexNoise", Vector=at, Scale=scale, Detail=detail).outputs[0]


    def streaks(self):
        """Fine runs down whatever stands upright, 0 to 1."""
        at = self.tree.nodes.new("ShaderNodeTexCoord").outputs["Object"]
        runs = []
        for scale, low, high in ((14, 0.52, 0.72), (3.5, 0.45, 0.7)):
            drawn = self.tree.nodes.new("ShaderNodeVectorMath")
            drawn.operation = "MULTIPLY"
            self.set(drawn.inputs[0], at)
            drawn.inputs[1].default_value = (scale, scale, scale * 0.05)
            runs.append(self.ramp(self.node("ShaderNodeTexNoise", Vector=drawn.outputs[0], Scale=1.0, Detail=3.0).outputs[0], low, high))
        facing = self.tree.nodes.new("ShaderNodeSeparateXYZ")
        self.tree.links.new(self.tree.nodes.new("ShaderNodeNewGeometry").outputs["Normal"], facing.inputs[0])
        upright = self.ramp(self.math("ABSOLUTE", facing.outputs["Z"]), 0.5, 0.2)
        return self.math("MULTIPLY", self.math("MULTIPLY", *runs), upright)

    def moss(self, amount):
        """Where moss lies on what faces up, and its colour."""
        facing = self.tree.nodes.new("ShaderNodeSeparateXYZ")
        self.tree.links.new(self.tree.nodes.new("ShaderNodeNewGeometry").outputs["Normal"], facing.inputs[0])
        patches = self.ramp(self.noise(3.2, 8.0), 0.68 - 0.4 * amount, 0.78 - 0.4 * amount)
        tone = self.mix(self.ramp(self.noise(38), 0.35, 0.65), (0.022, 0.035, 0.008, 1), (0.085, 0.11, 0.022, 1))
        return self.math("MULTIPLY", patches, self.ramp(facing.outputs["Z"], 0.25, 0.75)), tone

    def mud(self, top):
        """Where mud is caked on, thinning out about the height `top`, and
        its colour."""
        at = self.tree.nodes.new("ShaderNodeSeparateXYZ")
        self.tree.links.new(self.tree.nodes.new("ShaderNodeTexCoord").outputs["Object"], at.inputs[0])
        # Not clamped, since heights may be below zero.
        ragged = self.node("ShaderNodeMapRange", Value=self.noise(6, 8.0), To_Min=-0.22, To_Max=0.22).outputs[0]
        low = self.tree.nodes.new("ShaderNodeMath")
        self.set(low.inputs[0], at.outputs["Z"])
        self.set(low.inputs[1], ragged)
        tone = self.mix(self.ramp(self.noise(22), 0.35, 0.65), (0.022, 0.015, 0.009, 1), (0.06, 0.043, 0.026, 1))
        return self.ramp(low.outputs[0], top + 0.05, top - 0.05), tone


    def old_paint(self, surface, folder, base, rough, metal, normal, edge):
        """Paint of many years and battles: bleached, scuffed, flaked down to
        primer and rust, and blown off where the mesh's "harm" says so (see
        `blender_battle.py`). Returns colour, roughness, metal, and normal."""
        harm = self.tree.nodes.new("ShaderNodeAttribute")
        harm.attribute_name = "harm"
        blown = self.node("ShaderNodeSeparateColor", Color=harm.outputs["Color"]).outputs["Red"]
        fine = self.noise(60, 5.0)
        pitted, pits, flakes = under_paint(folder)
        flaked = _image_node(self.tree, flakes, "tile").outputs["Color"]
        # The flakes of a real sheet, in more or less eaten patches.
        flakes = self.math("ADD", self.math("MULTIPLY", self.noise(3.5, 10.0), 0.72), self.math("MULTIPLY", flaked, 0.28))
        flakes = self.math("ADD", flakes, self.math("MULTIPLY", edge, 0.16))
        at = 0.7 - 0.13 * surface.peel
        lost, primer = self.ramp(flakes, at, at + 0.012), self.ramp(flakes, at - 0.022, at - 0.012)
        # Torn off where it was struck: a jagged edge, a rim of primer, and
        # then steel.
        ragged = self.math("ADD", self.math("MULTIPLY", self.noise(34, 6.0), 0.75), self.math("MULTIPLY", blown, 0.75))
        torn = self.ramp(ragged, 0.66, 0.68)
        lost, primer = self.math("MAXIMUM", lost, torn), self.math("MAXIMUM", primer, self.ramp(ragged, 0.565, 0.585))
        stained = self.math("MULTIPLY", self.ramp(flakes, at - 0.11, at - 0.01), 0.5)
        # Bleached in clouds, most on what faces up.
        facing = self.tree.nodes.new("ShaderNodeSeparateXYZ")
        self.tree.links.new(self.tree.nodes.new("ShaderNodeNewGeometry").outputs["Normal"], facing.inputs[0])
        sun = self.math("ADD", self.math("MULTIPLY", self.ramp(facing.outputs["Z"], -0.1, 0.9), 0.3), 0.12)
        sun = self.math("MULTIPLY", sun, self.ramp(self.noise(2.3, 9.0), 0.35, 0.65))
        pale = [0.6 * c + 0.4 * (sum(surface.tint) / 3) + 0.13 for c in surface.tint]
        out = self.mix(sun, base, (*(float(c) for c in _linear(pale)), 1))
        if surface.scratches:
            coords = self.tree.nodes.new("ShaderNodeTexCoord").outputs["Object"]
            lines = []
            for across, along, low in ((85, 1.3, 0.62), (190, 3.0, 0.64)):
                drawn = self.tree.nodes.new("ShaderNodeVectorMath")
                drawn.operation = "MULTIPLY"
                self.set(drawn.inputs[0], coords)
                drawn.inputs[1].default_value = (across, along, across)
                lines.append(self.ramp(self.node("ShaderNodeTexNoise", Vector=drawn.outputs[0], Scale=1.0, Detail=1.0).outputs[0], low, low + 0.05))
            scuffed = self.math("MULTIPLY", self.math("MAXIMUM", *lines), self.ramp(self.noise(1.7, 4.0), 0.42, 0.6))
            out = self.mix(self.math("MULTIPLY", scuffed, surface.scratches), out, (0.2, 0.17, 0.125, 1))
        rust = _image_node(self.tree, pitted, "tile").outputs["Color"]
        rust = self.mix(0.35, rust, self.mix(self.ramp(fine, 0.36, 0.64), (0.028, 0.013, 0.008, 1), (0.17, 0.062, 0.022, 1)))
        out = self.mix(stained, out, (0.12, 0.05, 0.02, 1))
        out = self.mix(primer, out, (0.13, 0.03, 0.018, 1))
        # Struck metal is still bright in places.
        bright = self.math("MULTIPLY", torn, self.ramp(self.math("ADD", self.noise(24, 6.0), self.math("MULTIPLY", blown, 0.3)), 0.44, 0.52))
        out = self.mix(lost, out, self.mix(bright, rust, (0.36, 0.34, 0.32, 1)))
        bright = self.math("MULTIPLY", bright, lost)
        dull = self.math("MAXIMUM", stained, lost)
        rough = self.math("MAXIMUM", rough, 0.72)
        rough = self.math("SUBTRACT", self.math("ADD", rough, self.math("MULTIPLY", dull, 0.2)), self.math("MULTIPLY", bright, 0.4))
        metal = self.math("MAXIMUM", self.math("MULTIPLY", metal, self.math("SUBTRACT", 1.0, lost)), self.math("MULTIPLY", bright, 0.85))
        deep = self.node("ShaderNodeNormalMap", Color=_image_node(self.tree, pits, "tile").outputs["Color"]).outputs[0]
        # The rough steel shows through what paint is left.
        normal = self.mix(self.math("MAXIMUM", lost, 0.5), normal, deep)
        if surface.cast:
            lumps = self.math("ADD", self.math("MULTIPLY", self.noise(26, 4.0), 0.7), self.math("MULTIPLY", self.noise(85, 3.0), 0.3))
            normal = self.node("ShaderNodeBump", Height=lumps, Normal=normal, Strength=surface.cast, Distance=0.02).outputs[0]
        else:
            # Rolled plate is never quite flat.
            normal = self.node("ShaderNodeBump", Height=self.noise(4, 3.0), Normal=normal, Strength=0.25, Distance=0.03).outputs[0]
        lower = self.node("ShaderNodeBump", Height=self.math("SUBTRACT", 1.0, lost), Normal=normal, Strength=0.55, Distance=0.004)
        return out, rough, metal, lower.outputs[0]

    def soot(self):
        """Where it was scorched."""
        harm = self.tree.nodes.new("ShaderNodeAttribute")
        harm.attribute_name = "harm"
        burnt = self.node("ShaderNodeSeparateColor", Color=harm.outputs["Color"]).outputs["Green"]
        return self.math("MULTIPLY", burnt, self.math("ADD", self.ramp(self.noise(9, 8.0), 0.3, 0.6), self.ramp(burnt, 0.5, 0.95)))

    def caked(self, amount, open_):
        """Where mud has dried on, and its colour."""
        tucked = self.math("MULTIPLY", self.ramp(open_, 0.95, 0.35), 0.22)
        where = self.math("ADD", self.noise(4.5, 10.0), tucked)
        tone = self.mix(self.ramp(self.noise(26), 0.35, 0.65), (0.05, 0.035, 0.022, 1), (0.13, 0.098, 0.064, 1))
        return self.math("MULTIPLY", self.ramp(where, 0.72 - 0.25 * amount, 0.8 - 0.25 * amount), 0.92), tone


def glowing(name, colour, emission, strength, image=None):
    """A material that shines by itself. `image`, a (height, width, 3) array,
    scales the light over the mesh's own UVs."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = mat.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*(float(c) for c in _linear(colour)), 1)
    shader.inputs["Roughness"].default_value = 0.5
    shader.inputs["Emission Strength"].default_value = strength
    shader.inputs["Emission Color"].default_value = (*(float(c) for c in _linear(emission)), 1)
    if image is not None:
        tinted = _write(f"{name}-light", _srgb(image * _linear(emission)), False)
        mat.node_tree.links.new(_image_node(mat.node_tree, tinted).outputs["Color"], shader.inputs["Emission Color"])
    return mat


def _bake_material(name, surface, folder, reach):
    """A shader with worn edges and grime. Returns it with its colour and
    occlusion-roughness-metal sockets, to be baked as emission."""
    colour, orm, normal = images(surface, folder)
    mat = _standard(name, colour, orm, normal, uv="tile")
    tree = mat.node_tree
    g = _Graph(tree)
    shader = tree.nodes["Principled BSDF"]
    base = shader.inputs["Base Color"].links[0].from_socket
    rough = shader.inputs["Roughness"].links[0].from_socket
    metal = shader.inputs["Metallic"].links[0].from_socket
    occlusion = g.node("ShaderNodeAmbientOcclusion", Distance=reach)
    occlusion.samples = 12
    open_ = occlusion.outputs["AO"]
    # Edges: where a rounded normal leaves the true one, out in the open.
    rounded = g.node("ShaderNodeBevel", Radius=reach * 0.035)
    rounded.samples = 8
    dot = tree.nodes.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    tree.links.new(rounded.outputs[0], dot.inputs[0])
    tree.links.new(tree.nodes.new("ShaderNodeNewGeometry").outputs["Normal"], dot.inputs[1])
    edge = g.ramp(g.math("SUBTRACT", 1.0, dot.outputs["Value"]), 0.003, 0.045)
    edge = g.math("MULTIPLY", edge, g.ramp(open_, 0.55, 0.85))
    patchy = g.ramp(g.noise(5 / reach), 0.62 - 0.3 * surface.wear, 0.72 - 0.2 * surface.wear)
    worn = g.math("MULTIPLY", g.math("MULTIPLY", edge, patchy), min(surface.wear * 1.6, 1.0))
    if surface.peel:
        normal = shader.inputs["Normal"].links[0].from_socket
        base, rough, metal, normal = g.old_paint(surface, folder, base, rough, metal, normal, edge)
        tree.links.new(normal, shader.inputs["Normal"])
    bare = (*(float(c) for c in _linear(surface.bare)), 1)
    out = g.mix(worn, base, bare)
    # Grime: in corners, and faintly in patches all over.
    corner = g.ramp(open_, 0.85, 0.25)
    patch = g.ramp(g.noise(1.4 / reach, 9.0), 0.45, 0.75)
    grime = g.math("ADD", g.math("MULTIPLY", corner, 0.75), g.math("MULTIPLY", patch, 0.22))
    grime = g.math("MULTIPLY", grime, surface.grime)
    out = g.mix(grime, out, (0.045, 0.034, 0.024, 1))
    if surface.streaks:
        out = g.mix(g.math("MULTIPLY", g.streaks(), surface.streaks), out, (0.06, 0.048, 0.036, 1))
    covers = []
    if surface.peel:
        runs = g.math("MULTIPLY", g.streaks(), g.ramp(g.noise(1.1, 3.0), 0.42, 0.6))
        out = g.mix(g.math("MULTIPLY", runs, 0.75), out, (0.115, 0.047, 0.018, 1))
        covers.append((g.soot(), (0.006, 0.0055, 0.005, 1)))
    if surface.caked:
        covers.append(g.caked(surface.caked, open_))
    if surface.moss:
        covers.append(g.moss(surface.moss))
    if surface.mud is not None:
        covers.append(g.mud(surface.mud))
    for share, tone in covers:
        out = g.mix(share, out, tone)
    combined = tree.nodes.new("ShaderNodeCombineColor")
    g.set(combined.inputs[0], open_)
    g.set(combined.inputs[1], rough)
    g.set(combined.inputs[2], metal)
    pack = g.mix(worn, combined.outputs[0], (1, 0.34, surface.bare_metal, 1))
    pack = g.mix(grime, pack, (0.7, 0.92, 0.0, 1))
    for share, _ in covers:
        pack = g.mix(share, pack, (0.9, 0.93, 0.0, 1))
    return mat, out, pack


def _use_gpu(scene):
    scene.render.engine = "CYCLES"
    scene.render.threads_mode, scene.render.threads = "FIXED", 4
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("CUDA", "HIP"):
        try:
            prefs.compute_device_type = kind
        except TypeError:
            continue
        prefs.get_devices()
        if any(d.type == kind for d in prefs.devices):
            for device in prefs.devices:
                device.use = device.type == kind
            scene.cycles.device = "GPU"
            return


def _covered(mesh):
    """How much of the texture a mesh's faces take up."""
    uv = np.empty(len(mesh.loops) * 2, np.float32)
    mesh.uv_layers["atlas"].uv.foreach_get("vector", uv)
    uv, total = uv.reshape(-1, 2), 0.0
    for face in mesh.polygons:
        ring = uv[face.loop_start : face.loop_start + face.loop_total]
        after = np.roll(ring, -1, 0)
        total += abs(float((ring[:, 0] * after[:, 1] - after[:, 0] * ring[:, 1]).sum())) / 2
    return total


def _tuck(mesh, hidden, by=0.12):
    """Shrinks the unwrapped faces with the face attribute `hidden` set. They
    must share no edge with the others."""
    if hidden not in mesh.attributes:
        return
    uv = mesh.uv_layers["atlas"].uv
    for face, flag in zip(mesh.polygons, mesh.attributes[hidden].data):
        for loop in face.loop_indices if flag.value else ():
            uv[loop].vector *= by


def bake(objects, surfaces, folder, size, reach, samples=12, hidden=None, packing="AABB"):
    """Unwraps `objects` together and bakes their surfaces (one material slot
    per entry of `surfaces`, a name to `Surface` map) into one material, which
    replaces the slots. `reach` is the scale of wear and grime in metres.
    Faces with the attribute `hidden` get little of the texture, and `packing`
    is how closely the unwrapped pieces are fitted."""
    scene = bpy.context.scene
    _use_gpu(scene)
    scene.cycles.samples = samples
    # Each object is baked over the last, so margins must not meet.
    scene.render.bake.margin = 2
    used = {f.material_index for o in objects for f in o.data.polygons}
    shaders = {i: _bake_material(n, s, folder, reach) for i, (n, s) in enumerate(surfaces.items()) if i in used}
    bpy.ops.object.select_all(action="DESELECT")
    for index, obj in enumerate(objects):
        # Broken faces spoil how the islands are packed.
        obj.data.validate()
        obj.data.uv_layers.new(name="atlas")
        obj.data.uv_layers.active = obj.data.uv_layers["atlas"]
        obj.data.uv_layers["atlas"].active_render = True
        # Apart, so that one part does not shade another.
        obj.location.x = index * 50
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.0)
    bpy.ops.uv.average_islands_scale()
    if hidden:
        bpy.ops.object.mode_set(mode="OBJECT")
        for obj in objects:
            _tuck(obj.data, hidden)
        bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.uv.pack_islands(margin=2.5 / size, margin_method="ADD", shape_method=packing)
    bpy.ops.object.mode_set(mode="OBJECT")
    share = sum(_covered(obj.data) for obj in objects)
    assert share > 0.25, f"only {share:.0%} of the texture is used"
    # Only now, as unwrapping goes by the shape of a material's image.
    for obj in objects:
        for slot, (mat, *_) in shaders.items():
            obj.data.materials[slot] = mat

    baked = []
    for kind in ("color", "orm", "normal"):
        image = bpy.data.images.new(f"baked-{kind}", size, size)
        if kind != "color":
            image.colorspace_settings.name = "Non-Color"
        for mat, colour, orm in shaders.values():
            tree = mat.node_tree
            output = next(n for n in tree.nodes if n.type == "OUTPUT_MATERIAL")
            if kind == "normal":
                tree.links.new(tree.nodes["Principled BSDF"].outputs[0], output.inputs["Surface"])
            else:
                emit = tree.nodes.new("ShaderNodeEmission")
                tree.links.new(colour if kind == "color" else orm, emit.inputs["Color"])
                tree.links.new(emit.outputs[0], output.inputs["Surface"])
            target = tree.nodes.new("ShaderNodeTexImage")
            target.image = image
            tree.nodes.active = target
        bpy.ops.object.bake(type="NORMAL" if kind == "normal" else "EMIT", use_clear=False)
        image.pack()
        baked.append(image)
    final = _standard("baked", *baked)
    for obj in objects:
        obj.location.x = 0
        obj.data.uv_layers.remove(obj.data.uv_layers["tile"])
        if "harm" in obj.data.attributes:
            obj.data.attributes.remove(obj.data.attributes["harm"])
        obj.data.materials.clear()
        obj.data.materials.append(final)
        for face in obj.data.polygons:
            face.material_index = 0
        obj.select_set(False)
    return final
