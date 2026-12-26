"""Motion for the trailer's shots: cars on springs, a camera that glides and shakes, lights and effects by time."""

from hero import Hero
from kit import *

RATE = 240


def glide(keys, t):
    """A smooth way through (time, values...) keys, without overshoot at the ends."""
    k = np.array(keys, float)
    if len(k) == 1:
        return k[0, 1:]
    slope = np.gradient(k[:, 1:], k[:, 0], axis=0)
    slope[0] = slope[-1] = 0
    i = int(np.clip(np.searchsorted(k[:, 0], t) - 1, 0, len(k) - 2))
    d = k[i + 1, 0] - k[i, 0]
    u = np.clip((t - k[i, 0]) / d, 0, 1)
    return (2 * u**3 - 3 * u**2 + 1) * k[i, 1:] + (u**3 - 2 * u**2 + u) * d * slope[i] + (3 * u**2 - 2 * u**3) * k[i + 1, 1:] + (u**3 - u**2) * d * slope[i + 1]


class Run:
    """A drive along `way(s)` -> x, y over the ground `height(x, y)`, the body on
    springs over its four wheels. `speed(t)` is in m/s."""

    def __init__(self, way, height, speed, start, seconds, axle=(0.73, 1.16)):
        n = int((seconds + 0.3) * RATE)
        self.t0 = -0.1
        t = self.t0 + np.arange(n) / RATE
        v = np.array([speed(max(x, 0.0)) for x in t], float)
        s = start + np.cumsum(v) / RATE - v[0] * 0.1
        at = lambda s: np.stack([np.broadcast_to(np.asarray(c, float), s.shape) for c in way(s)], -1)
        p, d = at(s), at(s + 0.6) - at(s - 0.6)
        self.xy, self.speed = p, v
        self.heading = np.unwrap(np.arctan2(-d[:, 0], d[:, 1]))
        c, w = np.cos(self.heading), np.sin(self.heading)
        self.ground = []
        for side, end in ((-1, 1), (1, 1), (-1, -1), (1, -1)):
            x, y = side * axle[0], end * axle[1]
            self.ground.append(height(p[:, 0] + c * x - w * y, p[:, 1] + w * x + c * y))
        g = self.ground = np.array(self.ground)
        turn = np.gradient(self.heading) * RATE
        gain = np.clip(np.gradient(v) * RATE, -9, 9)
        goal = np.stack([g.mean(0), (g[0] + g[1] - g[2] - g[3]) / (4 * axle[1]) + 0.008 * gain, (g[0] + g[2] - g[1] - g[3]) / (4 * axle[0]) + 0.009 * v * turn], -1)
        rate, damp = (2 * np.pi * np.array([2.0, 1.8, 1.7])) ** 2, 2 * 0.30 * 2 * np.pi * np.array([2.0, 1.8, 1.7])
        z, dz, out = goal[0].copy(), np.zeros(3), np.zeros((n, 3))
        for i in range(n):
            dz += (rate * (goal[i] - z) - damp * dz) / RATE
            z += dz / RATE
            out[i] = z
        self.body = out
        self.steer = np.clip(np.arctan2(turn * 2 * axle[1], np.maximum(np.abs(v), 1.5)), -0.5, 0.5)
        self.rolled = np.cumsum(v) / RATE

    def index(self, t):
        return int(np.clip((t - self.t0) * RATE, 0, len(self.xy) - 1))

    def at(self, t):
        i = self.index(t)
        return Vector((*self.xy[i], self.body[i, 0])), self.heading[i]

    def turned(self, t):
        i = self.index(t)
        return Euler((0, 0, self.heading[i])).to_quaternion() @ Euler((self.body[i, 1], self.body[i, 2], 0)).to_quaternion()


class Take:
    """One shot's time: what moves in it, frame by frame."""

    def __init__(self, frames):
        self.frames, self.length = frames, frames / FPS
        self.effects, self.keyed = [], []

    def every(self):
        return range(-1, self.frames + 2)

    def key(self, o, where):
        """`where(t)` gives a place and a turn (Euler angles or a quaternion)."""
        for f in self.every():
            place_, turn = where(f / FPS)
            o.location = place_
            if turn is not None:
                if isinstance(turn, Quaternion):
                    o.rotation_mode, o.rotation_quaternion = "QUATERNION", turn
                    o.keyframe_insert("rotation_quaternion", frame=f)
                else:
                    o.rotation_mode, o.rotation_euler = "XYZ", turn
                    o.keyframe_insert("rotation_euler", frame=f)
            o.keyframe_insert("location", frame=f)
        ease_out(o)

    def value(self, owner, name, how, tree=None):
        """Keys the number `name` of `owner`; `tree` is its node tree if a socket."""
        for f in self.every():
            setattr(owner, name, how(f / FPS))
            owner.keyframe_insert(name, frame=f)
        self.keyed.append(tree or owner)

    def each(self, effect):
        """Runs `effect(t, eye)` before each frame is drawn."""
        self.effects.append(effect)

    def drive(self, car, run, lift=lambda t: 0.0):
        """Puts a hero, or a (root, body, spins, parts) of the cast, on a run."""
        if isinstance(car, Hero):
            stand = car.radius - car.WHEEL + car.STANDS
            for f in self.every():
                i, q = run.index(f / FPS), run.turned(f / FPS)
                car.body.location, car.body.rotation_quaternion = (*run.xy[i], run.body[i, 0] + stand + lift(f / FPS)), q
                car.body.keyframe_insert("location", frame=f)
                car.body.keyframe_insert("rotation_quaternion", frame=f)
                for k, (hub, spin, _) in enumerate(car.wheels):
                    plane = run.body[i, 0] + lift(f / FPS) + (q @ Vector((hub.location.x, hub.location.y, 0))).z
                    hub.location.z = car.WHEEL - car.STANDS + max(-0.14, min(0.10, run.ground[k][i] - plane))
                    hub.rotation_euler = (0, 0, run.steer[i] if k < 2 else 0)
                    spin.rotation_euler = (-run.rolled[i] / car.radius, 0, 0)
                    for o, name in ((hub, "location"), (hub, "rotation_euler"), (spin, "rotation_euler")):
                        o.keyframe_insert(name, frame=f)
            moved = [car.body] + [o for hub, spin, _ in car.wheels for o in (hub, spin)]
        else:
            root, _, spins, _ = car
            self.key(root, lambda t: (run.at(t)[0] + Vector((0, 0, lift(t))), run.turned(t)))
            moved = []
            for k, (hub, wheel) in enumerate(spins):
                turn = link(bpy.data.objects.new("turn", None))
                turn.parent, wheel.parent = hub, turn
                for f in self.every():
                    i = run.index(f / FPS)
                    hub.rotation_euler = (0, 0, run.steer[i] if k < 2 else 0)
                    turn.rotation_euler = (-run.rolled[i] / wheel.scale[0], 0, 0)
                    hub.keyframe_insert("rotation_euler", frame=f)
                    turn.keyframe_insert("rotation_euler", frame=f)
                moved += [hub, turn]
        for o in moved:
            ease_out(o)
        return run

    def lights(self, hero, how):
        """The hero's lamps at `how(t)` of their full strength."""
        for socket, tree, full in hero.glows:
            self.value(socket, "default_value", lambda t: full * how(t), tree)
        for data, full in hero.beams:
            self.value(data, "energy", lambda t: full * how(t))

    def camera(self, how, shake=0.006, stop=5.6, jolts=()):
        """`how(t)` gives eye, target, lens and focus distance (or None). A jolt is
        (time, strength): the blow shakes the camera and fades."""
        before = None
        for f in self.every():
            t = f / FPS
            eye, target, lens, focus = how(t)
            force = shake + sum(0.03 * a * math.exp(-(t - j) * 5) for j, a in jolts if t >= j)
            w = [noise(np.array([[t * rate, k * 7.7, 0.5]]), 31)[0] for k, rate in enumerate((1.9, 2.3, 2.1, 2.6, 2.2, 1.7) if force < 0.02 else (9, 10, 11, 8.5, 9.5, 7))]
            camera = look(Vector(eye) + Vector(w[:3]) * force, target, lens, focus, stop, roll=w[5] * force * 0.5)
            q = camera.rotation_quaternion @ Euler((w[3] * force * 0.35, w[4] * force * 0.35, 0)).to_quaternion()
            if before and before.dot(q) < 0:
                q.negate()
            before = q.copy()
            camera.rotation_quaternion = q
            camera.keyframe_insert("location", frame=f)
            camera.keyframe_insert("rotation_quaternion", frame=f)
            camera.data.keyframe_insert("lens", frame=f)
            if focus is not None:
                camera.data.dof.keyframe_insert("focus_distance", frame=f)

    def flash(self, at, power, colour, when, last, size=0.3, rise=0.03):
        """A light that comes at `when` and is gone `last` seconds later. `at` may
        be a function of time."""
        o = lamp("POINT", at(when) if callable(at) else at, 0, colour, size)
        self.value(o.data, "energy", lambda t: power * (max(0.0, 1 - (t - when) / last) ** 1.6 if t >= when else max(0.0, 1 - (when - t) / rise)))
        return o


def aim(o, target):
    """Turns a lamp or a beam at `target`."""
    return (Vector(target) - Vector(o.location)).to_track_quat("-Z", "Y")
