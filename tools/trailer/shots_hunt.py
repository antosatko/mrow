"""The second act: what hunts the car, and what it builds against them."""

import math

import numpy as np
from mathutils import Matrix, Vector

from air import *
from cars import *
from plants import *
from shots_calm import BIRCH, LOW, PINES, along_road, road_points, run, verge
from sprites import BALL, GLOW, PUFF, WISP, Effects
from stage import *

FERNS = ["fern", "fern-1", "fern-2", "fern-3", "weeds", "weeds-2"]


class Tank:
    """The tank, its tracks laid round the wheels and running."""

    def __init__(self):
        self.root, self.parts = place("hunters/tank", skip=("link",))
        hang(self.parts["guns"], self.parts["turret"])
        self.turret, self.guns = (Matrix.LocRotScale(p.location, p.rotation_quaternion, p.scale) for p in (self.parts["turret"], self.parts["guns"]))
        self.link = next(o for o in load("hunters/tank") if o.name.split(".")[0] == "link")

    def drive(self, mats, travelled, look, lift, recoil=None):
        n = len(mats)
        self.mats = mats
        bake(self.root, mats)
        kick = np.zeros(n) if recoil is None else recoil
        bake(self.parts["turret"], [self.turret @ rot("Z", a) for a in look])
        bake(self.parts["guns"], [self.guns @ rot("X", a) @ Matrix.Translation((0, -k, 0)) for a, k in zip(lift, kick)])
        for name, o in self.parts.items():
            r = 0.45 if name.startswith("wheel") else 0.27 if name.startswith(("idler", "sprocket")) else None
            if r:
                rest = Matrix.LocRotScale(o.location, o.rotation_quaternion, o.scale)
                bake(o, [Matrix.Translation(rest.translation) @ Matrix.Rotation(-d / r, 4, "X") @ rest.to_3x3().to_4x4() for d in travelled])
        circles = [(2.6, 0.68, 0.27), (-2.62, 0.66, 0.28)] + [(y, 0.45, 0.45) for y in (1.86, 0.93, 0, -0.93, -1.86)]
        points = sorted({(y + r * math.cos(a), z + r * math.sin(a)) for y, z, r in circles for a in (math.tau * i / 48 for i in range(48))})

        def half(row):
            hull = []
            for p in row:
                while len(hull) > 1 and (hull[-1][0] - hull[-2][0]) * (p[1] - hull[-2][1]) - (hull[-1][1] - hull[-2][1]) * (p[0] - hull[-2][0]) <= 0:
                    hull.pop()
                hull.append(p)
            return hull[:-1]

        ring = np.array(half(points) + half(points[::-1]))
        ring = np.concatenate([ring, ring[:1]])
        along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(ring, axis=0), axis=1))])
        total = along[-1]
        turn = self.link.matrix_world.to_3x3().to_4x4()
        for k in range(74):
            s = (k * total / 74 - np.asarray(travelled)) % total
            y, z = np.interp(s, along, ring[:, 0]), np.interp(s, along, ring[:, 1])
            y2, z2 = np.interp((s + 0.05) % total, along, ring[:, 0]), np.interp((s + 0.05) % total, along, ring[:, 1])
            a = np.arctan2(z2 - z, y2 - y)
            for x in (-1.22, 1.22):
                shoe = bpy.data.objects.new("shoe", self.link.data)
                scene().collection.objects.link(shoe)
                shoe.parent = self.root
                bake(shoe, [Matrix.Translation((x, y[i], z[i])) @ Matrix.Rotation(a[i], 4, "X") @ turn for i in range(n)])

    def muzzle(self, i):
        """The muzzle and the way it points on frame index `i`."""
        _turret, guns = self.parts["turret"], self.parts["guns"]
        scene().frame_set(i + 1)
        m = guns.matrix_world
        ys = [v[1] for v in guns.bound_box]
        return m @ Vector((0, max(ys), 0)), (m.to_3x3() @ Vector((0, 1, 0))).normalized()


def path_mats(height, xy, headings, long=2.4, wide=1.2):
    """A tracked body lying on the ground along a path; headings in degrees."""
    out = []
    for (x, y), h in zip(xy, headings):
        a = math.radians(h)
        f, s = np.array([-math.sin(a), math.cos(a)]), np.array([math.cos(a), math.sin(a)])
        q = [float(height(*(np.array([x, y]) + f * u * long + s * w * wide))) for u, w in ((1, 0), (-1, 0), (0, 1), (0, -1))]
        pitch, roll = math.atan2(q[0] - q[1], 2 * long), -math.atan2(q[2] - q[3], 2 * wide)
        out.append(Matrix.Translation((x, y, (q[0] + q[1] + q[2] + q[3]) / 4)) @ Matrix.Rotation(a, 4, "Z") @ Matrix.Rotation(pitch, 4, "X") @ Matrix.Rotation(roll, 4, "Y"))
    return out


def fall(path, at, turn, way, begin, n, size=1.0, sink=0.1, pace=1.0):
    """A tree that is pushed over towards `way` (degrees) from frame `begin`."""
    root, made = place(path, at, turn, size)
    a, v, out = 0.02, 0.0, []
    for i in range(n):
        if i >= begin:
            v += (math.sin(a) * 2.6 * pace + 0.10) / FPS
            a = min(a + v / FPS, 1.5)
            if a >= 1.5:
                v = -v * 0.12
        out.append(Matrix.Translation(Vector(at) - Vector((0, 0, sink))) @ rot("Z", way) @ Matrix.Rotation(-(a - 0.02), 4, "X") @ rot("Z", turn - way) @ Matrix.Scale(size, 4))
    bake(root, out)
    return root


def forest_floor(seed):
    return lambda x, y: 1.3 * fbm(x, y, 34, 5, seed) + 0.16 * fbm(x, y, 5, 3, seed + 1) + 0.03 * np.maximum(np.asarray(y, float) - 20, 0)


def tank():
    """It pushes out between the pines, finds the lens, and fires."""
    reset(6, True)
    n = 144
    height = forest_floor(50)
    t = np.linspace(0, 1, n)
    y = 21 - 13.2 * smooth(0, 1, t * 0.93) - 1.6 * t
    x = 2.2 - 2.0 * smooth(0.1, 0.9, t)
    travelled = np.concatenate([[0], np.cumsum(np.hypot(np.diff(x), np.diff(y)))])
    headings = 180 - 7 * smooth(0.0, 0.5, t) + 10 * smooth(0.5, 1, t)
    it = Tank()
    fire = 126
    kick = np.array([0.42 * math.exp(-(i - fire) / 5) if i >= fire else 0 for i in range(n)])
    look = 46 - 62 * smooth(0.28, 0.80, t)
    it.drive(path_mats(height, np.stack([x, y], 1), headings), travelled, look, 5 - 5.6 * smooth(0.5, 0.85, t), kick)
    land(height, land_material(dry=0.2, tint=(0.75, 0.8, 0.8), top="soil", bare="dirt"), (0, 14), (22, 26), 260, (380, 380), 0.2)
    eye = above(np.stack([ease(-2.7, -2.0, n), ease(-3.2, -1.2, n), 0 * t], 1), height, 0.85)
    eye[:, 2] = eye[:, 2].mean() + ease(0, 0.12, n)
    look_at = np.stack([ease(1.4, 0.2, n), y - 1, height(x, y) + 1.5], 1)
    shake = 0.12 + 0.6 * t**2 + np.array([3.0 * math.exp(-(i - fire) / 5) if i >= fire else 0 for i in range(n)])
    _, eyes = camera(eye, look_at, ease(30, 27, n), shake, focus=np.linalg.norm(eye - look_at, axis=1), stop=2.4, quick=4)
    track = lambda x_, y_, m: np.min(np.hypot(np.asarray(x_)[:, None] - x[None, ::6], np.asarray(y_)[:, None] - y[None, ::6]), 1) > m
    view = lambda x_, y_: ~((y_ < 9) & (np.abs(x_ + 1.5) < 1.7 + 0.16 * np.maximum(y_ + 4, 0)))
    sight = lambda x_, y_: ~((y_ < 14) & (y_ > -1.6) & (np.abs(x_ + 2.4 - (y_ + 3) * 0.2) < 0.9 + 0.17 * np.maximum(y_ + 3, 0)))
    wood(PINES, height, 260, (-36, 38, 1, 34), 11, (1.0, 1.7), lambda a, b: track(a, b, 3.1) & view(a, b) & (np.hypot(a + 2.5, b + 2) > 4), clear=3.0, thin=0.5)
    wood(PINES, height, 900, (-90, 90, 30, 170), 12, (1.2, 1.9), lambda a, b: track(a, b, 4) & (np.hypot(a - 2, b - 30) > 6), clear=2.2, name="deep", thin=0.12, shadow=False)
    ferns = lambda a, b: track(a, b, 2.0) & sight(a, b) & (np.hypot(a + 2.4, b + 2.6) > 1.6)
    wood(FERNS[:4] + ["weeds"], height, 1700, (-22, 24, -3, 34), 13, (0.4, 1.0), ferns, name="ferns", sway=0.08, sink=0.02)
    meadow(height, eye, look_at, 15000, lambda a, b: track(a, b, 1.7) & (fbm(a, b, 6, 2, 9) > -0.1), 0.15, share=0.3, reach=34, fov=80, green=(0.026, 0.045, 0.014), dry=(0.08, 0.065, 0.03))
    wood(["log", "branches", "branches-1", "stump", "moss-rock", "moss-rock-2", "moss-rock-3"], height, 90, (-16, 18, -1, 30), 15, (0.7, 1.4), lambda a, b: track(a, b, 2.6) & sight(a, b) & (np.hypot(a + 2.4, b + 2.6) > 2.4), name="litter", sway=0)
    for i, (dx, dy, way, begin) in enumerate(((-0.4, 14.6, 168, 14), (2.9, 10.6, 196, 44), (0.2, 17.5, 182, 2))):
        fall(f"props/{PINES[i % 3]}", (dx, dy, float(height(dx, dy))), 40 * i, way, begin, n, (0.62, 0.55, 0.7)[i], pace=1.6)
    toward = Vector((-0.55, 0.9, 0.62))
    sky((0.72, 0.78, 0.8), (0.42, 0.52, 0.6), toward, (1.5, 1.35, 1.1), (0.95, 0.95, 0.92), (0.45, 0.5, 0.55), 0.8, 0.55)
    sun(toward, 7.5, (1, 0.88, 0.7), 1.0)
    light("AREA", (-6, -1, 6), (0.5, 9, 1.2), 2600, (0.8, 0.9, 1), 5)
    fog(0.017, (0.9, 0.96, 1), 14, -1, 170, near=0.3, patch=0.5)
    fx = Effects(toward, (0.9, 0.85, 0.72), (0.34, 0.38, 0.42))
    muzzle, way = it.muzzle(fire)
    fx.shot(fire / FPS, muzzle, way, 4.2, smoke=0.9, frames=n)
    fx.cards.add(fire / FPS, muzzle + way * 1.2, BALL, 0.16, way * 10, 2, 0, (2.4, 4.6), 1, 0, (1, 0.7, 0.4), 1, 12)
    for i in range(26):
        fx.cards.add(fire / FPS + 0.02, muzzle + way * 0.6, PUFF, 1.6, way * fx.rng.uniform(3, 15) + Vector(fx.rng.normal(0, 1.6, 3)), 3, -0.2, (0.5, 3.6), fx.rng.uniform(0, 6), 0.3, (0.85, 0.8, 0.74), 0.5)
    for i in range(0, n, 2):
        m = it.mats[i]
        for s in (-0.7, 0.7):
            fx.cards.add(i / FPS, m @ Vector((s, -3.1, 1.2)), WISP, 1.6, m.to_3x3() @ Vector((0, -1.6, 0.8)), 1.2, -0.4, (0.25, 2.2), fx.rng.uniform(0, 6), 0.4, (0.1, 0.1, 0.1), 0.35)
            if i > 6:
                p = m @ Vector((s * 1.75, -2.6, 0.1))
                fx.puff_up(i / FPS, p, 0.35, (0.16, 0.12, 0.08), 1, 1.5, 0.3, 0.8)
    scene().view_settings.exposure = 0.42
    return n, [fx], eyes


def heli():
    """The car comes at the lens by night; the helicopter rises behind it."""
    reset(8, True)
    n = 144
    line = lambda y: 7 * np.sin(np.asarray(y) / 40) + 2
    base = lambda x, y: 5 * fbm(x, y, 130, 5, 61) + 0.6 * fbm(x, y, 16, 3, 62) + 16 * smooth(60, 200, np.asarray(y, float)) + 150 * smooth(260, 900, np.hypot(x, y)) * (1 - np.abs(fbm(x, y, 420, 7, 63))) ** 2.5
    height = along_road(line, base=base)
    car = Car("hatchback")
    v = np.full(n + 20, 27.0)
    car.drive(run(line, 116, v, 1.5, way=-1, wander=0.25), height, bumps=0.012, droop=0.08)
    land(height, land_material(dry=0.3, wet=0.5, tint=(0.7, 0.75, 0.85)), (0, 40), (40, 90), 1500, (400, 460), 0.4)
    ribbon(road_points(height, line, -60, 260, 0.9), 3.3, asphalt(3.3, 0.85))
    t = np.linspace(0, 1, n)
    body = np.array([m.translation[:] for m in car.mats])
    eye = np.stack([line(body[:, 1] - 9) + 2.6, body[:, 1] - ease(8.2, 6.6, n), 0 * t], 1)
    eye[:, 2] = height(eye[:, 0], eye[:, 1]) + ease(0.55, 0.8, n)
    look = body + np.stack([ease(0.6, 0.9, n), 6 + 0 * t, ease(0.9, 1.75, n)], 1)
    _, eyes = camera(eye, look, ease(24, 21, n), 0.55, quick=3)
    # It climbs over the trees behind and noses down after the car.
    root, parts = place("hunters/heli")
    gun = parts["guns"]
    hang(gun, parts["mount"])
    p = np.stack([line(body[:, 1]) + ease(-14, -2.5, n), body[:, 1] + ease(44, 15.5, n), 0 * t], 1)
    p[:, 2] = height(p[:, 0], p[:, 1]) * 0.3 + body[:, 2] * 0.7 + ease(3.5, 8.6, n) + 0.3 * np.sin(t * 9)
    mats = []
    for i in range(n):
        aim = body[i] - p[i]
        yaw = math.atan2(-aim[0], aim[1])
        mats.append(Matrix.Translation(p[i]) @ Matrix.Rotation(yaw, 4, "Z") @ rot("X", -11 - 6 * math.sin(t[i] * 5)) @ rot("Y", 9 * math.sin(t[i] * 6.3)))
    bake(root, mats)
    for name, ax, speed in (("rotor", "Z", 21.0), ("tail-rotor", "X", 47.0)):
        o = parts[name]
        rest = Matrix.LocRotScale(o.location, o.rotation_quaternion, o.scale)
        bake(o, [rest @ Matrix.Rotation(speed * i / FPS, 4, ax) for i in range(n)])
    lamp = light("SPOT", power=130000, colour=(0.85, 0.93, 1), size=0.12, angle=11)
    lamp.data.volume_factor = 1.6
    beams = []
    for i in range(n):
        a = mats[i] @ Vector((0, 4.6, -1.5))
        swing = (1 - smooth(0.12, 0.5, t[i])) * 13
        b = Vector(body[i]) + Vector((math.sin(t[i] * 14) * (0.8 + swing), 3 * math.cos(t[i] * 11) * (0.3 + swing / 13), -0.3))
        beams.append(Matrix.LocRotScale(a, (b - a).to_track_quat("-Z", "Y"), Vector((1, 1, 1))))
    bake(lamp, beams)
    car.lamps(1500, (1, 0.87, 0.66), 52)
    off = lambda x, y, m: np.abs(x - line(y)) > m
    meadow(height, eye, look, 34000, lambda x, y: off(x, y, 3.8), 0.42, share=0.35, reach=50, fov=85, green=(0.05, 0.08, 0.04), dry=(0.14, 0.13, 0.08))
    verge(height, line, -10, 150, count=380)
    wood(PINES, height, 900, (-60, 70, -40, 210), 6, (1.0, 1.7), lambda x, y: off(x, y, 8.5), clear=3.6, thin=0.4)
    wood(PINES, height, 2400, (-330, 330, 60, 600), 7, (1.2, 2), lambda x, y: off(x, y, 62), name="pines", thin=0.12, shadow=False)
    toward = Vector((0.5, 1, 0.42))
    sky((0.16, 0.22, 0.31), (0.018, 0.03, 0.065), toward, (0.35, 0.42, 0.52), (0.2, 0.26, 0.35), (0.03, 0.04, 0.065), 0.7, 0.55, seed=3.0)
    sun(toward, 0.9, (0.62, 0.78, 1), 1.5)
    fog(0.0085, (0.85, 0.93, 1), 16, -3, 420, near=0.4, patch=0.4)
    fx = Effects(toward, (0.3, 0.38, 0.5), (0.07, 0.09, 0.12), (0, 3, 0))
    fx.lines.pour(3000, (1.2, 3.5, -13), shine=0.3)
    car.glare(fx, n)
    fx.dust(car, height, n, 1.6, (0.75, 0.82, 0.95), (0.35, 2.4), 0.2, 0.7, slow=3)
    # Its gun opens up and stitches the road.
    for i, f in enumerate(range(90, 140, 3)):
        a = mats[f] @ Vector((0, 3.4, -2.2))
        side = -2.9 + 0.13 * i
        b = Vector((body[f][0] + side, body[f][1] - 5 + 0.5 * i, 0))
        b.z = float(height(b.x, b.y)) + 0.05
        way = (b - a).normalized()
        fx.shot(f / FPS, a, way, 1.3, light=i % 2 == 0, smoke=0.1, frames=n)
        fx.tracer(f / FPS, a, b, 160)
        fx.puff_up(f / FPS + (b - a).length / 160, b, 0.55, (0.5, 0.52, 0.55), 3, 4.5, 0.5, 0.7)
        for _ in range(7):
            fx.spark(f / FPS + (b - a).length / 160, 0.35, b, Vector((fx.rng.normal(0, 3), fx.rng.normal(0, 3), fx.rng.uniform(2, 7))), 0.3, 0.015, (1, 0.6, 0.25), 16, 9.8)
    scene().view_settings.exposure = 1.0
    return n, [fx], eyes


def rails(height, a, b, x=0.0, lift=0.0):
    """A track along Y with its bed."""
    stone = bpy.data.materials.new("ballast")
    k, _ = nodes(stone)
    g = Graph(stone.node_tree)
    uv = g.vec("SCALE", g.node("UVMap", uv_map="m").outputs[0], scale=0.55)
    folder = ASSETS / "textures" / "railways"
    g.put(k["Principled BSDF"].inputs["Base Color"], g.mix(1.0, g.image(folder / "ballast_color.webp", uv).outputs[0], (0.7, 0.66, 0.62), "MULTIPLY"))
    g.put(k["Principled BSDF"].inputs["Normal"], g.node("NormalMap", {"Strength": 1.6, "Color": g.image(folder / "ballast_normal.webp", uv, True).outputs[0]}))
    k["Principled BSDF"].inputs["Roughness"].default_value = 0.8
    y = np.arange(a, b, 2.0)
    ribbon(np.stack([0 * y + x, y, height(0 * y + x, y) + 0.02], 1), 2.3, stone, 0.03)
    steel, wood_ = plain("rail", (0.42, 0.38, 0.35), 0.28, 0.95), plain("sleeper", (0.055, 0.04, 0.03), 0.85)
    cube = lambda size, at: [(at[0] + sx * size[0] / 2, at[1] + sy * size[1] / 2, at[2] + sz * size[2] / 2) for sz in (-1, 1) for sy in (-1, 1) for sx in (-1, 1)]
    faces = np.array([(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)])
    top = float(height(x, 0.0))
    for name, boxes, m in (("rail", [((0.075, b - a, 0.15), (x + s * 0.75, (a + b) / 2, top + 0.19)) for s in (-1, 1)], steel), ("ties", [((2.5, 0.24, 0.16), (x, q, top + 0.07)) for q in np.arange(a, b, 0.62)], wood_)):
        v = np.concatenate([cube(*q) for q in boxes])
        mesh_object(name, v, np.concatenate([faces + 8 * i for i in range(len(boxes))]), m, False)
    return top + 0.265


TRAIN = [("armoured-turret-car", False), ("armoured-assault-car", False), ("armoured-engine", False), ("armoured-turret-car-kv", False), ("armoured-assault-car", True), ("armoured-turret-car", True)]


class Train:
    """The armoured train on a track along Y, front towards -Y (or +Y)."""

    def __init__(self, x, top, way=-1, cars=TRAIN):
        self.cars, y = [], 0.0
        for name, turned in cars:
            hull = [o for o in load(f"trains/{name}") if o.type == "MESH"]
            ys = [(o.matrix_world @ Vector(c)).y for o in hull if "gun" not in o.name and "turret" not in o.name for c in o.bound_box]
            front, back = max(ys), min(ys)
            root, parts = place(f"trains/{name}")
            if "guns" in parts and "turret" in parts:
                hang(parts["guns"], parts["turret"])
            self.cars.append((name, root, parts, y + front, turned))
            y += front - back + 0.35
        self.long, self.x, self.top, self.way = y, x, top, way

    def run(self, front, seed=1):
        """`front` is where its nose is along Y on each frame."""
        self.mats = []
        for k, (name, root, parts, back, turned) in enumerate(self.cars):
            mats = []
            for i, f in enumerate(front):
                y = f - self.way * back
                jolt = 0.012 * wobble(i / FPS, seed + k, 7) + 0.02 * wobble(i / FPS, seed + k + 9, 2.4)
                mats.append(Matrix.Translation((self.x + jolt, y, self.top)) @ rot("Z", (180 if self.way < 0 else 0) + (180 if turned else 0)) @ rot("Y", jolt * 22))
            bake(root, mats)
            self.mats.append(mats)

    def aim(self, k, yaw, pitch):
        parts = self.cars[k][2]
        turret, guns = parts["turret"], parts["guns"]
        a, b = (Matrix.LocRotScale(o.location, o.rotation_quaternion, o.scale) for o in (turret, guns))
        bake(turret, [a @ rot("Z", q) for q in yaw])
        bake(guns, [b @ rot("X", q) for q in pitch])

    def muzzle(self, k, i):
        scene().frame_set(i + 1)
        guns = self.cars[k][2]["guns"]
        return guns.matrix_world @ Vector((0, max(v[1] for v in guns.bound_box), 0)), (guns.matrix_world.to_3x3() @ Vector((0, 1, 0))).normalized()

    def smoke(self, fx, n, warm=26, colour=(0.2, 0.19, 0.19), rate=3, alpha=0.75):
        k = next(i for i, c in enumerate(self.cars) if c[0] == "armoured-engine")
        for i in range(-warm * 1, n):
            m = self.mats[k][max(i, 0)]
            extra = (self.mats[k][1].translation - self.mats[k][0].translation) * min(i, 0)
            for _ in range(rate):
                p = m @ Vector((fx.rng.normal(0, 0.15), 3.2 + fx.rng.normal(0, 0.2), 4.15)) + extra
                fx.cards.add(i / FPS, p, fx.rng.choice((PUFF, WISP)), fx.rng.uniform(1.5, 3.2), (fx.rng.normal(0, 0.8), fx.rng.normal(0, 0.8), fx.rng.uniform(4, 8)), 1.3, -0.3, (0.8, 6.5), fx.rng.uniform(0, 6.28), fx.rng.uniform(-0.4, 0.4), [c * fx.rng.uniform(0.7, 1.3) for c in colour], alpha, rise=0.05)


def train():
    """Low beside the line in the rain as the armoured train storms by."""
    reset(7, True)
    n = 144

    def height(x, y):
        off = np.maximum(np.abs(np.asarray(x, float)) - 2.5, 0)
        return -np.minimum(off * 0.5, 1.2) + (1.6 * fbm(x, y, 46, 5, 71) + 0.25 * fbm(x, y, 7, 3, 72)) * smooth(1, 9, off) + np.maximum(np.abs(x) - 22, 0) * 0.16 + 90 * smooth(200, 700, np.hypot(x, y)) * (1 - np.abs(fbm(x, y, 330, 6, 73))) ** 2

    top = rails(height, -60, 260)
    it = Train(0, top)
    front = 72 - np.arange(n) / FPS * 25.0
    it.run(front)
    t = np.linspace(0, 1, n)
    it.aim(0, 26 - 74 * smooth(0.0, 0.62, t), 2 + 5 * np.sin(t * 5))
    it.aim(3, 20 - 95 * smooth(0.2, 0.95, t), 3 + 0 * t)
    land(height, land_material(dry=0.35, wet=0.6, tint=(0.7, 0.75, 0.82)), (0, 30), (24, 70), 1200, (380, 420), 0.3)
    eye = np.stack([-3.5 + 0 * t, ease(-1.5, -4.5, n), height(-3.5, -2) + ease(0.55, 0.9, n)], 1)
    near = np.stack([0 * t + 0.2, np.maximum(front + 3, -30 + 0 * t), top + 2.0 + 0 * t], 1)
    # The lens lets the front go by and stays with the guns.
    follow = np.stack([0 * t, 16 - 14 * smooth(0.45, 1.0, t), top + 2.5 + 0 * t], 1)
    w = smooth(0.42, 0.72, t)[:, None]
    look = near * (1 - w) + follow * w
    gap = np.abs(front - eye[:, 1])
    _, eyes = camera(eye, look, ease(24, 20, n), 0.12 + 1.1 * np.exp(-gap / 14) + 0.55 * (front < eye[:, 1]), quick=5)
    lamp = light("SPOT", power=22000, colour=(1, 0.86, 0.62), size=0.2, angle=42)
    lamp.data.volume_factor = 1.0
    bake(lamp, [Matrix.Translation((0, f - 0.4, top + 2.3)) @ rot("X", -87) @ rot("Z", 180) for f in front])
    glare = light("POINT", power=500, colour=(1, 0.8, 0.5), size=0.2)
    bake(glare, [Matrix.Translation((0, f - 0.7, top + 1.4)) for f in front])
    meadow(height, eye, look, 26000, lambda x, y: (np.abs(x) > 2.6) & ~((x > -4.3) & (x < 0) & (y > -7)), 0.4, share=0.5, reach=44, fov=100, green=(0.05, 0.08, 0.035), dry=(0.17, 0.15, 0.08))
    wood(LOW + ["fern-2"], height, 700, (-14, 16, -8, 90), 8, (0.6, 1.2), lambda x, y: (np.abs(x) > 3) & ~((x > -4.6) & (x < 0)), name="weeds", sway=0.12)
    wood(BIRCH + PINES, height, 420, (-110, 110, -30, 260), 9, (1.1, 1.8), lambda x, y: np.abs(x) > 14, thin=0.35, clear=4)
    toward = Vector((0.7, 0.8, 0.35))
    sky((0.36, 0.43, 0.52), (0.07, 0.1, 0.16), toward, (0.75, 0.72, 0.68), (0.42, 0.46, 0.53), (0.09, 0.11, 0.15), 0.85, 0.6, seed=6.0)
    sun(toward, 1.6, (0.8, 0.88, 1), 3)
    light("AREA", (-16, 2, 11), (0, 10, 2), 6000, (0.7, 0.83, 1), 9, volume=0.1)
    fog(0.008, (0.9, 0.95, 1), 18, -2, 380, near=0.3, patch=0.3)
    fx = Effects(toward, (0.45, 0.47, 0.52), (0.13, 0.15, 0.19), (1.5, 6, 0))
    fx.lines.pour(3200, (2.5, 2.5, -13), shine=0.4)
    it.smoke(fx, n)
    # Steam and sparks along the wheels.
    for i in range(20, n, 1):
        for _ in range(2):
            y = front[i] + fx.rng.uniform(1, it.long)
            if -10 < y < 30:
                for _ in range(4):
                    fx.spark(i / FPS, fx.rng.uniform(0.15, 0.5), (-0.8, y, top + 0.05), (fx.rng.uniform(-5, -0.5), -20 + fx.rng.uniform(-4, 9), fx.rng.uniform(0.5, 3.4)), 0.4, 0.014, (1, 0.5, 0.15), 20, 9.8)
        if i % 3 == 0:
            fx.cards.add(i / FPS, (-1.6, front[i] + fx.rng.uniform(2, 60), top + 0.4), WISP, 1.1, (-2.5, -12, 0.8), 1.6, -0.5, (0.4, 3.0), fx.rng.uniform(0, 6), 0.4, (0.75, 0.78, 0.82), 0.3)
    fire = 108
    muzzle, way = it.muzzle(3, fire)
    fx.shot(fire / FPS, muzzle, way, 4.5, smoke=0.8, frames=n)
    fx.explode(fire / FPS, muzzle + way * 0.8, 0.35, 1.2, earth=False, frames=n)
    scene().view_settings.exposure = 0.7
    return n, [fx], eyes


def guns():
    """One roof, four guns, each louder than the last. Cut every two beats."""
    reset(10, True)
    n = 144
    height = lambda x, y: 0.5 * fbm(x, y, 30, 4, 81) * smooth(4, 14, np.hypot(x, y)) + 60 * smooth(120, 600, np.hypot(x, y)) * (1 - np.abs(fbm(x, y, 260, 6, 82))) ** 2
    car = Car("truck")
    car.stand((0, 0, 0), 0)
    kinds = ("machine-gun", "scattergun", "cannon", "railgun")
    span = n // 4
    np.linspace(0, 1, n)
    rigs = []
    for k, kind in enumerate(kinds):
        car.mount(kind, CARS["truck"][3], CARS["truck"][4])
        yaw = np.interp(np.arange(n), [k * span, k * span + 14, (k + 1) * span], [48, 6, -8])
        car.aim(yaw, np.interp(np.arange(n), [k * span, k * span + 20, (k + 1) * span], [-6, 9, 7]))
        for o in car.gun_parts.values():
            if len(o.data.materials) and any(w in o.name for w in ("hot", "coils", "bank")):
                o.data = o.data.copy()
                o.data.materials.clear()
                o.data.materials.append(plain("glow", (1, 0.35, 0.08) if kind != "railgun" else (0.25, 0.7, 1), shine=1.0))
                strength = o.data.materials[0].node_tree.nodes["Principled BSDF"].inputs["Emission Strength"]
                power = np.interp(np.arange(n), [k * span, k * span + 10, (k + 1) * span], [0, 0.6, 7])
                for f in range(n):
                    strength.default_value = power[f]
                    strength.keyframe_insert("default_value", frame=f + 1)
            hidden = np.array([0 if k * span <= i < (k + 1) * span else 1 for i in range(n)], float)
            curve(o, "hide_render", hidden)
        rigs.append((car.gun, car.pitch))
    land(height, land_material(dry=0.5), (0, 0), (12, 12), 900, (260, 260), 0.35)
    top = car.mats[0] @ Vector((0, -0.25, 1.2))
    eye, look = [], []
    for k in range(4):
        a = np.radians(np.linspace((-32, 208, -140, 28)[k], (-14, 190, -158, 12)[k], span))
        r, h = np.linspace((2.0, 2.1, 2.9, 2.7)[k], (1.7, 1.75, 2.5, 2.1)[k], span), np.linspace((0.25, 0.5, 0.15, 0.42)[k], (0.36, 0.3, 0.3, 0.22)[k], span)
        eye.append(np.stack([top.x + np.cos(a) * r, top.y + 0.5 + np.sin(a) * r, top.z + h], 1))
        look.append(np.tile([top.x, top.y + (0.45, 0.3, 0.9, 0.8)[k], top.z + 0.04], (span, 1)))
    eye, look = np.concatenate(eye), np.concatenate(look)
    _, eyes = camera(eye, look, 40, 0.18, focus=np.linalg.norm(eye - look, axis=1) - 0.15, stop=2.8, cuts=(span, 2 * span, 3 * span))
    wood(PINES, height, 900, (-260, 260, -260, 260), 4, (1, 1.8), lambda x, y: np.hypot(x, y) > 38, thin=0.12, shadow=False)
    toward = Vector((-0.8, 0.9, 0.16))
    sky((0.85, 0.42, 0.26), (0.07, 0.11, 0.22), toward, (2.2, 1.0, 0.45), (0.8, 0.42, 0.33), (0.1, 0.1, 0.16), 0.7, 0.7, seed=2.0)
    sun(toward, 6, (1, 0.6, 0.35), 0.8)
    light("AREA", (4, -3, 5), top, 260, (0.6, 0.78, 1), 3)
    light("AREA", (-4, -4, 3), top, 120, (1, 0.75, 0.5), 2)
    fog(0.006, (1, 0.9, 0.8), 14, -2, 400, near=0.2)
    fx = Effects(toward, (1.2, 0.7, 0.45), (0.2, 0.2, 0.28))
    # Dust in the light, and the railgun gathering its charge.
    for _ in range(420):
        p = fx.rng.uniform((-3, -3, 0.8), (3, 3, 3.6))
        fx.cards.add(-1, p, GLOW, 8, fx.rng.normal(0, 0.12, 3), 0.05, 0, (0.012, 0.012), 0, 0, (1, 0.75, 0.5), 0.6, 1.6)
    scene().frame_set(n - 10)
    nose = rigs[3][1].matrix_world @ Vector((0, 1.9, 0))
    for i in range(90):
        b = 3 * span / FPS + fx.rng.uniform(0.3, 1.1)
        v = Vector(fx.rng.normal(0, 1, 3)).normalized()
        fx.spark(b, 0.2, nose + v * 0.55, -v * 2.4, 0.12, 0.006, (0.4, 0.75, 1), 18)
    glow = light("POINT", nose, power=0, colour=(0.35, 0.7, 1), size=0.1)
    curve(glow.data, "energy", np.interp(np.arange(n), [3 * span, n], [0, 160]) * (np.arange(n) >= 3 * span))
    scene().view_settings.exposure = 0.45
    return n, [fx], eyes


SHOTS = {"tank": tank, "heli": heli, "train": train, "guns": guns}
