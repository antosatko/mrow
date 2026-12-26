"""The opening of the trailer: the meadow, the farm road and the lighthouse."""

from take import *
from water import drops, pour

MORNING = {
    "low": (rgba(0.42, 0.40, 0.46), rgba(1.25, 0.66, 0.34)), "high": (rgba(0.13, 0.22, 0.38), rgba(0.30, 0.42, 0.60)),
    "lit": (rgba(0.55, 0.42, 0.42), rgba(1.5, 0.75, 0.45)), "shade": (rgba(0.18, 0.19, 0.26), rgba(0.55, 0.36, 0.36)), "clear": 0.54,
    "sun": (6.5, (1.0, 0.66, 0.38)),
}


def near_and_far(rng, n, reach, cone, eye=(0, 0)):
    """Points in front of the camera, thick near it and thin far off."""
    r = reach * rng.random(n) ** 1.7 + 0.5
    a = rng.uniform(-cone, cone, n)
    return np.c_[eye[0] + r * np.sin(a), eye[1] + r * np.cos(a)]


def land(rng, points, height, keep=None):
    if keep is not None:
        points = points[keep(points[:, 0], points[:, 1])]
    return np.c_[points, height(points[:, 0], points[:, 1])]


def meadow(take):
    """It wakes among the wrecks, in flowers up to its bumper."""
    mood(sun=(-0.55, 1.0, 0.17), sky=MORNING, fog={"density": 0.0062, "height": 6.0, "gold": rgba(1.0, 0.56, 0.26), "cool": rgba(0.30, 0.34, 0.44), "bright": 0.9, "base": 0.26})
    sky()
    rng = np.random.default_rng(1)

    def height(x, y):
        p = np.c_[x, y, 0 * x]
        flat = np.clip((np.hypot(x, y - 6) - 9) / 40, 0, 1)
        return fbm(p * 0.013, 4, 3) * 13 * flat + 0.16 * fbm(p * 0.16, 3, 5) + 9 * np.clip((y - 60) / 200, 0, 1)

    ground(height, 420, 1.6)
    hero = Hero(0, dirt=0.20)
    at = np.array([0.0, 7.0])
    z = float(height(at[:1], at[1:])[0])
    # Asleep it hangs low on its springs; the spark goes through it, and it stands.
    wakes = 4.0
    turn = math.radians(160)

    def stands(t):
        k = t - wakes
        rise = 0.0 if k < 0 else 1 - math.exp(-3.2 * k) * math.cos(11 * k)
        shiver = 0.0 if k < 0 else math.exp(-2.2 * k) * math.sin(47 * k)
        return (at[0], at[1], z + hero.STANDS - 0.05 + 0.07 * rise), Euler((0, 0, turn)).to_quaternion() @ Euler((0.012 * shiver, 0.010 * shiver, 0)).to_quaternion()

    take.key(hero.body, stands)
    flicker = lambda t: 0.0 if t < wakes - 0.55 else (0.35 if (t * 13) % 1 < 0.45 else 0.0) if t < wakes else min(1.0, 0.45 + (t - wakes) * 0.8)
    take.lights(hero, flicker)
    wrecks = props("ghost-wreck", "parked-car-1", "parked-car-3", "parked-car")
    spots = [(-7.5, 13, 0.6, 0), (7.2, 15.5, 2.2, 1), (-3.2, 24, 1.2, 2), (11.5, 27, 0.2, 3), (-15, 30, 2.6, 1), (3.5, 38, 1.9, 2), (-9, 47, 0.5, 3), (20, 46, 1.1, 1), (-27, 56, 2.0, 2), (12, 64, 0.7, 3)]
    for x, y, yaw, k in spots:
        again(wrecks[k], (x, y, float(height(np.array([x]), np.array([y]))[0]) - (0.45 if k else 0.15)), yaw, 1, (rng.normal(0, 0.06), rng.normal(0, 0.09)))
    clear = lambda x, y: (np.abs(x * math.cos(0.35) + (y - 7) * math.sin(0.35)) > 1.0) | (np.abs((y - 7) * math.cos(0.35) - x * math.sin(0.35)) > 2.05)
    tufts = [grass(f"meadow-{i}", np.random.default_rng(i), h, 60, 0.26) for i, h in enumerate((0.24, 0.32, 0.42))]
    scatter(tufts, land(rng, near_and_far(rng, 90000, 95, 0.75), height, clear), rng.uniform(0.7, 1.3, 90000)[: 1], rng)
    red, white, blue = (0.75, 0.035, 0.015), (0.85, 0.83, 0.76), (0.10, 0.13, 0.62)
    # Each kind keeps to its own drifts.
    for k, (colour, heart, petals, size, tall) in enumerate(((red, (0.02, 0.01, 0.02), 5, 0.050, 0.50), (white, (0.75, 0.45, 0.03), 11, 0.030, 0.42), (blue, (0.05, 0.03, 0.2), 8, 0.026, 0.50))):
        blooms = [flower(f"bloom-{k}-{i}", np.random.default_rng(80 + 3 * k + i), colour, heart, petals, size, tall) for i in range(3)]
        p = near_and_far(rng, (15000, 9000, 6000)[k], 60, 0.75)
        p = p[fbm(np.c_[p * 0.13, 0 * p[:, 0]], 3, 8 + k) + rng.normal(0, 0.12, len(p)) > (0.0, 0.0, 0.05)[k]]
        scatter(blooms, land(rng, p, height, clear), 1.1, rng)
    trees = props("tree", "tree-5", "tree-9", "tree-1", "tree-10")
    p = np.c_[rng.uniform(-190, 190, 420), rng.uniform(62, 300, 420)]
    p = p[(np.abs(p[:, 0] + 0.52 * p[:, 1]) > 16) & (fbm(np.c_[p * 0.02, 0 * p[:, 0]], 2, 12) > -0.05)]
    scatter(trees, land(rng, p, height), 1.5, rng)
    # Seeds and gnats adrift in the light.
    seeds = drops("seeds", (1.0, 0.9, 0.7))
    n = 900
    float_, radius, phase = np.c_[rng.uniform(-9, 9, n), rng.uniform(1.5, 26, n), rng.uniform(0.3, 3.8, n)], rng.uniform(0.003, 0.009, n), rng.uniform(0, 6.28, (n, 3))
    take.each(lambda t, eye: pour(seeds, float_ + np.array([0.22, -0.05, 0.03]) * t + 0.12 * np.sin(phase + t * np.array([0.7, 0.9, 1.1])), radius))
    keys = [(0, 3.3, -0.6, 0.62, 0.1, 7.2, 0.86, 34, 6.3), (4.0, 2.5, 0.2, 0.72, -0.25, 7.2, 0.98, 32, 5.6), (9.2, 1.35, 1.3, 0.88, -0.6, 7.2, 1.06, 30, 4.7)]
    take.camera(lambda t: ((k := glide(keys, t))[:3], k[3:6], k[6], k[7]), stop=2.4)
    scene().view_settings.exposure = 0.55


def farm(take):
    """Small and alone between the fields. The stone in the corn sees it pass."""
    mood(sun=(0.75, 1.0, 0.42), sky={**MORNING, "sun": (6.0, (1.0, 0.80, 0.58)), "low": (rgba(0.42, 0.50, 0.60), rgba(1.0, 0.76, 0.52)), "clear": 0.55}, fog={"density": 0.0022, "height": 24.0, "gold": rgba(1.0, 0.78, 0.52), "cool": rgba(0.45, 0.52, 0.62), "bright": 0.7, "base": 0.34})
    sky()
    rng = np.random.default_rng(2)
    middle = lambda y: 7.0 + 9 * np.sin((y - 10) * 0.021) - 0.045 * y
    height = lambda x, y: fbm(np.c_[x, y, 0 * x] * 0.0065, 3, 21) * 11 * np.clip((np.hypot(x, y) - 12) / 70, 0, 1) + 0.05 * fbm(np.c_[x, y, 0 * x] * 0.5, 2, 5)
    h = lambda x, y: float(height(np.array([float(x)]), np.array([float(y)]))[0])
    ground(height, 520, 1.6, soil=(0.12, 0.085, 0.055), track=lambda x, y: 1.0 - np.clip((np.abs(x - middle(y)) - 1.9) / 1.0, 0, 1))
    corn = [grass(f"corn-{i}", np.random.default_rng(30 + i), 0.95, 34, 0.30, low=(0.10, 0.085, 0.022), high=(0.62, 0.40, 0.12), ears=1.0) for i in range(3)]
    verge = [grass(f"verge-{i}", np.random.default_rng(40 + i), 0.30, 50, 0.3) for i in range(2)]
    away = lambda x, y: np.abs(x - middle(y))
    p = near_and_far(rng, 170000, 230, 0.72)
    scatter(corn, land(rng, p, height, lambda x, y: (away(x, y) > 4.4) & (np.hypot(x + 4.3, y - 7.6) > 0.8)), 1.15, rng)
    p = np.c_[rng.uniform(-6, 6, 26000), 200 * rng.random(26000) ** 1.5]
    p[:, 0] += middle(p[:, 1])
    scatter(verge, land(rng, p, height, lambda x, y: (away(x, y) > 2.1) & (away(x, y) < 4.6)), 1.0, rng)
    stone, = props("rune-stone-1")
    again(stone, (-4.3, 7.6, h(-4.3, 7.6) + 0.25), 1.9, 1.0, (0.04, 0.10))
    for name, x, y, yaw, size in (("farmhouse", 38, 122, 2.6, 1), ("barn", 58, 134, 0.6, 1), ("windmill", 26, 140, 0.4, 1.5), ("silo", 70, 126, 0, 1), ("haystack", -26, 70, 0, 1.2), ("hay-wagon", 27, 66, 0.8, 1)):
        o, = props(name)
        again(o, (x, y, h(x, y)), yaw, size)
    trees = props("tree", "tree-5", "tree-9", "tree-10")
    p = np.c_[rng.uniform(-300, 300, 700), rng.uniform(150, 420, 700)]
    p = p[fbm(np.c_[p * 0.016, 0 * p[:, 0]], 2, 31) > 0.12]
    scatter(trees, land(rng, p, height), 1.4, rng)
    hero = Hero(0, dirt=0.30)
    take.drive(hero, Run(lambda s: (middle(s), s), height, lambda t: 9.5, 13.0, take.length))
    low = h(-1.6, -1.5)
    keys = [(0, -3.0, -1.7, low + 2.55, 4.2, 30, low + 1.2, 29), (4.4, -1.0, -1.4, low + 3.5, 2.7, 34, low + 1.5, 31)]
    take.camera(lambda t: ((k := glide(keys, t))[:3], k[3:6], k[6], 14), stop=8.0)
    scene().view_settings.exposure = 0.45


def lighthouse(take):
    """The last light, and what it shines on."""
    from spires import boulder, rock_material, sea
    mood(sun=(0.34, 1.0, 0.045), fog={"density": 0.0018, "height": 16.0, "gold": rgba(1.0, 0.42, 0.20), "cool": rgba(0.20, 0.22, 0.38), "bright": 1.1, "base": 0.30},
         sky={"low": (rgba(0.20, 0.22, 0.38), rgba(1.3, 0.42, 0.16)), "high": (rgba(0.05, 0.08, 0.20), rgba(0.16, 0.20, 0.42)), "lit": (rgba(0.18, 0.14, 0.24), rgba(1.6, 0.42, 0.22)), "shade": (rgba(0.04, 0.045, 0.09), rgba(0.30, 0.12, 0.17)), "clear": 0.52, "sun": (4.5, (1.0, 0.42, 0.18))})
    sky()
    sea()
    rng = np.random.default_rng(3)

    def height(x, y):
        # A tongue of land that ends in a rock for the tower.
        p = np.c_[x, y, 0 * x]
        off = np.abs(x + 6 - 8 * np.sin(y * 0.03)) - (7 + 3 * fbm(p * 0.05, 3, 4))
        off = np.where(y > 58, np.hypot(x + 0, y - 58) - 17 - 4 * fbm(p * 0.06, 3, 6), off)
        off = np.where(y < 62, np.minimum(off, np.hypot(x - 0, y - 58) - 17), off)
        top = 4.2 + 0.030 * np.clip(y, 0, 60) + 0.8 * fbm(p * 0.09, 4, 9)
        return np.where(off < 0, top, top - off * 1.5 - 1.6 * (off > 0) * np.abs(fbm(p * 0.35, 3, 2)))

    h = lambda x, y: float(height(np.array([float(x)]), np.array([float(y)]))[0])
    path = lambda y: -6 + 8 * np.sin(y * 0.03)
    land_ = ground(height, 110, 0.8, soil=(0.10, 0.080, 0.060), cover=(0.055, 0.060, 0.022), track=lambda x, y: 1.0 - np.clip((np.abs(x - path(y)) - 1.5) / 1.2, 0, 1))
    rocks = [store(boulder(f"b{i}", i)) for i in range(4)]
    p = np.c_[rng.uniform(-32, 32, 5200), rng.uniform(-20, 82, 5200)]
    z = height(p[:, 0], p[:, 1])
    slope = (z > -1.5) & (z < 3.4)
    scatter(rocks, np.c_[p, z][slope], rng.uniform(0.6, 1.9), rng, tilt=0.8)
    tower, kept = model("props/lighthouse.glb", keep=("panes",), skip=())
    place(tower, (2, 60, h(2, 60) + 0.6), -0.5)
    light = Vector((2, 60, h(2, 60) + 0.6 + 20.3))
    target = Vector((-150, 215, 1))
    # The light goes round, and is over the wrecks when the music asks.
    round_ = math.atan2(target.y - light.y, target.x - light.x)

    def shines(t, back=0.0):
        a = round_ + (t - 5.6) * 0.42 + back
        return light, aim(sweep, light + Vector((math.cos(a) * 210, math.sin(a) * 210, -19 if not back else 19)))

    sweep = beam(light, target, 330, 13, (1.0, 0.86, 0.60), 0.85)
    take.key(sweep, shines)
    take.key(beam(light, target, 200, 8, (1.0, 0.86, 0.60), 0.35), lambda t: shines(t, math.pi))
    take.key(lamp("SPOT", light, 3.2e6, (1.0, 0.86, 0.62), 0.4, target, 6.5, 0.5), shines)
    lamp("POINT", light, 2600, (1.0, 0.80, 0.50), 0.5)
    for path_, at, yaw, tilt in (("ships/river-monitor-wreck.glb", (-118, 186, 0.6), 1.9, (0.10, 0.28)), ("ships/omd-wreck.glb", (-72, 150, -0.2), 0.7, (-0.14, -0.35)), ("ships/omd-wreck.glb", (-170, 250, 0.0), 2.7, (0.3, 0.2))):
        o, _ = model(path_)
        place(o, at, yaw, 1.0, tilt)
    tufts = [grass(f"dune-{i}", np.random.default_rng(60 + i), 0.42, 50, 0.28, low=(0.06, 0.06, 0.02), high=(0.34, 0.30, 0.12)) for i in range(3)]
    p = np.c_[rng.uniform(-24, 18, 46000), rng.uniform(-14, 78, 46000)]
    p = land(rng, p, height, lambda x, y: np.abs(x - path(y)) > 1.7)
    scatter(tufts, p[p[:, 2] > 3.2], 1.0, rng)
    hero = Hero(0, dirt=0.35)
    take.drive(hero, Run(lambda s: (path(s), s), height, lambda t: 4.6 - 0.25 * t, 6.5, take.length))
    low = h(-7, -1)
    keys = [(0, -11.2, -3.0, low + 1.0, -5.0, 40, 11.0, 24), (8.7, -9.4, 1.0, low + 3.0, -2.2, 42, 13.0, 27)]
    take.camera(lambda t: ((k := glide(keys, t))[:3], k[3:6], k[6], 16), stop=5.6)
