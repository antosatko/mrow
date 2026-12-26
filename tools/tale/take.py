"""Motion for the trailer's shots: cars on springs, a camera held by a person, lights and effects by time."""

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


def spring(goal, rate=1.7, damp=0.28, seconds=8.0):
    """What hangs on a spring and is pulled to `goal(t)`: late, and past it."""
    w, x, v, out = 2 * math.pi * rate, float(goal(0.0)), 0.0, []
    for i in range(int(seconds * RATE)):
        v += (w * w * (goal(i / RATE) - x) - 2 * damp * w * v) / RATE
        x += v / RATE
        out.append(x)
    return lambda t: out[min(len(out) - 1, max(0, int(t * RATE)))]


def waver(t, rate, seed):
    """One number that wanders between -1 and 1."""
    return float(noise(np.array([[t * rate, seed * 7.7, 0.5]]), 31)[0])


def blink(t, times, long=0.17):
    """Lamps: a short light at each of `times`, soft at its end."""
    return max([0.0] + [min(1.0, (t - b) * 30) * min(1.0, max(0.0, b + long - t) * 14) for b in times if b <= t])


class Run:
    """A drive along `way(s)` -> x, y over the ground `height(x, y)`, the body on
    springs over its four wheels. `speed(t)` is in m/s. Its driver is alive: it
    surges and corrects. `slip` lets the tail hang out of a bend, `yaw(t)` turns
    the body on top of that, and over a crest it flies."""

    def __init__(self, way, height, speed, start, seconds, axle=(0.73, 1.16), alive=1.0, slip=0.0, yaw=None, seed=1):
        n = int((seconds + 0.3) * RATE)
        self.t0 = -0.1
        t = self.t0 + np.arange(n) / RATE
        v = np.array([speed(max(x, 0.0)) for x in t], float)
        near = np.c_[t, 0 * t + seed * 5.3, 0 * t]
        v = v * (1 + 0.025 * alive * noise(near * 0.9, 41))
        s = start + np.cumsum(v) / RATE - v[0] * 0.1
        at = lambda s: np.stack([np.broadcast_to(np.asarray(c, float), s.shape) for c in way(s)], -1)
        p, d = at(s), at(s + 0.6) - at(s - 0.6)
        d /= np.linalg.norm(d, axis=1, keepdims=True)
        off = alive * (0.16 * noise(near * 0.55, 42) + 0.035 * noise(near * 1.9, 43)) * np.clip(v / 12, 0, 1)
        p = p + np.c_[d[:, 1], -d[:, 0]] * off[:, None]
        self.xy, self.speed = p, v
        course = np.unwrap(np.arctan2(-d[:, 0], d[:, 1])) - np.gradient(off) * RATE / np.maximum(np.abs(v), 4)
        turn = np.gradient(course) * RATE
        lean, hang = v * turn / 9.81, np.zeros(n)
        for i in range(1, n):
            hang[i] = hang[i - 1] + (np.clip(slip * lean[i], -0.6, 0.6) - hang[i - 1]) * 5.0 / RATE
        extra = np.array([yaw(max(x, 0.0)) for x in t]) if yaw else 0 * t
        self.heading = course + hang + extra
        c, w = np.cos(self.heading), np.sin(self.heading)
        self.ground = []
        for side, end in ((-1, 1), (1, 1), (-1, -1), (1, -1)):
            x, y = side * axle[0], end * axle[1]
            self.ground.append(height(p[:, 0] + c * x - w * y, p[:, 1] + w * x + c * y))
        g = self.ground = np.array(self.ground)
        gain = np.clip(np.gradient(v) * RATE, -9, 9)
        goal = np.stack([g.mean(0), (g[0] + g[1] - g[2] - g[3]) / (4 * axle[1]) + 0.013 * gain, (g[0] + g[2] - g[1] - g[3]) / (4 * axle[0]) + 0.010 * np.clip(v * turn, -11, 11)], -1)
        rate, damp = (2 * np.pi * np.array([1.8, 1.6, 1.5])) ** 2, 2 * 0.24 * 2 * np.pi * np.array([1.8, 1.6, 1.5])
        z, dz, out = goal[0].copy(), np.zeros(3), np.zeros((n, 3))
        for i in range(n):
            push = rate * (goal[i] - z) - damp * dz
            if z[0] - goal[i, 0] > 0.13:  # In the air nothing holds it but its own turning.
                push = np.array([-9.81, -0.25, 0.0])
            push[0] = max(push[0], -9.81)
            if z[0] < goal[i, 0] - 0.13:  # And at the end of the spring there is rubber.
                push[0] += 1100 * (goal[i, 0] - 0.13 - z[0]) - 26 * min(dz[0], 0)
            dz += push / RATE
            z += dz / RATE
            out[i] = z
        # The road is felt through all of it.
        out[:, 0] += 0.006 * alive * np.clip(v / 20, 0, 1) * noise(near * 11, 44)
        out[:, 2] += 0.004 * alive * np.clip(v / 20, 0, 1) * noise(near * 8, 45)
        self.body = out
        self.steer = np.clip(np.arctan2(turn * 2 * axle[1], np.maximum(np.abs(v), 1.5)) - hang - np.clip(extra, -0.5, 0.5), -0.5, 0.5)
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

    def stand(self, car, at, yaw, height=None, move=lambda t: (0, 0, 0), idle=1.0):
        """Lets a hero stand with its engine running. `move(t)` is what it wants to do:
        rise in m, pitch and roll in radians; its springs do the rest."""
        parts = [spring(lambda t, k=k: move(t)[k]) for k in range(3)]
        base = car.radius - car.WHEEL + car.STANDS

        def pose(t):
            shiver = idle * (math.sin(t * 74) * 0.0016 + 0.0010 * waver(t, 7, 3))
            up, pitch, roll = (p(t) for p in parts)
            return (at[0], at[1], at[2] + base + up + shiver), Euler((0, 0, yaw)).to_quaternion() @ Euler((pitch + shiver * 0.7, roll + shiver * 1.6, 0)).to_quaternion()

        self.key(car.body, pose)
        # The wheels stay on the ground.
        for hub, _, _ in car.wheels:
            x, y = hub.location.x, hub.location.y
            self.key(hub, lambda t: ((x, y, car.WHEEL - car.STANDS - parts[0](t) - y * parts[1](t) + x * parts[2](t)), None))
        return pose

    def lights(self, hero, how, only=None):
        """The hero's lamps at `how(t)` of their full strength; `only` is 0 for its
        left headlamp, 1 for the right one, 2 for its tail."""
        for k, (socket, tree, full) in enumerate(hero.glows):
            if only is None or k == only:
                self.value(socket, "default_value", lambda t: full * how(t), tree)
        for k, (data, full) in enumerate(hero.beams):
            if only is not None and k != only:
                continue
            self.value(data, "energy", lambda t: full * how(t))

    def operator(self, eye, subject, lens, hand=1.0, lag=0.10, stop=4.0, jolts=(), focus=None):
        """A camera in somebody's hands. `eye(t)` is where they are, `subject(t)` what
        they try to keep in frame, `lag` seconds behind it; `hand` is 0 on a
        tripod, 1 on a shoulder, 2 or 3 in a car. A jolt is (time, strength)."""
        zoom = lens if callable(lens) else lambda t: lens
        w, step = 1.0 / lag, 1 / RATE

        def wanted(t):
            d = Vector(subject(t)) - Vector(eye(t))
            return np.array([math.atan2(d.y, d.x), math.atan2(d.z, math.hypot(d.x, d.y))])

        frames, a, v = list(self.every()), wanted(-0.1), np.zeros(2)
        angles, t, last, before = {}, -0.1, a.copy(), None
        for f in frames:
            while t < f / FPS:
                goal = wanted(t)
                goal[0] = last[0] + (goal[0] - last[0] + math.pi) % (2 * math.pi) - math.pi
                rate = np.clip((goal - last) / step, -6, 6)
                last = goal
                # They see where it is going too, only not quite.
                v += (w * w * (goal - a) + 1.7 * w * (0.8 * rate - v)) * step
                a = a + v * step
                t += step
            angles[f] = a.copy()
        for f in frames:
            t = f / FPS
            yaw, pitch = angles[f]
            blow = sum(s * math.exp(-(t - j) * 7) * (0.6 + 0.4 * math.sin((t - j) * 61)) for j, s in jolts if t >= j)
            soft = 0.0042 * hand * (35 / zoom(t)) ** 0.5
            sway = [waver(t, 0.55, k) + 0.45 * waver(t, 1.6, k + 9) + (0.16 + 0.10 * hand) * waver(t, 5.5, k + 19) for k in range(3)]
            hit = [waver(t, 13, k + 30) * 0.020 * blow for k in range(3)]
            yaw, pitch = yaw + soft * sway[0] + hit[0], pitch + soft * 0.8 * sway[1] + hit[1]
            at = Vector(eye(t)) + Vector((waver(t, 0.7, 40), waver(t, 0.8, 41), waver(t, 0.9, 42))) * 0.012 * hand + Vector((0, 0, 0.05 * hit[2] * 20))
            far = Vector((math.cos(yaw) * math.cos(pitch), math.sin(yaw) * math.cos(pitch), math.sin(pitch)))
            camera = look(at, at + far * 10, zoom(t), focus(t) if focus else max(0.5, (Vector(subject(t)) - at).length), stop, roll=soft * 0.8 * sway[2] + hit[2] * 0.6)
            q = camera.rotation_quaternion.copy()
            if before and before.dot(q) < 0:
                q.negate()
            before = camera.rotation_quaternion = q
            camera.keyframe_insert("location", frame=f)
            camera.keyframe_insert("rotation_quaternion", frame=f)
            camera.data.keyframe_insert("lens", frame=f)
            camera.data.dof.keyframe_insert("focus_distance", frame=f)
        ease_out(scene().camera)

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
