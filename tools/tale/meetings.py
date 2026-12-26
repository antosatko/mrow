"""The meetings of the trailer that build the hero up: the ghost, the first gun, the knight."""

from cast import *
from hero import Hero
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


def swamp(shot):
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
    p = np.c_[rng.uniform(-60, 60, 300), rng.uniform(5, 130, 300)]
    p = land(rng, p, height, lambda x, y: np.abs(x - path(y)) > 4.2)
    scatter(dead, p - (0, 0, 0.3), 1.5, rng, tilt=0.10)
    for x, y, yaw, size in ((-5.0, 8.5, 0.4, 1.35), (6.6, 12.0, 2.0, 1.6), (-6.2, 20, 4.0, 1.7), (5.8, 25, 5.0, 1.5)):
        again(dead[int(yaw) % 4], (x, y, h(x, y) - 0.3), yaw, size)
    low = props("reeds", "reeds-1", "reeds-2", "marsh-plants", "sedge", "sedge-1")
    p = land(rng, near_and_far(rng, 5200, 60, 0.8), height, lambda x, y: (np.abs(x - path(y)) > 2.7) & (y > 4.5))
    scatter(low, p, 0.9, rng)
    for i, name in enumerate(("glow-mushrooms", "glow-mushrooms-2", "glow-plants")):
        whole, kept = model(f"props/{name}.glb", keep=("glow",))
        for o in kept.values():
            glow_on(o, (0.08, 0.75, 0.55), 1.3)
            o.parent = None
            p = land(np.random.default_rng(50 + i), near_and_far(np.random.default_rng(50 + i), 260, 40, 0.8), height, lambda x, y: np.abs(x - path(y)) > 2.4)
            p = p[p[:, 2] > -0.1]
            scatter([store(o)], p, 1.0, np.random.default_rng(9))
            scatter([store(whole)], p, 1.0, np.random.default_rng(9))
    # Fireflies; most of them round what lies in the water on the left.
    flies = drops("flies")
    flies.data.materials.clear()
    flies.data.materials.append(material("fly", lambda n: n.add("ShaderNodeEmission", {0: rgba(0.62, 1.0, 0.30), 1: 90.0}).outputs[0]))
    q = np.concatenate([np.c_[rng.uniform(-14, 14, 170), rng.uniform(4, 40, 170), rng.uniform(0.4, 3.4, 170)], rng.normal(0, 1, (110, 3)) * (1.5, 2.0, 0.7) + (-6.0, 15.0, 1.3)])
    pour(flies, q[q[:, 2] > 0.25], rng.uniform(0.010, 0.022, len(q))[q[:, 2] > 0.25])
    lamp("POINT", (-6.0, 15.0, 1.3), 60, (0.55, 1.0, 0.35), 1.2)
    sunk, = props("ghost-wreck")
    again(sunk, (-6.0, 15.0, -0.35), 0.8, 1.0, (0.25, 0.32))
    g = ghost()
    y = 15.2
    place(g, (path(y) - 1.15, y, h(path(y), y) + 0.12), math.pi - 0.05)
    hero = Hero(0, dirt=0.5)
    y = 8.2
    hero.body.location = (path(y) + 0.75, y, h(path(y), y) + hero.STANDS)
    hero.body.rotation_quaternion = Euler((0, 0, math.pi - 0.22)).to_quaternion()
    look((-0.75, 1.9, 0.80), (0.55, 9.4, 1.22), 27, focus=6.0, stop=4.0)
    scene().view_settings.exposure = 1.25
    lamp("AREA", (-1.6, 3.2, 2.6), 26, (0.55, 0.85, 1.0), 2.0, (0.9, 8.0, 1.0))
    lamp("POINT", (-0.6, 12.6, 1.9), 160, (0.30, 1.0, 0.62), 0.5)


def first_shot(shot):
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
    hero.body.location, hero.body.rotation_quaternion = (0, 8.0, hero.STANDS + 0.02), Euler((0, 0, math.pi + 0.38)).to_quaternion()
    hero.mount.rotation_euler = (0, 0, -0.16)
    # Flame at both muzzles, brass in the air, smoke left by the shots before.
    way = Euler((0, 0, math.pi + 0.22)).to_matrix()
    water = Water(11)
    turn = Euler((0, 0, math.pi + 0.38)).to_matrix()
    for side in (-0.13, 0.13):
        muzzle = Vector((0, 8.0, hero.STANDS + 0.02)) + turn @ Vector((0, -0.2, 0.72)) + way @ Vector((side, 1.27, 0.37))
        d = np.array(way @ Vector((0, 1, 0)))
        for reach, size in ((0.05, 0.10), (0.22, 0.17), (0.45, 0.13), (0.68, 0.08)):
            water.puff(-0.03, np.array([muzzle]) + d * reach, np.zeros((1, 3)), size, 0.0, 1.0, 1.0, 0.4, glow=2.6)
        lamp("POINT", muzzle + Vector(d) * 0.5, 1100, (1.0, 0.58, 0.24), 0.14)
    water.puff(-1.0, np.array(muzzle) + rng.normal(0, 0.45, (9, 3)) + (0.9, -0.2, 0.7), np.tile([0.3, -0.4, 0.5], (9, 1)), 0.25, 0.6, 1.2, 0.10, 3.0)
    brass = drops("brass")
    brass.data.materials.clear()
    brass.data.materials.append(material("brass", lambda n: n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(0.85, 0.52, 0.18), "Metallic": 1.0, "Roughness": 0.22}).outputs[0]))
    pour(brass, np.array([0.1, 7.7, 1.9]) + rng.normal(0, 1, (26, 3)) * (0.75, 0.6, 0.35), np.full(26, 0.012))
    water.throw(-0.1, np.array([[0, 0, -50.0]]), np.zeros((1, 3)), 0.01, 1.0)
    water.ready()
    look((-1.65, 2.6, 0.62), (0.15, 8.0, 1.22), 29, focus=5.0, stop=2.8)
    water.show(0.0, np.array(scene().camera.location))
    scene().view_settings.exposure = 1.2


def knight(shot):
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
    old, _ = tank(0.10)
    place(old, (-0.6, 13.5, h(-0.6, 13.5) + 0.02), math.pi - 0.20)
    young, _ = spotter(0.35)
    place(young, (-4.6, 11.4, h(-4.6, 11.4) + 0.02), math.pi + 0.45)
    # The mark it knows, on a stone it has parked beside.
    stone, = props("rune-stone-2")
    again(stone, (4.6, 11.2, h(4.6, 11.2) + 0.2), 2.6, 1.15, (0.05, -0.06))
    hero = Hero(2, dirt=0.55)
    hero.body.location = (2.7, 6.0, h(2.7, 6.0) + hero.STANDS + 0.05)
    hero.body.rotation_quaternion = Euler((0, 0, 0.42)).to_quaternion()
    # Light through the crowns.
    for x, y, wide in ((-0.8, 12.5, 1.7), (-4.6, 11.8, 1.1), (5.5, 18, 1.4), (-1.5, 24, 1.6)):
        foot = Vector((x, y, h(x, y)))
        beam(foot + SUN * 34, foot - SUN * 4, 38, wide, (1.0, 0.88, 0.50), 0.16)
        lamp("SPOT", foot + SUN * 34, 60000, (1.0, 0.86, 0.55), 0.5, foot, 5.5, 0.6)
    look((0.3, -0.6, h(0.3, -0.6) + 1.35), (-0.1, 13.0, h(0, 13) + 1.65), 29, focus=12.0, stop=4.0)
    scene().view_settings.exposure = 1.5
