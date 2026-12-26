"""The meetings of the trailer that build the hero up: the ghost, the first gun, the knight."""

from cast import *
from take import *
from opening import land, near_and_far
from water import Water, drops, pour

NIGHT = {
    "low": (rgba(0.030, 0.050, 0.075), rgba(0.10, 0.16, 0.20)), "high": (rgba(0.006, 0.011, 0.024), rgba(0.015, 0.028, 0.050)),
    "lit": (rgba(0.020, 0.030, 0.045), rgba(0.16, 0.22, 0.26)), "shade": (rgba(0.006, 0.009, 0.015), rgba(0.020, 0.030, 0.042)), "clear": 0.53,
    "sun": (0.55, (0.55, 0.75, 1.0)), "halo": rgba(0.28, 0.38, 0.46),
}


def still_water(wet=(0.004, 0.009, 0.007)):
    def build(n):
        at = n.add("ShaderNodeNewGeometry").outputs["Position"]
        ripple = n.noise(at, 1.4, 3.0, 0.5, 0.6)
        scum = n.ramp(n.noise(at, 0.55, 9.0, 0.66, 0.8), 0.55, 0.62)
        bump = n.add("ShaderNodeBump", {"Height": ripple, "Strength": 0.10, "Distance": 0.08})
        colour = n.mix(scum, rgba(*wet), rgba(0.040, 0.060, 0.018))
        return n.add("ShaderNodeBsdfPrincipled", {"Base Color": colour, "Roughness": n.math("ADD", 0.03, n.math("MULTIPLY", scum, 0.5)), "Normal": bump, "IOR": 1.33}).outputs[0]
    return mesh("still-water", [(-300, -300, 0), (300, -300, 0), (300, 300, 0), (-300, 300, 0)], [[0, 1, 2, 3]], material("still-water", build))


def swamp(take):
    """The lights that lead it astray, and what owns them."""
    mood(sun=(0.25, 1.0, 0.28), sky=NIGHT, fog={"density": 0.014, "height": 4.5, "gold": rgba(0.22, 0.42, 0.42), "cool": rgba(0.045, 0.085, 0.095), "bright": 0.42, "base": 0.42})
    sky()
    rng = np.random.default_rng(4)
    path = lambda y: 0.6 + 1.5 * np.sin(y * 0.07)
    height = lambda x, y: np.where(np.abs(x - path(y)) < 2.2, 0.32, 0.32 - 0.5 * (np.abs(x - path(y)) - 2.2)) .clip(-0.9) + 0.16 * fbm(np.c_[x, y, 0 * x] * 0.4, 4, 3) + 1.25 * np.maximum(0, fbm(np.c_[x, y, 0 * x] * 0.055, 3, 14) - 0.10) * (np.abs(x - path(y)) > 3)
    h = lambda x, y: float(height(np.array([float(x)]), np.array([float(y)]))[0])
    ground(height, 160, 1.0, soil=(0.030, 0.022, 0.014), cover=(0.020, 0.030, 0.010), wet=0.9, track=lambda x, y: 1.0 * (np.abs(x - path(y)) < 1.6))
    still_water()
    dead = props("dead_tree", "dead_tree-1", "dead_tree-2", "dead_tree-3")
    p = np.c_[rng.uniform(-60, 60, 300), rng.uniform(5, 150, 300)]
    p = land(rng, p, height, lambda x, y: np.abs(x - path(y)) > 4.2)
    scatter(dead, p - (0, 0, 0.3), 1.5, rng, tilt=0.10)
    for x, y, yaw, size in ((-5.0, 8.5, 0.4, 1.35), (6.6, 12.0, 2.0, 1.6), (-6.2, 20, 4.0, 1.7), (5.8, 25, 5.0, 1.5)):
        again(dead[int(yaw) % 4], (x, y, h(x, y) - 0.3), yaw, size)
    low = props("reeds", "reeds-1", "reeds-2", "marsh-plants", "sedge", "sedge-1")
    p = land(rng, np.c_[rng.uniform(-17, 17, 7600), rng.uniform(-4, 112, 7600)], height, lambda x, y: np.abs(x - path(y)) > 2.8)
    scatter(low, p, 0.9, rng)
    for i, name in enumerate(("glow-mushrooms", "glow-mushrooms-2", "glow-plants")):
        whole, kept = model(f"props/{name}.glb", keep=("glow",))
        for o in kept.values():
            glow_on(o, (0.08, 0.75, 0.55), 1.3)
            o.parent = None
            spots = np.random.default_rng(50 + i)
            p = land(spots, np.c_[spots.uniform(-13, 13, 520), spots.uniform(-2, 105, 520)], height, lambda x, y: np.abs(x - path(y)) > 2.4)
            p = p[p[:, 2] > -0.1]
            scatter([store(o)], p, 1.0, np.random.default_rng(9))
            scatter([store(whole)], p, 1.0, np.random.default_rng(9))
    # Fireflies; most of them round what lies in the water on the left.
    flies = drops("flies")
    flies.data.materials.clear()
    flies.data.materials.append(material("fly", lambda n: n.add("ShaderNodeEmission", {0: rgba(0.62, 1.0, 0.30), 1: 90.0}).outputs[0]))
    # They gather round something sunken.
    q = np.concatenate([np.c_[rng.uniform(-14, 14, 420), rng.uniform(2, 95, 420), rng.uniform(0.4, 3.4, 420)], rng.normal(0, 1, (130, 3)) * (1.4, 2.0, 0.7) + (-5.6, 34.0, 1.3)])
    q = q[(q[:, 2] > 0.25) & (np.abs(q[:, 0] - path(q[:, 1])) > 1.3)]
    size, phase = rng.uniform(0.010, 0.020, len(q)), rng.uniform(0, 6.28, (len(q), 3))
    take.each(lambda t, eye: pour(flies, q + 0.35 * np.sin(phase + t * np.array([1.3, 1.0, 1.7])), size * (0.35 + 0.65 * np.clip(np.sin(phase[:, 0] * 3 + t * 2.6), 0, 1))))
    lamp("POINT", (-5.6, 34.0, 1.3), 60, (0.55, 1.0, 0.35), 1.2)
    sunk, = props("ghost-wreck")
    again(sunk, (-5.6, 34.0, -0.30), 0.8, 1.0, (0.25, 0.32))
    # The hero flees towards us; the ghost is always a little nearer.
    hero = Hero(0, dirt=0.5)
    back = lambda side: lambda s: (path(-s) + side(-s), -s)
    pace = lambda t: 8.2 + 0.4 * t
    run = take.drive(hero, Run(back(lambda y: 0.55 + 0.25 * np.sin(y * 0.4)), height, pace, -66.0, take.length))
    hunt = Run(back(lambda y: -0.75 + 0.5 * np.sin(y * 0.23)), height, lambda t: pace(t) + 1.05, -82.0, take.length, (0.72, 1.25))
    take.key(ghost(), lambda t: (hunt.at(t)[0] + Vector((0, 0, 0.16 + 0.07 * math.sin(t * 2.3))), hunt.turned(t)))
    chill = lamp("AREA", (0, 0, 0), 30, (0.55, 0.85, 1.0), 2.0)

    def film(t):
        at, _ = run.at(t)
        y = at.y - (6.6 + 0.5 * math.sin(t * 0.7))
        eye = Vector((float(path(y)) - 1.15 + 0.08 * t, y, 1.18))
        return eye, at + Vector((-0.35, 0.8, 1.12)), 27, (at - eye).length - 1.4

    take.key(chill, lambda t: (film(t)[0] + Vector((-0.6, 1.2, 2.0)), aim(chill, run.at(t)[0] + Vector((0, 0, 0.8)))))
    take.camera(film, shake=0.022, stop=4.0)
    scene().view_settings.exposure = 1.25


def first_shot(take):
    """Dark, then its own gun shows it to us."""
    mood(sun=(-0.6, 1.0, 0.35), sky=NIGHT, fog={"density": 0.007, "height": 8.0, "gold": rgba(0.10, 0.16, 0.22), "cool": rgba(0.035, 0.050, 0.075), "bright": 0.3, "base": 0.35})
    sky()
    rng = np.random.default_rng(5)
    height = lambda x, y: 0.10 * fbm(np.c_[x, y, 0 * x] * 0.35, 4, 3) + 3.0 * np.clip((np.abs(x) - 7) / 30, 0, 1) * (1 + fbm(np.c_[x, y, 0 * x] * 0.05, 3, 8))
    ground(height, 180, 1.0, soil=(0.050, 0.037, 0.026), cover=(0.030, 0.036, 0.012), wet=1.0, track=lambda x, y: 1.0 * (np.abs(x) < 4.5))
    trees = props("tree-2", "tree-4", "tree-7", "dead_tree-1")
    p = np.c_[rng.uniform(-70, 70, 420), rng.uniform(-10, 120, 420)]
    scatter(trees, land(rng, p, height, lambda x, y: np.abs(x) > 8), 1.1, rng)
    blades = [grass(f"night-{i}", np.random.default_rng(i), 0.35, 40, 0.28) for i in range(2)]
    p = np.c_[rng.uniform(-22, 22, 16000), 70 * rng.random(16000) ** 1.5 - 2]
    scatter(blades, land(rng, p, height, lambda x, y: np.abs(x) > 4.4), 1.0, rng)
    hero = Hero(1, dirt=0.65)
    spot, turn = Vector((0, 8.0, hero.STANDS + 0.02)), math.pi + 0.38
    # Out of the dark, three bursts; each round shows it for an instant.
    rounds = [b + k * 0.092 for b, n in ((0.55, 4), (1.45, 7), (2.60, 11)) for k in range(n)]
    kick = lambda t: sum(math.exp(-(t - r) * 26) for r in rounds if 0 <= t - r < 0.3)
    take.key(hero.body, lambda t: (spot + Vector((0, 0.012 * kick(t), 0.004 * kick(t))), Euler((0, 0, turn)).to_quaternion() @ Euler((-0.006 * kick(t), 0.004 * kick(t), 0)).to_quaternion()))
    swing = lambda t: glide([(0, -0.42), (1.4, -0.30), (2.5, -0.05), (4.4, -0.16)], t)[0]
    take.key(hero.mount, lambda t: (Vector((0, -0.2 - 0.030 * kick(t), 0.72)), Euler((0, 0, swing(t)))))
    take.lights(hero, lambda t: 0.0 if t < 3.75 else min(1.0, (t - 3.75) * 5))
    water = Water(11, floor=0.02, rise=0.25)
    brass_at, brass_way, brass_born = [], [], []
    for i, r in enumerate(rounds):
        way = Euler((0, 0, turn + swing(r))).to_matrix()
        side = -0.13 if i % 2 else 0.13
        muzzle = spot + Euler((0, 0, turn)).to_matrix() @ Vector((0, -0.2, 0.72)) + way @ Vector((side, 1.27, 0.37))
        d = np.array(way @ Vector((0, 1, 0)))
        for reach, size in ((0.05, 0.10), (0.20, 0.16), (0.42, 0.12), (0.62, 0.07)):
            size *= rng.uniform(0.75, 1.3)
            water.puff(r - 0.02, np.array([muzzle]) + d * reach, np.zeros((1, 3)), size, 0.0, 1.0, 1.0, 0.085, glow=3.4)
        water.puff(r, np.array([muzzle, muzzle]) + d * 0.5, d * rng.uniform(2, 6, (2, 1)), 0.10, 0.75, 2.6, 0.11, 1.5)
        s_ = d + rng.normal(0, 0.16, (14, 3))
        water.throw(r, np.tile(np.array(muzzle), (14, 1)), s_ * rng.uniform(6, 26, (14, 1)), 0.004, 2.0)
        take.flash(muzzle + Vector(d) * 0.5, 1500, (1.0, 0.58, 0.24), r, 0.075, 0.14, 0.02)
        brass_at.append(np.array(spot + Vector((0.1, -0.1, 1.05))))
        brass_way.append(np.array(way @ Vector((1.6, -0.3, 0))) + rng.normal(0, 0.35, 3) + (0, 0, 2.2))
        brass_born.append(r)
    # What it hits blows up behind us and lights its face.
    take.flash((3.0, -9.0, 2.5), 26000, (1.0, 0.42, 0.14), 3.62, 1.1, 1.6)
    brass = drops("brass")
    brass.data.materials.clear()
    brass.data.materials.append(material("brass", lambda n: n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(0.85, 0.52, 0.18), "Metallic": 1.0, "Roughness": 0.22}).outputs[0]))
    brass_at, brass_way, brass_born = np.array(brass_at), np.array(brass_way), np.array(brass_born)

    def eject(t, eye):
        age = (t - brass_born)[:, None]
        p = brass_at + brass_way * age - np.array([0, 0, 4.9]) * age**2
        out = age[:, 0] > 0
        pour(brass, np.maximum(p, (-99, -99, 0.03))[out], np.full(out.sum(), 0.012))

    take.each(eject)
    water.ready()
    take.each(water.show)
    keys = [(0, -2.25, 1.9, 0.52, 0.25, 8.0, 1.10, 30, 5.6), (4.4, -1.45, 3.0, 0.70, 0.10, 8.0, 1.25, 28, 4.6)]
    take.camera(lambda t: ((k := glide(keys, t))[:3], k[3:6], k[6], k[7]), shake=0.010, stop=2.8, jolts=[(r, 0.35) for r in rounds] + [(3.62, 1.6)])
    scene().view_settings.exposure = 1.2


def knight(take):
    """An old soldier under its branches, its apprentice at its side."""
    mood(sun=(-0.40, 1.0, 0.62), fog={"density": 0.0085, "height": 15.0, "gold": rgba(0.86, 0.80, 0.42), "cool": rgba(0.12, 0.19, 0.13), "bright": 0.75, "base": 0.30},
         sky={**NIGHT, "low": (rgba(0.30, 0.38, 0.34), rgba(0.95, 0.85, 0.55)), "high": (rgba(0.12, 0.20, 0.24), rgba(0.40, 0.48, 0.42)), "lit": (rgba(0.4, 0.45, 0.4), rgba(1.0, 0.9, 0.6)), "shade": (rgba(0.12, 0.15, 0.15), rgba(0.4, 0.38, 0.28)), "sun": (13.0, (1.0, 0.86, 0.56)), "halo": rgba(1.0, 0.85, 0.5)})
    sky()
    rng = np.random.default_rng(6)
    height = lambda x, y: 0.55 * fbm(np.c_[x, y, 0 * x] * 0.11, 4, 3) + 3.2 * np.clip((y - 16) / 34, 0, 1) + 1.0 * np.clip((np.abs(x) - 8) / 14, 0, 1)
    h = lambda x, y: float(height(np.array([float(x)]), np.array([float(y)]))[0])
    ground(height, 150, 0.9, soil=(0.045, 0.030, 0.018), cover=(0.040, 0.060, 0.012), track=lambda x, y: 0.8 * (np.abs(x + 0.4) < 1.7) * (y < 9))
    trees = props("tree-2", "tree-4", "tree-7", "tree-3", "tree-6")
    p = np.c_[rng.uniform(-60, 60, 620), rng.uniform(-14, 110, 620)]
    free = lambda x, y: ((np.abs(x) > 6.0) | (y > 21)) & (np.abs(x + 0.42 * (y - 14)) > 1.6)
    scatter(trees, land(rng, p, height, free) - (0, 0, 0.2), 1.6, rng)
    ferns = props("fern", "fern-1", "fern-2", "fern-3")
    p = land(rng, near_and_far(rng, 5200, 46, 0.85), height, lambda x, y: (np.hypot((x + 0.6) / 2.4, (y - 12.6) / 5.0) > 1) & (np.hypot(x + 4.6, y - 11.4) > 2.4) & (np.hypot(x - 2.7, y - 6.0) > 2.7) & (np.hypot(x, y) > 2.0))
    scatter(ferns, p, 0.85, rng)
    stones = props("moss-rock", "moss-rock-2", "moss-rock-4", "mossy-log", "stump")
    scatter(stones, land(rng, near_and_far(rng, 130, 36, 0.85), height, lambda x, y: (np.abs(x) > 3.6)), 1.2, rng)
    old, tower = tank(0.10)
    place(old, (-0.6, 13.5, h(-0.6, 13.5) + 0.02), math.pi - 0.20)
    young, small = spotter(0.35)
    place(young, (-4.6, 11.4, h(-4.6, 11.4) + 0.02), math.pi + 0.45)
    # The mark it knows, on a stone it has parked beside.
    stone, = props("rune-stone-2")
    again(stone, (4.6, 11.2, h(4.6, 11.2) + 0.2), 2.6, 1.15, (0.05, -0.06))
    hero = Hero(2, dirt=0.55)
    # It rolls up and stops; the squire sees it at once, the knight later.
    way = lambda s: (3.6 - 0.22 * s - 0.010 * s * s, s)
    take.drive(hero, Run(way, height, lambda t: 2.6 * max(0.0, 1 - t / 3.4) ** 0.8, 1.2, take.length))
    take.key(small, lambda t: (small.location.copy(), Euler((0, 0, glide([(0, 0.85), (1.5, 0.85), (2.1, -0.62), (6.5, -0.55)], t)[0]))))
    take.key(tower, lambda t: (tower.location.copy(), Euler((0, 0, glide([(0, 0.62), (2.9, 0.62), (5.0, -0.34), (6.5, -0.36)], t)[0]))))
    motes = drops("motes", (1.0, 0.95, 0.7))
    m, phase = np.c_[rng.uniform(-6, 6, 700), rng.uniform(1.5, 18, 700), rng.uniform(0.3, 5, 700)], rng.uniform(0, 6.28, (700, 3))
    take.each(lambda t, eye: pour(motes, m + (0.05 * t, 0, -0.04 * t) + 0.10 * np.sin(phase + t * 0.8), np.full(700, 0.0035)))
    # Light through the crowns.
    for x, y, wide in ((-0.8, 12.5, 1.7), (-4.6, 11.8, 1.1), (5.5, 18, 1.4), (-1.5, 24, 1.6)):
        foot = Vector((x, y, h(x, y)))
        beam(foot + SUN * 34, foot - SUN * 4, 38, wide, (1.0, 0.88, 0.50), 0.16)
        lamp("SPOT", foot + SUN * 34, 60000, (1.0, 0.86, 0.55), 0.5, foot, 5.5, 0.6)
    low, far = h(0.3, -0.6), h(0, 13)
    keys = [(0, 1.3, -1.6, low + 1.05, 0.7, 13, far + 1.35, 28, 9.0), (3.0, 0.5, -0.8, low + 1.25, 0.1, 13, far + 1.55, 29, 11.0), (6.6, -0.3, 0.6, low + 1.40, -0.5, 13, far + 1.65, 31, 11.0)]
    take.camera(lambda t: ((k := glide(keys, t))[:3], k[3:6], k[6], k[7]), stop=4.0)
    scene().view_settings.exposure = 1.5
