"""Grass, trees and litter, lighter with distance."""

import math

import bpy
import numpy as np

from stage import Graph, fbm, load, mesh_object, nodes, scene


def thinned(mesh, share):
    """A lighter copy for the distance: `share` of the leaves, each larger."""
    key = f"{mesh.name}-{share}"
    if key in bpy.data.meshes:
        return bpy.data.meshes[key]
    n = len(mesh.polygons)
    corner = np.empty(len(mesh.loops), np.int32)
    mesh.loops.foreach_get("vertex_index", corner)
    co = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", co)
    uv = np.empty(len(mesh.loops) * 2, np.float32)
    mesh.uv_layers[0].data.foreach_get("uv", uv)
    skin = np.empty(n, np.int32)
    mesh.polygons.foreach_get("material_index", skin)
    normal = np.empty(len(mesh.loops) * 3, np.float32)
    mesh.corner_normals.foreach_get("vector", normal)
    co, uv, corner, normal = co.reshape(-1, 3), uv.reshape(-1, 3, 2), corner.reshape(-1, 3), normal.reshape(-1, 3, 3)
    leaf = np.zeros(n, bool)
    for i, m in enumerate(mesh.materials):
        if "leaf" in m.name.lower() or "leaves" in m.name.lower() or len(mesh.materials) == 1:
            leaf |= skin == i
    # Triangles come in pairs that make one leaf card.
    pair = np.random.default_rng(3).uniform(0, 1, n // 2 + 1).repeat(2)[:n] < share
    keep = ~leaf | pair
    p = co[corner]
    grow = leaf & pair
    ids = np.flatnonzero(grow)
    group = ids // 2
    centre = np.zeros((n // 2 + 1, 3))
    np.add.at(centre, group, p[ids].mean(1) / 2)
    p[ids] = centre[group][:, None] + (p[ids] - centre[group][:, None]) * share**-0.42
    if share < 0.5 and (~leaf).any():
        # Trunks and branches lose most of their faces.
        o = mesh_object("bark", co, corner[~leaf])
        o.data.uv_layers.new(name="u").data.foreach_set("uv", uv[~leaf].ravel())
        cut = o.modifiers.new("cut", "DECIMATE")
        cut.ratio = share * 0.7
        low = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
        low.calc_loop_triangles()
        tri = np.empty(len(low.loop_triangles) * 3, np.int32)
        low.loop_triangles.foreach_get("loops", tri)
        rows = np.array([(*low.vertices[low.loops[i].vertex_index].co, *low.uv_layers[0].data[i].uv, *low.corner_normals[i].vector) for i in tri], np.float32).reshape(-1, 3, 8)
        bark = skin[~leaf][0]
        bpy.data.objects.remove(o)
        keep = keep & leaf
        p, uv = np.concatenate([p[keep], rows[:, :, :3]]), np.concatenate([uv[keep], rows[:, :, 3:5]])
        normal, skin = np.concatenate([normal[keep], rows[:, :, 5:]]), np.concatenate([skin[keep], np.full(len(rows), bark, np.int32)])
    else:
        p, uv, normal, skin = p[keep], uv[keep], normal[keep], skin[keep]
    o = mesh_object(key, p.reshape(-1, 3), np.arange(len(p) * 3).reshape(-1, 3))
    out = o.data
    bpy.data.objects.remove(o)
    out.name = key
    out.uv_layers.new(name="UVMap").data.foreach_set("uv", uv.ravel())
    for m in mesh.materials:
        out.materials.append(m)
    out.polygons.foreach_set("material_index", skin)
    out.normals_split_custom_set(normal.reshape(-1, 3))
    out.use_fake_user = True
    return out


def scatter(paths, points, turns, sizes, name="wood", sway=0.0, shadow=True, picks=None, thin=1.0):
    """Instances of models at `points` (n x 3), drawn from one object."""
    pool = bpy.data.collections.new(name)
    for i, path in enumerate(paths):
        if isinstance(path, bpy.types.Object):
            pool.objects.link(path)
            path.name = f"{name}{i:02}"
            continue
        parts = [o for o in load(path) if o.type == "MESH"]
        c = bpy.data.objects.new(f"{name}{i:02}", thinned(parts[0].data, thin) if thin < 1 else parts[0].data)
        pool.objects.link(c)
    points = np.asarray(points, np.float32).reshape(-1, 3)
    n = len(points)
    mesh = bpy.data.meshes.new(name)
    mesh.vertices.add(n)
    mesh.vertices.foreach_set("co", points.ravel())
    rng = np.random.default_rng(len(points))
    picks = rng.integers(0, len(paths), n) if picks is None else picks
    for key, kind, v in (("turn", "FLOAT", np.asarray(turns, np.float32)), ("size", "FLOAT", np.asarray(sizes, np.float32)), ("pick", "INT", np.asarray(picks, np.int32))):
        mesh.attributes.new(key, kind, "POINT").data.foreach_set("value", v)
    o = bpy.data.objects.new(name, mesh)
    scene().collection.objects.link(o)
    t = bpy.data.node_groups.new(name, "GeometryNodeTree")
    t.interface.new_socket("Geometry", in_out="INPUT", socket_type="NodeSocketGeometry")
    t.interface.new_socket("Geometry", in_out="OUTPUT", socket_type="NodeSocketGeometry")
    a, b = t.nodes.new("NodeGroupInput"), t.nodes.new("NodeGroupOutput")
    info = t.nodes.new("GeometryNodeCollectionInfo")
    info.inputs[0].default_value = pool
    info.inputs["Separate Children"].default_value = True
    info.inputs["Reset Children"].default_value = True
    on = t.nodes.new("GeometryNodeInstanceOnPoints")
    on.inputs["Pick Instance"].default_value = True

    def read(key, kind):
        x = t.nodes.new("GeometryNodeInputNamedAttribute")
        x.data_type = kind
        x.inputs[0].default_value = key
        return x.outputs[0]

    spin = t.nodes.new("ShaderNodeCombineXYZ")
    t.links.new(read("turn", "FLOAT"), spin.inputs[2])
    if sway:
        clock = t.nodes.new("GeometryNodeInputSceneTime")
        where = t.nodes.new("GeometryNodeInputPosition")
        drift = t.nodes.new("ShaderNodeCombineXYZ")
        pace = t.nodes.new("ShaderNodeMath")
        pace.operation = "MULTIPLY"
        pace.inputs[1].default_value = 3.2
        t.links.new(clock.outputs["Seconds"], pace.inputs[0])
        t.links.new(pace.outputs[0], drift.inputs[0])
        add = t.nodes.new("ShaderNodeVectorMath")
        t.links.new(where.outputs[0], add.inputs[0])
        t.links.new(drift.outputs[0], add.inputs[1])
        gust = t.nodes.new("ShaderNodeTexNoise")
        gust.inputs["Scale"].default_value = 0.28
        gust.inputs["Detail"].default_value = 1
        t.links.new(add.outputs[0], gust.inputs["Vector"])
        lean = t.nodes.new("ShaderNodeMath")
        lean.operation = "MULTIPLY_ADD"
        lean.inputs[1].default_value, lean.inputs[2].default_value = 2 * sway, -0.75 * sway
        t.links.new(gust.outputs[0], lean.inputs[0])
        t.links.new(lean.outputs[0], spin.inputs[0])
    for x, y in ((a.outputs[0], on.inputs["Points"]), (info.outputs[0], on.inputs["Instance"]), (read("pick", "INT"), on.inputs["Instance Index"]), (spin.outputs[0], on.inputs["Rotation"]), (read("size", "FLOAT"), on.inputs["Scale"]), (on.outputs[0], b.inputs[0])):
        t.links.new(x, y)
    m = o.modifiers.new("on", "NODES")
    m.node_group = t
    o.visible_shadow = shadow
    return o


def grass_material(green=(0.10, 0.16, 0.03), dry=(0.32, 0.26, 0.09), share=0.5):
    material = bpy.data.materials.new("blade")
    n, _ = nodes(material)
    g = Graph(material.node_tree)
    up = g.node("Attribute", attribute_name="up").outputs["Fac"]
    pos = g.node("NewGeometry").outputs["Position"]
    big = g.step(g.noise(g.vec("SCALE", pos, scale=0.06), 1.0, 4), 0.6 - share * 0.4, 0.8 - share * 0.4)
    own = g.node("ObjectInfo").outputs["Random"]
    colour = g.mix(g.math("ADD", big, g.math("MULTIPLY", g.math("SUBTRACT", own, 0.5), 0.7), clamp=True), green, dry)
    colour = g.mix(g.step(up, 0.0, 0.8), g.mix(1.0, colour, (0.18, 0.16, 0.14), "MULTIPLY"), colour)
    normal = g.vec("NORMALIZE", g.vec("ADD", (0, 0, 1.4), g.node("NewGeometry").outputs["Normal"]))
    front = g.node("BsdfDiffuse", {"Color": colour, "Normal": normal})
    through = g.node("BsdfTranslucent", {"Color": g.mix(1.0, colour, (1.5, 1.4, 0.7), "MULTIPLY"), "Normal": normal})
    out = next(x for x in n if x.type == "OUTPUT_MATERIAL")
    g.put(out.inputs[0], g.node("MixShader", {0: 0.45, 1: front, 2: through}))
    return material


def clump(material, blades, tall, spread, seed, wide=0.012, rough=False):
    """A tuft of bent blades."""
    rng = np.random.default_rng(seed)
    v, f, up = [], [], []
    for _ in range(blades):
        a, lean_way = rng.uniform(0, math.tau, 2)
        foot = np.array([math.cos(a), math.sin(a), 0]) * spread * rng.uniform(0, 1) ** 0.5
        h, bend, w = tall * rng.uniform(0.45, 1.0), rng.uniform(0.1, 0.55), wide * rng.uniform(0.7, 1.3)
        way = np.array([math.cos(lean_way), math.sin(lean_way), 0])
        side = np.array([-way[1], way[0], 0]) * w
        base = len(v)
        if rough:
            v += [foot - side, foot + side, foot + way * bend * h + np.array([0, 0, h * 0.96])]
            up += [0, 0, 1]
            f.append((base, base + 1, base + 2))
            continue
        for t, thin in ((0, 1.0), (0.45, 0.85), (0.8, 0.5)):
            p = foot + way * bend * h * t**1.8 + np.array([0, 0, h * t])
            v += [p - side * thin, p + side * thin]
            up += [t, t]
        v.append(foot + way * bend * h + np.array([0, 0, h * 0.96]))
        up.append(1.0)
        f += [(base, base + 1, base + 3), (base, base + 3, base + 2), (base + 2, base + 3, base + 5), (base + 2, base + 5, base + 4), (base + 4, base + 5, base + 6)]
    o = mesh_object("clump", v, f, material, False)
    o.data.attributes.new("up", "FLOAT", "POINT").data.foreach_set("value", np.array(up, np.float32))
    scene().collection.objects.unlink(o)
    return o


def meadow(height, eyes, looks, count=45000, keep=None, tall=0.42, green=(0.10, 0.16, 0.03), dry=(0.32, 0.26, 0.09), share=0.5, reach=75, fov=62, seed=5, sway=0.22, near=0.6, fine=13):
    """Grass where the camera passes, thinner and larger with distance."""
    rng = np.random.default_rng(seed)
    material = grass_material(green, dry, share)
    kinds = [clump(material, 26, tall, 0.22, 1), clump(material, 20, tall * 1.35, 0.17, 2), clump(material, 30, tall * 0.65, 0.28, 3), clump(material, 12, tall * 1.8, 0.12, 4, wide=0.008)]
    eyes, looks = np.asarray(eyes, float)[:, :2], np.asarray(looks, float)[:, :2]
    k = rng.integers(0, len(eyes), count)
    way = looks[k] - eyes[k]
    a = np.arctan2(way[:, 1], way[:, 0]) + np.radians(rng.uniform(-fov / 2, fov / 2, count))
    r = near + (reach - near) * rng.uniform(0, 1, count) ** 1.25
    x, y = eyes[k, 0] + np.cos(a) * r, eyes[k, 1] + np.sin(a) * r
    ok = np.ones(count, bool) if keep is None else keep(x, y)
    x, y, r = x[ok], y[ok], r[ok]
    size = rng.uniform(0.7, 1.25, len(x)) * (1 + r / reach * 1.1)
    size *= 0.75 + 0.5 * (fbm(x, y, 9, 2, 77) + 0.5)
    far = [clump(material, 11, tall * 1.05, 0.42, 5, 0.03, True), clump(material, 8, tall * 1.3, 0.38, 6, 0.026, True)]
    turns, size = rng.uniform(0, math.tau, len(x)), np.clip(size, 0.3, 3)
    at = np.stack([x, y, height(x, y) - 0.02], 1)
    # Distance to the nearest point the camera passes.
    path = eyes[:: max(len(eyes) // 24, 1)]
    gap = np.min(np.hypot(x[:, None] - path[None, :, 0], y[:, None] - path[None, :, 1]), 1)
    clear = gap > 1.1
    at, turns, size, gap = at[clear], turns[clear], size[clear], gap[clear]
    close = gap < fine
    scatter(kinds, at[close], turns[close], size[close], "grass", sway, False, rng.choice(4, close.sum(), p=(0.4, 0.25, 0.25, 0.1)))
    return scatter(far, at[~close], turns[~close], size[~close], "far-grass", sway, False)


def wood(paths, height, count, area, seed=1, size=(0.8, 1.4), keep=None, sink=0.08, sway=0.012, shadow=True, name="trees", clear=0.0, thin=1.0):
    """Trees or anything else scattered over `area` (x0, x1, y0, y1)."""
    rng = np.random.default_rng(seed)
    x, y = rng.uniform(area[0], area[1], count), rng.uniform(area[2], area[3], count)
    if keep is not None:
        ok = keep(x, y)
        x, y = x[ok], y[ok]
    if clear:
        kept = []
        for i in range(len(x)):
            if all((x[i] - x[j]) ** 2 + (y[i] - y[j]) ** 2 > clear**2 for j in kept[-600:]):
                kept.append(i)
        x, y = x[kept], y[kept]
    return scatter([p if "/" in p else f"props/{p}" for p in paths], np.stack([x, y, height(x, y) - sink], 1), rng.uniform(0, math.tau, len(x)), rng.uniform(*size, len(x)), name, sway, shadow, None, thin)
