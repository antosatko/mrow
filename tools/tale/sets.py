"""The places of the trailer: the plain at dusk, the swamp, the woods, and the night they share."""

from cast import glow_on
from kit import *
from water import drops, pour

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


def dusk():
    mood(sun=(-0.35, 1.0, 0.10), fog={"density": 0.0070, "height": 12.0, "gold": rgba(1.0, 0.34, 0.10), "cool": rgba(0.13, 0.12, 0.17), "bright": 1.4, "base": 0.24},
         sky={"low": (rgba(0.16, 0.14, 0.20), rgba(1.2, 0.34, 0.10)), "high": (rgba(0.04, 0.045, 0.09), rgba(0.18, 0.13, 0.20)), "lit": (rgba(0.14, 0.09, 0.12), rgba(1.6, 0.36, 0.12)), "shade": (rgba(0.04, 0.035, 0.05), rgba(0.20, 0.07, 0.06)), "clear": 0.44, "sun": (6.0, (1.0, 0.42, 0.16))})
    sky()


def field(rng, height, long, keep, tufts=30000):
    """Dry land with a track through it, from y -30 to `long`."""
    ground(height, max(260, long + 60), 1.0, soil=(0.075, 0.050, 0.034), cover=(0.050, 0.046, 0.018), wet=0.4, track=lambda x, y: 1.0 * (np.abs(x - 0.4) < 4.6))
    trees = props("tree-2", "tree-4", "dead_tree-1", "dead_tree-3")
    p = np.c_[rng.uniform(-150, 150, 800), rng.uniform(-60, long + 160, 800)]
    scatter(trees, land(rng, p, height, lambda x, y: (np.abs(x) > 26) & keep(x, y)), 1.4, rng)
    blades = [grass(f"burnt-{i}", np.random.default_rng(i), 0.34, 40, 0.28, low=(0.05, 0.04, 0.012), high=(0.30, 0.21, 0.07)) for i in range(2)]
    p = np.c_[rng.uniform(-26, 26, tufts), rng.uniform(-20, long, tufts)]
    scatter(blades, land(rng, p, height, lambda x, y: (np.abs(x - 0.4) > 4.0) & keep(x, y)), 1.0, rng)


def swamp_land(take):
    """The causeway through the swamp, along Y; gives its middle `path(y)` and `height`."""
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
    return path, height


def night(clear=0.53, fog=0.010):
    mood(sun=(0.30, 1.0, 0.32), sky={**NIGHT, "clear": clear}, fog={"density": fog, "height": 9.0, "gold": rgba(0.16, 0.24, 0.32), "cool": rgba(0.040, 0.062, 0.090), "bright": 0.42, "base": 0.40})
    sky()


def daylight():
    """Late light in green air."""
    mood(sun=(-0.40, 1.0, 0.62), fog={"density": 0.0085, "height": 15.0, "gold": rgba(0.86, 0.80, 0.42), "cool": rgba(0.12, 0.19, 0.13), "bright": 0.75, "base": 0.30},
         sky={**NIGHT, "low": (rgba(0.30, 0.38, 0.34), rgba(0.95, 0.85, 0.55)), "high": (rgba(0.12, 0.20, 0.24), rgba(0.40, 0.48, 0.42)), "lit": (rgba(0.4, 0.45, 0.4), rgba(1.0, 0.9, 0.6)), "shade": (rgba(0.12, 0.15, 0.15), rgba(0.4, 0.38, 0.28)), "sun": (13.0, (1.0, 0.86, 0.56)), "halo": rgba(1.0, 0.85, 0.5)})
    sky()


def woods(take, open_):
    """A wood round a clearing: `open_(x, y)` is below 1 where no tree stands."""
    rng = np.random.default_rng(6)
    height = lambda x, y: 0.55 * fbm(np.c_[x, y, 0 * x] * 0.11, 4, 3) * np.clip(open_(x, y), 0.15, 1) + 3.2 * np.clip((y - 20) / 34, 0, 1)
    h = lambda x, y: float(height(np.array([float(x)]), np.array([float(y)]))[0])
    ground(height, 150, 0.9, soil=(0.045, 0.030, 0.018), cover=(0.040, 0.060, 0.012), track=lambda x, y: 1.0 * (open_(x, y) < 0.5))
    trees = props("tree-2", "tree-4", "tree-7", "tree-3", "tree-6")
    p = np.c_[rng.uniform(-60, 60, 620), rng.uniform(-14, 110, 620)]
    scatter(trees, land(rng, p, height, lambda x, y: open_(x, y) > 1.0) - (0, 0, 0.2), 1.6, rng)
    ferns = props("fern", "fern-1", "fern-2", "fern-3")
    p = land(rng, near_and_far(rng, 5200, 46, 0.85), height, lambda x, y: open_(x, y) > 0.55)
    scatter(ferns, p, 0.85, rng)
    stones = props("moss-rock", "moss-rock-2", "moss-rock-4", "mossy-log", "stump")
    scatter(stones, land(rng, near_and_far(rng, 130, 36, 0.85), height, lambda x, y: open_(x, y) > 0.9), 1.2, rng)
    return h, height, rng
