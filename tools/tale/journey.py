"""The trailer's second act: what the hero meets on its way to the light, and what each of them leaves on it."""

from battle import *


def ghost_road(take):
    """The lights that lead astray had an owner. It has no way to hit back."""
    path, height = swamp_land(take)
    rng = np.random.default_rng(41)
    hero = Hero(0, dirt=0.6)
    back = lambda side: lambda s: (path(-s) + side(-s), -s)
    run = take.drive(hero, Run(back(lambda y: 0.75 + 0.45 * np.sin(y * 0.16)), height, lambda t: 17.0 + 0.6 * math.sin(t * 2.6), -84.0, take.length, alive=1.5, slip=0.9))
    # It comes out of the mist, swings out, and leans on its tail.
    hunt = Run(back(lambda y: -1.35 + 0.35 * np.sin(y * 0.13 + 1.0)), height, lambda t: 17.0 + (7.4 if t < 2.0 else 7.4 * max(0.0, 1 - (t - 2.0) / 0.5)), -103.0, take.length, (0.72, 1.25), alive=1.2, seed=5)
    dead = ghost()
    take.key(dead, lambda t: (hunt.at(t)[0] + Vector((0, 0, 0.16 + 0.09 * math.sin(t * 3.1))), hunt.turned(t) @ Euler((0.05 * math.sin(t * 2.2), 0.09 * math.sin(t * 2.9), 0)).to_quaternion()))
    water = Water(41, floor=0.05, rise=0.15)
    dust(water, run, rng, take.length, 50, 0.14)
    for x in (-0.4, 0.4):  # What it trails.
        plume(water, lambda t: hunt.at(t)[0] + Vector((x, 1.4, 0.5)), rng, -1.0, take.length, 26, (0, 5, 0.6), 0.35, 1.5, 0.16, 1.4, 0.004, 0.4, 1.6)
    water.ready()
    take.each(water.show)
    ahead = Run(back(lambda y: -0.75 + 0 * y), height, lambda t: 16.4 + 0.15 * t, -76.6, take.length, alive=1.2, seed=7)
    take.operator(lambda t: ahead.at(t)[0] + Vector((0, 0, 1.20)), lambda t: run.at(t)[0] * 0.75 + hunt.at(t)[0] * 0.25 + Vector((0, 0, 0.95)), 34, hand=2.4, lag=0.17, jolts=[(2.55, 1.6)])
    scene().view_settings.exposure = 1.25


def _bench():
    """A dark place with two lamps, for the moments when something is bolted on."""
    night(0.6, 0.02)
    rng = np.random.default_rng(42)
    ground(lambda x, y: 0.02 * fbm(np.c_[x, y, 0 * x] * 1.2, 3, 4), 30, 0.4, soil=(0.040, 0.032, 0.026), cover=(0.03, 0.03, 0.015), wet=1.0, track=lambda x, y: 0 * x + 1.0)
    lamp("AREA", (3.4, -2.6, 2.7), 420, (1.0, 0.62, 0.30), 0.8, (0, 0.3, 0.9))
    lamp("AREA", (-3.0, 2.8, 2.6), 260, (0.45, 0.70, 1.0), 1.2, (0, 0, 1.0))
    return rng


def _clamp(take, stage, part):
    """Something heavy lands on it, and its springs say how heavy."""
    rng = _bench()
    hero, hit = Hero(stage, dirt=0.4), 0.25
    after = lambda t: 1.0 if t >= hit else 0.0
    if part == "wheel":
        side = 1
        take.stand(hero, (0, 0, 0), 0.0, move=lambda t: (0.10 * (1 - after(t)), 0.0, 0.035 * math.exp(-8 * max(0, t - hit)) * after(t)))
        hub, spin, _ = hero.wheels[1]
        home = hub.location.copy()
        take.key(hub, lambda t: ((home.x + 0.95 * max(0.0, 1 - t / hit) ** 0.7 + 0.02 * math.exp(-20 * max(0, t - hit)) * after(t), home.y, home.z), Euler((0, 0, 0))))
        take.key(spin, lambda t: (Vector((0, 0, 0)), Euler((-9 * min(t, hit) - 1.6 * (1 - math.exp(-5 * max(0, t - hit))), 0, 0))))
        at, eye, target, lens = Vector((0.88, 1.16, 0.34)), Vector((3.3, 2.9, 0.55)), Vector((0.75, 0.95, 0.52)), 48
    else:
        weight = 0.085 if part == "cannon" else 0.06
        take.stand(hero, (0, 0, 0), 0.0, move=lambda t: (-0.7 * weight * after(t) + (-1.8 * weight * math.exp(-14 * (t - hit)) if t >= hit else 0), 0.0, 0.0))
        take.key(hero.mount, lambda t: (Vector((0, -0.2, 0.72 + 13.0 * max(0.0, hit - t) ** 1.25)), Euler((0, 0, 0.22 * max(0.0, 1 - t / hit) + 0.03 * math.exp(-9 * max(0, t - hit)) * math.sin(50 * max(0, t - hit))))))
        at = Vector((0, 0.0, 1.55))
        eye, target, lens = Vector((2.6, 3.3, 1.62)), Vector((0, 0.05, 1.62)), 42 if part == "cannon" else 50
    for k in range(5):
        n = 70
        a = 6.28 * k / 5 + 0.4
        sparks(take, at + Vector((0.32 * math.cos(a), 0.40 * math.sin(a), 0)) * (part != "wheel"), rng.normal(0, 0.7, (n, 3)) + np.array([math.cos(a), math.sin(a), 0.5]) * rng.uniform(1.0, 4.5, (n, 1)), rng, hit)
    take.flash(at + Vector((0.4, 0.5, 0.25)), 260, (1.0, 0.72, 0.42), hit, 0.18, 0.15, 0.01)
    water = Water(42, floor=0.0, rise=0.1)
    water.puff(hit, np.tile(at, (22, 1)) + rng.normal(0, 0.18, (22, 3)) * (1, 1, 0.2), rng.normal(0, 1.3, (22, 3)) * (1, 1, 0.3), 0.08, 0.40, 3.0, 0.20, 0.8)
    water.ready()
    take.each(water.show)
    take.lights(hero, lambda t: 0.0)
    take.operator(lambda t: eye, lambda t: target, lens, hand=1.0, lag=0.2, jolts=[(hit, 1.7)], stop=2.8)
    scene().view_settings.exposure = 0.9


def clamp_gun(take):
    _clamp(take, 1, "gun")


def clamp_wheels(take):
    _clamp(take, 2, "wheel")


def clamp_cannon(take):
    _clamp(take, 3, "cannon")


def turn(take):
    """The same road, the same ghost. This time it whips round."""
    path, height = swamp_land(take)
    rng = np.random.default_rng(43)
    hero = Hero(1, dirt=0.6)
    spin = lambda t: math.pi * float(np.interp(t, (0.10, 0.30, 0.58, 0.74), (0, 0.22, 0.93, 1.0)))
    slide = lambda t: 13.5 * max(0.0, 1 - t / 1.15) ** 1.2
    back = lambda side: lambda s: (path(-s) + side(-s), -s)
    run = take.drive(hero, Run(back(lambda y: -0.55 + 0 * y), height, slide, -15.0, take.length, alive=0.5, yaw=spin))
    burst = 1.98
    hunt = Run(back(lambda y: 1.05 + 0.35 * np.sin(y * 0.22)), height, lambda t: 13.5, -43.0, take.length, (0.72, 1.25), seed=5)
    rounds = [r + rng.uniform(-0.010, 0.010) for r in np.arange(0.78, burst, 0.088)]
    kick = lambda t: sum(math.exp(-(t - r) * 24) for r in rounds if 0 <= t - r < 0.3)
    hurt = lambda t: sum(math.exp(-(t - r - 0.05) * 16) for r in rounds if 0.05 <= t - r < 0.4)
    dead = ghost()
    take.key(dead, lambda t: (Vector((0, 0, -80)) if t > burst + 0.02 else hunt.at(t)[0] + Vector((0.05 * hurt(t) * math.sin(t * 90), 0, 0.20 + 0.05 * hurt(t))), hunt.turned(t) @ Euler((0.03 * hurt(t) + 0.05 * math.sin(t * 3), 0.10 * hurt(t) * math.sin(t * 47), 0)).to_quaternion()))
    # Its gun follows it; the body does the rest.
    look_ = spring(lambda t: max(-0.7, min(0.7, 1.15 * (math.pi - spin(t)))) if t > 0.3 else 0.0, 2.2, 0.4)
    take.key(hero.mount, lambda t: (Vector((0, -0.2 - 0.035 * kick(t), 0.72 + 0.004 * kick(t))), Euler((0, 0, look_(t)))))
    water = Water(43, floor=0.05, rise=0.25)
    for i, r in enumerate(rounds):
        q = run.turned(r)
        muzzle = run.at(r)[0] + Vector((0, 0, hero.STANDS)) + q @ (Vector((0, -0.2, 0.72)) + Euler((0, 0, look_(r))).to_matrix() @ Vector((0.13 if i % 2 else -0.13, 1.27, 0.37)))
        foe = hunt.at(r)[0] + Vector((rng.normal(0, 0.4), 0, 0.85 + rng.normal(0, 0.2)))
        d = np.array((foe - muzzle).normalized())
        for reach, size in ((0.05, 0.10), (0.22, 0.17), (0.45, 0.12), (0.66, 0.07)):
            water.puff(r - 0.02, np.array([muzzle]) + d * reach, np.zeros((1, 3)), size * rng.uniform(0.8, 1.4), 0.0, 1.0, 1.0, 0.075, glow=3.4)
        water.puff(r, np.array([muzzle]) + d * 0.5, d[None] * 3 + (0, 0, 0.4), 0.10, 0.7, 2.6, 0.12, 1.2)
        take.flash(muzzle + Vector(d) * 0.6, 1300, (1.0, 0.58, 0.24), r, 0.07, 0.14, 0.012)
        sparks(take, foe, rng.normal(0, 2.4, (36, 3)) - d * 3 + (0, 0, 1.5), rng, r + 0.05)
        take.flash(foe + Vector((0, -0.8, 0.3)), 700, (0.45, 1.0, 0.66), r + 0.05, 0.08, 0.3, 0.01)
    end = hunt.at(burst)[0]
    blast(take, water, end + Vector((0, 0, 0.8)), 2.6, rng, burst, 26000, (0, -8, 0))
    take.flash(end + Vector((0, -0.5, 1.2)), 42000, (0.35, 1.0, 0.62), burst, 0.55, 1.2, 0.02)
    # Mud from four locked wheels.
    n = 9000
    born = np.sort(rng.uniform(0.12, 1.0, n))
    i = [run.index(t) for t in born]
    q = np.c_[run.xy[i], run.body[i, 0] + 0.1] + np.c_[rng.uniform(-1.0, 1.0, (n, 2)), np.zeros(n)]
    water.throw(born, q, np.c_[rng.normal(0, 1.6, n), -run.speed[i] * rng.uniform(0.3, 1.1, n), rng.uniform(0.6, 3.6, n)], 0.004 + 0.016 * rng.random(n) ** 4, 0.8)
    pick = rng.integers(0, n, 60)
    water.puff(born[pick], q[pick] + (0, 0, 0.2), np.c_[rng.normal(0, 0.8, 60), -run.speed[i][pick] * 0.5, rng.uniform(0.3, 1.2, 60)], 0.25, 1.1, 1.8, 0.20, 1.3)
    water.ready()
    take.each(water.show)
    # Behind its shoulder once it has turned.
    stop = run.at(take.length)[0]
    take.operator(lambda t: Vector((stop.x + 1.75, stop.y - 6.2, stop.z + 1.45)), lambda t: run.at(t)[0] * 0.75 + hunt.at(t)[0] * 0.25 + Vector((0.2, 0, 0.95)), 33, hand=1.5, lag=0.12, jolts=[(r, 0.25) for r in rounds] + [(burst, 2.2)])
    scene().view_settings.exposure = 1.25


def knight(take):
    """A gun as long as itself, and nowhere to go. It bows."""
    daylight()
    h, height, rng = woods(take, lambda x, y: np.minimum(np.abs(y - 11.0) / (3.4 + 0 * x), np.where(y < 11, np.hypot(x / 7.5, 0), 9.0)))
    low = h(0, 11)
    old, tower = tank(0.0)
    gun = next(o for o in tower.children if o.name.startswith("guns"))
    tx = 4.4
    # A heavy thing: the turret comes round, passes, settles.
    swing = spring(lambda t: glide([(0, 0.30), (0.62, 0.02), (4, 0.0)], t)[0], 1.1, 0.42)
    bow, nod = 1.917, 2.42
    sink = spring(lambda t: 0.0 if t < nod else -0.105, 0.9, 0.5)
    place(old, (tx, 11.4, h(tx, 11.4) + 0.02), math.pi / 2 + 0.05)
    take.key(tower, lambda t: (tower.location.copy(), Euler((0, 0, swing(t)))))
    rest = gun.location.copy()
    take.key(gun, lambda t: (rest, Euler((sink(t), 0, 0))))
    young, small = spotter(0.0)
    place(young, (8.4, 15.2, h(8.4, 15.2) + 0.02), math.pi / 2 + 0.35)
    peep = spring(lambda t: 0.5 if t < 0.5 else -0.25 if t < 2.6 else 0.15, 1.6, 0.4)
    take.key(small, lambda t: (small.location.copy(), Euler((0, 0, peep(t)))))
    # It comes in too fast, stands on its brakes, and looks up the barrel.
    hero = Hero(1, dirt=0.65)
    run = Run(lambda s: (s, 10.75 + 0.10 * np.sin(s * 0.8)), height, lambda t: 11.5 * max(0.0, 1 - t / 0.72) ** 0.85, -8.2, take.length, alive=0.8)
    take.drive(hero, run)
    shrink = spring(lambda t: 0.018 if 0.85 < t < bow else (-0.085 if bow <= t < bow + 0.62 else 0.0), 1.9, 0.33)
    for f in take.every():
        t = f / FPS
        dive = shrink(t)
        hero.body.rotation_quaternion = run.turned(t) @ Euler((dive, 0.0014 * math.sin(t * 73), 0)).to_quaternion()
        hero.body.location = run.at(t)[0] + Vector((0, 0, hero.STANDS - 0.25 * abs(dive)))
        hero.body.keyframe_insert("rotation_quaternion", frame=f)
        hero.body.keyframe_insert("location", frame=f)
    ease_out(hero.body)
    take.lights(hero, lambda t: 1.0 if t < bow else 1.0 - 0.85 * math.exp(-((t - bow - 0.35) / 0.22) ** 2))
    droop = spring(lambda t: 0.0 if t < 0.9 else -0.02 if t < bow else -0.07, 1.4, 0.4)
    take.key(hero.mount, lambda t: (Vector((0, -0.2, 0.72)), Euler((droop(t), 0, 0.0))))
    water = Water(44, floor=-2.0, rise=0.2)
    n = 2600
    born = rng.uniform(0.0, 0.7, n)
    i = [run.index(t) for t in born]
    q = np.c_[run.xy[i], run.body[i, 0] + 0.08] + np.c_[rng.normal(0.9, 0.4, n), rng.choice((-0.75, 0.75), n), np.zeros(n)]
    water.throw(born, q, np.c_[run.speed[i] * rng.uniform(0.4, 1.1, n), rng.normal(0, 0.8, n), rng.uniform(0.3, 2.4, n)], 0.004 + 0.018 * rng.random(n) ** 4, 1.0)
    pick = rng.integers(0, n, 34)
    water.puff(born[pick], q[pick], np.c_[run.speed[i][pick] * 0.4, rng.normal(0, 0.4, 34), rng.uniform(0.2, 0.9, 34)], 0.25, 1.0, 1.6, 0.20, 1.6)
    plume(water, lambda t: (tx + 3.0, 11.6, low + 1.2), rng, -2.0, take.length, 9, (0.8, 0.2, 1.1), 0.15, 0.9, 0.16, 2.0)
    water.ready()
    take.each(water.show)
    for x, y, wide in ((3.0, 12.0, 1.6), (-4.5, 14.0, 1.2), (8.0, 16.0, 1.5)):
        foot = Vector((x, y, h(x, y)))
        beam(foot + SUN * 34, foot - SUN * 4, 38, wide, (1.0, 0.88, 0.50), 0.16)
        lamp("SPOT", foot + SUN * 34, 60000, (1.0, 0.86, 0.55), 0.5, foot, 5.5, 0.6)
    lamp("AREA", (-2.0, 3.5, low + 4.5), 260, (0.95, 0.95, 0.80), 4.0, (0, 11, low + 0.8))
    # Both of them in profile; a tripod, and a slow step closer.
    eye = lambda t: Vector((-0.75, -0.9 + 0.22 * t, low + 1.45))
    take.operator(eye, lambda t: Vector((-0.35, 11.0, low + 1.15)), 33, hand=0.5, lag=0.3, stop=5.6, jolts=[(0.72, 0.25)])
    scene().view_settings.exposure = 1.6


def dragon(take):
    """It is over the crossing by the length of its own shadow."""
    dusk()
    rng = np.random.default_rng(45)
    line = 11.0
    height = lambda x, y: 0.10 * fbm(np.c_[x, y, 0 * x] * 0.30, 4, 3) + 0.95 * np.clip(1.25 - np.abs(y - line) / 4.0, 0, 1) ** 0.8
    field(rng, height, 130, lambda x, y: np.abs(y - line) > 4.4, 40000)
    top = 0.98
    steel = material("steel", lambda n: n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(0.32, 0.27, 0.23), "Metallic": 1.0, "Roughness": 0.25}).outputs[0])
    corner = np.array([[a, b, c] for c in (0, 1) for b in (-1, 1) for a in (-1, 1)], float)
    box = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
    for side in (-0.72, 0.72):
        mesh("rail", corner * (200, 0.035, 0.10) + (0, line + side, top - 0.03), box, steel, smooth=False)
    hero = Hero(2, dirt=0.6)
    run = take.drive(hero, Run(lambda s: (0.9 + 0.7 * np.sin(s * 0.10), -s), height, lambda t: 27.0 + 1.5 * t, -38.6, take.length, alive=1.4, slip=0.6))
    cross = next(t for t in np.arange(0.2, 2.4, 0.005) if run.at(t)[0].y < line - 1.9)
    # The nose is on the road the moment the tail is off it.
    beast = train(("armoured-engine", "armoured-turret-car", "armoured-assault-car", "armoured-turret-car-kv", "armoured-turret-car"))
    pace = 31.0
    nose = lambda t: 2.0 - pace * (t - cross - 0.03)
    take.key(beast, lambda t: ((nose(t), line, top + 0.10), Euler((0.004 * math.sin(t * 23), 0.014 * math.sin(t * 9.5), math.pi / 2))))
    for y in (-0.6, 0.6):
        l = lamp("SPOT", (y, 0.4, 1.5), 60000, (1.0, 0.62, 0.28), 0.1, (y * 2, 30, 0.0), 46, 0.8)
        l.parent = beast
    maw = lamp("POINT", (0, 1.4, 0.7), 2600, (1.0, 0.24, 0.05), 0.4)
    maw.parent = beast
    water = Water(45, floor=0.05, rise=0.5)
    plume(water, lambda t: (nose(t) + 4.6, line, 6.0), rng, -1.5, take.length, 60, (-14, 0, 4.0), 0.45, 2.4, 0.40, 2.2, 0.0, 0.5, 1.3)
    for back, power in ((1.0, 0.05), (9.0, 0.02), (24.0, 0.02), (40.0, 0.02)):
        plume(water, lambda t: (nose(t) + back, line - 1.6, 1.5), rng, 0.2, take.length, 40, (-16, -4.5, 0.6), 0.25, 1.4, 0.26, 1.1, power, 0.5, 1.8)
    n = 9000
    born = np.sort(rng.uniform(cross - 0.7, take.length, n))
    water.throw(born, np.c_[np.array([nose(t) for t in born]) + rng.uniform(0, 60, n), line - 1.5 + rng.normal(0, 0.2, n), np.full(n, 1.0)], np.c_[rng.uniform(-18, -4, n), rng.uniform(-7, 0, n), rng.uniform(0.5, 5.5, n)], 0.006 + 0.022 * rng.random(n) ** 4, 0.8)
    dust(water, run, rng, take.length, 80, 0.20)
    water.ready()
    take.each(water.show)
    for k in range(9):  # Wheels strike sparks from the rail.
        r = cross + 0.12 + 0.15 * k
        if r < take.length:
            sparks(take, (nose(r) + 6, line - 1.2, top + 0.2), rng.normal(0, 1.4, (120, 3)) + (-20, -3, 2.5), rng, r)
    # By the roadside; the train takes the whole picture.
    take.operator(lambda t: Vector((-2.1, -3.4, 1.95)), lambda t: (run.at(t)[0] * 0.8 + Vector((0.0, 1.6, 1.35))).lerp(Vector((0.6, line, 2.9)), float(glide([(0, 0), (cross - 0.02, 0), (cross + 0.22, 1), (3, 1)], t)[0])), lambda t: float(glide([(0, 44), (0.55, 40), (1.0, 29), (3, 28)], t)[0]), hand=1.7, lag=0.14, jolts=[(cross + 0.05 + 0.24 * k, 1.5 - 0.15 * k) for k in range(6)])
    scene().view_settings.exposure = 1.05


def bird(take):
    """Rain, a cliff road, a light that finds it, and rockets that walk after it."""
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
    hero = Hero(2, dirt=0.65)
    run = take.drive(hero, Run(lambda s: (0.5 + 1.5 * np.sin(s * 0.105 + 0.6), -s), height, lambda t: 21.0 + 0.7 * math.sin(t * 2), -118.0, take.length, alive=1.6, slip=1.0))
    twist = spring(lambda t: glide([(0, 0.0), (0.7, 0.0), (1.1, 2.7), (4, 2.9)], t)[0], 1.8, 0.4)
    take.key(hero.mount, lambda t: (hero.mount.location.copy(), Euler((0.10, 0, twist(t)))))
    heli, blades = gunship()
    # It drops out of the cloud, finds the road, then the hero, and stays.
    offset = [(0, -9.5, 36, 19), (0.9, -6.8, 27, 13.5), (2.1, -5.6, 23, 9.6), (3.6, -5.0, 20, 8.4)]

    def hangs(t):
        at, _ = run.at(t)
        o = glide(offset, t)
        return Vector((o[0] + 0.5 * math.sin(t * 1.3), at.y + o[1], o[2] + 0.3 * math.sin(t * 1.9)))

    lean = lambda t: Euler((-0.24 + 0.05 * math.sin(t * 2.1), 0.10 * math.sin(t * 1.7), math.pi - 0.20 + 0.06 * math.sin(t * 1.1)))
    take.key(heli, lambda t: (hangs(t), lean(t)))
    for name, o in blades.items():
        rest = o.rotation_euler.copy()
        tail = name.startswith("tail")
        take.key(o, lambda t: (o.location.copy(), Euler((rest.x + (t * 61 if tail else 0), rest.y, rest.z + (0 if tail else t * 33)))))
    nose = lambda t: hangs(t) + lean(t).to_matrix() @ Vector((0, 6.6, -2.7))

    def seeks(t):
        at, _ = run.at(t)
        w = glide([(0, -2.5, 9.0), (0.45, 2.6, 2.5), (0.85, -0.6, -0.8), (1.3, 0.3, 0.3), (2.2, -0.4, 0.4), (3.6, 0.0, 0.0)], t)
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
    strike = lambda t: sum(a * math.exp(-(t - w) * 13) for w, a in ((0.20, 1.0), (0.34, 0.6)) if t >= w)
    take.value(sun, "energy", lambda t: 0.55 + 9.0 * strike(t))
    water = Water(46, floor=0.02, rise=0.4)
    hits = ((0.833, 3.2, 9.0), (1.5, -3.0, 6.5), (2.167, 3.1, 4.6), (2.75, -2.6, 3.4))
    for r, x, back in hits:
        at = run.at(r)[0]
        goal = Vector((x, at.y + back, 0.3))
        blast(take, water, goal, 2.0, rng, r, 42000)
        n = 2600
        water.throw(r + rng.random(n) * 0.05, np.tile(np.array(goal), (n, 1)), rng.normal(0, 1, (n, 3)) * (2.8, 2.8, 3) + (0, 0, 9), 0.006 + 0.03 * rng.random(n) ** 5, 0.5)
        begin, long = hangs(r - 0.42) + Vector((1.3, -1.0, -1.4)), 0.42
        flame = embers("rocket", np.zeros((1, 3)), rng, 90)
        take.each(lambda t, eye, o=flame, a=np.array(begin), b=np.array(goal), r=r: pour(o, a + (b - a) * np.clip((t - r + long) / long - np.linspace(0, 0.10, 30), 0, 1)[:, None] ** 1.3 if r - long < t < r else np.array([[0, 0, -90.0]]), np.full(30 if r - long < t < r else 1, 0.075)))
        path_ = lambda t, a=begin, b=goal, r=r: a.lerp(b, max(0.0, min(1.0, (t - r + long) / long)) ** 1.3)
        plume(water, path_, rng, r - long, r, 110, (0, 0, 0.2), 0.12, 0.5, 0.35, 0.9, 0.0, 0.15)
    dust(water, run, rng, take.length, 90, 0.22)
    water.ready()
    take.each(water.show)
    ahead = Run(lambda s: (-0.9 + 0 * s, -s), height, lambda t: 20.4 + 0.25 * t, -110.4, take.length, alive=1.2, seed=7)
    take.operator(lambda t: ahead.at(t)[0] + Vector((0, 0, 1.05)), lambda t: run.at(t)[0] + Vector((-1.1, 0, 2.05)), 25, hand=2.4, lag=0.16, jolts=[(r, 1.2 + 0.3 * k) for k, (r, _, _) in enumerate(hits)])
    rain(take, rng)
    splash = drops("splashes")

    def splashes(t, eye):
        k = np.random.default_rng(int(t * 60))
        q = np.c_[k.uniform(-5, 5, 2600), eye[1] + k.uniform(1.5, 26, 2600), k.uniform(0.02, 0.09, 2600)]
        pour(splash, q, np.full(2600, 0.0032))

    take.each(splashes)
    scene().view_settings.exposure = 1.15
