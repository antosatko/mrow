"""What burns, breaks and falls in the trailer: blasts, smoke, dust, rain, guns, and the train."""

from cast import *
from take import *
from sets import *
from water import Water, drops, pour


def embers(name, points, rng, power=34.0):
    o = drops(name)
    o.data.materials.clear()
    o.data.materials.append(bpy.data.materials.get("ember") or material("ember", lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.34, 0.06), 1: power}).outputs[0]))
    pour(o, points, 0.003 + 0.011 * rng.random(len(points)) ** 3)
    return o


def blast(take, water, at, size, rng, when, light=60000, ride=(0, 0, 0)):
    """An explosion at `when`: fire, dark smoke that hangs, sparks that fall. What
    blows up may be moving, `ride` metres a second."""
    at, ride = np.array(at, float), np.array(ride, float)
    n = 60
    d = rng.normal(0, 1, (n, 3)) * (1, 1, 0.8) + (0, 0, 0.6)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    fast = rng.random((n, 1)) ** 0.5
    water.puff(when + rng.random(n) * 0.05, at + d * size * 0.12, ride * 0.6 + d * fast * size * 4.2, size * 0.20, size * 0.42, 3.2, 0.95, rng.uniform(0.35, 0.9, n), glow=rng.uniform(0.4, 2.0, n))
    water.puff(when + 0.05 + rng.random(n) * 0.2, at + d * size * 0.2, ride * 0.4 + d * fast * size * 3.6 + (0, 0, size * 0.5), size * 0.22, size * 0.55, 2.4, 0.42, rng.uniform(1.6, 3.4, n))
    s = rng.normal(0, 1, (420, 3)) + (0, 0, 0.7)
    s /= np.linalg.norm(s, axis=1, keepdims=True)
    sparks(take, at, ride * 0.7 + s * size * rng.uniform(1.5, 8.5, (420, 1)), rng, when)
    take.flash(at + (0, 0, size * 0.3), light, (1.0, 0.46, 0.16), when, 0.9, size * 0.5)


def sparks(take, at, velocity, rng, when):
    """Burning bits that fly from `at` and go out."""
    o, at = embers("sparks", np.zeros((1, 3)), rng), np.array(at, float)
    n = len(velocity)
    size, life, k = 0.004 + 0.012 * rng.random(n) ** 3, rng.uniform(0.4, 1.8, n), 1.3

    def fly(t, eye):
        age = t - when
        on = (age > 0) & (age < life)
        if age <= 0 or not on.any():
            return pour(o, np.array([[0, 0, -90.0]]), np.array([0.001]))
        fall = np.array([0, 0, -9.81 / k])
        fade = math.exp(-k * age)
        p = at + fall * age + (velocity - fall) * (1 - fade) / k
        pour(o, p[on], (size * (1 - age / life))[on], (fall + (velocity - fall) * fade)[on])

    take.each(fly)


def plume(water, where, rng, begin, end, each, way, size, grow, solid, life, glow=0.0, spread=0.3, drag=0.8):
    """Steam or smoke that streams from a place that moves, `each` puffs a second."""
    born = np.sort(rng.uniform(begin, end, int((end - begin) * each)))
    at = np.array([where(t) for t in born], float) + rng.normal(0, spread * 0.3, (len(born), 3))
    water.puff(born, at, np.array(way, float) + rng.normal(0, spread, (len(born), 3)) * (2.2, 2.2, 1.2), size * rng.uniform(0.6, 1.3, len(born)), grow * rng.uniform(0.6, 1.4, len(born)), drag, solid * rng.uniform(0.5, 1.2, len(born)), life * rng.uniform(0.6, 1.2, len(born)), glow)


def train(names, glow=(1.0, 0.20, 0.03)):
    """The armoured train as one thing: its nose at the origin, itself behind, +Y ahead."""
    root = link(bpy.data.objects.new("train", None))
    y = 0.0
    for name in names:
        long = 17.2 if "engine" in name else 14.8
        car, parts = model(f"trains/{name}.glb", keep=("core-", "vent-"))
        car.parent, car.location = root, (0, y - long / 2, 0)
        for o in parts.values():
            glow_on(o, glow, 26.0)
        y -= long
    return root


def rain(take, rng, n=15000, reach=17.0):
    """Falling rain in a box that goes with the camera."""
    o = drops("rain")
    # The night is too dark to light it: it has a little light of its own.
    o.data.materials.clear()
    o.data.materials.append(material("rain", lambda n: n.add("ShaderNodeEmission", {0: rgba(0.55, 0.68, 0.85), 1: 0.55}).outputs[0]))
    size = np.array([2 * reach, 2 * reach, 11.0])
    seat, fall = rng.random((n, 3)) * size, np.array([1.1, 0.5, -9.5])

    def falls(t, eye):
        # Each drop keeps its place in the world and comes round again.
        corner = np.array(eye) - size / 2 + (0, 0, 2.0)
        p = corner + (seat + fall * t - corner) % size
        p = p[np.linalg.norm(p - eye, axis=1) > 0.6]
        pour(o, p, np.full(len(p), 0.0042), np.tile(fall, (len(p), 1)))

    take.each(falls)


def cannon(take, water, hero, run, when, rng, yaw):
    """The hero's gun: flame, smoke and light. Gives where the shell leaves and which way."""
    at, _ = run.at(when)
    q = run.turned(when)
    way = q @ (Euler((0, 0, yaw)).to_quaternion() @ Vector((0, 1, 0)))
    muzzle = at + Vector((0, 0, hero.STANDS)) + q @ Vector((0, -0.2, 0.96)) + way * 2.35
    ride = np.array(q @ Vector((0, 1, 0))) * run.speed[run.index(when)]
    d = np.array(way)
    water.puff(when, np.array(muzzle) + d * rng.uniform(0, 1.6, (12, 1)), ride + d * rng.uniform(4, 16, (12, 1)), 0.26, 1.4, 1.6, 1.0, 0.12, glow=2.4)
    water.puff(when + 0.03, np.array(muzzle) + d * rng.uniform(0, 1.4, (26, 1)), ride * 0.7 + d * rng.uniform(3, 13, (26, 1)) + rng.normal(0, 1, (26, 3)), 0.24, 1.5, 2.6, 0.36, 1.0)
    take.flash(muzzle, 9000, (1.0, 0.55, 0.22), when, 0.13, 0.3)
    return muzzle, way


def dust(water, run, rng, seconds, each=70, solid=0.16):
    """What the wheels tear out of the ground."""
    n = int(seconds * 1500)
    born = np.sort(rng.uniform(0, seconds, n))
    i = np.array([run.index(t) for t in born])
    c, s = np.cos(run.heading[i]), np.sin(run.heading[i])
    x, y = np.where(rng.random(n) < 0.5, -0.76, 0.76), np.where(rng.random(n) < 0.35, 1.0, -1.35)
    at = np.c_[run.xy[i, 0] + c * x - s * y, run.xy[i, 1] + s * x + c * y, run.body[i, 0] + 0.10]
    v = run.speed[i] * rng.uniform(0.0, 0.5, n)
    way = np.c_[-s * v, c * v, rng.uniform(0.8, 4.2, n)] + rng.normal(0, 0.8, (n, 3))
    water.throw(born, at, way, 0.003 + 0.013 * rng.random(n) ** 4, 1.0)
    pick = rng.integers(0, n, int(seconds * each))
    water.puff(born[pick], at[pick] + (0, 0, 0.2), way[pick] * (0.6, 0.6, 0.35), 0.28, 1.5, 1.8, solid * rng.uniform(0.5, 1.3, len(pick)), rng.uniform(0.8, 1.8, len(pick)))
