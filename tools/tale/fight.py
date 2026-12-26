"""The trailer's third act: the hunters again, the dragon, the bird, and the leap."""

from battle import *


def standoff(take):
    """The hunters again. This time it is standing in the road."""
    dusk()
    rng = np.random.default_rng(20)
    height = lambda x, y: 0.08 * fbm(np.c_[x, y, 0 * x] * 0.30, 4, 3)
    field(rng, height, 120, lambda x, y: True, 30000)
    hero = Hero(4)
    ready = 1.25, 1.667
    crouch = lambda t: -0.02 if t < 1.95 else -0.06
    take.stand(hero, (0.35, 25.0, 0.0), math.pi + 0.10, move=lambda t: (crouch(t), 0.0 if t < 1.95 else 0.03, 0.0), idle=2.2)
    take.lights(hero, lambda t: max(blink(t, ready, 0.20), min(1.0, max(0.0, t - 2.12) * 10)))
    turned = spring(lambda t: 0.9 if t < 0.55 else 0.0, 0.9, 0.55)
    take.key(hero.mount, lambda t: (Vector((0, -0.2, 0.72)), Euler((0, 0, turned(t)))))
    water = Water(20, floor=0.02, rise=0.25)
    # Two of them stand on their brakes, and think again.
    for car, x, far, begin, turn_ in ((truck(), 2.75, 8.2, 13.0, 0.10), (buggy(), -2.9, 10.8, 15.0, -0.22)):
        stop = 0.75
        run = Run(lambda s: (x + 0 * s, s), height, lambda t: begin * max(0.0, 1 - t / stop) ** 0.9, far - begin * stop / 1.9, take.length, (0.9, 1.4), alive=0.6, yaw=lambda t: turn_ * min(1.0, t / stop) ** 2)
        take.drive(car, run)
        dust(water, run, rng, stop, 90, 0.26)
        for side in (-0.62, 0.62):
            box = mesh("brake", np.array([[a * 0.09 + side, 0, b * 0.05] for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]), [[0, 1, 2, 3]], bpy.data.materials.get("brake") or material("brake", lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.03, 0.015), 1: 14.0}).outputs[0]), smooth=False)
            box.parent, box.location = car[0], (side, -2.62 if car[0].name.startswith("truck") else -1.95, 1.0)
    plume(water, lambda t: (0.35, 27.2, 0.3), rng, -2.0, take.length, 12, (0.6, 0.4, 0.5), 0.3, 1.4, 0.18, 2.4)
    water.ready()
    take.each(water.show)
    take.operator(lambda t: Vector((-0.15, -0.6 + 0.35 * t, 1.35)), lambda t: Vector((0.25, 25.0, 1.15)), 62, hand=0.8, lag=0.3, stop=2.8, focus=lambda t: float(glide([(0, 10.0), (0.6, 10.0), (1.15, 25.0), (3, 24.6)], t)[0]))
    scene().view_settings.exposure = 1.1


def chase(take):
    """Flat out beside the dragon, and it is the dragon that burns."""
    dusk()
    rng = np.random.default_rng(21)
    rail = -9.5
    height = lambda x, y: 0.10 * fbm(np.c_[x, y, 0 * x] * 0.30, 4, 3) + 1.1 * np.clip(1 - np.abs(x - rail) / 4.2, 0, 1) ** 0.6
    field(rng, height, 190, lambda x, y: np.abs(x - rail) > 3.4, 52000)
    steel = material("steel", lambda n: n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(0.32, 0.27, 0.23), "Metallic": 1.0, "Roughness": 0.25}).outputs[0])
    corner = np.array([[a, b, c] for c in (0, 1) for b in (-1, 1) for a in (-1, 1)], float)
    for side in (-0.72, 0.72):
        mesh("rail", corner * (0.035, 260, 0.14) + (rail + side, 100, 1.05), [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]], steel, smooth=False)
    water = Water(21, floor=0.05, rise=0.5)
    hero = Hero(4)
    run = take.drive(hero, Run(lambda s: (0.4 + 1.3 * np.sin(s * 0.085), s), height, lambda t: 25.0 + 0.8 * t + 0.6 * math.sin(t * 2.3), 8.0, take.length, alive=1.6, slip=0.8))
    beast = train(("armoured-engine", "armoured-turret-car", "armoured-assault-car", "armoured-turret-car-kv"))
    nose = lambda t: 32.0 + 24.0 * t
    take.key(beast, lambda t: ((rail, nose(t), 1.28), Euler((0.004 * math.sin(t * 21), 0.012 * math.sin(t * 9), 0))))
    plume(water, lambda t: (rail, nose(t) - 4.6, 6.0), rng, -1.5, take.length, 46, (0.4, 9.0, 4.0), 0.42, 2.4, 0.34, 2.4, 0.0, 0.5, 1.2)
    yaw = lambda t: glide([(0, 1.05), (0.7, 1.12), (1.8, 1.32), (2.8, 1.45), (4.5, 1.2)], t)[0]
    shots = (0.62, 1.72, 2.80)
    recoil = lambda t: sum(math.exp(-(t - r) * 9) for r in shots if t >= r)
    take.key(hero.mount, lambda t: (Vector((0, -0.2, 0.72)), Euler((0, 0, yaw(t)))))
    for k, r in enumerate(shots):
        muzzle, way = cannon(take, water, hero, run, r, rng, yaw(r))
        reach = (rail + 1.9 - muzzle.x) / min(way.x, -0.2)
        hit = muzzle + way * reach
        blast(take, water, (rail + 1.9, hit.y + 1.0, 3.0 + 0.4 * k), 2.1 + 0.7 * k, rng, r + 0.07, 70000, (0, 23, 0))
        plume(water, lambda t: (rail + 1.4, hit.y + 24 * (t - r), 3.2), rng, r + 0.1, take.length, 40, (0.8, 12, 2.0), 0.4, 1.8, 0.42, 1.6, 0.02, 0.5, 1.6)
    # Its own guns answer.
    for r in np.arange(0.9, 4.2, 0.115):
        x, _ = run.at(r)
        water.throw(r, np.array([[x.x - rng.uniform(1.3, 3.2), x.y + rng.uniform(-2, 3), 0.1]] * 60) + rng.normal(0, 0.06, (60, 3)), rng.normal(0, 0.7, (60, 3)) + (0.4, 6, 4.2), 0.010, 1.0)
        take.flash((rail + 2.0, nose(r) - 27, 3.2), 700, (1.0, 0.7, 0.35), r, 0.05, 0.1, 0.01)
    dust(water, run, rng, take.length)
    water.ready()
    take.each(water.show)

    fill = lamp("AREA", (0, 0, 0), 260, (1.0, 0.66, 0.42), 2.5)
    take.key(fill, lambda t: (run.at(t)[0] + Vector((4.6, 1.5, 2.6)), Vector((-4.6, -1.5, -1.9)).to_track_quat("-Z", "Y")))

    # A camera car that lets it come past.
    beside = Run(lambda s: (4.7 + 0.3 * np.sin(s * 0.05), s), height, lambda t: 24.7 - 1.1 * t + 0.4 * math.sin(t * 1.7), 13.4, take.length, alive=1.3, seed=8)
    take.operator(lambda t: beside.at(t)[0] + Vector((0, 0, 1.05)), lambda t: run.at(t)[0] + Vector((-1.2, 0.2, 1.35)), 28, hand=2.4, lag=0.15, stop=5.6, jolts=[(r, 1.5) for r in shots])
    scene().view_settings.exposure = 0.95


def falling_bird(take):
    """One round, straight up; the storm comes down."""
    dusk()
    rng = np.random.default_rng(22)
    height = lambda x, y: 0.12 * fbm(np.c_[x, y, 0 * x] * 0.30, 4, 3) + 0.8 * fbm(np.c_[x, y, 0 * x] * 0.03, 3, 7) * np.clip(np.abs(x) / 20, 0, 1)
    field(rng, height, 120, lambda x, y: True)
    water = Water(22, floor=0.05, rise=0.5)
    hero = Hero(4)
    run = take.drive(hero, Run(lambda s: (0.9 + 0.6 * np.sin(s * 0.10), s), height, lambda t: 19.0 + 0.7 * t, 7.0, take.length, alive=1.5, slip=0.8))
    take.key(hero.mount, lambda t: (Vector((0, -0.2, 0.72)), Euler((0.42, 0, 0.30))))
    cannon(take, water, hero, run, 0.22, rng, 0.30)
    heli, blades = gunship()
    hit = 0.36
    start = Vector((-3.0, 74.0, 17.0))

    def falls(t):
        k = max(0.0, t - hit)
        return start + Vector((-1.5 * k - 1.2 * k * k, -6.0 * t - 4.5 * k * k, 0.8 * k - 6.6 * k * k)), Euler((-0.18 - 0.25 * k, 0.3 * k + 0.3 * k * k, math.pi - 0.1 + 1.4 * k + 1.8 * k * k))

    take.key(heli, falls)
    for name, o in blades.items():
        rest, tail = o.rotation_euler.copy(), name.startswith("tail")
        take.key(o, lambda t: (o.location.copy(), Euler((rest.x + (t * 61 if tail and t < hit else 0), rest.y, rest.z + (0 if tail else t * 30)))))
    tail = lambda t: falls(t)[0] + falls(t)[1].to_matrix() @ Vector((0, -4.0, 0.5))
    blast(take, water, tail(hit), 3.4, rng, hit, 160000, (0, -4, 0))
    plume(water, tail, rng, hit, take.length, 90, (0, 1.0, 1.0), 0.7, 2.4, 0.5, 2.4, 0.0, 0.8, 1.0)
    plume(water, tail, rng, hit, take.length, 60, (0, 0, 0.5), 0.4, 0.7, 0.8, 0.45, 1.0, 0.5, 1.0)
    down = next(t for t in np.arange(hit, 3, 0.01) if falls(t)[0].z < 1.2)
    blast(take, water, falls(down)[0], 5.5, rng, down, 260000, (0, -4, 0))
    dust(water, run, rng, take.length)
    water.ready()
    take.each(water.show)

    behind = Run(lambda s: (2.3 + 0 * s, s), height, lambda t: 19.2, 0.2, take.length, alive=1.4, seed=9)
    # They look at the gun, then up, and follow it down.
    up = spring(lambda t: 0.22 if t < 0.12 else 0.45, 1.3, 0.8)
    take.operator(lambda t: behind.at(t)[0] + Vector((0, 0, 1.0)), lambda t: (run.at(t)[0] + Vector((0, 6, 2.2))).lerp(falls(t)[0], up(t)), 27, hand=2.4, lag=0.13, stop=5.6, focus=lambda t: 9.0, jolts=[(0.22, 1.6), (0.40, 1.6), (down, 2.6)])
    scene().view_settings.exposure = 0.95


def leap(take):
    """No more manners: it leaps through what is left of a raider, and time holds its breath."""
    dusk()
    rng = np.random.default_rng(9)
    height = lambda x, y: 0.35 * fbm(np.c_[x, y, 0 * x] * 0.10, 4, 3) + 0.08 * fbm(np.c_[x, y, 0 * x] * 0.8, 3, 5) + 1.5 * np.exp(-((y - 15) / 3.0) ** 2) * np.exp(-((x - 0.6) / 3.4) ** 2)
    h = lambda x, y: float(height(np.array([float(x)]), np.array([float(y)]))[0])
    field(rng, height, 90, lambda x, y: np.abs(x + 0.33 * y) > 7)
    # The film's time to the world's: real, then a fifth of it in the air, then real again.
    pace = lambda t: np.interp(t, (0.9, 1.35, 4.9, 5.5), (1.0, 0.17, 0.17, 1.0))
    clock = np.r_[0, np.cumsum([pace(k / 480) / 480 for k in range(int((take.length + 0.4) * 480))])]
    world = lambda t: float(np.interp(t, np.arange(len(clock)) / 480, clock)) + min(t, 0.0)
    water = Water(9, floor=0.02, rise=0.5)
    hero = Hero(4)
    # Off the hump at y 14 towards us, in the air by its own speed, and down.
    speed, off = 11.5, 1.02
    foot = lambda w: 14.0 - speed * (w - off)
    up, top = 4.1, h(0.45, 14.0)

    def flies(t):
        w = world(t)
        y, k = foot(w), w - off
        if k < 0:
            z, pitch = h(0.45, y), math.atan2(h(0.45, y - 0.8) - h(0.45, y + 0.8), 1.6)
        else:
            z = top + up * k - 4.905 * k * k
            pitch = 0.20 - 0.40 * k
            floor = h(0.45, y)
            if z < floor:
                z, pitch = floor, 0.02
        roll = 0.13 * math.sin(max(0, min(k, 0.9)) * 2.4)
        return Vector((0.45, y, z + hero.STANDS)), Euler((pitch, roll, math.pi + 0.30 * min(1, max(0, k) * 1.6))).to_quaternion()

    take.key(hero.body, flies)
    for i, (hub, spin, _) in enumerate(hero.wheels):
        rest = hub.location.copy()
        take.key(hub, lambda t: (rest - Vector((0, 0, 0.11 * min(1, max(0, (world(t) - off) * 7)) * (world(t) < off + 0.98))), Euler((0, 0, 0))))
        take.key(spin, lambda t: (spin.location.copy(), Euler((-speed * world(t) / hero.radius, 0, 0))))
    yaw = lambda t: glide([(0, 0.15), (1.0, 0.25), (2.6, 0.62), (6.7, 0.5)], t)[0]
    take.key(hero.mount, lambda t: (Vector((0, -0.2, 0.72)), Euler((0, 0, yaw(t)))))
    # The raider it has just met.
    boom = off + 0.04
    foe, _, spins, _ = truck()
    whole = Vector((-3.4, 18.0, h(-3.4, 18.0)))

    def tumbles(t):
        k = world(t) - boom
        if k < 0:
            return whole + Vector((0, -13.0 * k, 0)), Euler((0, 0, math.pi))
        return whole + Vector((-2.4 * k, -4.0 * k, max(0.4, 7.2 * k - 4.905 * k * k) + 0.2)), Euler((1.9 * k, 2.6 * k, math.pi + 1.2 * k))

    take.key(foe, tumbles)
    for (hub, _), way in zip(spins[:2], ((-2.6, 2.5, 5.0), (2.4, 3.0, 6.0))):
        rest = hub.location.copy()
        take.key(hub, lambda t: (rest + Vector(way) * max(0.0, world(t) - boom), Euler((max(0.0, world(t) - boom) * 9, 0, 0))))

    class Slow:
        """The take, as the world's clock sees it."""
        each = staticmethod(lambda effect: take.each(lambda t, eye: effect(world(t), eye)))

        @staticmethod
        def flash(at, power, colour, when, last, size=0.3, rise=0.03):
            o = lamp("POINT", at, 0, colour, size)
            take.value(o.data, "energy", lambda t: power * (max(0.0, 1 - (world(t) - when) / last) ** 1.6 if world(t) >= when else max(0.0, 1 - (when - world(t)) / rise)))
            return o

    blast(Slow, water, whole + Vector((0.2, -0.4, 1.0)), 3.2, rng, boom, 60000)
    blast(Slow, water, (-17, 58, 4.5), 6.0, rng, 1.35, 220000)
    # More of them, still coming.
    for car, x, y, v in ((buggy(), 4.4, 27.0, 11.0), (rally(), 7.4, 34.0, 11.0)):
        take.key(car[0], lambda t: ((x, y - v * world(t), h(x, y - v * world(t))), Euler((0, 0.05 * math.sin(world(t) * 9), math.pi))))
        for side in (-0.5, 0.5):
            l = lamp("SPOT", (side, 1.85, 0.75), 900, (1.0, 0.75, 0.45), 0.08, (side, 12, 0.2), 50, 0.8)
            l.parent = car[0]
    beast = train(("armoured-turret-car", "armoured-engine", "armoured-assault-car"))
    place(beast, (12, 62, 0.4), -math.pi / 2 + 0.05, 1.0, (0.0, 0.05))
    # Dirt torn off the hump.
    n = 7000
    k = rng.random(n)
    water.throw(off - 0.12 + 0.2 * k, np.c_[0.45 + rng.choice((-0.75, 0.75), n) + rng.normal(0, 0.12, n), 15.6 - 2.6 * k, top + 0.05 + 0 * k], np.c_[rng.normal(0, 0.9, n), rng.uniform(-13, -2, n), rng.uniform(0.5, 5.2, n)], 0.004 + 0.020 * rng.random(n) ** 4, 0.9)
    water.puff(off - 0.1 + 0.25 * rng.random(46), np.c_[rng.normal(0.45, 0.8, 46), rng.uniform(12.5, 16, 46), np.full(46, top + 0.2)], np.c_[rng.normal(0, 1.2, 46), rng.uniform(-6, 0, 46), rng.uniform(0.2, 2, 46)], 0.4, 1.4, 1.6, 0.22, 2.4)
    drift = np.c_[rng.uniform(-9, 9, 420), rng.uniform(0, 28, 420), rng.uniform(0.2, 8, 420)]
    ash, wide = embers("embers", drift, rng), 0.003 + 0.007 * rng.random(420) ** 3
    take.each(lambda t, eye: pour(ash, drift + np.array([0.6, -0.9, 0.7]) * world(t) + 0.15 * np.sin(drift[:, ::-1] * 3 + world(t) * 4), wide))
    water.ready()
    take.each(lambda t, eye: water.show(world(t), eye))
    fill = lamp("AREA", (2.6, 3.2, 0.5), 380, (1.0, 0.62, 0.36), 2.5, (0.4, 8.9, 2.3))

    def spot(t):
        at = flies(t)[0]
        w = glide([(0, 2.6, -0.6, 1.15, 0.30), (1.3, 2.5, -0.9, 0.95, 0.60), (4.9, 2.9, -3.6, 0.80, 0.86), (5.6, 3.3, -4.6, 0.85, 0.93), (7, 3.8, -5.6, 0.95, 0.80)], t)
        return Vector(w[:3]), Vector((-0.6, 14, 2.6)).lerp(at + Vector((-0.35, 0, 0.25)), w[3])

    landing = next(f / FPS for f in range(take.frames) if world(f / FPS) > off + 0.98)
    lamp("AREA", (6.5, -6.0, 4.5), 1500, (1.0, 0.60, 0.40), 4.0, (0.4, -1, 1.0))
    take.operator(lambda t: spot(t)[0], lambda t: spot(t)[1], lambda t: 26, hand=1.6, lag=0.12, stop=5.6, jolts=[(landing, 2.6)])
    scene().view_settings.exposure = 0.9
