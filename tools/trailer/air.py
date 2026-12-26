"""Sky, sun, lamps, fog, water and the camera."""

import math

import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

from stage import FPS, Graph, bake, curve, mesh_object, nodes, scene, wobble


def light(kind, at=(0, 0, 0), to=None, power=100, colour=(1, 1, 1), size=1.0, angle=50, shadow=True, volume=1.0):
    data = bpy.data.lights.new(kind, kind)
    data.energy, data.color = power, colour
    if kind == "AREA":
        data.size = size
    elif kind == "SUN":
        data.angle = math.radians(size)
    else:
        data.shadow_soft_size = size
    if kind == "SPOT":
        data.spot_size, data.spot_blend = math.radians(angle), 0.7
    data.use_shadow = shadow
    data.volume_factor = volume
    o = bpy.data.objects.new(kind, data)
    scene().collection.objects.link(o)
    o.rotation_mode = "QUATERNION"
    o.location = at
    if to is not None:
        o.rotation_quaternion = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y")
    return o


def sun(direction, power=4.0, colour=(1, 0.8, 0.6), size=0.6):
    """`direction` points to the sun."""
    o = light("SUN", (0, 0, 0), -Vector(direction), power, colour, size)
    o.data.shadow_maximum_resolution = 0.004
    return o


def sky(horizon, zenith, towards, glow=(1.6, 0.9, 0.45), cloud=(1.0, 0.7, 0.5), shade=(0.25, 0.25, 0.33), cover=0.5, strength=1.0, scale=1.0, disc=0.0, drift=(0.02, 0.01), haze=0.0, seed=0.0, ground=(0.08, 0.07, 0.05), tight=6.0):
    """A graded sky with lit drifts of cloud that move."""
    world = bpy.data.worlds.new("sky")
    scene().world = world
    world.use_nodes = True
    world.sun_threshold = 0
    g = Graph(world.node_tree)
    out = next((x for x in g.n if x.type == "OUTPUT_WORLD"), None) or g.node("OutputWorld")
    back = next((x for x in g.n if x.type == "BACKGROUND"), None) or g.node("Background")
    g.l.new(back.outputs[0], out.inputs[0])
    back.inputs[1].default_value = strength
    way = g.node("TexCoord").outputs["Generated"]
    z = g.node("SeparateXYZ", {0: way}).outputs[2]
    aim = Vector(towards).normalized()
    near = g.math("MAXIMUM", g.vec("DOT_PRODUCT", way, tuple(aim)), 0.0)
    blue = g.math("POWER", g.math("MAXIMUM", z, 0.0), 0.5)
    colour = g.mix(g.step(blue, 0.0, 0.85), horizon, zenith)
    low = g.math("POWER", g.math("SUBTRACT", 1.0, g.math("MAXIMUM", z, 0.0)), 5.0)
    colour = g.mix(g.math("MULTIPLY", g.math("POWER", near, tight), g.math("MULTIPLY_ADD", low, 0.65, 0.35)), colour, glow)
    if cover:
        flat = g.vec("SCALE", way, scale=g.math("DIVIDE", 1.0, g.math("ADD", g.math("MAXIMUM", z, 0.0), 0.12)))
        move = g.node("CombineXYZ", {2: seed})
        moved = g.vec("ADD", flat, move)
        world["drift"] = drift
        for i in (0, 1):
            f = move.inputs[i].driver_add("default_value").driver
            f.expression = f"frame*{drift[i] / FPS}"
        bend = g.vec("SCALE", tuple((aim.x * 0.12, aim.y * 0.12, 0)), scale=1.0)
        d = g.noise(moved, 0.85 * scale, 10, 0.58)
        e = g.noise(g.vec("ADD", moved, bend), 0.85 * scale, 5, 0.55)
        thick = g.step(d, 0.62 - 0.3 * cover, 0.80 - 0.3 * cover)
        lit = g.step(g.math("SUBTRACT", d, e), -0.03, 0.08)
        bright = g.mix(g.math("POWER", near, 3.0), cloud, tuple(min(c * 1.7, 6) for c in glow))
        tone = g.mix(lit, shade, bright)
        fade = g.step(z, 0.015, 0.16)
        colour = g.mix(g.math("MULTIPLY", thick, g.math("MULTIPLY", fade, 0.93)), colour, tone)
    if disc:
        colour = g.mix(g.step(near, 0.99975, 0.99992), colour, tuple(c * disc for c in glow))
    colour = g.mix(g.step(z, 0.0, -0.05), colour, ground)
    g.put(back.inputs[0], colour)
    return world


def fog(density, colour=(1, 0.95, 0.9), top=25.0, base=0.0, end=600.0, near=0.5, patch=0.0, ambient=0.0, tint=(0.5, 0.6, 0.7)):
    """Air that thickens towards the ground."""
    material = bpy.data.materials.new("air")
    n, _ = nodes(material)
    g = Graph(material.node_tree)
    n.remove(n["Principled BSDF"])
    out = next(x for x in n if x.type == "OUTPUT_MATERIAL")
    # A world volume would swallow the sun, so the air is a box.
    r, z0, z1 = end * 1.02, base - 90, base + top * 5
    v = [(x, y, z) for z in (z0, z1) for x, y in ((-r, -r), (r, -r), (r, r), (-r, r))]
    mesh_object("air", v, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], material, False)
    pos = g.node("NewGeometry").outputs["Position"]
    z = g.node("SeparateXYZ", {0: pos}).outputs[2]
    fall = g.math("EXPONENT", g.math("MULTIPLY", g.math("MAXIMUM", g.math("SUBTRACT", z, base), 0.0), -1 / top))
    amount = g.math("MULTIPLY", fall, density)
    if patch:
        lumps = g.step(g.noise(g.vec("MULTIPLY", pos, (0.05, 0.05, 0.12)), 1.0, 3), 0.4, 0.65, 1 - patch, 1 + patch)
        amount = g.math("MULTIPLY", amount, lumps)
    v = g.node("VolumePrincipled", {"Color": (*colour, 1), "Density": amount, "Anisotropy": 0.45})
    if ambient:
        v.inputs["Emission Color"].default_value = (*tint, 1)
        g.put(v.inputs["Emission Strength"], g.math("MULTIPLY", amount, ambient))
    g.l.new(v.outputs[0], out.inputs[1])
    e = scene().eevee
    e.use_volume_custom_range = True
    e.volumetric_start, e.volumetric_end = near, end
    e.volumetric_sample_distribution = 0.85


def camera(at, to, lens=35, shake=0.0, roll=None, focus=None, stop=2.8, seed=1, quick=1.6, cuts=()):
    """A camera whose place, target and lens are given for every frame.
    `cuts` are the indexes where it jumps, which must not blur."""
    data = bpy.data.cameras.new("camera")
    data.clip_start, data.clip_end, data.sensor_width = 0.08, 6000, 36
    o = bpy.data.objects.new("camera", data)
    scene().collection.objects.link(o)
    scene().camera = o
    mats = []
    for i, (a, b) in enumerate(zip(at, to)):
        t = i / FPS
        q = (Vector(b) - Vector(a)).to_track_quat("-Z", "Y")
        amount = shake[i] if hasattr(shake, "__len__") else shake
        jolt = Quaternion((1, 0, 0), math.radians(amount * wobble(t, seed, quick * 2))) @ Quaternion((0, 1, 0), math.radians(amount * wobble(t, seed + 1, quick * 2))) @ Quaternion((0, 0, 1), math.radians(amount * 0.6 * wobble(t, seed + 2, quick * 2) + (0 if roll is None else roll[i])))
        mats.append(Matrix.LocRotScale(Vector(a), q @ jolt, Vector((1, 1, 1))))
    bake(o, mats)
    if hasattr(lens, "__len__"):
        curve(data, "lens", lens)
    else:
        data.lens = lens
    if focus is not None:
        data.dof.use_dof, data.dof.aperture_fstop = True, stop
        if hasattr(focus, "__len__"):
            curve(data, "dof.focus_distance", focus)
        else:
            data.dof.focus_distance = focus
    for owner in (o, data) if cuts else ():
        for f in owner.animation_data.action.layers[0].strips[0].channelbags[0].fcurves if owner.animation_data else ():
            for i in cuts:
                f.keyframe_points[i - 1].interpolation = "CONSTANT"
    return o, mats


def sea(size=700, waves=2.2, choppy=1.1, wind=14, seed=3, colour=(0.006, 0.022, 0.028), foam=0.35, tiles=3, at=(0, 0), speed=1.0, resolution=11, edge=(0.35, 0.95)):
    """A running sea."""
    material = bpy.data.materials.new("sea")
    n, _ = nodes(material)
    g = Graph(material.node_tree)
    p = n["Principled BSDF"]
    pos = g.node("TexCoord").outputs["Object"]
    white = g.node("Attribute", attribute_name="foam").outputs["Fac"]
    broken = g.step(g.math("ADD", white, g.math("MULTIPLY", g.math("SUBTRACT", g.noise(pos, 0.9, 8, 0.7), 0.5), 1.4)), *edge)
    g.put(p.inputs["Base Color"], g.mix(broken, colour, (0.62, 0.68, 0.7)))
    g.put(p.inputs["Roughness"], g.math("MULTIPLY_ADD", broken, 0.6, 0.09))
    p.inputs["IOR"].default_value = 1.33
    g.put(p.inputs["Normal"], g.node("Bump", {"Strength": 0.55, "Distance": 0.12, "Height": g.noise(pos, 1.1, 6, 0.6)}))
    o = mesh_object("sea", [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)], [(0, 1, 2, 3)], material)
    m = o.modifiers.new("ocean", "OCEAN")
    m.geometry_mode = "GENERATE"
    m.repeat_x = m.repeat_y = tiles
    m.spatial_size = int(size / tiles)
    m.size = 1.0
    m.resolution = m.viewport_resolution = resolution
    m.wave_scale, m.choppiness, m.wind_velocity, m.random_seed = waves, choppy, wind, seed
    m.wave_scale_min = 0.05
    m.use_foam, m.foam_layer_name, m.foam_coverage = True, "foam", foam
    curve(o, 'modifiers["ocean"].time', np.arange(600) / FPS * speed)
    o.location = (at[0] - size / 2 + size / tiles / 2, at[1] - size / 2 + size / tiles / 2, 0)
    return o


def pool(level, half=120, at=(0, 0), colour=(0.01, 0.014, 0.009), ripple=0.25, scale=1.0):
    """Still water."""
    material = bpy.data.materials.new("pool")
    n, _ = nodes(material)
    g = Graph(material.node_tree)
    p = n["Principled BSDF"]
    p.inputs["Base Color"].default_value = (*colour, 1)
    p.inputs["Roughness"].default_value = 0.05
    move = g.node("CombineXYZ")
    move.inputs[0].driver_add("default_value").driver.expression = f"frame*{0.25 / FPS}"
    pos = g.vec("ADD", g.node("TexCoord").outputs["Object"], move)
    g.put(p.inputs["Normal"], g.node("Bump", {"Strength": ripple, "Distance": 0.05, "Height": g.noise(pos, scale, 4)}))
    x, y = at
    return mesh_object("pool", [(x - half, y - half, level), (x + half, y - half, level), (x + half, y + half, level), (x - half, y + half, level)], [(0, 1, 2, 3)], material)
