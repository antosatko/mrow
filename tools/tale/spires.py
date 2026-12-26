"""The Spires for the trailer: the sea road, its walls and lanterns, rock pillars, falls, pines and the sea."""

from stage import *

DECK = 3.2  # The road above the sea.
HALF = 3.9  # Half the road's width.
RNG = np.random.default_rng(7)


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


def spires(gate=True):
    """The gate the road goes through, its neighbours, and shapes far out."""
    crowns = []
    near = [  # Along the road, to the right, radius, height
        (292, 31, 21, 118), (318, -43, 24, 142), (246, -52, 13, 64), (228, 58, 15, 78), (372, 76, 22, 104),
        (405, -40, 19, 128), (276, 84, 20, 96), (300, -96, 26, 112), (196, -88, 11, 46), (455, 112, 26, 150), (470, -78, 28, 122),
    ]
    for i, (s, side, radius, height) in enumerate(near if gate else ()):
        x, y, _ = road(s, side)
        crowns.append(spire((x, y), radius, height, i + 1, 1.5 if i < 2 else 1.1)[1])
    rng = np.random.default_rng(21)
    placed = 0
    while placed < 46:
        x, y = rng.uniform(-900, 760), rng.uniform(330, 1500)
        if min(math.hypot(x - a, y - b) for a, b in zip(*road(np.arange(200, 740, 20.0))[:2])) < 95:
            continue
        # Room for the title.
        if not gate and abs(x + 14) < 60 + 0.30 * y and y < 560:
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
