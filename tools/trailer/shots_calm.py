"""The first act: a small red hatchback and all the land it wants."""

import math

import numpy as np
from mathutils import Vector

from air import *
from cars import *
from plants import *
from sprites import Effects
from stage import *

BROAD = ["tree", "tree-1", "tree-5", "tree-9"]
BIRCH = ["tree-3", "tree-6", "tree-8"]
PINES = ["tree-2", "tree-4", "tree-7"]
LOW = ["weeds", "weeds-1", "weeds-2", "weeds-3", "flowers", "flowers-1", "flowers-2", "flowers-3"]


def road_x(y):
    return 11 * np.sin(np.asarray(y) / 58) + 26 * np.sin(np.asarray(y) / 190 + 0.4) - 10


def open_land(x, y):
    """Rolling land with mountains far ahead (+Y)."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    d = np.hypot(x, y)
    hills = 15 * fbm(x, y, 210, 6, 3) + 1.1 * fbm(x, y, 24, 3, 9)
    far = smooth(420, 1500, d)
    ridge = (1 - np.abs(fbm(x, y, 620, 7, 21))) ** 3
    return hills * (1 - 0.3 * far) + far * (210 * ridge + 40 * fbm(x, y, 300, 5, 5)) - 10 * smooth(60, 260, y) * (1 - far)


def along_road(line=road_x, half=3.3, base=open_land, soft=9.0):
    """`base` with a level road let into it."""

    def centre(y):
        c = line(y)
        return (base(c, y - 14) + base(c, y) * 2 + base(c, y + 14)) / 4

    def height(x, y):
        x, y = np.asarray(x, float), np.asarray(y, float)
        off = np.abs(x - line(y))
        return centre(y) + (base(x, y) - centre(y)) * smooth(half + 0.7, half + soft, off) - 0.12 * smooth(half, half + 1.2, off) * smooth(half + 4, half + 1.2, off) - 0.05 * (off < half)

    return height


def road_points(height, line, a, b, step=0.7):
    y = np.arange(a, b, step)
    x = line(y)
    return np.stack([x, y, height(x, y) + 0.05], 1)


def run(line, start, speeds, lane=1.6, warm=20, wander=0.0, way=1):
    """Points along a road, one per frame, at `speeds` m/s."""
    y, out = start, []
    for i, v in enumerate(speeds):
        slope = float(line(y + 0.5) - line(y - 0.5))
        out.append((float(line(y)) + way * lane + wander * math.sin(i / 23), y))
        y += way * v / FPS / math.hypot(1, slope)
    return np.array(out)


def verge(height, line, a, b, seed=3, half=3.3, count=700, wide=16):
    rng = np.random.default_rng(seed)
    y = rng.uniform(a, b, count)
    x = line(y) + rng.choice((-1, 1), count) * (half + 0.5 + rng.exponential(wide / 3, count))
    return scatter([f"props/{p}" for p in LOW], np.stack([x, y, height(x, y) - 0.03], 1), rng.uniform(0, 6.28, count), rng.uniform(0.5, 1.15, count), "verge", 0.12, True)


def poles(height, line, a, b, off=7.5, gap=42):
    for y in np.arange(a, b, gap):
        x = float(line(y)) - off
        place("props/pole", (x, y, float(height(x, y)) - 0.1), 0)


def dawn():
    """Behind the car as it leaves; the camera climbs and the land opens."""
    reset(8, True)
    n = 216
    height = along_road()
    toward = Vector((-0.22, 1, 0.19))
    car = Car("hatchback")
    car.drive(run(road_x, -9, np.linspace(15, 21, n + 20), 1.55), height, bumps=0.012)
    land(height, land_material(dry=0.75), (0, 30), (60, 110), 2600, (460, 520), 0.5)
    ribbon(road_points(height, road_x, -40, 700, 1.2), 3.3, asphalt(3.3), 0.0)
    t = np.linspace(0, 1, n)
    up = smooth(0.12, 1.0, t)
    eye = np.stack([road_x(-4) - 1.1 + 5 * up, -5 + 26 * t + 0 * t, height(road_x(-4), -5) + 0.55 + 15.5 * up**1.6], 1)
    look = np.array([m.translation[:] for m in car.mats])
    ahead = np.stack([road_x(260) * 0.6 + 0 * t, 260 + 0 * t, float(height(road_x(260), 260)) + 9 + 0 * t], 1)
    w = (0.12 + 0.62 * smooth(0.0, 0.85, t))[:, None]
    view = look * (1 - w) + ahead * w
    _, eyes = camera(eye, view, ease(30, 25, n), 0.25)
    off = lambda x, y, m=4.0: np.abs(x - road_x(y)) > m
    meadow(height, eye, view, 60000, lambda x, y: off(x, y, 3.7), 0.5, share=0.85, reach=95, dry=(0.42, 0.3, 0.1))
    verge(height, road_x, -4, 120)
    poles(height, road_x, 20, 420)
    wood(BROAD + BIRCH, height, 700, (-190, 200, 45, 400), 4, (0.9, 1.6), lambda x, y: off(x, y, 13) & (fbm(x, y, 90, 2, 60) > 0.08), thin=0.3)
    wood(PINES, height, 2600, (-460, 480, 170, 800), 5, (1.2, 2.1), lambda x, y: off(x, y, 16) & (fbm(x, y, 130, 2, 61) > 0.0), name="pines", thin=0.12, shadow=False)
    place("props/windmill", (-31, 74, float(height(-31, 74))), 160, 1.6)
    place("props/barn", (46, 128, float(height(46, 128))), 200)
    place("props/tall-silo", (60, 140, float(height(60, 140))), 0)
    sky((0.95, 0.55, 0.32), (0.13, 0.24, 0.46), toward, (2.6, 1.35, 0.6), (0.95, 0.55, 0.42), (0.26, 0.24, 0.34), 0.62, 0.9, disc=14)
    sun(toward, 8, (1, 0.62, 0.34), 0.7)
    fog(0.0021, (1, 0.86, 0.72), 24, -8, 1500, patch=0.5)
    fx = Effects(toward, (1.5, 0.95, 0.55), (0.3, 0.3, 0.36))
    scene().view_settings.exposure = 0.55
    return n, [fx], eyes


def rushing():
    """Beside the front wheel, trees flying past, sun flickering through."""
    reset(8, True)
    n = 144
    line = lambda y: 5 * np.sin(np.asarray(y) / 45) + 8 * np.sin(np.asarray(y) / 120)
    base = lambda x, y: 2.6 * fbm(x, y, 190, 5, 13) + 0.35 * fbm(x, y, 14, 3, 14) + 90 * smooth(250, 900, np.hypot(x, y - 60)) * (1 - np.abs(fbm(x, y, 420, 6, 22))) ** 2
    height = along_road(line, base=base)
    toward = Vector((-1, 0.42, 0.3))
    car = Car("hatchback")
    car.drive(run(line, -14, np.linspace(24, 27, n + 20), 1.6), height, bumps=0.008, droop=0.06)
    land(height, land_material(dry=0.6), (0, 60), (40, 110), 1800, (380, 460), 0.45, )
    ribbon(road_points(height, line, -60, 330, 0.9), 3.3, asphalt(3.3))
    t = np.linspace(0, 1, n)
    body = np.array([m.translation[:] for m in car.mats])
    # From the wheel, sliding forward and round to the front.
    a = np.radians(ease(-32, 58, n))
    r = 3.6 + 1.1 * np.sin(t * math.pi)
    eye = body + np.stack([np.cos(a) * r, np.sin(a) * r, -0.35 + 0.55 * t], 1)
    look = body + np.stack([0 * t, 0.6 + 0.3 * t, -0.12 + 0 * t], 1)
    _, eyes = camera(eye, look, ease(26, 30, n), 0.45, focus=np.linalg.norm(eye - look, axis=1), stop=2.0, quick=2.6)
    off = lambda x, y, m: np.abs(x - line(y)) > m
    meadow(height, eye, look - (0, 0, 0), 42000, lambda x, y: off(x, y, 3.75), 0.45, share=0.7, reach=60, fov=100, fine=8)
    verge(height, line, -30, 160, count=500)
    wood(BROAD + BIRCH, height, 420, (-60, 30, -40, 230), 6, (0.9, 1.5), lambda x, y: off(x, y, 8), clear=4.5, thin=0.45)
    wood(PINES, height, 1500, (-330, 200, -60, 520), 7, (1.2, 2), lambda x, y: off(x, y, 40), name="pines", thin=0.12, shadow=False)
    sky((0.95, 0.62, 0.38), (0.16, 0.3, 0.55), toward, (2.6, 1.4, 0.65), (1, 0.66, 0.5), (0.3, 0.29, 0.38), 0.5, 1.0, disc=14)
    sun(toward, 9, (1, 0.68, 0.4), 0.7)
    fog(0.0038, (1, 0.88, 0.74), 12, -5, 700)
    scene().view_settings.exposure = 0.35
    return n, [], eyes


def headland(x, y):
    """A cliff coast: sea to the right (+X), land to the left."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    edge = 26 + 16 * fbm(y, y * 0 + 3, 70, 4, 31) + 40 * smooth(60, 150, y) * smooth(260, 170, y)
    d = edge - x + 4 * fbm(x, y, 16, 4, 32)
    top = 24 + 5 * fbm(x, y, 90, 5, 33) + 0.4 * fbm(x, y, 12, 3, 34) + 5 * smooth(110, 170, y)
    cliff = smooth(-7, 5, d) * 0.55 + smooth(-16, -5, d) * 0.45
    return -9 + (top + 9) * cliff + 2.2 * fbm(x, y, 7, 4, 35) * np.sin(np.clip(cliff, 0, 1) * math.pi)


def coast():
    """Over the cliffs: the car on the headland road below, a lighthouse and open sea."""
    reset(8, True, True)
    n = 144
    line = lambda y: 6 * np.sin(np.asarray(y) / 38) + 12 * smooth(60, 170, y) - 4
    height = along_road(line, 2.4, headland, 6)
    toward = Vector((0.62, 1, 0.13))
    car = Car("hatchback")
    car.drive(run(line, 14, np.linspace(17, 19, n + 20), 0.2), height, bumps=0.05)
    land(height, land_material(dry=0.45, rock_slope=(0.62, 0.82)), (20, 90), (70, 130), 420, (520, 640), 0.42, path=lambda x, y: smooth(2.6, 1.3, np.abs(x - line(y))) * smooth(0.25, 0.7, np.abs(np.abs(x - line(y)) - 0.05)))
    # Shots of the sea need waves that hold up from above.
    sea(1500, 1.5, 1.15, 12, 3, foam=0.12, tiles=5, at=(480, 260), resolution=13)
    np.linspace(0, 1, n)
    eye = np.stack([ease(43, 30, n), ease(-14, 22, n), ease(41, 36, n)], 1)
    look = np.stack([ease(22, 26, n), ease(90, 130, n), ease(24, 30, n)], 1)
    _, eyes = camera(eye, look, ease(27, 30, n), 0.2)
    z = float(height(44, 166))
    _, tower = place("props/lighthouse", (44, 166, z - 0.3), 200, 1.15)
    lamp = Vector((44, 166, z + 24.2))
    beam = light("SPOT", lamp, lamp + Vector((1, 0, 0)), 260000, (1, 0.9, 0.7), 0.4, 9)
    beam.data.volume_factor = 3
    bake(beam, [Matrix.Translation(lamp) @ rot("Z", -60 - 50 * i / FPS) @ rot("Y", -86) for i in range(n)])
    off = lambda x, y, m: np.abs(x - line(y)) > m
    flat = lambda x, y: np.abs(height(x + 0.7, y) - height(x - 0.7, y)) < 0.9
    meadow(height, eye, look, 60000, lambda x, y: off(x, y, 2.2) & flat(x, y) & (height(x, y) > 12), 0.42, share=0.6, reach=130, fov=75, fine=9)
    wood(["bush", "bush-1", "bush-3"], height, 260, (-60, 60, 20, 240), 8, (0.8, 1.6), lambda x, y: off(x, y, 5) & flat(x, y) & (height(x, y) > 14), name="bushes", thin=0.4)
    rng = np.random.default_rng(5)
    for _ in range(26):
        y = rng.uniform(-10, 230)
        xs = np.linspace(20, 100, 200)
        x = xs[np.argmax(height(xs, y + 0 * xs) < 0.4)] + rng.uniform(-1, 9)
        place(str(rng.choice(["props/rock", "props/rock-1", "props/rock-2", "props/rock-3"])), (x, y, -0.8), rng.uniform(0, 360), rng.uniform(1.6, 5))
    sky((0.98, 0.55, 0.34), (0.12, 0.22, 0.44), toward, (2.8, 1.35, 0.6), (1, 0.58, 0.42), (0.24, 0.23, 0.33), 0.66, 1.0, disc=16, seed=4.0)
    sun(toward, 8, (1, 0.6, 0.34), 0.7)
    fog(0.0011, (1, 0.86, 0.74), 34, 0, 1200)
    fx = Effects(toward, (1.5, 0.95, 0.55), (0.3, 0.3, 0.36))
    fx.dust(car, height, n, 1.3, (0.66, 0.54, 0.42), (0.5, 3.6), 0.3, 2.2)
    scene().view_settings.exposure = 0.45
    return n, [fx], eyes


def crest():
    """It stops at the top of the hill. Night is coming, and something else."""
    reset(7, True)
    n = 144
    line = lambda y: 3 * np.sin(np.asarray(y) / 40)
    base = lambda x, y: 7 * np.exp(-((np.asarray(y, float) - 24) / 26) ** 2) + 1.2 * fbm(x, y, 40, 4, 41) - 26 * smooth(34, 150, y) + 9 * fbm(x, y, 240, 6, 42) * smooth(60, 260, y) + 200 * smooth(500, 1600, np.hypot(x, y)) * (1 - np.abs(fbm(x, y, 560, 7, 43))) ** 3
    height = along_road(line, 2.3, base, 5)
    toward = Vector((-0.5, 1, 0.035))
    car = Car("hatchback")
    v = np.concatenate([np.linspace(11, 11, 40), 11 * (1 - smooth(0, 1, np.linspace(0, 1, 62))), np.zeros(n + 20 - 102)])
    car.drive(run(line, 9.0, np.maximum(v, 0.0001), 0.0), height, bumps=0.03, heading=np.zeros(n + 20), steer=np.zeros(n + 20))
    land(height, land_material(dry=0.5, tint=(0.8, 0.85, 0.95)), (0, 30), (40, 60), 2600, (420, 520), 0.35, path=lambda x, y: smooth(2.4, 1.2, np.abs(x - line(y))))
    t = np.linspace(0, 1, n)
    stop = car.mats[-1].translation
    eye = np.stack([ease(2.6, 1.6, n), ease(stop.y - 9.5, stop.y - 7.0, n), stop.z + ease(-0.35, 0.75, n)], 1)
    look = np.stack([ease(0.6, 0.2, n), stop.y + 4 + 0 * t, stop.z + ease(0.35, 0.55, n)], 1)
    eye = above(eye, height, 0.45)
    _, eyes = camera(eye, look, 26, 0.18, focus=ease(7.6, 7.2, n), stop=4)
    off = lambda x, y, m: np.abs(x - line(y)) > m
    meadow(height, eye, look, 36000, lambda x, y: off(x, y, 2.1) & (y < 60), 0.45, share=0.55, reach=44, fov=80, green=(0.07, 0.1, 0.04), dry=(0.2, 0.17, 0.08))
    verge(height, line, stop.y - 8, 50, half=2.3, count=260, wide=9)
    wood(PINES, height, 3400, (-460, 460, 110, 900), 7, (1.2, 2.1), lambda x, y: off(x, y, 12) & (fbm(x, y, 150, 2, 47) > -0.12), name="pines", thin=0.12, shadow=False)
    place("props/signpost", (-3.4, stop.y + 1.5, float(height(-3.4, stop.y + 1.5)) - 0.1), 150)
    car.lamps(700, (1, 0.84, 0.58), 55)
    sky((0.62, 0.3, 0.24), (0.035, 0.06, 0.13), toward, (1.6, 0.62, 0.28), (0.5, 0.26, 0.24), (0.05, 0.06, 0.1), 0.72, 0.8, seed=9.0)
    sun(Vector((-0.5, 1, 0.09)), 1.6, (1, 0.5, 0.3), 1.0)
    fog(0.0034, (0.85, 0.9, 1), 16, -24, 900, patch=0.6)
    # Far off, behind the ridge, something fires.
    fx = Effects(toward, (0.5, 0.3, 0.22), (0.12, 0.13, 0.18))
    for when, x, y in ((2.75, -60, 420), (3.05, 40, 460), (3.6, -10, 440), (4.1, 95, 430)):
        z = float(height(x, y))
        fx.explode(when, (x, y, z + 3), 5.5, 0.8, earth=False, frames=n)
    for i in range(12):
        fx.tracer(3.2 + i * 0.07, (120, 470, float(height(120, 470)) + 8), (-40 + i * 2, 430, float(height(-40, 430)) + 26 + i), 190, wide=0.5, long=16, shine=14)
    fx.dust(car, height, n, 0.8, (0.3, 0.26, 0.24), (0.4, 2.4), 0.25, 1.8)
    scene().view_settings.exposure = 0.9
    return n, [fx], eyes


SHOTS = {"dawn": dawn, "rushing": rushing, "coast": coast, "crest": crest}
