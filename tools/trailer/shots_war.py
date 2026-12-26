"""The third act: it shoots back."""

import math

import numpy as np
from mathutils import Matrix, Vector

from air import *
from cars import *
from plants import *
from shots_calm import BIRCH, BROAD, LOW, PINES, along_road
from shots_hunt import FERNS, Tank, Train, fall, path_mats, rails
from sprites import BALL, FLAME, GLOW, PUFF, WISP, Effects
from stage import *


def plain_land(seed, rough=0.5, far=170):
    """Open dry land inside a ring of mountains."""
    return lambda x, y: 2.6 * fbm(x, y, 90, 5, seed) + rough * fbm(x, y, 13, 3, seed + 1) + far * smooth(260, 1100, np.hypot(x, y)) * (1 - np.abs(fbm(x, y, 480, 7, seed + 2))) ** 3


def trail(xy0, headings, speeds):
    """Points from headings (degrees) and speeds, one per frame."""
    h = np.radians(headings)
    step = np.stack([-np.sin(h), np.cos(h)], 1) * (np.asarray(speeds) / FPS)[:, None]
    return np.asarray(xy0, float) + np.concatenate([[(0, 0)], np.cumsum(step, axis=0)[:-1]])


def aim_gun(car, target, n, limit=None):
    """Turns a car's gun to world points and returns muzzle points and ways."""
    yaw, pitch, out = [], [], []
    h, b = PIVOTS[car.kind]
    for i in range(n):
        m = car.mats[i] @ car.gun_at @ Matrix.Translation((0, -b, h))
        d = m.inverted() @ Vector(target[i])
        yaw.append(math.degrees(math.atan2(-d.x, d.y)))
        pitch.append(math.degrees(math.atan2(d.z, math.hypot(d.x, d.y))))
        out.append((m @ rot("Z", yaw[-1]) @ rot("X", pitch[-1])))
    car.aim(np.unwrap(np.radians(yaw)) * 180 / math.pi, pitch)
    return out


def armed(name, kind, enemy=False, **more):
    c = Car(name, kind, enemy, **more)
    c.kind = kind
    return c


def tumble(car, start, n, at, v, spin, height, bounce=0.35, size=0.9):
    """Throws a car from index `start` of its drive, spinning about a world axis."""
    mats, p, v = list(car.mats[:start]), Vector(at), Vector(v)
    r = car.mats[start].to_3x3().to_4x4()
    spin = Vector(spin)
    for i in range(start, n):
        r = Matrix.Rotation(spin.length / FPS, 4, spin.normalized()) @ r
        p = p + v / FPS
        v.z -= 9.81 / FPS
        low = float(height(p.x, p.y)) + size
        if p.z < low:
            p.z, v.z = low, abs(v.z) * bounce
            v.x, v.y = v.x * 0.86, v.y * 0.86
            spin = spin * 0.86
        mats.append(Matrix.Translation(p) @ r)
    bake(car.body, mats)
    for sx, sy, hub in car.wheels:
        local = Matrix.Translation((sx * car.x, sy * car.z, WHEEL_Y - 0.06))
        bake(hub, [m @ local @ Matrix.Rotation(-i * 0.9, 4, "X") for i, m in enumerate(mats)])
    car.mats = mats
    return mats


def chase():
    """The buggy slides at the lens with two raiders in its dust."""
    reset(8, True)
    n = 144
    height = plain_land(101, 0.55)
    warm = n + 20
    k = np.arange(warm) / FPS
    swing = 180 + 17 * np.sin(k * 1.55 + 0.3)
    v = np.full(warm, 26.0)
    path = trail((0, 118), swing, v)
    hero = armed("buggy", "machine-gun")
    hero.drive(path, height, slip=13 * np.sin(k * 1.55 - 0.5), bumps=0.05, seed=1)
    raiders = []
    for j, (name, kind, dx, dy, phase) in enumerate((("truck", "cannon", 5.5, 15.5, 1.1), ("rally", "machine-gun", -5.2, 21, 2.4))):
        c = armed(name, kind, True)
        # They hold their places behind it, weaving on their own.
        q = np.stack([path[:, 0] * 0.8 + dx + 1.6 * np.sin(k * 1.9 + phase), path[:, 1] + dy - (6 if j == 0 else 7) * smooth(0, 5, k)], 1)
        c.drive(q, height, bumps=0.05, seed=3 + j)
        c.lamps(500, volume=0.6)
        raiders.append(c)
    truck, rally = raiders
    body = np.array([m.translation[:] for m in hero.mats])
    t = np.linspace(0, 1, n)
    eye = body + np.stack([ease(3.4, -2.6, n), ease(-7.4, -6.2, n), 0 * t], 1)
    eye[:, 2] = height(eye[:, 0], eye[:, 1]) + 0.62 + 0.35 * np.sin(t * 3)
    look = body * (1, 1, 1) + np.stack([ease(-0.4, 0.8, n), 3 + 0 * t, 0.35 + 0 * t], 1)
    _, eyes = camera(eye, look, ease(23, 26, n), 0.8, quick=4)
    dead = 112
    tumble(truck, dead, n, truck.mats[dead].translation, (3.5, -17, 8.5), (5.5, 1.5, 3.2), height)
    guns = aim_gun(hero, [m.translation + Vector((0, 0, 0.2)) for m in truck.mats], n)
    back = [aim_gun(c, [Vector(b) + Vector((0, 0, 0.4)) for b in body], n) for c in raiders]
    toward = Vector((-0.75, 0.6, 0.3))
    land(height, land_material(dry=0.9, top="grass", tint=(1.05, 0.95, 0.8)), (0, 30), (30, 100), 1700, (380, 480), 0.4, path=lambda x, y: 0.5 + 0.55 * fbm(x, y, 22, 4, 8))
    meadow(height, eye, look, 30000, lambda x, y: fbm(x, y, 22, 4, 8) < -0.06, 0.34, share=0.95, reach=60, fov=90, dry=(0.42, 0.31, 0.13), fine=9)
    wood(LOW + ["bush-1"], height, 520, (-40, 40, -40, 130), 8, (0.5, 1.1), lambda x, y: np.min(np.hypot(x[:, None] - path[None, ::5, 0], y[:, None] - path[None, ::5, 1]), 1) > 3.2, name="scrub", sway=0.1)
    wood(["rock", "rock-1", "rock-3"], height, 130, (-150, 150, -60, 300), 9, (0.6, 2.4), lambda x, y: np.min(np.hypot(x[:, None] - path[None, ::5, 0], y[:, None] - path[None, ::5, 1]), 1) > 13, name="rocks", sway=0)
    wood(BROAD, height, 260, (-300, 300, 60, 480), 10, (0.9, 1.6), lambda x, y: np.abs(x) > 34, thin=0.3)
    sky((0.95, 0.66, 0.42), (0.17, 0.3, 0.52), toward, (2.4, 1.35, 0.65), (1, 0.72, 0.55), (0.32, 0.3, 0.38), 0.45, 1.0, seed=12)
    sun(toward, 8.5, (1, 0.72, 0.45), 0.7)
    fog(0.0032, (1, 0.86, 0.7), 14, -3, 800)
    fx = Effects(toward, (1.7, 1.15, 0.72), (0.34, 0.31, 0.32), (1.5, 1, 0))
    sand = (0.62, 0.48, 0.33)
    for c, rate in ((hero, 2.2), (truck, 1.6), (rally, 1.5)):
        c.speed = np.full(n, 26.0)
        fx.dust(c, height, n if c is not truck else dead, rate, sand, (0.6, 4.4), 0.42, 1.9)
    fx.clods(hero, height, n, 1.4)
    r = fx.rng
    for f in range(4, 112, 3):
        m = guns[f]
        for s in ((-0.13, 0.13)[(f // 3) % 2],):
            a = m @ Vector((s, 1.25, 0.03))
            way = m.to_3x3() @ Vector((0, 1, 0))
            fx.shot(f / FPS, a, way, 0.9, light=f % 6 == 4, smoke=0.12, frames=n)
            hit = truck.mats[min(f + 2, n - 1)].translation + Vector(r.normal(0, 0.55, 3))
            fx.tracer(f / FPS, a, hit, 210, wide=0.05, long=4)
            for _ in range(5):
                fx.spark(f / FPS + 0.07, 0.3, hit, Vector((0, -20, 0)) + Vector(r.normal(0, 4, 3)), 0.35, 0.018, (1, 0.6, 0.25), 20, 9.8)
    for j, c in enumerate(raiders):
        for f in range(10 + 13 * j, dead if j == 0 else n, 36 if j == 0 else 5):
            m = back[j][f]
            a = m @ Vector((0, 1.95 if j == 0 else 1.25, 0))
            miss = Vector(body[min(f + 6, n - 1)]) + Vector((r.choice((-1, 1)) * r.uniform(1.8, 3.4), r.uniform(-3, 3), 0))
            miss.z = float(height(miss.x, miss.y))
            fx.shot(f / FPS, a, m.to_3x3() @ Vector((0, 1, 0)), 2.4 if j == 0 else 0.8, light=j == 0, frames=n)
            fx.tracer(f / FPS, a, miss, 150, (1, 0.35, 0.12), wide=0.09 if j == 0 else 0.045)
            if j == 0:
                fx.explode(f / FPS + 0.12, miss, 0.55, 0.9, frames=n)
            else:
                fx.puff_up(f / FPS + 0.12, miss, 0.45, sand, 2, 4, 0.5, 0.8)
    hit = truck.mats[dead].translation
    fx.explode(dead / FPS, hit, 1.15, 1.1, frames=n)
    for f in range(dead, n):
        fx.cards.add(f / FPS, truck.mats[f].translation, FLAME, 0.5, (0, -6, 2), 1, 0, (1.6, 2.2), 0, 0, (1, 0.8, 0.6), 0.7, 3.4, loop=30, tall=1.6)
        fx.cards.add(f / FPS, truck.mats[f].translation, PUFF, 1.6, (0, -4, 3), 1, -0.3, (0.9, 4), r.uniform(0, 6), 0.4, (0.1, 0.09, 0.09), 0.7)
    scene().view_settings.exposure = 0.2
    return n, [fx], eyes


def boom():
    """The cannon: one shot, one truck, straight over the camera."""
    reset(8, True)
    n = 72
    height = plain_land(120, 0.35)
    k = np.arange(n + 20) / FPS
    hero = armed("rally", "cannon")
    hero.drive(np.stack([-7.5 + 0 * k, 30 - 19 * k], 1), height, bumps=0.04, slip=np.full(n + 20, -14.0), heading=np.full(n + 20, math.pi))
    truck = armed("truck", "machine-gun", True)
    truck.drive(np.stack([3.6 - 1.2 * k, 46 - 21 * k], 1), height, bumps=0.05, seed=4)
    dead = 18
    guns = aim_gun(hero, [truck.mats[min(i, dead)].translation for i in range(n)], n)
    tumble(truck, dead, n, truck.mats[dead].translation, (0.6, -17.5, 9.8), (7.4, -1.2, 0.8), height, 0.3)
    t = np.linspace(0, 1, n)
    eye = np.stack([ease(0.6, 0.2, n), ease(3.0, 0.8, n), 0 * t], 1)
    eye[:, 2] = height(eye[:, 0], eye[:, 1]) + 0.55
    aim = np.array([m.translation[:] for m in truck.mats])
    look = np.stack([aim[:, 0] - 1.6, np.maximum(aim[:, 1], 9), np.clip(aim[:, 2], 1, 6) * 0.75 + 0.35], 1)
    jolt = 0.35 + np.array([4.5 * math.exp(-(i - dead) / 7) if i >= dead else 0 for i in range(n)])
    _, eyes = camera(eye, look, 24, jolt, quick=6)
    toward = Vector((0.55, 1, 0.24))
    land(height, land_material(dry=0.8, tint=(1, 0.93, 0.8)), (0, 20), (30, 50), 1700, (340, 380), 0.35, path=lambda x, y: 0.5 + 0.5 * fbm(x, y, 18, 4, 8))
    meadow(height, eye, look, 24000, lambda x, y: (fbm(x, y, 18, 4, 8) < -0.02) & (np.hypot(x, y - 2) > 2), 0.3, share=0.9, reach=50, fov=90, dry=(0.4, 0.3, 0.13), fine=9)
    wood(PINES, height, 1500, (-330, 330, 80, 560), 7, (1.2, 2.1), None, name="pines", thin=0.12, shadow=False)
    wood(["rock", "rock-1", "rock-3"], height, 40, (-40, 40, 20, 90), 9, (0.6, 1.8), lambda x, y: np.abs(x) > 12, name="rocks", sway=0)
    sky((0.95, 0.6, 0.38), (0.16, 0.27, 0.48), toward, (2.6, 1.35, 0.6), (1, 0.66, 0.48), (0.3, 0.28, 0.36), 0.6, 1.0, seed=15)
    sun(toward, 7.5, (1, 0.68, 0.42), 0.7)
    fog(0.0035, (1, 0.86, 0.72), 14, -3, 700)
    fx = Effects(toward, (1.6, 1.05, 0.65), (0.33, 0.31, 0.34), (1, 0, 0))
    truck.speed = np.full(n, 20.0)
    fx.dust(hero, height, n, 2.0, (0.6, 0.47, 0.33), (0.6, 4), 0.42, 1.7)
    fx.dust(truck, height, dead, 2.0, (0.6, 0.47, 0.33), (0.6, 4), 0.42, 1.7)
    m = guns[dead - 2]
    a = m @ Vector((0, 1.95, 0))
    fx.shot((dead - 2) / FPS, a, m.to_3x3() @ Vector((0, 1, 0)), 3.4, smoke=0.8, frames=n)
    fx.tracer((dead - 2) / FPS, a, truck.mats[dead].translation, 260, wide=0.12)
    at = truck.mats[dead].translation
    fx.explode(dead / FPS, at, 1.7, 1.2, frames=n)
    fx.explode((dead + 27) / FPS, truck.mats[dead + 27].translation, 0.9, 0.9, earth=False, frames=n)
    r = fx.rng
    for f in range(dead, n):
        p = truck.mats[f].translation
        for _ in range(2):
            fx.cards.add(f / FPS, p + Vector(r.normal(0, 0.5, 3)), FLAME, 0.4, (0, -8, 2), 1, 0, (1.4, 2.2), r.uniform(-0.6, 0.6), 0, (1, 0.8, 0.6), 0.7, 3.4, loop=30, tall=1.6)
        fx.cards.add(f / FPS, p, PUFF, 1.5, (0, -5, 3), 1, -0.3, (1, 4.2), r.uniform(0, 6), 0.4, (0.1, 0.09, 0.09), 0.75)
    # What comes off it.
    for path, v, spin in (("props/tyre", (-3.4, -13, 9), 9), ("props/tyre", (2.4, -15, 7), 12), ("props/barrel", (3.6, -10, 11), 8), ("props/crate", (-4.6, -11, 10), 7), ("props/jerrycan", (-1.6, -14, 10), 13)):
        root, _ = place(path, (0, 0, -50))
        p, v, out = Vector(at), Vector(v), []
        for f in range(n):
            if f < dead:
                out.append(Matrix.Translation((0, 0, -50)))
                continue
            p, v.z = p + v / FPS, v.z - 9.81 / FPS
            if p.z < float(height(p.x, p.y)) + 0.3:
                p.z, v = float(height(p.x, p.y)) + 0.3, Vector((v.x * 0.7, v.y * 0.7, abs(v.z) * 0.45))
            out.append(Matrix.Translation(p) @ Matrix.Rotation(spin * (f - dead) / FPS, 4, Vector((1, 0.4, 0.2)).normalized()))
        bake(root, out)
    scene().view_settings.exposure = 0.15
    return n, [fx], eyes


def jump():
    """Slowly, off the top of the hill and across the sun."""
    reset(8, True)
    n = 144
    toward = Vector((-0.26, 1, 0.2))
    base = plain_land(140, 0.3, 230)

    def height(x, y):
        x, y = np.asarray(x, float), np.asarray(y, float)
        return base(x, y) * smooth(10, 60, np.hypot(x, y)) + 3.2 * np.exp(-(((x + 7.5) / 4.6) ** 2 + ((y - 10) / 10) ** 2)) + 0.12 * fbm(x, y, 5, 3, 3)

    car = armed("buggy", "machine-gun")
    # Slow enough to end as the wheels touch down.
    slow = 0.3
    s = np.arange(n) / FPS * slow
    x, z = -9.6 + 11.5 * s, 3.9 + 5.3 * s - 4.905 * s**2
    yaw, pitch, roll_ = -90 + 12 * s * 1.2 - 14, 15 - 21 * s, -9 + 14 * s
    mats = [Matrix.Translation((x[i], 10.2 - 0.6 * s[i], z[i])) @ rot("Z", yaw[i]) @ rot("X", pitch[i]) @ rot("Y", roll_[i]) for i in range(n)]
    car.fly(mats, 24 * slow, 0.1, 10)
    car.aim(np.linspace(30, 78, n), np.full(n, 6.0))
    t = np.linspace(0, 1, n)
    eye = np.stack([ease(-1.6, 1.4, n), ease(-0.6, 0.6, n), ease(0.62, 0.85, n)], 1)
    look = np.stack([x * 0.72 + 0.4, 10 + 0 * t, z * 0.62 + 1.25], 1)
    _, eyes = camera(eye, look, ease(30, 27, n), 0.12, focus=ease(11.5, 9.6, n), stop=2.8)
    land(height, land_material(dry=0.8), (0, 15), (24, 30), 2200, (420, 420), 0.22, path=lambda x, y: 0.75 * smooth(2.6, 0.8, np.abs(y - 10)) * smooth(3, -2, x))
    meadow(height, eye, look, 42000, lambda x, y: (np.hypot(x, y) > 1.6) & ~((np.abs(y - 10) < 1.7) & (x < 1)), 0.5, share=0.85, reach=70, fov=95, dry=(0.45, 0.33, 0.12), sway=0.1)
    wood(LOW, height, 420, (-22, 22, 1.5, 34), 8, (0.5, 1.0), lambda x, y: ~((np.abs(y - 10) < 2) & (x < 1)) & (np.hypot(x, y) > 3), name="weeds", sway=0.06)
    wood(BROAD + BIRCH, height, 420, (-170, 170, 50, 330), 10, (1, 1.7), lambda x, y: np.abs(x + 0.26 * y) > 10, thin=0.3)
    wood(PINES, height, 1700, (-420, 420, 170, 700), 7, (1.2, 2.1), None, name="pines", thin=0.12, shadow=False)
    place("props/windmill", (22, 52, float(height(22, 52))), 160, 1.5)
    sky((1.0, 0.56, 0.3), (0.14, 0.23, 0.44), toward, (3.0, 1.45, 0.6), (1, 0.6, 0.42), (0.27, 0.25, 0.34), 0.55, 1.0, disc=18, seed=18)
    sun(toward, 9, (1, 0.62, 0.34), 0.7)
    light("AREA", (2, 1, 7), (0, 10, 4), 420, (0.85, 0.9, 1), 4)
    fog(0.0024, (1, 0.86, 0.72), 22, -4, 1200)
    fx = Effects(toward, (1.9, 1.15, 0.62), (0.34, 0.3, 0.32), (0.3, 0, 0))
    r = fx.rng
    # Earth thrown off the lip, hanging in the light.
    for i in range(260):
        b = r.uniform(-1.4, 0.7)
        p = Vector((-7.6 + r.normal(0, 0.8), 10 + r.normal(0, 0.8), 3.3))
        v = Vector((r.uniform(1, 9), r.normal(0, 0.8), r.uniform(1.2, 5.2))) * slow
        fx.lines.add(b, r.uniform(1.8, 4.6), p, v, 0.03, r.uniform(0.02, 0.09), (0.09, 0.06, 0.035), 1, 9.8 * slow**2)
    for i in range(60):
        b = r.uniform(-1.2, 1.2)
        p = Vector((-7.6 + r.normal(0, 1), 10 + r.normal(0, 0.9), 3.1))
        fx.cards.add(b, p, r.choice((PUFF, WISP)), r.uniform(2.6, 5), (r.uniform(0.4, 2.6), r.normal(0, 0.3), r.uniform(0.1, 0.9)), 0.8, -0.03, (0.6, 3.2), r.uniform(0, 6), r.uniform(-0.2, 0.2), (0.66, 0.5, 0.34), 0.42)
    scene().view_settings.exposure = 0.35
    return n, [fx], eyes


def woods():
    """The rally car threads the pines while the tank takes them down."""
    reset(6, True)
    n = 144
    height = lambda x, y: 1.6 * fbm(x, y, 46, 5, 150) + 0.14 * fbm(x, y, 6, 3, 151)
    k = np.arange(n + 20) / FPS
    path = np.stack([4.4 * np.sin(k * 1.35), 6 + 19.5 * k], 1)
    hero = armed("rally", "railgun")
    hero.drive(path, height, slip=15 * np.sin(k * 1.35 + 0.9), bumps=0.06, seed=2)
    body = np.array([m.translation[:] for m in hero.mats])
    t = np.linspace(0, 1, n)
    eye = np.stack([body[:, 0] * 0.55 + 0.6, body[:, 1] - ease(6.4, 5.4, n), 0 * t], 1)
    eye[:, 2] = height(eye[:, 0], eye[:, 1]) + ease(1.25, 1.0, n)
    look = body + np.stack([0 * t, 5 + 0 * t, 0.7 + 0 * t], 1)
    shells = (26, 62, 98)
    jolt = 0.7 + sum(np.array([2.2 * math.exp(-(i - f) / 6) if i >= f else 0 for i in range(n)]) for f in shells)
    _, eyes = camera(eye, look, 23, jolt, quick=4)
    # The tank waits across the end of the lane.
    it = Tank()
    ty = 158.0
    it.drive(path_mats(height, np.stack([ease(9, 4, n), np.full(n, ty)], 1), np.full(n, 90.0)), np.linspace(0, 5, n), 90 + 3 * np.sin(t * 6), np.full(n, 0.0))
    near = lambda x, y, m: np.min(np.hypot(np.asarray(x)[:, None] - path[None, ::4, 0], np.asarray(y)[:, None] - path[None, ::4, 1]), 1) > m
    clear = lambda x, y: near(x, y, 2.7) & ~((np.abs(x) < 4.6) & (y > 96))
    land(height, land_material(dry=0.3, top="soil", tint=(0.85, 0.85, 0.8)), (0, 70), (24, 110), 420, (300, 560), 0.33)
    wood(PINES, height, 520, (-34, 34, -4, 190), 21, (1.0, 1.7), clear, clear=3.2, thin=0.3)
    wood(PINES, height, 1200, (-120, 120, 0, 330), 22, (1.2, 2), lambda x, y: (np.abs(x) > 34) | (y > 190), name="deep", thin=0.12, shadow=False, clear=2.2)
    wood(FERNS[:4] + ["weeds", "branches", "moss-rock"], height, 1900, (-20, 20, -2, 170), 23, (0.5, 1.1), lambda x, y: near(x, y, 1.6), name="ferns", sway=0.06)
    toward = Vector((0.6, 0.75, 0.55))
    sky((0.75, 0.8, 0.8), (0.42, 0.52, 0.6), toward, (1.6, 1.4, 1.1), (0.95, 0.95, 0.9), (0.45, 0.5, 0.55), 0.8, 0.5)
    sun(toward, 9, (1, 0.86, 0.64), 0.8)
    fog(0.012, (0.95, 0.96, 0.95), 14, -2, 260, near=0.3, patch=0.4)
    fx = Effects(toward, (1.0, 0.9, 0.72), (0.3, 0.33, 0.34))
    fx.dust(hero, height, n, 1.4, (0.36, 0.29, 0.21), (0.5, 3), 0.38, 1.3)
    fx.clods(hero, height, n, 2.6)
    for j, f in enumerate(shells):
        side = (-1, 1, -1)[j]
        ahead = min(f + 13, n - 1)
        at = Vector((body[ahead][0] + side * 4.4, body[ahead][1] + 5, 0))
        at.z = float(height(at.x, at.y))
        muzzle = Vector((0.5, ty - 5.5, float(height(0.5, ty)) + 2.1))
        fx.shot((f - 7) / FPS, muzzle, (0, -1, 0), 5, smoke=0.8, frames=n)
        fx.tracer((f - 7) / FPS, muzzle, at, (muzzle - at).length / (7 / FPS), (1, 0.6, 0.3), wide=0.16, long=9)
        fx.explode(f / FPS, at, 1.15, 1.0, frames=n)
        fall(f"props/{PINES[j % 3]}", at + Vector((side * 1.3, 2.2, 0)), 60 * j, 90 * side + 12, f + 1, n, 1.35, pace=2.6)
    # And its answer, along the whole lane.
    f = 122
    guns = aim_gun(hero, [Vector((3.5, ty, float(height(3.5, ty)) + 1.6))] * n, n)
    a, b = guns[f] @ Vector((0, 1.9, 0)), Vector((3.5, ty - 2, float(height(3.5, ty)) + 1.6))
    way = (b - a).normalized()
    for i in range(3):
        fx.spark((f + i) / FPS, 0.034, b, way * 0.001, 0.01, 0.01, (0.4, 0.75, 1), 1)
    for i in range(70):
        p = a + (b - a) * (i / 70) ** 1.6
        fx.cards.add(f / FPS, p, GLOW, 0.30, (0, 0, 0), 0, 0, (0.75 + 0.02 * i, 0.5), 0, 0, (0.35, 0.72, 1), 0.85, 7)
        fx.spark(f / FPS, fx.rng.uniform(0.15, 0.5), p, fx.rng.normal(0, 2.2, 3), 0.25, 0.012, (0.4, 0.75, 1), 14)
    fx.flash(f / FPS, a + way, 2400, (0.4, 0.75, 1), 0.25, 0.2, n)
    fx.explode((f + 1) / FPS, b, 2.6, 1.2, frames=n)
    scene().view_settings.exposure = 0.35
    return n, [fx], eyes


def leap():
    """Rocket on its back, straight over the armoured train."""
    reset(8, True)
    n = 216

    def height(x, y):
        x, y = np.asarray(x, float), np.asarray(y, float)
        off = np.maximum(np.abs(x) - 2.6, 0)
        ramp = 5.4 * smooth(-34, -10.5, x) * smooth(-8.2, -9.6, x) * np.exp(-((y / 7) ** 4))
        rough = (2.2 * fbm(x, y, 70, 5, 171) + 0.3 * fbm(x, y, 8, 3, 172)) * smooth(2, 14, off)
        return ramp - np.minimum(off * 0.5, 0.9) + rough * (1 - 0.8 * np.exp(-((y / 9) ** 4))) + 150 * smooth(240, 900, np.hypot(x, y)) * (1 - np.abs(fbm(x, y, 430, 7, 173))) ** 3

    top = rails(height, -150, 200)
    # The clock: fast up the ramp, slow over the roofs, fast again.
    speed, vz = 23.0, 8.6
    start_z = float(height(-9.7, 0.0))
    slow, fast = 0.05, 1.0
    # Slow enough for the wheels to touch on the bar, 96 frames after the lip.
    for _ in range(40):
        mid = (slow + fast) / 2
        pace = np.interp(np.arange(n), [0, 58, 72, 118, 132, n], [1, 1, mid, mid, 1, 1])
        clock = np.concatenate([[0], np.cumsum(pace[:-1])]) / FPS
        air = clock[144] - clock[48]
        low = start_z + vz * air - 4.905 * air**2 <= float(height(-9.6 + speed * air, 0.0))
        slow, fast = (slow, mid) if low else (mid, fast)
    lip = clock[48]
    s = clock - lip
    hero = Car("buggy", None, extra=(("utilities/rocket-boost", (0, -1.75, 0.28), 0),))
    ride = hero.r - WHEEL_Y
    x = -9.6 + speed * s
    ground = height(x, 0 * x)
    z_air = start_z + vz * s - 4.905 * s**2
    z = np.where(s < 0, ground, z_air)
    down = next((i for i in range(60, n) if z_air[i] <= ground[i]), n)
    slope = math.degrees(math.atan2(vz, speed))
    mats = []
    dip = 0.0
    for i in range(n):
        if s[i] < 0:
            g = [float(height(x[i] + d, 0.0)) for d in (1.2, -1.2)]
            pitch, roll_, up = math.degrees(math.atan2(g[0] - g[1], 2.4)), 0, z[i]
        elif i < down:
            u = s[i] / s[down]
            pitch, roll_, up = slope * (1 - u) + 4 - 15 * u + 9 * math.sin(u * math.pi), 16 * math.sin(u * math.pi) ** 2, z[i]
        else:
            q = (i - down) / FPS
            dip = math.exp(-q * 5) * math.cos(q * 15)
            g = [float(height(x[i] + d, 0.0)) for d in (1.2, -1.2)]
            pitch, roll_, up = math.degrees(math.atan2(g[0] - g[1], 2.4)) - 7 * dip, 3 * dip, ground[i] - 0.14 * dip
        mats.append(Matrix.Translation((x[i], 0.0, up + ride)) @ rot("Z", -90) @ rot("X", pitch) @ rot("Y", roll_))
    hero.mats = mats
    bake(hero.body, mats)
    turn = np.cumsum(pace) / FPS * speed / hero.r
    for sx, sy, hub in hero.wheels:
        droop = [0.13 * float(smooth(0, 0.12, s[i])) * (1 if i < down else 0) for i in range(n)]
        bake(hub, [m @ Matrix.Translation((sx * hero.x, sy * hero.z, WHEEL_Y - d)) @ Matrix.Rotation(-turn[i], 4, "X") for i, (m, d) in enumerate(zip(mats, droop))])
    it = Train(0, top)
    # The gap in the timetable: the engine is under it at the top of the leap.
    apex = 94
    engine = it.cars[2][3]
    it.run(-engine + 3 + 21 * (clock[apex] - clock))
    it.aim(0, np.linspace(10, 60, n), np.full(n, 4.0))
    it.aim(3, np.linspace(30, 75, n), np.linspace(2, 16, n))
    t = np.linspace(0, 1, n)
    body = np.array([m.translation[:] for m in mats])
    f = np.arange(n)
    # In front of the train, low, swinging round as the car goes over.
    eye = np.stack([np.interp(f, [0, 48, 118, n], [5.5, 6.6, 9.6, 12.5]), np.interp(f, [0, 48, 118, n], [-17, -16, -13.5, -13]), 0 * t], 1)
    eye = np.stack([np.convolve(np.pad(eye[:, i], 12, mode="edge"), np.ones(25) / 25, "valid") for i in range(3)], 1)
    eye[:, 2] = height(eye[:, 0], eye[:, 1]) + 0.7
    look = np.stack([body[:, 0] * 0.8 + 0.4, body[:, 1] * 0 + 0.6, np.clip(body[:, 2], 5.4, 9) * 0.8 + 0.4], 1)
    look = np.stack([np.convolve(np.pad(look[:, i], 6, mode="edge"), np.ones(13) / 13, "valid") for i in range(3)], 1)
    jolt = 0.35 + np.array([3.2 * math.exp(-(i - down) / 7) if i >= down else 0 for i in range(n)])
    lens = np.interp(f, [0, 48, 94, 142, 143, n], [24, 26, 29, 27, 40, 24])
    # From the ground ahead when it lands, on the bar.
    c = down - 1
    stand = Vector((body[down][0] + 27, -3.9, 0))
    eye[c:] = (*stand[:2], float(height(stand.x, stand.y)) + 0.95)
    look[c:] = body[c:] + np.array((0, 0, 0.25))
    _, eyes = camera(eye, look, lens, jolt, quick=4, cuts=(c,))
    toward = Vector((-0.35, 1, 0.26))
    land(height, land_material(dry=0.7), (0, 0), (46, 26), 2000, (520, 380), 0.3, path=lambda x, y: np.where(np.abs(y) < 7, 0.95 * smooth(3.4, 1.4, np.abs(y)) * smooth(-7.8, -9.5, x) + 0.8 * smooth(3, 1, np.abs(y)) * smooth(6, 12, x), 0))
    meadow(height, eye, look, 42000, lambda x, y: (np.abs(x) > 3) & (np.abs(y) > 2.8) & (np.hypot(x - 8, y + 15) > 2.4) & (np.hypot(x - stand.x, y - stand.y) > 3.2), 0.42, share=0.75, reach=70, fov=105, fine=11)
    wood(LOW, height, 420, (-34, 34, -14, 40), 8, (0.5, 1.0), lambda x, y: (np.abs(x) > 3.2) & (np.abs(y) > 3) & (np.hypot(x - stand.x, y - stand.y) > 3), name="weeds", sway=0.08)
    wood(BROAD + BIRCH, height, 420, (-190, 190, 26, 360), 9, (1, 1.7), lambda x, y: np.abs(x) > 12, thin=0.3)
    wood(PINES, height, 1700, (-420, 420, 150, 700), 7, (1.2, 2.1), lambda x, y: np.abs(x) > 12, name="pines", thin=0.12, shadow=False)
    sky((0.98, 0.58, 0.34), (0.14, 0.24, 0.45), toward, (2.8, 1.4, 0.62), (1, 0.62, 0.45), (0.28, 0.27, 0.36), 0.62, 1.0, disc=16, seed=21)
    sun(toward, 8.5, (1, 0.66, 0.38), 0.7)
    light("AREA", (9, -14, 10), (0, 0, 4), 2600, (0.8, 0.88, 1), 7)
    fog(0.0035, (1, 0.87, 0.74), 18, -3, 800)
    lamp = light("SPOT", power=9000, colour=(1, 0.86, 0.62), size=0.2, angle=40)
    fx = Effects(toward, (1.6, 1.0, 0.62), (0.32, 0.3, 0.34), (1.0, 1.5, 0))
    r = fx.rng
    # Effects run on the same clock; everything is laid down in frames.
    for i in range(0, n):
        w = pace[i]
        m = mats[i]
        jet = m @ Vector((0, -2.45, 0.3))
        back = (m.to_3x3() @ Vector((0, -1, 0))).normalized()
        if 14 <= i < down:
            for q in range(3):
                fx.cards.add(i / FPS - 0.001, jet + back * (0.45 * q + 0.2), BALL, 0.036, back * 4, 0, 0, (1.05 - 0.22 * q,) * 2, r.uniform(0, 6), 0, (1, 0.85, 0.7), 1, 11, tall=1.0)
            fx.cards.add(i / FPS - 0.001, jet + back * 0.4, GLOW, 0.036, (0, 0, 0), 0, 0, (4.2, 4.2), 0, 0, (1, 0.6, 0.28), 0.4, 2.6, rise=0)
            if r.uniform() < 0.35 + w * 0.65:
                fx.cards.add(i / FPS, jet + back * 1.3, r.choice((PUFF, WISP)), 2.2 / max(w, 0.4), back * 5 * w + Vector(r.normal(0, 0.3, 3)), 1.2 * w, -0.1, (0.5, 3.0), r.uniform(0, 6), 0.3 * w, (0.8, 0.76, 0.72), 0.5)
            for _ in range(r.poisson(4 * w)):
                fx.spark(i / FPS, r.uniform(0.2, 0.5) / max(w, 0.4), jet, (back * r.uniform(8, 20) + Vector(r.normal(0, 1.6, 3))) * w, 0.09, 0.02, (1, 0.5, 0.18), 18, 9.8 * w * w)
        if (s[i] < 0 or i >= down) and w > 0.5:
            for _ in range(5 if i >= down else 3):
                g = float(height(x[i] - 1.4, 0.0))
                fx.cards.add(i / FPS, (x[i] - 1.4 + r.normal(0, 0.3), r.normal(0, 0.8), g + 0.2), r.choice((PUFF, WISP)), r.uniform(1.2, 2.6), (r.uniform(2, 7), r.normal(0, 0.8), r.uniform(0.5, 2.4)), 1.6, -0.1, (0.6, 4.2), r.uniform(0, 6), 0.3, (0.62, 0.48, 0.34), 0.45)
        k = 2
        p = it.mats[k][i] @ Vector((r.normal(0, 0.15), 3.2, 4.15))
        for _ in range(2 if w > 0.5 else 1):
            fx.cards.add(i / FPS, p, r.choice((PUFF, WISP)), r.uniform(2, 3.6) / max(w, 0.5), (r.normal(0, 0.8) * w, r.normal(0, 0.8) * w, r.uniform(4, 7) * w), 1.3 * w, -0.2 * w, (0.9, 6), r.uniform(0, 6), 0.3 * w, (0.24, 0.22, 0.22), 0.6)
    g = Vector((x[min(down, n - 1)], 0, float(ground[min(down, n - 1)])))
    fx.puff_up(down / FPS, g, 1.9, (0.6, 0.47, 0.33), 12, 3.5, 0.6)
    jetlight = light("POINT", power=0, colour=(1, 0.6, 0.28), size=0.3)
    bake(jetlight, [m @ Matrix.Translation((0, -3, 0.4)) for m in mats])
    curve(jetlight.data, "energy", [900 * (1 + 0.3 * r.normal()) if 14 <= i < down else 0 for i in range(n)])
    bake(lamp, [it.mats[0][i] @ Matrix.Translation((0, 9, 2.2)) @ rot("X", 87) for i in range(n)])
    # The guns below try to follow.
    for q in range(56, 122, 9):
        a = Vector((0.4, it.mats[4][q].translation.y + 2, top + 3.4))
        b = Vector(body[q]) + Vector((r.uniform(-4, 4), r.uniform(1, 4), r.uniform(1, 5)))
        fx.shot(q / FPS, a, b - a, 1.4, light=False, smoke=0.2, frames=n)
        fx.tracer(q / FPS, a, a + (b - a).normalized() * 60, 90, (1, 0.4, 0.15), wide=0.06, long=4)
    scene().view_settings.exposure = 0.25
    print("LANDS", down)
    return n, [fx], eyes


def wreck():
    """A storm off the Reefs: the wrecks fire on the lighthouse coast."""
    reset(8, True, True)
    n = 144
    t = np.linspace(0, 1, n)
    sea(1100, 3.9, 1.3, 22, 5, (0.006, 0.026, 0.032), 0.0, 5, (0, 330), 1.15, 13, (0.78, 1.25))
    fx = Effects((-0.4, 1, 0.3), (0.42, 0.5, 0.56), (0.12, 0.15, 0.18), (7, -2, 0))
    r = fx.rng
    ships = []
    for path, at, turn, seed in (("ships/river-monitor-wreck", (5, 54, 0.8), 118, 1), ("ships/omd-wreck", (-46, 128, 0.4), 72, 5)):
        root, parts = place(path)
        for end in ("fore", "aft"):
            for a, b in ((f"guns-{end}", f"turret-{end}"), (f"mgs-{end}", f"mg-{end}"), (f"barrel-{end}", f"gun-{end}")):
                if a in parts and b in parts:
                    hang(parts[a], parts[b])
        mats = [Matrix.Translation(Vector(at) + Vector((0, 0, 1.1 * wobble(i / FPS, seed, 0.33)))) @ rot("Z", turn) @ rot("X", 2.6 * wobble(i / FPS, seed + 1, 0.3)) @ rot("Y", 6.5 * wobble(i / FPS, seed + 2, 0.27) + 3) for i in range(n)]
        bake(root, mats)
        ships.append((root, parts, mats))
    parts = ships[0][1]
    fires = {"fore": (18, 90), "aft": (54, 126)}
    for end, sign in (("fore", 1), ("aft", -1)):
        turret, guns_ = parts[f"turret-{end}"], parts[f"guns-{end}"]
        a, b = (Matrix.LocRotScale(o.location, o.rotation_quaternion, o.scale) for o in (turret, guns_))
        yaw = 78 if end == "fore" else 104
        bake(turret, [a @ rot("Z", sign * yaw - sign * 12 * (1 - float(smooth(0, 0.4, q)))) for q in t])
        kick = [sum(0.7 * math.exp(-(i - f) / 6) for f in fires[end] if i >= f) for i in range(n)]
        bake(guns_, [b @ rot("X", 9) @ Matrix.Translation((0, -k, 0)) for k in kick])
        for f in fires[end]:
            scene().frame_set(f + 1)
            m = guns_.matrix_world
            long = max(v[1] for v in guns_.bound_box)
            way = (m.to_3x3() @ Vector((0, 1, 0))).normalized()
            for s in (-0.45, 0.45):
                p = m @ Vector((s, long, 0))
                fx.shot(f / FPS, p, way, 6.5, smoke=0.9, light=s > 0, frames=n)
                for _ in range(14):
                    fx.cards.add(f / FPS + 0.02, p, r.choice((PUFF, WISP)), r.uniform(1.6, 3), way * r.uniform(4, 26) + Vector(r.normal(0, 1.5, 3)), 2.4, -0.1, (1, 7), r.uniform(0, 6), 0.3, (0.7, 0.66, 0.6), 0.6)
            fx.flash(f / FPS, m @ Vector((0, long + 2, 1)), 60000, (1, 0.55, 0.22), 0.3, 1, n, volume=0.12)

    def coast_(x, y):
        inland = (x - 34) * 0.8 + (y - 150) * 0.55
        return 21 * smooth(-9, 9, inland + 6 * fbm(x, y, 24, 5, 3)) - 9 + 2.6 * fbm(x, y, 13, 5, 5) + 0.08 * np.maximum(inland, 0)

    land(coast_, land_material(dry=0.3, wet=0.5, tint=(0.75, 0.8, 0.85), rock_slope=(0.7, 0.9)), (80, 190), (60, 60), 700, (380, 380), 0.8)
    base = float(coast_(74, 178))
    place("props/lighthouse", (74, 178, base - 0.3), 200, 1.35)
    lamp = Vector((74, 178, base + 27.8))
    beam = light("SPOT", lamp, power=2600000, colour=(1, 0.92, 0.74), size=0.6, angle=7)
    beam.data.volume_factor = 1.7
    bake(beam, [Matrix.Translation(lamp) @ rot("Z", 92 + 70 * q) @ rot("X", 87) for q in t * 1.0])
    glow = light("POINT", lamp, power=16000, colour=(1, 0.86, 0.6), size=0.9)
    glow.data.use_shadow = False
    eye = np.stack([ease(-13, -6, n), ease(4, 11, n), 5.6 + 1.3 * np.sin(t * 4.2)], 1)
    look = np.stack([ease(8, 11, n), 54 + 0 * t, ease(6.6, 8.0, n)], 1)
    kick = 0.5 + sum(np.array([1.5 * math.exp(-(i - f) / 6) if i >= f else 0 for i in range(n)]) for q in fires.values() for f in q)
    _, eyes = camera(eye, look, ease(29, 25, n), kick, quick=1.6)
    toward = Vector((-0.55, 1, 0.24))
    sky((0.26, 0.33, 0.37), (0.03, 0.045, 0.065), toward, (0.95, 0.88, 0.72), (0.27, 0.32, 0.36), (0.03, 0.04, 0.055), 0.92, 0.8, seed=24, scale=0.8, drift=(0.12, 0.05))
    sun(toward, 3.2, (0.95, 0.95, 0.9), 2)
    fog(0.0034, (0.88, 0.95, 1), 30, 0, 700, near=0.5)
    fx.lines.pour(3600, (7, -3, -14), (30, 30, 15), shine=0.45, long=0.5)
    # Spray torn off the crests, and shells falling short.
    for _ in range(520):
        p = (r.uniform(-60, 60), r.uniform(12, 150), r.uniform(0.5, 2.4))
        fx.cards.add(r.uniform(-1.5, n / FPS), p, WISP, r.uniform(0.9, 2), (r.uniform(5, 11), -2, r.uniform(0.5, 2.5)), 0.7, 0.8, (0.8, 5), r.uniform(0, 6), 0.3, (0.9, 0.96, 1), 0.28)
    for f, x, y in ((36, -9, 34), (72, 15, 38), (108, -2, 29)):
        for _ in range(26):
            v = (r.normal(0, 1.3), r.normal(0, 1.3), r.uniform(6, 19))
            fx.cards.add(f / FPS + r.uniform(0, 0.1), (x + r.normal(0, 0.5), y, 0.5), r.choice((PUFF, WISP)), r.uniform(1.2, 2.2), v, 1.0, 8.5, (1.0, 4.2), r.uniform(0, 6), 0.3, (0.92, 0.97, 1), 0.75, rise=0.02)
    # The keeper's car answers from the shore below the light.
    for f in range(30, 140, 5):
        a = Vector((46, 146, 13.5))
        b = Vector((4 + r.normal(0, 5), 62, 4 + r.normal(0, 1.5)))
        fx.tracer(f / FPS, a, b, 210, (1, 0.5, 0.2), wide=0.2, long=9, shine=30)
        fx.cards.add(f / FPS, a, GLOW, 0.06, (0, 0, 0), 0, 0, (5, 5), 0, 0, (1, 0.7, 0.35), 0.7, 6)
        for _ in range(5):
            fx.spark(f / FPS + (b - a).length / 210, 0.5, b, r.normal(0, 7, 3), 0.7, 0.05, (1, 0.6, 0.25), 20, 9.8)
    scene().view_settings.exposure = 0.3
    return n, [fx], eyes


def race():
    """Snow, two rally cars and a gate."""
    reset(8, True)
    n = 72
    line = lambda y: 9 * np.sin(np.asarray(y) / 34)
    base = lambda x, y: 3 * fbm(x, y, 80, 5, 201) + 0.4 * fbm(x, y, 10, 3, 202) + 260 * smooth(110, 700, np.hypot(x, y - 40)) * (1 - np.abs(fbm(x, y, 380, 8, 203))) ** 2.2
    height = along_road(line, 5.0, base, 7)
    k = np.arange(n + 20) / FPS
    cars = []
    for name, lane, start, slip in (("rally", 1.7, 62, 16), ("buggy", -1.8, 70, -12)):
        c = Car(name)
        y = start - 27 * k
        c.drive(np.stack([line(y) + lane + 0.7 * np.sin(k * 2.2 + lane), y], 1), height, slip=slip * np.cos(y / 34), bumps=0.02, droop=0.06, seed=int(start))
        cars.append(c)
    t = np.linspace(0, 1, n)
    lead = np.array([m.translation[:] for m in cars[0].mats])
    eye = np.stack([line(np.zeros(n)) - 3.7, ease(1.5, 0.2, n), 0 * t], 1)
    eye[:, 2] = height(eye[:, 0], eye[:, 1]) + 0.5
    look = np.stack([lead[:, 0] - 0.4, np.maximum(lead[:, 1], -16), lead[:, 2] + 0.5], 1)
    gap = np.linalg.norm(lead - eye, axis=1)
    _, eyes = camera(eye, look, ease(30, 22, n), 0.3 + 2.4 * np.exp(-gap / 5), quick=6)
    land(height, land_material(top="snow", bare="snow", tint=(0.92, 0.96, 1.05), rock_slope=(0.66, 0.84)), (0, 30), (24, 60), 1500, (420, 460), 0.28, path=lambda x, y: 0 * x)
    wood(PINES, height, 700, (-140, 140, -30, 260), 5, (1, 1.9), lambda x, y: np.abs(x - line(y)) > 10, thin=0.35, clear=4)
    wood(PINES, height, 1300, (-380, 380, 120, 620), 6, (1.2, 2), lambda x, y: np.abs(x - line(y)) > 20, name="pines", thin=0.12, shadow=False)
    # A gate of flares and flags.
    red = plain("flag", (0.75, 0.05, 0.03), 0.7)
    white = plain("flag2", (0.9, 0.9, 0.9), 0.7)
    fx = Effects((-0.6, 0.8, 0.4), (1.5, 1.35, 1.2), (0.45, 0.52, 0.66), (1, 0, 0))
    for j, y in enumerate((9, 24, 40)):
        for s in (-1, 1):
            x = float(line(y)) + s * 5.4
            z = float(height(x, y))
            v = [(x - 0.04, y, z), (x + 0.04, y, z), (x + 0.04, y, z + 3.4), (x - 0.04, y, z + 3.4), (x + 0.04, y, z + 3.3), (x + 0.04 + 1.1, y + 0.1, z + 3.1), (x + 0.04 + 1.1, y + 0.1, z + 1.2), (x + 0.04, y, z + 1.0)]
            mesh_object("flag", v, [(0, 1, 2, 3), (4, 5, 6, 7)], red if j % 2 == 0 else white, False)
            place("props/tyre", (x, y + 0.3, z + 0.1), 0, 1.4)
            for f in range(-30, n, 3):
                q = fx.rng.uniform(-1, 1, 3)
                fx.cards.add(f / FPS, (x + q[0] * 0.3, y + 0.3, z + 0.75), FLAME, 0.5, (0.3, 0, 1.6), 0.5, 0, (0.7, 1.1), q[1] * 0.3, 0, (1, 0.8, 0.6), 1, 5, loop=30)
                fx.cards.add(f / FPS, (x + q[0] * 0.2, y + 0.3, z + 1.4), PUFF, 2.4, (0.8, 0, 2.6), 0.7, -0.3, (0.5, 3.2), q[2] * 3, 0.3, (0.10, 0.095, 0.095), 0.7)
    toward = Vector((-0.6, 0.8, 0.4))
    sky((0.7, 0.82, 0.95), (0.13, 0.3, 0.62), toward, (1.9, 1.7, 1.4), (1, 1, 1), (0.6, 0.66, 0.76), 0.4, 1.0, seed=30, disc=14)
    sun(toward, 6.5, (1, 0.93, 0.82), 0.6)
    fog(0.0014, (0.92, 0.96, 1), 30, -2, 900)
    for c in cars:
        c.speed = np.full(n, 27.0)
        fx.dust(c, height, n, 3.4, (0.95, 0.98, 1.05), (0.5, 3.8), 0.6, 1.5, wheels=(0, 1, 2, 3), lift=1.5)
        fx.clods(c, height, n, 4, (0.8, 0.85, 0.95))
    scene().view_settings.exposure = 0.05
    return n, [fx], eyes


SHOTS = {"chase": chase, "boom": boom, "jump": jump, "woods": woods, "leap": leap, "wreck": wreck, "race": race}
