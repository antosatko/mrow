"""The trailer's great foes and the fight: the dragon, the bird, and the end of manners."""

from cast import *
from hero import Hero
from meetings import NIGHT
from opening import land, near_and_far
from water import Water, drops, pour


def embers(name, points, rng, power=34.0):
    o = drops(name)
    o.data.materials.clear()
    o.data.materials.append(bpy.data.materials.get("ember") or material("ember", lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.34, 0.06), 1: power}).outputs[0]))
    pour(o, points, 0.003 + 0.011 * rng.random(len(points)) ** 3)
    return o


def blast(water, at, size, rng, age=0.22, light=60000):
    """An explosion caught `age` seconds in: fire, dark smoke, sparks."""
    at = np.array(at, float)
    n = 46
    d = rng.normal(0, 1, (n, 3)) * (1, 1, 0.8) + (0, 0, 0.6)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    reach = size * rng.random((n, 1)) ** 0.5
    water.puff(-age, at + d * reach * 0.55, d * size * 1.2, size * 0.28, size * 0.35, 2.0, 0.95, 1.0, glow=rng.uniform(0.25, 1.6, n))
    water.puff(-age, at + d * reach * 1.15 + (0, 0, size * 0.35), d * size, size * 0.30, size * 0.40, 2.0, 0.55, 1.6)
    s = rng.normal(0, 1, (260, 3)) + (0, 0, 0.7)
    s /= np.linalg.norm(s, axis=1, keepdims=True)
    embers("sparks", at + s * size * rng.uniform(0.5, 2.4, (260, 1)), rng)
    lamp("POINT", at + (0, 0, size * 0.3), light, (1.0, 0.46, 0.16), size * 0.5)


def steam(water, at, way, n, rng, size=0.7, solid=0.5, glow=0.0):
    k = rng.random((n, 1))
    water.puff(-2.0, np.array(at) + np.array(way) * k + rng.normal(0, 0.30, (n, 3)) * (0.3 + k), np.zeros((n, 3)), size * (0.4 + 1.6 * k[:, 0]), 0.0, 1.0, solid * (1 - 0.65 * k[:, 0]), 6.0, glow)


def dragon(shot):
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
    y = 11.2
    for name, long in (("armoured-engine", 17.2), ("armoured-turret-car", 14.8), ("armoured-assault-car", 14.8), ("armoured-turret-car-kv", 14.8)):
        car, parts = model(f"trains/{name}.glb", keep=("core-", "vent-"))
        place(car, (line, y + long / 2, -0.22), math.pi)
        for o in parts.values():
            glow_on(o, (1.0, 0.20, 0.03), 26.0)
        y += long
    for side in (-0.55, 0.55):
        lamp("SPOT", (line + side, 10.9, 1.35), 5200, (1.0, 0.40, 0.12), 0.10, (line + side * 3, -8, 0.0), 44, 0.8)
        lamp("POINT", (line + side * 3.6, 16, 1.2), 900, (1.0, 0.22, 0.04), 0.3)
    water = Water(7)
    for side in (-1, 1):
        steam(water, (line + side * 1.5, 12.0, 0.1), (side * 1.6, -2.6, 0.5), 46, rng, 0.42, 0.26, 0.004)
        steam(water, (line + side * 1.8, 18, 0.8), (side * 1.8, -1.5, 1.2), 26, rng, 0.45, 0.26, 0.010)
    steam(water, (line, 16, 4.3), (3.0, 16.0, 8.0), 110, rng, 1.15, 0.34, 0.006)
    water.throw(-0.1, np.array([[0, 0, -50.0]]), np.zeros((1, 3)), 0.01, 1.0)
    water.ready()
    hero = Hero(2, dirt=0.6)
    hero.body.location, hero.body.rotation_quaternion = (line + 1.75, 4.6, -0.52 + hero.STANDS), Euler((0, 0, 0.20)).to_quaternion()
    # Wires run from the dead clock along the platform's edge.
    clock, = props("station-clock")
    post = mesh("post", corner * (0.06, 0.06, 3.7) + (line + 4.6, 8.4, -0.3), box, m, smooth=False)
    again(clock, (line + 3.72, 8.4, 3.05), math.pi, 1.0)
    mesh("arm", corner * (0.55, 0.035, 0.06) + (line + 4.1, 8.4, 4.05 - 0.1), box, m, smooth=False)
    look((line - 1.5, -1.9, 0.30), (line + 0.95, 11, 1.95), 25, focus=12, stop=5.6)
    water.show(0.0, np.array(scene().camera.location))
    scene().view_settings.exposure = 0.95


def rain(rng, eye, n=26000, reach=26.0):
    """Falling rain round the camera, blurred by its fall."""
    o = drops("rain")
    p = rng.uniform(-1, 1, (n, 3)) * (reach, reach, 9) + np.array(eye) + (0, reach * 0.8, 3)
    long = 5
    streak = np.concatenate([p + np.array([0.05, 0.02, -0.34]) * k / long for k in range(long)])
    pour(o, streak, np.full(len(streak), 0.0021))
    return o


def bird(shot):
    """Rain, a cliff road, and a light from above that finds everything."""
    mood(sun=(0.5, 1.0, 0.5), sky={**NIGHT, "low": (rgba(0.045, 0.060, 0.085), rgba(0.11, 0.15, 0.20)), "clear": 0.40}, fog={"density": 0.0085, "height": 30.0, "gold": rgba(0.13, 0.18, 0.24), "cool": rgba(0.050, 0.070, 0.095), "bright": 0.4, "base": 0.42})
    sky()
    from spires import rock_material
    rng = np.random.default_rng(8)
    height = lambda x, y: 0.03 * fbm(np.c_[x, y, 0 * x] * 0.4, 3, 4) - 26 * np.clip((-x - 5) / 6, 0, 1) ** 0.8
    ground(height, 200, 0.9, soil=(0.030, 0.028, 0.028), cover=(0.022, 0.028, 0.012), wet=1.0, track=lambda x, y: 1.0 * (np.abs(x) < 4.6))
    # The cliff on the right, as a wall of the same rock as the Spires.
    y, z = np.meshgrid(np.linspace(-20, 120, 420), np.linspace(-1, 52, 190), indexing="ij")
    p = np.c_[0 * y.ravel(), y.ravel(), z.ravel()]
    out = 5.6 + 0.16 * p[:, 2] - 2.6 * fbm(p * (1, 0.09, 0.05), 4, 3) - 1.3 * fbm(p * (1, 0.30, 0.06), 4, 9, ridged=True) - 0.5 * fbm(p * 0.8, 4, 5)
    mesh("cliff", np.c_[out, p[:, 1], p[:, 2]], grid_faces(420, 190), rock_material())
    heli, _ = gunship()
    place(heli, (-6.4, 33, 13.2), math.pi - 0.30, 1.0, (0.16, -0.10))
    eye = Vector((-8.2, 25.6, 9.9))
    foot = Vector((0.6, 9.6, 0.2))
    beam(eye, foot, (foot - eye).length + 0.4, 2.7, (0.80, 0.90, 1.0), 3.2)
    lamp("SPOT", eye, 420000, (0.80, 0.90, 1.0), 0.15, foot, 17, 0.35)
    lamp("POINT", (-6.4, 30, 11.2), 700, (0.8, 0.9, 1.0), 0.4)
    lamp("POINT", (-9.2, 33, 13.6), 260, (1.0, 0.04, 0.02), 0.1)
    # The same mark, cut into the cliff's foot.
    stone, = props("rune-stone-3")
    again(stone, (4.5, 12.6, 0.4), 2.4, 1.5, (0.0, 0.08))
    hero = Hero(3, dirt=0.6)
    hero.body.location, hero.body.rotation_quaternion = (0.55, 9.2, 0.05 + hero.STANDS), Euler((0, 0, math.pi - 0.30)).to_quaternion()
    hero.mount.rotation_euler = (0, 0, 2.7)
    look((-1.7, 0.6, 0.62), (-1.0, 14, 3.5), 22, focus=8, stop=5.6)
    rain(rng, (-1.5, 1.3, 1.0))
    splash = drops("splashes")
    q = np.c_[rng.uniform(-6, 6, 5000), rng.uniform(2, 24, 5000), rng.uniform(0.02, 0.10, 5000)]
    pour(splash, q, np.full(5000, 0.004))
    on = hero.body.location
    pour(drops("mist-off-roof"), np.array(on) + rng.normal(0, 1, (2600, 3)) * (0.5, 0.9, 0.05) + (0, 0, 0.70), np.full(2600, 0.0016))
    scene().view_settings.exposure = 1.15


def fight(shot):
    """No more manners: it leaps through what is left of a raider."""
    mood(sun=(-0.35, 1.0, 0.10), fog={"density": 0.0070, "height": 12.0, "gold": rgba(1.0, 0.34, 0.10), "cool": rgba(0.13, 0.12, 0.17), "bright": 1.4, "base": 0.24},
         sky={"low": (rgba(0.16, 0.14, 0.20), rgba(1.2, 0.34, 0.10)), "high": (rgba(0.04, 0.045, 0.09), rgba(0.18, 0.13, 0.20)), "lit": (rgba(0.14, 0.09, 0.12), rgba(1.6, 0.36, 0.12)), "shade": (rgba(0.04, 0.035, 0.05), rgba(0.20, 0.07, 0.06)), "clear": 0.47, "sun": (6.0, (1.0, 0.42, 0.16))})
    sky()
    rng = np.random.default_rng(9)
    height = lambda x, y: 0.35 * fbm(np.c_[x, y, 0 * x] * 0.10, 4, 3) + 0.08 * fbm(np.c_[x, y, 0 * x] * 0.8, 3, 5) + 1.5 * np.exp(-((y - 15) / 3.0) ** 2) * np.exp(-((x - 0.6) / 3.4) ** 2)
    h = lambda x, y: float(height(np.array([float(x)]), np.array([float(y)]))[0])
    ground(height, 260, 1.0, soil=(0.075, 0.050, 0.034), cover=(0.050, 0.046, 0.018), wet=0.4, track=lambda x, y: 1.0 * (np.abs(x - 0.4) < 5))
    trees = props("tree-2", "tree-4", "dead_tree-1", "dead_tree-3")
    p = np.c_[rng.uniform(-130, 130, 460), rng.uniform(34, 190, 460)]
    scatter(trees, land(rng, p, height, lambda x, y: np.abs(x + 0.33 * y) > 7), 1.4, rng)
    tufts = [grass(f"burnt-{i}", np.random.default_rng(i), 0.34, 40, 0.28, low=(0.05, 0.04, 0.012), high=(0.30, 0.21, 0.07)) for i in range(2)]
    scatter(tufts, land(rng, near_and_far(rng, 26000, 70, 0.9), height, lambda x, y: np.abs(x - 0.4) > 3.6), 1.0, rng)
    water = Water(9)
    hero = Hero(4)
    hero.body.location = (0.45, 8.9, 2.35)
    hero.body.rotation_quaternion = Euler((0.05, 0.12, math.pi + 0.34)).to_quaternion()
    for hub, _, _ in hero.wheels:
        hub.location.z -= 0.10
    hero.mount.rotation_euler = (0, 0, 0.55)
    # Raiders: one in the air in pieces, two still coming.
    foe, body, spins, _ = truck()
    place(foe, (-4.7, 16.5, 2.5), 2.2, 1.0, (0.55, 0.95))
    for (hub, _), off in zip(spins[:2], ((-2.0, 1.1, 1.6), (0.9, 1.6, 2.2))):
        hub.location = Vector(hub.location) + Vector(off)
    blast(water, (-4.4, 17.6, 1.7), 3.0, rng)
    second, _, _, _ = buggy()
    place(second, (4.6, 17.5, h(4.6, 17.5)), math.pi - 0.5, 1.0, (0.0, 0.07))
    third, _, _, _ = rally()
    place(third, (6.9, 26, h(6.9, 26)), math.pi - 0.35)
    for o in (second, third):
        for side in (-0.5, 0.5):
            c = o.matrix_basis @ Vector((side, 1.85, 0.75))
            lamp("SPOT", c, 900, (1.0, 0.75, 0.45), 0.08, c + (Vector((0.5, 0, 0.6)) - c) * 0.6, 50, 0.8)
    # The dragon burns behind, the bird circles above.
    y = 0
    for k, name in enumerate(("armoured-turret-car", "armoured-engine", "armoured-assault-car")):
        car, _ = model(f"trains/{name}.glb")
        place(car, (-26 + 15.5 * k, 60 + 3 * k, h(-26 + 15.5 * k, 60) + 0.4), math.pi / 2 + 0.16 * (k - 1), 1.0, (0.0, 0.10 * (k - 1)))
    blast(water, (-14, 57, 4.5), 5.5, rng, 0.4, 160000)
    steam(water, (-14, 58, 5), (9, 14, 24), 70, rng, 4.0, 0.7)
    heli, _ = gunship()
    place(heli, (13.5, 46, 15.5), math.pi - 0.55, 1.0, (0.22, 0.20))
    beam(Vector((13.2, 41.5, 14.3)), Vector((5, 20, 0)), 28, 2.8, (0.85, 0.92, 1.0), 0.45)
    # Dirt off its wheels.
    n = 5200
    k = rng.random(n)
    water.throw(-0.35 * k - 0.05, np.c_[0.35 + rng.normal(0, 0.8, n), 10.5 + 4.0 * k, 2.2 - 0.9 * k], np.c_[rng.normal(0, 1.2, n), rng.uniform(-5, 1, n), rng.uniform(0, 3.4, n)], 0.004 + 0.022 * rng.random(n) ** 4, 1.0)
    water.puff(-0.4, np.c_[rng.normal(0.4, 1.0, 40), rng.uniform(11.5, 16, 40), rng.uniform(1.2, 2.4, 40)], rng.normal(0, 0.8, (40, 3)), 0.5, 0.9, 1.4, 0.24, 1.8)
    embers("embers", np.c_[rng.uniform(-9, 9, 420), rng.uniform(4, 28, 420), rng.uniform(0.2, 8, 420)], rng)
    water.ready()
    lamp("AREA", (2.6, 3.2, 0.5), 420, (1.0, 0.62, 0.36), 2.5, (0.4, 8.9, 2.3))
    look((1.7, 1.7, 0.75), (-0.55, 12.0, 2.75), 23, focus=7.0, stop=5.6)
    water.show(0.0, np.array(scene().camera.location))
    scene().view_settings.exposure = 0.9
