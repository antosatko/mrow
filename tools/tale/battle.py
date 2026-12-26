"""The trailer's great foes and the fight: the dragon, the bird, and the end of manners."""

from cast import *
from take import *
from meetings import NIGHT
from opening import land, near_and_far
from water import Water, drops, pour


def embers(name, points, rng, power=34.0):
    o = drops(name)
    o.data.materials.clear()
    o.data.materials.append(bpy.data.materials.get("ember") or material("ember", lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.34, 0.06), 1: power}).outputs[0]))
    pour(o, points, 0.003 + 0.011 * rng.random(len(points)) ** 3)
    return o


def blast(take, water, at, size, rng, when, light=60000, ride=(0, 0, 0)):
    """An explosion at `when`: fire, dark smoke that hangs, sparks that fall. What
    blows up may be moving, `ride` metres a second."""
    at, ride = np.array(at, float), np.array(ride, float)
    n = 60
    d = rng.normal(0, 1, (n, 3)) * (1, 1, 0.8) + (0, 0, 0.6)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    fast = rng.random((n, 1)) ** 0.5
    water.puff(when + rng.random(n) * 0.05, at + d * size * 0.12, ride * 0.6 + d * fast * size * 4.2, size * 0.20, size * 0.42, 3.2, 0.95, rng.uniform(0.35, 0.9, n), glow=rng.uniform(0.4, 2.0, n))
    water.puff(when + 0.05 + rng.random(n) * 0.2, at + d * size * 0.2, ride * 0.4 + d * fast * size * 3.6 + (0, 0, size * 0.5), size * 0.22, size * 0.55, 2.4, 0.42, rng.uniform(1.6, 3.4, n))
    s = rng.normal(0, 1, (420, 3)) + (0, 0, 0.7)
    s /= np.linalg.norm(s, axis=1, keepdims=True)
    sparks(take, at, ride * 0.7 + s * size * rng.uniform(1.5, 8.5, (420, 1)), rng, when)
    take.flash(at + (0, 0, size * 0.3), light, (1.0, 0.46, 0.16), when, 0.9, size * 0.5)


def sparks(take, at, velocity, rng, when):
    """Burning bits that fly from `at` and go out."""
    o = embers("sparks", np.zeros((1, 3)), rng)
    n = len(velocity)
    size, life, k = 0.004 + 0.012 * rng.random(n) ** 3, rng.uniform(0.4, 1.8, n), 1.3

    def fly(t, eye):
        age = t - when
        on = (age > 0) & (age < life)
        if age <= 0 or not on.any():
            return pour(o, np.array([[0, 0, -90.0]]), np.array([0.001]))
        fall = np.array([0, 0, -9.81 / k])
        fade = math.exp(-k * age)
        p = at + fall * age + (velocity - fall) * (1 - fade) / k
        pour(o, p[on], (size * (1 - age / life))[on], (fall + (velocity - fall) * fade)[on])

    take.each(fly)


def plume(water, where, rng, begin, end, each, way, size, grow, solid, life, glow=0.0, spread=0.3, drag=0.8):
    """Steam or smoke that streams from a place that moves, `each` puffs a second."""
    born = np.sort(rng.uniform(begin, end, int((end - begin) * each)))
    at = np.array([where(t) for t in born], float) + rng.normal(0, spread * 0.3, (len(born), 3))
    water.puff(born, at, np.array(way, float) + rng.normal(0, spread, (len(born), 3)) * (2.2, 2.2, 1.2), size * rng.uniform(0.6, 1.3, len(born)), grow * rng.uniform(0.6, 1.4, len(born)), drag, solid * rng.uniform(0.5, 1.2, len(born)), life * rng.uniform(0.6, 1.2, len(born)), glow)


def train(names, glow=(1.0, 0.20, 0.03)):
    """The armoured train as one thing: its nose at the origin, itself behind, +Y ahead."""
    root = link(bpy.data.objects.new("train", None))
    y = 0.0
    for name in names:
        long = 17.2 if "engine" in name else 14.8
        car, parts = model(f"trains/{name}.glb", keep=("core-", "vent-"))
        car.parent, car.location = root, (0, y - long / 2, 0)
        for o in parts.values():
            glow_on(o, glow, 26.0)
        y -= long
    return root


def dragon(take):
    """It breathes in the station, and the clock above it has stopped."""
    mood(sun=(-0.62, 1.0, 0.12), fog={"density": 0.0085, "height": 9.0, "gold": rgba(1.0, 0.40, 0.14), "cool": rgba(0.16, 0.15, 0.20), "bright": 1.35, "base": 0.24},
         sky={"low": (rgba(0.20, 0.18, 0.24), rgba(1.3, 0.42, 0.14)), "high": (rgba(0.05, 0.06, 0.12), rgba(0.20, 0.17, 0.26)), "lit": (rgba(0.16, 0.12, 0.16), rgba(1.6, 0.42, 0.16)), "shade": (rgba(0.05, 0.045, 0.07), rgba(0.24, 0.09, 0.08)), "clear": 0.44, "sun": (7.0, (1.0, 0.45, 0.18))})
    sky()
    rng = np.random.default_rng(7)
    ground(lambda x, y: -0.65 + 0.05 * fbm(np.c_[x, y, 0 * x] * 0.5, 3, 4), 260, 1.5, soil=(0.06, 0.05, 0.045), cover=(0.040, 0.042, 0.020), wet=0.5, track=lambda x, y: 1.0 * (np.abs(x) < 5))
    # Along +Y: the model runs along X, its tracks on the far side of the house.
    station, kept = model("props/rail-station.glb")
    place(station, (0, 30, 0), math.pi / 2)
    m = material("steel", lambda n: n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(0.32, 0.27, 0.23), "Metallic": 1.0, "Roughness": 0.25}).outputs[0])
    wood = material("sleeper", lambda n: n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(0.035, 0.025, 0.018), "Roughness": 0.8}).outputs[0])
    corner = np.array([[a, b, c] for c in (0, 1) for b in (-1, 1) for a in (-1, 1)], float)
    box = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
    line = 0.0
    for side in (-0.72, 0.72):
        mesh("rail", corner * (0.035, 130, 0.14) + (line + side, 60, -0.36), box, m, smooth=False)
    tie = store(mesh("tie", corner * (0.12, 1.25, 0.14), box, wood, smooth=False))
    for k in range(260):
        again(tie, (line, -30 + 0.65 * k, -0.50), math.pi / 2)
    # It rolls in out of the sun and stops too near.
    front = lambda t: 11.4 + 34.0 * max(0.0, 1 - t / 5.2) ** 1.9
    beast = train(("armoured-engine", "armoured-turret-car", "armoured-assault-car", "armoured-turret-car-kv"))
    take.key(beast, lambda t: ((line, front(t), -0.22), Euler((0, 0, math.pi))))
    breath = lambda t: 0.55 + 0.45 * math.sin(t * 5.2 - 0.6 * math.sin(t * 2.6))
    # A fire under its brow, and one behind each side.
    maw = mesh("maw", corner * (0.62, 0.03, 0.20) + (0, 0.03, 1.02), box, material("maw-glow", lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.24, 0.04), 1: 40.0}).outputs[0]), smooth=False)
    maw.parent = beast
    mouth = next(n for n in maw.data.materials[0].node_tree.nodes if n.type == "EMISSION").inputs[1]
    take.value(mouth, "default_value", lambda t: 10 + 34 * breath(t), maw.data.materials[0].node_tree)
    for side in (-1, 1):
        l = lamp("SPOT", (side * 0.62, 0.25, 1.45), 9000, (1.0, 0.44, 0.14), 0.10, (side * 1.4, 22, 0.0), 40, 0.8)
        l.parent = beast
        l = lamp("POINT", (side * 1.15, 0.7, 0.45), 900, (1.0, 0.22, 0.04), 0.3)
        l.parent = beast
        take.value(l.data, "energy", lambda t: 1300 * breath(t))
    water = Water(7, floor=-5.0, rise=0.35)
    for side in (-1, 1):
        plume(water, lambda t: (line + side * 1.35, front(t) - 0.2, 0.25), rng, 0.0, 6.6, 26, (side * 2.6, -3.4, 0.3), 0.20, 1.5, 0.20, 1.7, 0.003, 0.35, 1.5)
        plume(water, lambda t: (line + side * 1.7, front(t) + 7, 0.7), rng, 0.0, 6.6, 16, (side * 2.0, -0.6, 0.8), 0.25, 1.5, 0.18, 2.0, 0.006, 0.4, 1.4)
    plume(water, lambda t: (line, front(t) + 4.6, 4.6), rng, -2.5, 6.6, 34, (0.6, 3.2, 4.2), 0.42, 2.6, 0.24, 3.4, 0.0, 0.5, 0.7)
    water.ready()
    hero = Hero(2, dirt=0.6)
    # The hero gives ground, a little at a time.
    back = lambda t: 5.4 - 1.5 * float(glide([(0, 0), (2.6, 0), (4.6, 1.0), (7, 1.05)], t)[0])
    rock = lambda t: 0.012 * math.sin(max(0, t - 2.6) * 6) * math.exp(-abs(t - 3.6))
    take.key(hero.body, lambda t: ((line + 1.75, back(t), -0.52 + hero.STANDS), Euler((0, 0, 0.20)).to_quaternion() @ Euler((rock(t), 0, 0)).to_quaternion()))
    for hub, spin, _ in hero.wheels:
        take.key(spin, lambda t: (spin.location.copy(), Euler((-(back(t) - 5.4) / hero.radius, 0, 0))))
    take.key(hero.mount, lambda t: (hero.mount.location.copy(), Euler((0, 0, glide([(0, -0.5), (1.6, -0.5), (2.4, 0.05), (7, 0.0)], t)[0]))))
    # Wires run from the dead clock along the platform's edge.
    clock, = props("station-clock")
    post = mesh("post", corner * (0.06, 0.06, 3.7) + (line + 4.6, 8.4, -0.3), box, m, smooth=False)
    again(clock, (line + 3.72, 8.4, 3.05), math.pi, 1.0)
    mesh("arm", corner * (0.55, 0.035, 0.06) + (line + 4.1, 8.4, 4.05 - 0.1), box, m, smooth=False)
    take.each(water.show)
    keys = [(0, line - 1.05, -2.6, 0.20, line + 1.35, 14, 1.75, 29, 9), (5.2, line - 1.5, -2.5, 0.10, line + 0.95, 11, 2.0, 25, 12), (6.6, line - 1.5, -2.4, 0.10, line + 0.9, 11, 2.05, 25, 12)]
    take.camera(lambda t: ((k := glide(keys, t))[:3], k[3:6], k[6], k[7]), shake=0.012, stop=5.6, jolts=[(5.2, 0.5)])
    scene().view_settings.exposure = 0.95


def rain(take, rng, n=15000, reach=17.0):
    """Falling rain in a box that goes with the camera."""
    o = drops("rain")
    # The night is too dark to light it: it has a little light of its own.
    o.data.materials.clear()
    o.data.materials.append(material("rain", lambda n: n.add("ShaderNodeEmission", {0: rgba(0.55, 0.68, 0.85), 1: 0.55}).outputs[0]))
    size = np.array([2 * reach, 2 * reach, 11.0])
    seat, fall = rng.random((n, 3)) * size, np.array([1.1, 0.5, -9.5])

    def falls(t, eye):
        # Each drop keeps its place in the world and comes round again.
        corner = np.array(eye) - size / 2 + (0, 0, 2.0)
        p = corner + (seat + fall * t - corner) % size
        p = p[np.linalg.norm(p - eye, axis=1) > 0.6]
        pour(o, p, np.full(len(p), 0.0042), np.tile(fall, (len(p), 1)))

    take.each(falls)


def bird(take):
    """Rain, a cliff road, and a light from above that finds everything."""
    mood(sun=(0.5, 1.0, 0.5), sky={**NIGHT, "low": (rgba(0.045, 0.060, 0.085), rgba(0.11, 0.15, 0.20)), "clear": 0.40}, fog={"density": 0.0085, "height": 30.0, "gold": rgba(0.13, 0.18, 0.24), "cool": rgba(0.050, 0.070, 0.095), "bright": 0.4, "base": 0.42})
    sky()
    from spires import rock_material
    rng = np.random.default_rng(8)
    height = lambda x, y: 0.03 * fbm(np.c_[x, y, 0 * x] * 0.4, 3, 4) - 26 * np.clip((-x - 5) / 6, 0, 1) ** 0.8
    ground(height, 240, 1.0, soil=(0.030, 0.028, 0.028), cover=(0.022, 0.028, 0.012), wet=1.0, track=lambda x, y: 1.0 * (np.abs(x) < 4.6))
    # The cliff on the right, as a wall of the same rock as the Spires.
    y, z = np.meshgrid(np.linspace(-20, 190, 620), np.linspace(-1, 52, 170), indexing="ij")
    p = np.c_[0 * y.ravel(), y.ravel(), z.ravel()]
    out = 5.6 + 0.16 * p[:, 2] - 1.9 * fbm(p * (1, 0.09, 0.05), 4, 3) - 0.6 * fbm(p * (1, 0.30, 0.06), 4, 9, ridged=True) - 0.5 * fbm(p * 0.8, 4, 5)
    mesh("cliff", np.c_[out, p[:, 1], p[:, 2]], grid_faces(620, 170), rock_material())
    hero = Hero(3, dirt=0.6)
    run = take.drive(hero, Run(lambda s: (0.45 + 0.35 * np.sin(s * 0.11), -s), height, lambda t: 14.5, -112.0, take.length))
    take.key(hero.mount, lambda t: (hero.mount.location.copy(), Euler((0, 0, glide([(0, 0.0), (3.6, 0.0), (5.2, 2.75), (7, 2.8)], t)[0]))))
    heli, blades = gunship()
    # It drops out of the cloud, finds the road, then the hero, and stays.
    offset = [(0, -13, 47, 27), (2.2, -7.5, 30, 15.5), (4.4, -6.2, 23, 12.6), (6.6, -5.6, 21, 11.8)]

    def hangs(t):
        at, _ = run.at(t)
        o = glide(offset, t)
        return Vector((o[0] + 0.5 * math.sin(t * 1.3), at.y + o[1], o[2] + 0.3 * math.sin(t * 1.9)))

    lean = lambda t: Euler((-0.20 + 0.03 * math.sin(t * 1.7), 0.05 * math.sin(t * 1.3), math.pi - 0.22))
    take.key(heli, lambda t: (hangs(t), lean(t)))
    for name, o in blades.items():
        rest = o.rotation_euler.copy()
        tail = name.startswith("tail")
        take.key(o, lambda t: (o.location.copy(), Euler((rest.x + (t * 61 if tail else 0), rest.y, rest.z + (0 if tail else t * 33)))))
    nose = lambda t: hangs(t) + lean(t).to_matrix() @ Vector((0, 6.6, -2.7))

    def seeks(t):
        at, _ = run.at(t)
        w = glide([(0, 6.0, 11.0), (1.5, 3.4, -9.0), (2.6, -2.2, 5.0), (3.5, 0.0, 0.3), (7, 0.0, 0.0)], t)
        return Vector((at.x + w[0], at.y + w[1], 0.3))

    cone = beam((0, 0, 0), (0, 1, 0), 26, 2.5, (0.80, 0.90, 1.0), 1.7)
    spot = lamp("SPOT", (0, 0, 0), 110000, (0.80, 0.90, 1.0), 0.15, (0, 1, 0), 16, 0.35)
    for o in (cone, spot):
        take.key(o, lambda t: (nose(t), (seeks(t) - nose(t)).to_track_quat("-Z", "Y")))
    lamp("POINT", (0, 5.5, -3.4), 700, (0.8, 0.9, 1.0), 0.4).parent = heli
    red = lamp("POINT", (-1.4, -1.0, -1.2), 260, (1.0, 0.04, 0.02), 0.1)
    red.parent = heli
    take.value(red.data, "energy", lambda t: 400.0 if (t * 1.4) % 1 < 0.15 else 0.0)
    # Lightning shows how large it is.
    sun = bpy.data.objects["sun"].data
    strike = lambda t: sum(a * math.exp(-(t - w) * 13) for w, a in ((1.55, 1.0), (1.72, 0.6), (4.85, 0.8)) if t >= w)
    take.value(sun, "energy", lambda t: 0.55 + 9.0 * strike(t))
    # The same mark, cut into the cliff's foot.
    stone, = props("rune-stone-3")
    for y_ in (47.0,):
        again(stone, (4.2, y_, 0.4), 2.4, 1.6, (0.0, 0.08))
    def film(t):
        at, _ = run.at(t)
        k = glide([(0, -1.6, -8.6, 0.62, 2.9), (3.2, -1.8, -8.0, 0.66, 3.7), (6.6, -1.9, -7.2, 0.72, 3.1)], t)
        return Vector((k[0], at.y + k[1], k[2])), Vector((-0.9, at.y + 5, k[3])), 22, 7.5

    take.camera(film, shake=0.020, stop=5.6, jolts=[(1.55, 0.5), (4.85, 0.5)])
    rain(take, rng)
    splash = drops("splashes")

    def splashes(t, eye):
        k = np.random.default_rng(int(t * 60))
        q = np.c_[k.uniform(-5, 5, 2600), eye[1] + k.uniform(1.5, 26, 2600), k.uniform(0.02, 0.09, 2600)]
        pour(splash, q, np.full(2600, 0.0032))

    take.each(splashes)
    scene().view_settings.exposure = 1.15
