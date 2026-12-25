"""The quiet before the end, the end, and the cat."""

import math

import numpy as np
from mathutils import Matrix, Vector

from air import *
from cars import *
from plants import *
from shots_calm import BIRCH, BROAD, PINES, along_road, poles, road_points, road_x, run
from sprites import GLOW, PUFF, WISP, Effects
from stage import *


def marsh(x, y):
    """Banks and pools round the wreck at the origin, and a track in from -Y."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    bank = 0.5 * np.exp(-(x**2 / 30 + (y - 0.5) ** 2 / 24))
    lane = 0.42 * np.exp(-((x + 1.2 - 0.05 * y) ** 2) / 7) * smooth(6, -4, y)
    return np.maximum(bank, lane) + 0.36 * fbm(x, y, 9, 4, 301) + np.maximum(np.hypot(x, y) - 34, 0) * 0.03 - 0.17


def swamp_set(n, ghost=False):
    land(marsh, land_material(dry=0.1, wet=0.55, tint=(0.55, 0.62, 0.55), top="soil"), (0, 10), (26, 34), 300, (360, 400), 0.24)
    pool(-0.05, 220, ripple=0.10, scale=0.7)
    rng = np.random.default_rng(7)
    trees = [("dead_tree", -6.4, 6.5, 1.25), ("dead_tree-1", 7.4, 7.5, 1.3), ("dead_tree-2", -11, 14, 1.5), ("dead_tree-3", 12, 16, 1.5), ("dead_tree", 3.5, 24, 1.4), ("dead_tree-2", 7.5, -6.5, 1.2), ("tree-10", -15, 20, 1.4), ("tree-11", 16, 25, 1.5), ("tree-10", 6, 33, 1.5), ("tree-11", -7, 34, 1.6), ("tree-10", 26, 34, 1.6), ("tree-11", -28, 31, 1.6), ("tree-10", -21, 3, 1.4), ("tree-11", 20, 6, 1.4), ("tree-10", 15, -12, 1.3), ("tree-11", -16, -12, 1.3)]
    for name, x, y, size in trees:
        place(f"props/{name}", (x, y, float(marsh(x, y)) - 0.15), float(rng.uniform(0, 360)), size)
    wood(["tree-10", "tree-11", "dead_tree-1", "dead_tree-3"], marsh, 120, (-90, 90, 38, 130), 5, (1.3, 1.9), None, name="far", thin=0.3, shadow=False)
    lane = lambda x, y: ~((np.abs(x + 1.2 - 0.05 * y) < 2.3) & (y < 2))
    # Nothing stands between the cameras and what they look at.
    aside = lambda x, y: np.abs(x - 3.3 + (y + 15) * 0.2) - 1.7 - (y + 15) * 0.16
    seen = lambda x, y: (y < -16.5) | (y > 4) | (aside(x, y) > 0)
    wood(["reeds", "reeds-1", "reeds-2"], marsh, 1100, (-24, 24, -22, 34), 2, (0.7, 1.2), lambda x, y: lane(x, y) & seen(x, y) & (np.hypot(x, y) > 3.6) & (marsh(x, y) < 0.05), name="reeds", sway=0.05)
    wood(["fern", "fern-1", "weeds", "weeds-2"], marsh, 420, (-18, 18, -20, 24), 3, (0.5, 1.1), lambda x, y: lane(x, y) & (np.hypot(x, y) > 3.2) & (marsh(x, y) > 0.02), name="ferns", sway=0.05)
    for k, (name, x, y, size) in enumerate((("glow-mushrooms", -3.1, -1.4, 1.0), ("glow-mushrooms-1", 3.4, -2.2, 1.0), ("glow-mushrooms-3", -4.6, 2.2, 1.1), ("glow-mushrooms-2", 4.6, 2.6, 1.1), ("glow-mushrooms-1", -1.6, 3.6, 1.1), ("glow-mushrooms-2", -6.4, 4.8, 1.3), ("glow-mushrooms", 5.4, -5.4, 1.1), ("glow-mushrooms-3", -4.4, -7.6, 1.1))):
        z = float(marsh(x, y))
        place(f"props/{name}", (x, y, z - 0.02), 47 * k, size)
        light("POINT", (x, y, z + 0.6), power=14, colour=(0.2, 1, 0.72), size=0.25, shadow=False)
    place("props/ghost-wreck", (0.3, 0.4, float(marsh(0.3, 0.4)) + 0.02), 128)
    for x, y, cover in ((-4.4, -3.6, "hook-cover"), (4.9, -0.8, "hook-cover-1"), (-5.4, 1.6, "hook-cover"), (5.2, 5.2, "hook-cover-1")):
        turn = math.degrees(math.atan2(-(-1.2 - x), -8 - y))
        place("weapons/hook-turret", (x, y, float(marsh(x, y))), turn, 1.1)
        place(f"props/{cover}", (x, y + 0.5, float(marsh(x, y)) - 0.05), turn, 0.85)
    sky((0.05, 0.10, 0.11), (0.008, 0.016, 0.03), (-0.4, 1, 0.3), (0.12, 0.24, 0.24), (0.06, 0.1, 0.11), (0.012, 0.022, 0.03), 0.6, 0.7, seed=2)
    sun((-0.5, 0.8, 0.75), 0.5, (0.55, 0.82, 1), 2)
    fog(0.017, (0.72, 0.95, 0.9), 5, -0.3, 200, near=0.3, patch=0.6)


def fireflies(fx, n, count=420, centre=(0.3, 0.4, 1.5), spread=(3.4, 3.0, 1.5), out=0.0):
    """They gather over the wreck and wander outside it."""
    r = fx.rng
    for i in range(count):
        core = i < count * 0.6
        p = np.array(centre) + r.normal(0, 1, 3) * (np.array(spread) * (1 if core else 3.4))
        p[2] = max(abs(p[2]), 0.3)
        born = r.uniform(-4, n / FPS)
        for q in range(3):
            v = r.normal(0, 0.26, 3)
            start = born + q * 2.0
            fx.cards.add(start, p, GLOW, 2.1, v, 0.1, -0.02, (0.05, 0.05), 0, 0, (0.8, 1, 0.3), 1.0, 26)
            fx.cards.add(start, p, GLOW, 2.1, v, 0.1, -0.02, (0.34, 0.34), 0, 0, (0.6, 1, 0.25), 0.16, 5)
            p = p + v * 2.0


def swamp():
    """Fireflies. The car creeps in; its lamps die; others light up."""
    reset(9, True, True)
    n = 288
    swamp_set(n)
    car = Car("hatchback")
    k = np.arange(n + 20) / FPS
    v = 4.4 * (1 - smooth(3.6, 5.6, k - 20 / FPS))
    y = -21 + np.concatenate([[0], np.cumsum(v[:-1])]) / FPS
    car.drive(np.stack([-1.2 + 0.05 * y, y], 1), marsh, bumps=0.03, heading=np.full(n + 20, math.atan(-0.05)), steer=np.zeros(n + 20), slip=None)
    lamps = car.lamps(1300, (1, 0.86, 0.62), 48, volume=1.0)
    die = 212
    flick = np.array([1.0 if i < die - 30 else (0.0 if i >= die else (1.0 if (i * 7919 % 13) > 5 else 0.12)) for i in range(n)])
    for o in lamps:
        curve(o.data, "energy", 1300 * flick)
    np.linspace(0, 1, n)
    eye = np.stack([ease(4.4, 1.9, n), ease(-15.5, -14.6, n), ease(0.62, 1.35, n)], 1)
    look = np.stack([ease(-1.0, -0.1, n), ease(-6, 2.0, n), ease(0.75, 1.35, n)], 1)
    _, eyes = camera(eye, look, ease(27, 36, n), 0.16, focus=ease(9, 15.5, n), stop=2.8)
    glow = light("POINT", (0.3, 0.2, 2.2), power=120, colour=(0.78, 1, 0.4), size=0.8)
    glow.data.specular_factor = 0
    curve(glow.data, "energy", [150 * (1 + 0.15 * wobble(i / FPS, 4, 1.4)) for i in range(n)])
    light("AREA", (6, -20, 5), (0, -6, 0.5), 90, (0.5, 0.8, 1), 4)
    # It was behind the wreck all along.
    wake = 246
    gx, gy = 2.2, 13.5
    ghost = Car("ghost", skip=("5-engine",))
    ghost.stand((gx, gy, float(marsh(gx, gy)) + 0.35), 180 - 9)
    on = np.array([0.0 if i < wake else (1.0 if (i - wake) > 7 or (i - wake) % 4 < 2 else 0.0) for i in range(n)])
    for part in ("6-glow", "7-headlight-glow"):
        if part in ghost.parts:
            curve(ghost.parts[part], "hide_render", 1 - on)
    for o in ghost.lamps(1, (0.62, 0.92, 1), 40, volume=1.5):
        curve(o.data, "energy", 7000 * on)
    aura = light("POINT", (gx, gy - 0.5, 2.2), power=0, colour=(0.35, 0.85, 1), size=0.7)
    curve(aura.data, "energy", 260 * on * np.linspace(1, 1.6, n))
    fx = Effects((-0.5, 0.8, 0.75), (0.08, 0.13, 0.15), (0.03, 0.05, 0.05), (0.15, 0.05, 0))
    fireflies(fx, n)
    ghost.mats = ghost.mats * n
    for i in range(n):
        if on[i]:
            for s in (-0.62, 0.62):
                p = ghost.mats[0] @ Vector((s, 2.1, 0.02))
                fx.cards.add(i / FPS - 0.0101, p, GLOW, 0.0301, (0, 0, 0), 0, 0, (3.4, 3.4), 0, 0, (0.5, 0.88, 1), 0.5, 3, rise=0)
                fx.cards.add(i / FPS - 0.0101, p, GLOW, 0.0301, (0, 0, 0), 0, 0, (0.7, 0.7), 0, 0, (0.8, 0.96, 1), 1, 9, rise=0)
    for i in range(130):
        fx.cards.add(fx.rng.uniform(-6, n / FPS), (fx.rng.uniform(-16, 16), fx.rng.uniform(-13, 26), 0.35), WISP, fx.rng.uniform(5, 8), (0.25, 0, 0.02), 0.1, 0, (2.4, 6), fx.rng.uniform(0, 6), 0.05, (0.75, 1, 0.95), 0.32, rise=0.3)
    scene().view_settings.exposure = 1.45
    return n, [fx], eyes


def ghost():
    """It comes."""
    reset(8, True, True)
    n = 72
    swamp_set(n, True)
    it = Car("ghost", skip=("5-engine",))
    t = np.arange(n) / FPS
    y = 24 - 3 * t - 5.05 * t**2
    x = 1.7 * np.sin(t * 2.6) * (1 - t / 2.6)
    mats = []
    for i in range(n):
        z = 0.95 + 0.10 * math.sin(t[i] * 9) + 0.25 * math.exp(-((y[i] - 1) / 4) ** 2) * 3.0
        dx = float(np.gradient(x)[i]) * FPS
        mats.append(Matrix.Translation((x[i], y[i], z)) @ rot("Z", 180 + 3 * dx) @ rot("X", 3 + 5 * math.sin(t[i] * 5)) @ rot("Y", -4 * dx))
    it.fly(mats, 40, 0.1)
    for o in it.lamps(1500, (0.6, 0.92, 1), 46, volume=0.45):
        pass
    aura = light("POINT", power=420, colour=(0.32, 0.85, 1), size=0.6)
    bake(aura, [m @ Matrix.Translation((0, -0.4, 1.5)) for m in mats])
    under = light("POINT", power=240, colour=(0.3, 0.85, 1), size=0.5)
    bake(under, [m @ Matrix.Translation((0, 0, -0.7)) for m in mats])
    eye = np.stack([ease(-0.7, -0.4, n), np.full(n, -13.2), ease(1.0, 0.8, n)], 1)
    look = np.stack([x * 0.7, y - 1, 1.25 + 0 * t], 1)
    look[:, 1] = np.maximum(look[:, 1], -11)
    _, eyes = camera(eye, look, ease(32, 22, n), 0.4 + 3.2 * (t / t[-1]) ** 3, quick=6)
    light("POINT", (0.3, 0.2, 2.6), power=130, colour=(0.78, 1, 0.4), size=0.8).data.specular_factor = 0
    fx = Effects((0, 1, 0.3), (0.12, 0.3, 0.36), (0.05, 0.1, 0.11), (0, 0, 0), 3)
    fireflies(fx, n, 260, spread=(5, 4, 2))
    r = fx.rng
    it.glare(fx, n, (0.6, 0.93, 1), 2.6, 4, alpha=0.32)
    for i in range(n):
        m = mats[i]
        for _ in range(5):
            p = m @ Vector((r.normal(0, 0.8), r.uniform(-2.4, 1), r.uniform(-0.7, 0.8)))
            fx.cards.add(i / FPS, p, r.choice((PUFF, WISP)), r.uniform(0.7, 1.7), (r.normal(0, 0.5), r.uniform(0, 3), r.uniform(0.2, 1.6)), 1.4, -0.4, (0.5, 3.2), r.uniform(0, 6), 0.5, (0.5, 1.4, 1.7), 0.42, rise=0.05)
        for _ in range(7):
            p = m @ Vector((r.normal(0, 1), r.uniform(-1.5, 1.8), -0.8))
            fx.spark(i / FPS, r.uniform(0.3, 0.8), p, (r.normal(0, 2.2), r.uniform(-3, 5), r.uniform(1.5, 6)), 0.25, 0.018, (0.35, 0.85, 1), r.uniform(3, 14), 6)
    scene().view_settings.exposure = 1.0
    return n, [fx], eyes


def title():
    """Morning. The red car goes on over the hills, and the land does not end."""
    reset(8, True)
    n = 288
    height = along_road()
    toward = Vector((0.13, 1, 0.105))
    t = np.linspace(0, 1, n)
    car = Car("hatchback")
    car.drive(run(road_x, 40, np.full(n + 20, 20.0), 1.55), height, bumps=0.01, droop=0.06)
    land(height, land_material(dry=0.45), (0, 60), (60, 110), 3200, (520, 600), 0.6)
    ribbon(road_points(height, road_x, -40, 1100, 1.4), 3.3, asphalt(3.3))
    eye = np.stack([road_x(24) - 9 + 5 * t, 6 + 38 * t, float(height(road_x(20) - 8, 14)) + 13 + 17 * smooth(0, 1, t)], 1)
    look = np.stack([road_x(330) * 0.55 + 0 * t, 330 + 40 * t, float(height(road_x(300), 300)) + 27 + 12 * t], 1)
    _, eyes = camera(eye, look, 25, 0.12)
    off = lambda x, y, m=4.0: np.abs(x - road_x(y)) > m
    meadow(height, eye, look, 60000, lambda x, y: off(x, y, 3.7), 0.5, share=0.55, reach=150, dry=(0.36, 0.3, 0.1), fine=8, fov=75)
    poles(height, road_x, 20, 620)
    wood(BROAD + BIRCH, height, 1100, (-230, 230, 40, 420), 4, (0.9, 1.7), lambda x, y: off(x, y, 12) & (y > 75) & (fbm(x, y, 90, 2, 60) > 0.05), thin=0.3)
    wood(PINES, height, 3600, (-560, 560, 170, 1000), 5, (1.2, 2.2), lambda x, y: off(x, y, 15) & (fbm(x, y, 130, 2, 61) > -0.05), name="pines", thin=0.12, shadow=False)
    place("props/barn", (46, 128, float(height(46, 128))), 200)
    place("props/tall-silo", (60, 140, float(height(60, 140))), 0)
    place("props/windmill", (-38, 96, float(height(-38, 96))), 160, 1.6)
    sky((1.0, 0.58, 0.32), (0.11, 0.22, 0.46), toward, (3.0, 1.45, 0.6), (1.0, 0.56, 0.4), (0.24, 0.23, 0.34), 0.7, 0.95, disc=18, seed=33)
    sun(toward, 8.5, (1, 0.62, 0.34), 0.7)
    fog(0.0022, (1, 0.84, 0.68), 22, -10, 1700, patch=0.5)
    scene().view_settings.exposure = 0.4
    return n, [], eyes


def cat():
    """The lucky cat on the bonnet waves, as it does in the game."""
    reset(14, True)
    n = 90
    height = along_road()
    car = Car("hatchback")
    car.stand((road_x(0) + 1.55, 0, float(height(road_x(0) + 1.55, 0))), 0)
    seat = car.mats[0] @ Vector((0, 1.4, 0.13))
    _, parts = place("utilities/lucky-cat", seat, 180)
    paw = next(o for k, o in parts.items() if "paw" in k)
    shoulder = Vector((0.175, 0, 0.33))
    beat = 0.6
    waves = []
    for i in range(n):
        q = 0.5 - 0.5 * math.cos(i / FPS / beat * math.tau)
        waves.append(Matrix.Translation(shoulder) @ rot("X", 4 + 58 * q))
    bake(paw, waves)
    land(height, land_material(dry=0.7), (0, -20), (50, 70), 2600, (420, 520), 0.6)
    ribbon(road_points(height, road_x, -300, 60, 1.2), 3.3, asphalt(3.3))
    np.linspace(0, 1, n)
    eye = np.stack([seat.x + ease(-0.75, -0.6, n), np.full(n, seat.y + 1.75), seat.z + ease(0.36, 0.30, n)], 1)
    look = np.stack([np.full(n, seat.x - 0.17), np.full(n, seat.y), np.full(n, seat.z + 0.33)], 1)
    _, eyes = camera(eye, look, 34, 0.08, focus=1.75, stop=2.8)
    toward = Vector((0.4, -1, 0.17))
    off = lambda x, y, m=4.0: np.abs(x - road_x(y)) > m
    meadow(height, eye, look, 30000, lambda x, y: off(x, y, 3.7), 0.5, share=0.8, reach=90, dry=(0.42, 0.3, 0.1), fine=8, sway=0.2)
    wood(PINES, height, 2200, (-420, 420, -800, -90), 5, (1.2, 2.1), lambda x, y: off(x, y, 15) & (fbm(x, y, 130, 2, 61) > -0.05), name="pines", thin=0.12, shadow=False)
    sky((1.0, 0.6, 0.36), (0.13, 0.25, 0.48), toward, (2.8, 1.45, 0.65), (1.0, 0.62, 0.46), (0.26, 0.25, 0.35), 0.55, 0.95, disc=14, seed=33)
    sun(toward, 8, (1, 0.66, 0.38), 0.7)
    light("AREA", (seat.x - 1.8, seat.y + 2.4, seat.z + 1.8), seat, 90, (0.85, 0.92, 1), 1.5)
    fog(0.0024, (1, 0.86, 0.72), 22, -8, 1200)
    scene().view_settings.exposure = 0.35
    return n, [], eyes


SHOTS = {"swamp": swamp, "ghost": ghost, "title": title, "cat": cat}
