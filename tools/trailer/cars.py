"""Cars that drive, fly, aim and light the road."""


import bpy
import numpy as np
from mathutils import Matrix, Vector

from air import light
from stage import FPS, bake, empty, fbm, load, place, plain, put, rot, scene

# Half track, half wheelbase, wheel radius (`VehicleSpec`), gun mount height and set-back.
CARS = {
    "hatchback": (0.73, 1.16, 0.31, 0.76, 0.2),
    "rally": (0.87, 1.18, 0.32, 0.77, 0.25),
    "truck": (0.92, 1.6, 0.38, 0.91, 0.25),
    "buggy": (0.86, 1.22, 0.4, 0.86, 0.3),
    "ghost": (0.72, 1.32, 0.34, 0.7, 0.2),
}
WHEEL_Y = -0.55
# Pivot of the pitching part (up, back) of each gun.
PIVOTS = {"machine-gun": (0.32, 0), "cannon": (0.22, -0.35), "scattergun": (0.32, 0), "railgun": (0.3, -0.05), "mortar": (0.14, 0.15)}


class Car:
    """A car whose wheels follow the ground while its body rides on springs."""

    def __init__(self, name, gun=None, enemy=False, skip=(), extra=()):
        self.name = name
        self.x, self.z, self.r, up, back = CARS[name]
        self.body = empty(name)
        paint = {}
        for o in load(f"vehicles/{name}"):
            part = o.name.split(".")[0]
            if o.type != "MESH" or part == "1-wheel" or part in skip:
                continue
            c = bpy.data.objects.new(part, o.data)
            scene().collection.objects.link(c)
            c.parent = self.body
            put(c, o.matrix_world)
            if enemy and part == "0-body" and len(o.data.materials) > 1:
                c.data = o.data.copy()
                c.data.materials[0] = o.data.materials[1]
            paint[part] = c
        self.parts = paint
        wheel = next(o for o in load(f"vehicles/{name}") if "1-wheel" in o.name)
        self.wheels = []
        for sx, sy in ((-1, 1), (1, 1), (-1, -1), (1, -1)):
            hub = empty("hub")
            c = bpy.data.objects.new("wheel", wheel.data)
            scene().collection.objects.link(c)
            c.parent = hub
            put(c, rot("Z", 180 if sx < 0 else 0) @ Matrix.Scale(self.r, 4) @ wheel.matrix_world)
            self.wheels.append((sx, sy, hub))
        self.gun = self.pitch = None
        if gun:
            self.mount(gun, up, back)
        for path, at, turn in extra:
            root, _ = place(path, at, turn)
            root.parent = self.body

    def mount(self, kind, up, back):
        self.gun = empty("gun", self.body)
        self.gun_at = Matrix.Translation((0, -back, up))
        put(self.gun, self.gun_at)
        self.pitch = empty("pitch", self.gun)
        h, b = PIVOTS[kind]
        self.pitch_at = Matrix.Translation((0, -b, h))
        put(self.pitch, self.pitch_at)
        self.gun_parts = {}
        for o in load(f"weapons/{kind}"):
            if o.type != "MESH":
                continue
            part = o.name.split(".")[0]
            c = bpy.data.objects.new(part, o.data)
            scene().collection.objects.link(c)
            if not o.data.materials:
                # Parts the game lights by code: the coils and the capacitors.
                c.data = o.data.copy()
                c.data.materials.append(plain(f"hot-{part}", (0.25, 0.6, 1), 0.4, shine=1.2))
            c.parent = self.gun if part.startswith("0") or part.endswith("bank") else self.pitch
            put(c, o.matrix_world)
            self.gun_parts[part] = c

    def aim(self, yaw, pitch):
        """Degrees per frame, relative to the car; positive yaw turns left."""
        bake(self.gun, [self.gun_at @ rot("Z", a) for a in yaw])
        bake(self.pitch, [self.pitch_at @ rot("X", a) for a in pitch])

    def stand(self, at, turn, steer=0.0, tilt=None):
        """Parks it, tyres at `at`."""
        m = Matrix.Translation(Vector(at) + Vector((0, 0, self.r - WHEEL_Y))) @ (tilt or rot("Z", turn))
        put(self.body, m)
        for sx, sy, hub in self.wheels:
            put(hub, m @ Matrix.Translation((sx * self.x, sy * self.z, WHEEL_Y)) @ rot("Z", steer if sy > 0 else 0))
        self.mats = [m]

    def drive(self, xy, height, slip=None, steer=None, warm=20, droop=0.08, bumps=0.03, seed=0, spin=1.0, heading=None, lean=1.0, stiff=130.0):
        """Drives over `height` along `xy`, one point per frame, `warm` of
        them before the first frame. Returns the body's matrices."""
        xy = np.asarray(xy, float)
        n = len(xy)
        v = np.gradient(xy, axis=0) * FPS
        speed = np.linalg.norm(v, axis=1)
        yaw = np.unwrap(np.arctan2(-v[:, 0], v[:, 1])) if heading is None else np.asarray(heading, float)
        facing = yaw + np.radians(slip if slip is not None else np.zeros(n))
        turn = np.gradient(yaw) * FPS
        steer = np.degrees(np.arctan(turn * self.z * 2 / np.maximum(speed, 3))) if steer is None else np.asarray(steer)
        if slip is not None:
            steer = steer - np.asarray(slip)
        steer = np.clip(steer, -34, 34)
        push = np.gradient(speed) * FPS
        ground = np.zeros((n, 4))
        for k, (sx, sy, _) in enumerate(self.wheels):
            px = xy[:, 0] + np.cos(facing) * sx * self.x - np.sin(facing) * sy * self.z
            py = xy[:, 1] + np.sin(facing) * sx * self.x + np.cos(facing) * sy * self.z
            ground[:, k] = height(px, py) + bumps * fbm(px, py, 0.9, 2, 40 + seed) + bumps * 1.6 * fbm(px, py, 3.5, 2, 50 + seed)
        # Four springs hold a body with heave, pitch and roll.
        ride = self.r - WHEEL_Y
        g0 = ground[0]
        z, pitch, roll = g0.mean() + ride, (g0[0] + g0[1] - g0[2] - g0[3]) / 4 / self.z, (g0[0] + g0[2] - g0[1] - g0[3]) / 4 / self.x
        slope = (ground[1] - ground[0]) * FPS
        vz, vp, vr = slope.mean(), 0.0, 0.0
        sub = 10
        dt = 1 / FPS / sub
        states, hubs = [], []
        arm = np.array([[sx * self.x, sy * self.z] for sx, sy, _ in self.wheels])
        for i in range(n):
            for s in range(sub):
                f = s / sub
                gz = ground[i] + (ground[min(i + 1, n - 1)] - ground[i]) * f
                mount = z + pitch * arm[:, 1] - roll * arm[:, 0]
                gv = (ground[min(i + 1, n - 1)] - ground[i]) * FPS
                squeeze = gz + ride - mount + 9.81 / (stiff * 1.0)
                mv = vz + vp * arm[:, 1] - vr * arm[:, 0]
                force = np.where(squeeze > 0, squeeze * stiff - (mv - gv) * 15.0, 0)
                force = np.clip(force, 0, 160)
                vz += (force.mean() - 9.81) * dt
                vp += ((force * arm[:, 1]).mean() / (self.z**2 * 0.9) + push[i] * 0.10 * lean * (force.mean() > 1)) * dt
                vr += (-(force * arm[:, 0]).mean() / (self.x**2 * 1.1) - turn[i] * speed[i] * 0.16 * lean * (force.mean() > 1)) * dt
                z, pitch, roll = z + vz * dt, pitch + vp * dt, roll + vr * dt
                low = (ground[i] + ride - 0.17 - (pitch * arm[:, 1] - roll * arm[:, 0])).max()
                if z < low:
                    z, vz = low, max(vz, 0)
            states.append((z, pitch, roll))
            mount = z + pitch * arm[:, 1] - roll * arm[:, 0]
            hubs.append(np.maximum(mount + WHEEL_Y - droop, np.minimum(ground[i] + self.r, mount + WHEEL_Y + 0.17)))
        roll_angle = np.cumsum(speed) / FPS / self.r * spin
        self.mats, wheels = [], [[] for _ in range(4)]
        for i in range(n):
            z, p, r = states[i]
            m = Matrix.Translation((xy[i, 0], xy[i, 1], z)) @ Matrix.Rotation(facing[i], 4, "Z") @ Matrix.Rotation(p, 4, "X") @ Matrix.Rotation(r, 4, "Y")
            self.mats.append(m)
            for k, (sx, sy, _) in enumerate(self.wheels):
                c = m @ Vector((sx * self.x, sy * self.z, WHEEL_Y))
                w = Matrix.Translation((c.x, c.y, hubs[i][k])) @ m.to_3x3().to_4x4() @ rot("Z", steer[i] if sy > 0 else 0) @ Matrix.Rotation(-roll_angle[i], 4, "X")
                wheels[k].append(w)
        self.speed, self.ground = speed[warm:], ground[warm:]
        self.mats = self.mats[warm:]
        bake(self.body, self.mats)
        for k, (_, _, hub) in enumerate(self.wheels):
            bake(hub, wheels[k][warm:])
        return self.mats

    def fly(self, mats, spin=0.0, droop=0.14, steer=0.0):
        """Moves it freely, wheels hanging."""
        self.mats = mats
        bake(self.body, mats)
        for sx, sy, hub in self.wheels:
            bake(hub, [m @ Matrix.Translation((sx * self.x, sy * self.z, WHEEL_Y - droop)) @ rot("Z", steer if sy > 0 else 0) @ Matrix.Rotation(-spin * i / FPS, 4, "X") for i, m in enumerate(mats)])

    def glare(self, fx, frames, colour=(1, 0.85, 0.6), size=1.1, shine=3.0, reach=0.62, height=0.02, at=1.95, alpha=0.5):
        """Halos on the headlights, one card a frame, seen from in front."""
        for i in range(frames):
            for s in (-reach, reach):
                p = self.mats[min(i, len(self.mats) - 1)] @ Vector((s, at + 0.12, height))
                for big, a in ((size, alpha * 0.45), (size * 0.28, alpha * 1.6)):
                    fx.cards.add(i / FPS - 0.0101, p, 6, 0.0301, (0, 0, 0), 0, 0, (big, big), 0, 0, colour, min(a, 1), shine, 0.0)

    def lamps(self, power=900, colour=(1, 0.86, 0.62), angle=50, reach=0.62, height=0.02, at=1.95, glow=True, volume=1.0):
        """Headlights: a beam on each side and a glare on the lens."""
        made = []
        for s in (-reach, reach):
            o = light("SPOT", (s, at, height), power=power, colour=colour, size=0.06, angle=angle)
            o.parent = self.body
            put(o, Matrix.Translation((s, at, height)) @ rot("Z", -s * 5) @ rot("X", 84))
            o.data.volume_factor = volume
            made.append(o)
        return made
