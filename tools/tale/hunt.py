"""The trailer's first act: the hero is hunted, hides, and sees a light far out at sea."""

from battle import *

DOWN = lambda way: lambda s: (way(s), -s)


def headlamps(car, power=2600, nose=2.0, high=0.75):
    """Lamps for a car of the cast, and the glare one sees of them."""
    out = []
    for side in (-0.55, 0.55):
        l = lamp("SPOT", (side, nose, high), power, (1.0, 0.72, 0.40), 0.08, (side, nose + 12, 0.1), 52, 0.8)
        l.parent = car[0]
        box = mesh("lens", np.array([[a * 0.10 + side, nose - 0.12, b * 0.07 + high] for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]), [[0, 1, 2, 3]], bpy.data.materials.get("raider-lens") or material("raider-lens", lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.62, 0.28), 1: 30.0}).outputs[0]), smooth=False)
        box.parent = car[0]
        out.append(l)
    return out


def tracers(take, water, begin, end, origin, target, rng, each=11):
    """A machine gun on something that moves: rounds, their light, and where they strike."""
    for r in np.arange(begin, end, 1 / each):
        r = float(r + rng.uniform(-0.012, 0.012))
        a, b = np.array(origin(r)), np.array(target(r)) + rng.normal(0, 0.8, 3) * (1, 1, 0)
        d = (b - a) / np.linalg.norm(b - a)
        o = embers("tracer", np.zeros((1, 3)), rng, 60)
        far = np.linalg.norm(b - a)

        def flies(t, eye, o=o, a=a, d=d, r=r, far=far):
            k = np.linspace(0, 1.6, 22) + (t - r) * 170
            on = (k > 0) & (k < far) & (t > r - 0.02)
            pour(o, (a + d * k[:, None])[on] if on.any() else np.array([[0, 0, -90.0]]), np.full(max(1, on.sum()), 0.022))

        take.each(flies)
        take.flash(a, 900, (1.0, 0.62, 0.28), r, 0.05, 0.1, 0.01)
        when = r + far / 170
        water.throw(when, np.tile(b * (1, 1, 0) + (0, 0, 0.1), (110, 1)), rng.normal(0, 0.8, (110, 3)) + (0, 0, 4.6), 0.013, 1.0)
        water.puff(when, np.array([[b[0], b[1], 0.2]]), np.array([[0, 0, 2.2]]), 0.15, 0.8, 1.8, 0.30, 0.8)


def plain():
    dusk()
    rng = np.random.default_rng(31)
    height = lambda x, y: 0.16 * fbm(np.c_[x, y, 0 * x] * 0.16, 4, 3) + 0.05 * fbm(np.c_[x, y, 0 * x] * 0.7, 3, 6) + 1.0 * fbm(np.c_[x, y, 0 * x] * 0.03, 3, 7) * np.clip((np.abs(x) - 8) / 24, 0, 1)
    field(rng, height, 170, lambda x, y: True, 42000)
    return rng, height


def hunted(take):
    """No beginning: it is already running for its life."""
    rng, height = plain()
    water = Water(31, floor=0.02, rise=0.5)
    hero = Hero(0, dirt=0.45)
    path = lambda s: 0.6 + 1.9 * np.sin(s * 0.085)
    run = take.drive(hero, Run(DOWN(path), height, lambda t: 23.5 + 0.8 * math.sin(t * 2.1), -96.0, take.length, alive=1.6, slip=0.9))
    foe, other = truck(), buggy()
    chase = take.drive(foe, Run(DOWN(lambda s: -1.9 + 1.0 * np.sin(s * 0.06 + 1)), height, lambda t: 25.4, -107.5, take.length, (0.92, 1.6), alive=1.5, slip=0.6, seed=2))
    flank = take.drive(other, Run(DOWN(lambda s: 3.7 + 0.9 * np.sin(s * 0.075 + 2)), height, lambda t: 27.5, -119.0, take.length, (0.86, 1.22), alive=2.0, slip=0.9, seed=3))
    headlamps(foe, nose=2.55, high=0.95), headlamps(other, nose=1.9)
    for r, x, back, size in ((0.42, -4.4, 1.0, 2.0), (1.30, 4.9, -2.5, 2.3), (2.12, -3.0, -4.6, 1.9)):
        at = run.at(r)[0]
        blast(take, water, (at.x + x, at.y - back, 0.4), size, rng, r, 34000)
        n = 1500
        water.throw(r + rng.random(n) * 0.05, np.tile([at.x + x, at.y - back, 0.2], (n, 1)), rng.normal(0, 1, (n, 3)) * (2.6, 2.6, 3) + (0, 0, 8.5), 0.006 + 0.03 * rng.random(n) ** 5, 0.5)
    tracers(take, water, 0.0, 0.9, lambda t: flank.at(t)[0] + Vector((0, -0.6, 1.7)), lambda t: run.at(t)[0] + Vector((1.9, -1.0, 0)), rng)
    for r in (run, chase, flank):
        dust(water, r, rng, take.length, 60, 0.20)
    water.ready()
    take.each(water.show)
    # From the back of a pickup that has trouble staying ahead.
    ahead = Run(DOWN(lambda s: 0.1 + 0.5 * np.sin(s * 0.05)), height, lambda t: 21.6 + 0.9 * t, -87.0, take.length, alive=1.0, seed=6)
    take.operator(lambda t: ahead.at(t)[0] + Vector((0, 0, 1.25)), lambda t: run.at(t)[0] + Vector((0.2, 0, 1.0)), 36, hand=2.4, lag=0.16, jolts=[(0.42, 1.2), (1.30, 1.4), (2.12, 1.8)])
    scene().view_settings.exposure = 1.0


def rammed(take):
    """The truck reaches it."""
    rng, height = plain()
    water = Water(32, floor=0.02, rise=0.5)
    hero = Hero(0, dirt=0.45)
    hit = 0.333
    # Pushed aside by a car's width; its tail goes round and is caught.
    speed, s0 = 23.0, 0.0
    s_hit = s0 + speed * hit
    shove = lambda s: 0.2 + 2.1 * (1 - np.exp(-np.clip(s - s_hit, 0, None) / 5.0)) * (s > s_hit)
    spin = lambda t: 0.0 if t < hit else 0.52 * math.exp(-1.6 * (t - hit)) * math.sin(5.2 * (t - hit))
    run = take.drive(hero, Run(lambda s: (shove(s), s), height, lambda t: speed + (3.0 * math.exp(-4 * (t - hit)) if t > hit else 0), s0, take.length, alive=1.0, yaw=spin))
    foe = truck()
    # It comes across from the left, strikes with its corner, and is thrown back a little.
    side = lambda s: np.interp(s, (-8, s_hit - 7, s_hit - 0.6, s_hit + 5, s_hit + 30), (-4.2, -3.4, -1.75, -1.35, -3.2))
    push = take.drive(foe, Run(lambda s: (side(s), s), height, lambda t: speed + (1.6 if t < hit else -1.6), s0 - 0.9 - 1.6 * hit, take.length, (0.92, 1.6), alive=1.0, seed=2, yaw=lambda t: -0.16 * math.exp(-((t - hit) / 0.16) ** 2)))
    headlamps(foe, nose=2.55, high=0.95)
    at = np.array(run.at(hit)[0]) + (-0.9, -0.6, 0.55)
    for k in range(3):
        n = 260
        sparks(take, at + (0, 0.5 * k, 0), rng.normal(0, 1, (n, 3)) * (2.6, 3.0, 2.2) + (1.0, speed * 0.8, 2.6), rng, hit + 0.03 * k)
    take.flash(at + (0, 0, 0.4), 2600, (1.0, 0.62, 0.30), hit, 0.16, 0.2, 0.01)
    for r in (run, push):
        dust(water, r, rng, take.length, 90, 0.24)
    water.ready()
    take.each(water.show)
    beside = Run(lambda s: (3.9 + 0 * s, s), height, lambda t: 23.4 - 0.4 * t, s0 + 8.6, take.length, alive=1.4, seed=8)
    take.operator(lambda t: beside.at(t)[0] + Vector((0, 0, 1.15)), lambda t: run.at(t)[0] * 0.62 + push.at(t)[0] * 0.38 + Vector((0, 0.3, 0.95)), 36, hand=2.2, lag=0.14, jolts=[(hit, 2.8)])
    scene().view_settings.exposure = 1.15


def off_road(take):
    """Over the bank, where they do not follow."""
    dusk()
    rng = np.random.default_rng(33)
    height = lambda x, y: 2.7 / (1 + np.exp(-(y - 13.0) * 1.25)) + 0.5 * np.exp(-((y - 15.2) / 1.5) ** 2) + 0.12 * fbm(np.c_[x, y, 0 * x] * 0.4, 4, 3) + 1.2 * np.clip((np.abs(x) - 6) / 20, 0, 1) * fbm(np.c_[x, y, 0 * x] * 0.05, 3, 8)
    ground(height, 190, 0.8, soil=(0.055, 0.038, 0.025), cover=(0.040, 0.042, 0.016), wet=0.5, track=lambda x, y: 0.7 * (np.abs(x - 0.3) < 2.4))
    trees = props("tree-2", "tree-4", "tree-7", "dead_tree-1")
    p = np.c_[rng.uniform(-60, 60, 700), rng.uniform(-60, 12, 700)]
    scatter(trees, land(rng, p, height, lambda x, y: np.abs(x) > 5.0), 1.4, rng)
    p = np.c_[rng.uniform(-120, 120, 260), rng.uniform(30, 190, 260)]
    scatter(trees, land(rng, p, height, lambda x, y: np.abs(x) > 14), 1.4, rng)
    tufts = [grass(f"bank-{i}", np.random.default_rng(i), 0.45, 46, 0.30, low=(0.05, 0.045, 0.012), high=(0.27, 0.20, 0.07)) for i in range(2)]
    p = np.c_[rng.uniform(-16, 16, 26000), rng.uniform(-8, 26, 26000)]
    scatter(tufts, land(rng, p, height, lambda x, y: np.abs(x - 0.3) > 1.3), 1.0, rng)
    water = Water(33, floor=0.02, rise=0.4)
    hero = Hero(0, dirt=0.55)
    run = take.drive(hero, Run(DOWN(lambda s: 0.5 + 0.9 * np.sin(s * 0.12)), height, lambda t: 17.5 - 1.6 * t, -26.5, take.length, alive=1.4, slip=0.7))
    for k, car in enumerate((truck(), buggy())):
        x = -3.4 + 6.4 * k
        stop = lambda t: 25.5 + 2.5 * k + 13 * max(0.0, 1 - max(0, t - 0.35) / 1.15) ** 2
        take.key(car[0], lambda t: ((x, stop(t), float(height(np.array([x]), np.array([stop(t)]))[0])), Euler((-0.05 * max(0, min(1, (t - 0.4) * 4)) * (t < 1.5), 0, math.pi + 0.12 * (k - 0.5)))))
        headlamps(car, 5200, 2.5 - 0.6 * k, 0.95 - 0.2 * k)
    dust(water, run, rng, take.length, 90, 0.26)
    n = 5000
    k = rng.random(n)
    land_at = next(t for t in np.arange(0.3, 2, 0.01) if run.at(t)[0].y < 9.6)
    q = np.array(run.at(land_at)[0])
    water.throw(land_at + 0.12 * k, np.c_[q[0] + rng.choice((-0.8, 0.8), n) + rng.normal(0, 0.15, n), q[1] - 1.5 * k, np.full(n, 0.35)], np.c_[rng.normal(0, 1.6, n), rng.uniform(-13, -3, n), rng.uniform(0.5, 4.6, n)], 0.005 + 0.022 * rng.random(n) ** 4, 0.9)
    water.ready()
    take.each(water.show)
    lamp("AREA", (-7, -3, 5), 900, (1.0, 0.62, 0.42), 4.0, (0.5, 3, 0.8))
    # Somebody kneels in the ditch, and turns as it flies by.
    take.operator(lambda t: Vector((-3.9, -2.4, 1.05)), lambda t: run.at(t)[0] + Vector((0, 0, 0.75)), 32, hand=1.4, lag=0.11, jolts=[(land_at, 1.6)])
    scene().view_settings.exposure = 1.6


def hide(take):
    """Lamps out. They pass so close that their light goes through the trees around it."""
    night(0.50, 0.013)
    h, height, rng = woods(take, lambda x, y: np.minimum(np.hypot((x - 0.2) / 3.0, (y - 7.6) / 3.2), np.where(y < 8, np.abs(x - 0.9) / 2.7, 9.0)))
    hero = Hero(0, dirt=0.6)
    yaw = math.pi + 0.62
    # It shrinks when the light is on it.
    fear = lambda t: -0.045 * float(np.clip((t - 0.35) * 4, 0, 1)) * float(np.clip((2.75 - t) * 3, 0, 1))
    take.stand(hero, (0.25, 7.6, h(0.25, 7.6)), yaw, move=lambda t: (fear(t), 0.022 * float(np.clip((t - 2.85) * 6, 0, 1)), 0.0), idle=0.9)
    off = lambda t: 1.0 if t < 0.16 else 0.45 if 0.24 < t < 0.29 else 0.0
    peek = lambda t: 0.0 if t < 2.72 else (0.35 if (t * 19) % 1 < 0.5 else 0.05) if t < 2.95 else 0.42
    take.lights(hero, off, 0)
    take.lights(hero, lambda t: max(off(t), peek(t)), 1)
    take.lights(hero, lambda t: 1.0 if t < 0.2 else 0.0, 2)
    # Two of them go by behind, left to right.
    for k, (car, late, y) in enumerate(((truck(), 0.0, 16.0), (buggy(), 0.75, 18.0))):
        x = lambda t: -17 + 13.0 * (t - late) + 0.4 * math.sin(t * 2)
        take.key(car[0], lambda t: ((x(t), y, h(max(-60, min(60, x(t))), y)), Euler((0, 0.03 * math.sin(t * 6 + k), -math.pi / 2 - 0.10))))
        for l in headlamps(car, 9000, 2.5 - 0.6 * k, 1.0):
            l.data.shadow_soft_size = 0.03
        # Their searching lamp points into the wood.
        seek = lamp("SPOT", (0, 0, 0), 60000, (1.0, 0.80, 0.52), 0.06, (0, 1, 0), 24, 0.5)
        shaft = beam((0, 0, 0), (0, 1, 0), 22, 2.6, (1.0, 0.80, 0.52), 0.30)
        for o in (seek, shaft):
            take.key(o, lambda t: ((x(t), y - 0.3, h(0, y) + 2.0), (Vector((x(t) * 0.42 + 1.4 * math.sin(t * 2.4 + k), 7.0, 0.8)) - Vector((x(t), y, h(0, y) + 2.0))).to_track_quat("-Z", "Y")))
    lamp("AREA", (-4.5, 3.0, 4.2), 22, (0.45, 0.62, 1.0), 3.0, (0.2, 7.6, 0.8))
    take.operator(lambda t: Vector((-0.75, 0.9, h(-0.75, 0.9) + 1.20)), lambda t: Vector((0.05, 7.6, h(0.25, 7.6) + 1.25)), 34, hand=0.7, lag=0.3)
    scene().view_settings.exposure = 1.75


def distant_light(take, how, at=(24.0, 1500.0, 16.0), size=7.0):
    """A lamp at the edge of the world: its core, its glow in the haze, its path on the water."""
    at = np.array(at)

    def glow(name, wide, high, power, sharp, centre):
        def build(n):
            uv = n.add("ShaderNodeAttribute", attribute_name="card").outputs["Vector"]
            near = n.math("MAXIMUM", n.math("SUBTRACT", 1.0, n.vec("LENGTH", uv, out=1)), 0.0)
            both = n.add("ShaderNodeAddShader")
            n.set(both.inputs[0], n.add("ShaderNodeBsdfTransparent").outputs[0])
            n.set(both.inputs[1], n.add("ShaderNodeEmission", {0: rgba(1.0, 0.74, 0.40), 1: n.math("MULTIPLY", n.math("POWER", near, sharp), n.add("ShaderNodeValue").outputs[0])}).outputs[0])
            return both.outputs[0]
        m = material(name, build, fog=False)
        corner = np.array([[-1, 0, -1], [1, 0, -1], [1, 0, 1], [-1, 0, 1]], float)
        o = mesh(name, corner * (wide, 0, high) + centre, [[0, 1, 2, 3]], m, smooth=False)
        o.data.attributes.new("card", "FLOAT_VECTOR", "POINT").data.foreach_set("vector", (corner[:, [0, 2, 1]]).astype(np.float32).ravel())
        socket = next(n for n in m.node_tree.nodes if n.type == "VALUE").outputs[0]
        take.value(socket, "default_value", lambda t: power * how(t), m.node_tree)

    glow("far-core", size, size, 60.0, 1.2, at)
    glow("far-halo", size * 9, size * 9, 0.8, 3.4, at + (0, 2, 0))
    glow("far-path", size * 1.6, size * 5, 2.2, 1.5, at - (0, 60, size * 5 + at[2] + 5))


def call(take):
    """Far out at sea a light blinks twice. It answers, and is gone to find it."""
    from spires import sea
    night(0.60, 0.0030)
    sea()
    rng = np.random.default_rng(35)
    edge = lambda x: 19 + 2.6 * np.sin(x * 0.16) + 1.6 * np.sin(x * 0.43 + 1)
    height = lambda x, y: 9.0 + 0.10 * fbm(np.c_[x, y, 0 * x] * 0.35, 4, 3) - 0.035 * np.clip(y, 0, 30) - 1.9 * np.clip(y - edge(x), 0, 9)
    h = lambda x, y: float(height(np.array([float(x)]), np.array([float(y)]))[0])
    ground(height, 60, 0.5, soil=(0.050, 0.040, 0.030), cover=(0.034, 0.044, 0.018))
    tufts = [grass(f"cliff-{i}", np.random.default_rng(i), 0.36, 46, 0.28, low=(0.03, 0.04, 0.012), high=(0.15, 0.17, 0.07)) for i in range(2)]
    p = np.c_[rng.uniform(-18, 18, 30000), rng.uniform(1.5, 22, 30000)]
    scatter(tufts, land(rng, p, height, lambda x, y: (y < edge(x)) & (np.hypot((x + 1.35) / 1.2, (y - 8.8) / 2.3) > 1)), 1.0, rng)
    trees = props("dead_tree-1", "tree-2")
    again(trees[0], (7.5, 15, h(7.5, 15) - 0.1), 1.0, 1.2)
    again(trees[1], (-9.5, 17, h(-9.5, 17) - 0.1), 0.4, 1.3)
    hero = Hero(0, dirt=0.6)
    there, answers, go = (0.667, 1.083), (2.083, 2.5), 2.72
    # It rolls the last metre and stops; at the light it pricks up its nose; then it is off.
    way = lambda s: (-1.35 + 0.030 * np.clip(s - 9.5, 0, None) ** 2, s)
    speed = lambda t: 1.6 * max(0.0, 1 - t / 0.55) + (0 if t < go else 9.0 * (t - go))
    run = Run(way, height, speed, 8.45, take.length, alive=0.0)
    take.drive(hero, run)
    rise = spring(lambda t: 0.030 if there[1] < t < go else -0.02 if t > go else 0.0, 1.5, 0.22)
    for f in take.every():
        t = f / FPS
        q = run.turned(t) @ Euler((rise(t), 0.0016 * math.sin(t * 71), 0)).to_quaternion()
        hero.body.rotation_quaternion = q
        hero.body.keyframe_insert("rotation_quaternion", frame=f)
    ease_out(hero.body)
    says = lambda t: max(blink(t, answers, 0.22), min(1.0, max(0.0, t - go) * 9))
    take.lights(hero, says)
    for side in (-1, 1):
        cone = beam((side * 0.60, 1.95, -0.03), (side * 0.9, 20, -1.2), 13, 2.2, (1.0, 0.84, 0.60), 0.5)
        cone.parent = hero.body
        m = cone.data.materials[0]
        gain = next(n for n in m.node_tree.nodes if n.type == "EMISSION").inputs[0]
        take.value(gain, "default_value", lambda t: rgba(*(c * says(t) for c in (1.0, 0.84, 0.60))), m.node_tree)
    distant_light(take, lambda t: blink(t, there, 0.24))
    lamp("AREA", (5.0, 5.5, 13.0), 70, (0.45, 0.62, 1.0), 3.0, (-1.3, 8.8, 9.8))
    # On a tripod behind it; a slow push, nothing else.
    eye = lambda t: Vector((1.15, 1.2 + 0.16 * t, h(1.15, 1.2) + 1.72))
    take.operator(eye, lambda t: Vector((-0.25, 14.0, h(0.5, 1.2) + 1.30)), 38, hand=0.45, lag=0.3, focus=lambda t: 9.0, stop=8.0)
    scene().view_settings.exposure = 1.7
