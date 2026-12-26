"""Ready-made things for the trailer's sets: the game's models whole, scattered plants and ground."""

from stage import *


def model(path, keep=(), skip=()):
    """The model at `path` as one mesh object, in the air of the scene. Nodes
    whose names start with one of `keep` stay objects of their own, its
    children; `skip` leaves nodes out. Gives the object and a dict of those."""
    parts = load(path)
    bpy.context.view_layer.update()
    meshes, kept = [], {}
    for o in parts:
        if o.type != "MESH" or any(o.name.startswith(k) for k in skip):
            continue
        world = o.matrix_world.copy()
        o.parent = None
        o.matrix_world = world
        name = next((k for k in keep if o.name.startswith(k)), None)
        if name:
            kept[o.name] = o
        else:
            meshes.append(o)
    for o in parts:
        if o not in meshes and o not in kept.values():
            bpy.data.objects.remove(o)
    for m in {m for o in [*meshes, *kept.values()] for m in o.data.materials if m}:
        in_fog(m)
    for o in meshes:
        o.data = o.data.copy()
        o.data.transform(o.matrix_world)
        o.matrix_world = Matrix.Identity(4)
    if len(meshes) > 1:
        with bpy.context.temp_override(active_object=meshes[0], selected_editable_objects=meshes):
            bpy.ops.object.join()
    whole = meshes[0]
    whole.name = Path(path).stem
    for o in kept.values():
        o.parent = whole
    return whole, kept


def place(o, at, yaw=0.0, size=1.0, tilt=(0, 0)):
    o.rotation_mode = "XYZ"
    o.location, o.rotation_euler, o.scale = at, (tilt[0], tilt[1], yaw), (size,) * 3
    return o


def again(o, at, yaw=0.0, size=1.0, tilt=(0, 0)):
    """Another of the same."""
    return place(link(o.copy()), at, yaw, size, tilt)


def scatter(kinds, at, size, rng, tilt=0.06):
    """Puts one of `kinds` at each point, turned at random, as instances on
    hidden faces: hundreds of thousands cost next to nothing."""
    at = np.asarray(at, float)
    size = np.broadcast_to(size, len(at))
    pick = rng.integers(0, len(kinds), len(at))
    for k, kind in enumerate(kinds):
        p, s = at[pick == k], size[pick == k]
        if not len(p):
            continue
        a = rng.uniform(0, 2 * np.pi, len(p))
        u = np.c_[np.cos(a), np.sin(a), rng.normal(0, tilt, len(p))]
        v = np.c_[-np.sin(a), np.cos(a), rng.normal(0, tilt, len(p))]
        corner = np.array([[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]])
        q = p[:, None] + s[:, None, None] * (u[:, None] * corner[None, :, :1] + v[:, None] * corner[None, :, 1:])
        field = mesh(f"field-{kind.name}", q.reshape(-1, 3), np.arange(len(p) * 4).reshape(-1, 4))
        field.instance_type, field.use_instance_faces_scale = "FACES", True
        field.show_instancer_for_render = field.show_instancer_for_viewport = False
        child = link(kind.copy())
        child.parent, child.matrix_world = field, Matrix.Identity(4)


def near_and_far(rng, n, reach, cone, eye=(0, 0)):
    """Points in front of the camera, thick near it and thin far off."""
    r = reach * rng.random(n) ** 1.7 + 0.5
    a = rng.uniform(-cone, cone, n)
    return np.c_[eye[0] + r * np.sin(a), eye[1] + r * np.cos(a)]


def land(rng, points, height, keep=None):
    if keep is not None:
        points = points[keep(points[:, 0], points[:, 1])]
    return np.c_[points, height(points[:, 0], points[:, 1])]


def store(o):
    """Takes a model off the set but keeps it for `scatter` and `again`."""
    for c in list(o.users_collection):
        c.objects.unlink(o)
    return o


def props(*names):
    return [store(model(f"props/{n}.glb")[0]) for n in names]


def grass(name, rng, height=0.5, blades=46, spread=0.30, low=(0.030, 0.060, 0.010), high=(0.20, 0.26, 0.055), ears=0.0):
    """A tuft of bent blades; `ears` makes it corn."""
    v, f, tip = [], [], []
    for _ in range(blades):
        a, r = rng.uniform(0, 6.28), spread * math.sqrt(rng.random())
        foot = np.array([math.cos(a) * r, math.sin(a) * r, 0])
        way = rng.uniform(0, 6.28)
        d, side = np.array([math.cos(way), math.sin(way), 0]), np.array([-math.sin(way), math.cos(way), 0])
        tall, bend = height * rng.uniform(0.55, 1.15), rng.uniform(0.05, 0.55 - 0.35 * bool(ears)) * height
        n, wide = len(v), 0.006 + 0.004 * height
        for k in (0, 0.35, 0.7, 1.0):
            c = foot + d * bend * k * k + np.array([0, 0, tall * k])
            w = wide * (1 - k) ** 0.6 + ears * 0.0045 * (k > 0.6) + 0.0006
            v += [c - side * w, c + side * w]
            tip += [k, k]
        f += [[n + 2 * i, n + 2 * i + 1, n + 2 * i + 3, n + 2 * i + 2] for i in range(3)]

    def build(n):
        k = n.add("ShaderNodeAttribute", attribute_name="tip").outputs["Fac"]
        each = n.add("ShaderNodeObjectInfo").outputs["Random"]
        colour = n.mix(k, rgba(*low), rgba(*high))
        colour = n.mix(n.math("MULTIPLY", each, 0.45), colour, rgba(high[0] * 1.15, high[1] * 0.85, high[2] * 0.7))
        front = n.add("ShaderNodeBsdfPrincipled", {"Base Color": colour, "Roughness": 0.45})
        through = n.add("ShaderNodeBsdfTranslucent", {0: colour})
        both = n.add("ShaderNodeMixShader", {0: 0.45})
        n.set(both.inputs[1], front.outputs[0])
        n.set(both.inputs[2], through.outputs[0])
        return both.outputs[0]

    o = mesh(name, v, f, material(name, build))
    o.data.attributes.new("tip", "FLOAT", "POINT").data.foreach_set("value", np.array(tip, np.float32))
    return store(o)


def flower(name, rng, colour, heart, petals=5, size=0.045, height=0.42):
    """A few flowers on thin stems, their petals cupped."""
    v, f, part = [], [], []
    for _ in range(4):
        foot = np.array([*rng.normal(0, 0.12, 2), 0.0])
        top = foot + np.array([*rng.normal(0, 0.05, 2), height * rng.uniform(0.75, 1.15)])
        n = len(v)
        v += [foot + (-0.002, 0, 0), foot + (0.002, 0, 0), top + (0.002, 0, 0), top + (-0.002, 0, 0)]
        f.append([n, n + 1, n + 2, n + 3])
        part += [0.0] * 4
        lean = np.array(Euler((rng.normal(0, 0.35), rng.normal(0, 0.35), 0)).to_matrix())
        for ring, (long, up, tone) in enumerate(((size, 0.35, 1.0), (size * 0.28, 0.5, 0.5))):
            for k in range(petals):
                a = 6.283 * (k + 0.5 * ring) / petals
                d, s = np.array([math.cos(a), math.sin(a), 0]), np.array([-math.sin(a), math.cos(a), 0])
                w = long * 2.6 / petals
                n = len(v)
                for along, wide in ((0.05, 0.25), (0.6, 1.0), (1.0, 0.62)):
                    c = d * long * along + np.array([0, 0, long * up * along**2 + 0.004 * ring])
                    v += [top + lean @ (c - s * w * wide), top + lean @ (c + s * w * wide)]
                    part += [tone] * 2
                f += [[n, n + 1, n + 3, n + 2], [n + 2, n + 3, n + 5, n + 4]]

    def build(n):
        tone = n.add("ShaderNodeAttribute", attribute_name="tip").outputs["Fac"]
        shade = n.mix(n.ramp(tone, 0.7, 0.8), n.mix(n.ramp(tone, 0.2, 0.3), rgba(0.05, 0.10, 0.02), rgba(*heart)), rgba(*colour))
        front, through = n.add("ShaderNodeBsdfDiffuse", {0: shade}), n.add("ShaderNodeBsdfTranslucent", {0: shade})
        both = n.add("ShaderNodeMixShader", {0: 0.55})
        n.set(both.inputs[1], front.outputs[0])
        n.set(both.inputs[2], through.outputs[0])
        return both.outputs[0]

    o = mesh(name, v, f, material(name, build))
    o.data.attributes.new("tip", "FLOAT", "POINT").data.foreach_set("value", np.array(part, np.float32))
    return store(o)


def ground(height, size=400.0, step=1.0, soil=(0.050, 0.036, 0.022), cover=(0.045, 0.060, 0.016), wet=0.0, track=None):
    """Land where `height(x, y)` gives the ground. `track(x, y)`, from 0 to 1, is
    where wheels have worn it to soil; `wet` makes puddles of the low spots."""
    a = np.arange(-size, size + step, step)
    # Finer where the camera is, coarser far away.
    a = np.sign(a) * (np.abs(a) / size) ** 1.7 * size
    x, y = np.meshgrid(a, a, indexing="ij")
    z = height(x.ravel(), y.ravel())

    def build(n):
        at = n.add("ShaderNodeNewGeometry").outputs["Position"]
        worn = n.add("ShaderNodeAttribute", attribute_name="worn").outputs["Fac"]
        big, fine = n.noise(at, 0.35, 6.0), n.noise(at, 5.0, 9.0, 0.68)
        bare = n.mix(fine, rgba(*(c * 0.5 for c in soil)), rgba(*(c * 1.7 for c in soil)))
        green = n.mix(big, rgba(*(c * 0.6 for c in cover)), rgba(*(c * 1.5 for c in cover)))
        colour = n.mix(n.ramp(n.math("ADD", worn, n.math("MULTIPLY", n.math("SUBTRACT", fine, 0.5), 0.5)), 0.35, 0.6), green, bare)
        pool = n.math("MULTIPLY", n.ramp(big, 0.52, 0.60), wet)
        colour = n.mix(n.math("MULTIPLY", pool, 0.7), colour, rgba(0.010, 0.009, 0.008))
        rough = n.math("SUBTRACT", 0.88 - 0.35 * wet, n.math("MULTIPLY", pool, 0.50))
        bump = n.add("ShaderNodeBump", {"Height": n.math("MULTIPLY", fine, n.math("SUBTRACT", 1.0, pool)), "Strength": 0.8, "Distance": 0.08})
        return n.add("ShaderNodeBsdfPrincipled", {"Base Color": colour, "Roughness": rough, "Normal": bump}).outputs[0]

    o = mesh("ground", np.c_[x.ravel(), y.ravel(), z], grid_faces(len(a), len(a)), material("ground", build))
    worn = track(x.ravel(), y.ravel()) if track else np.zeros(x.size)
    o.data.attributes.new("worn", "FLOAT", "POINT").data.foreach_set("value", worn.astype(np.float32))
    return o


def look(at, target, lens=35.0, focus=None, stop=4.0, roll=0.0):
    """Stands the camera at `at`, looking at `target`."""
    camera = scene().camera
    if not camera:
        camera = scene().camera = link(bpy.data.objects.new("camera", bpy.data.cameras.new("camera")))
        camera.data.clip_end, camera.data.clip_start = 20000, 0.04
        camera.rotation_mode = "QUATERNION"
    q = (Vector(target) - Vector(at)).to_track_quat("-Z", "Y") @ Euler((0, 0, roll)).to_quaternion()
    camera.location, camera.rotation_quaternion, camera.data.lens = at, q, lens
    camera.data.dof.use_dof = focus is not None
    if focus is not None:
        camera.data.dof.focus_distance, camera.data.dof.aperture_fstop = focus, stop
    return camera


def lamp(kind, at, power, colour, size=0.2, target=None, spot=None, blend=0.5):
    data = bpy.data.lights.new("lamp", kind)
    data.energy, data.color = power, colour
    if kind == "AREA":
        data.size = size
    else:
        data.shadow_soft_size = size
    if spot:
        data.spot_size, data.spot_blend = math.radians(spot), blend
    o = link(bpy.data.objects.new("lamp", data))
    o.location = at
    if target is not None:
        o.rotation_euler = (Vector(target) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    return o


def beam(at, target, far, wide, colour, power):
    """A shaft of light seen in the air: a cone that glows, thin at its rim."""
    a = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    k = np.linspace(0, 1, 24)
    v = np.array([[math.cos(t) * (0.25 + wide * j), math.sin(t) * (0.25 + wide * j), -far * j] for j in k for t in a])

    def build(n):
        share = n.add("ShaderNodeAttribute", attribute_name="along").outputs["Fac"]
        geometry = n.add("ShaderNodeNewGeometry")
        facing = n.math("ABSOLUTE", n.vec("DOT_PRODUCT", geometry.outputs["Normal"], geometry.outputs["Incoming"], out=1))
        dust = n.noise(geometry.outputs["Position"], 0.12, 5.0)
        shine = n.math("MULTIPLY", n.math("POWER", facing, 2.2), n.math("POWER", n.math("SUBTRACT", 1.0, share), 1.6))
        shine = n.math("MULTIPLY", shine, n.math("MULTIPLY", n.math("ADD", 0.35, dust), power))
        both = n.add("ShaderNodeAddShader")
        n.set(both.inputs[0], n.add("ShaderNodeBsdfTransparent").outputs[0])
        n.set(both.inputs[1], n.add("ShaderNodeEmission", {0: rgba(*colour), 1: shine}).outputs[0])
        return both.outputs[0]

    m = material("beam", build, fog=False)
    m.cycles.emission_sampling = "NONE"
    o = mesh("beam", v, grid_faces(len(k), len(a), wrap=True), m)
    o.data.attributes.new("along", "FLOAT", "POINT").data.foreach_set("value", np.repeat(k, len(a)).astype(np.float32))
    o.visible_shadow = False
    o.location = at
    o.rotation_euler = (Vector(target) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    return o
