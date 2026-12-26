"""How the hero moves: tyres that slip, springs that give, a driver who corrects."""

import math

import numpy as np

from hero import Hero
from spires import DECK, road
from stage import noise

STEP = 1 / 480


def simulate(seconds, start, side, speed, blows=(), lane=lambda t: 0.8):
    """Drives the road from `start`. A blow is (time, push to the right in m/s,
    turn to the left in rad/s, lift in m/s). Gives an array per quantity, one
    value each STEP."""
    front, rear, grip = 1.16, 1.16, 11.5
    x, y, h = road(start, side)
    x, y, heading = float(x), float(y), float(h)
    along, slide, turn = speed, 0.0, 0.0  # Slide: speed to the left.
    s, steer = start, 0.0
    z = np.zeros(4)  # Heave, pitch (nose up), roll (right side down), and none.
    dz = np.zeros(4)
    spin = 0.0
    n = int(seconds / STEP)
    out = {k: np.zeros(n) for k in ("x", "y", "s", "side", "heading", "heave", "pitch", "roll", "steer", "spin", "speed", "slip", "turn")}
    blows = sorted(blows)
    bumps = noise(np.c_[np.arange(n) * STEP * 34 * 0.55, np.zeros((n, 2))], 9) + 0.6 * noise(np.c_[np.arange(n) * STEP * 34 * 1.9, np.zeros((n, 2))], 11)
    tilts = noise(np.c_[np.arange(n) * STEP * 34 * 0.40, np.ones((n, 2))], 12)
    wet = 1.0
    for i in range(n):
        t = i * STEP
        while blows and blows[0][0] <= t:
            _, push, twist, lift = blows.pop(0)
            slide -= push
            turn += twist
            dz[0] += lift
            dz[2] += push * 0.35
            wet = 0.55
        wet += (1 - wet) * STEP / 0.9
        # Where on the road it is.
        for _ in range(2):
            rx, ry, rh = road(s)
            s += (-(x - rx) * math.sin(rh) + (y - ry) * math.cos(rh)) * 0.9
        off = (x - rx) * math.cos(rh) + (y - ry) * math.sin(rh)
        # The driver aims at the lane some way ahead, and steers into a slide.
        ahead = 15.0
        ax, ay, _ = road(s + ahead, lane(t))
        aim = math.atan2(-(ax - x), ay - y)
        beta = math.atan2(slide, along)
        want = beta + 0.70 * _wrap(aim - heading - beta) - 0.07 * turn
        want = max(-0.5, min(0.5, want))
        steer += max(-4 * STEP, min(4 * STEP, want - steer))
        slip_f = math.atan2(slide + front * turn, along) - steer
        slip_r = math.atan2(slide - rear * turn, along)
        force_f = -grip * 0.5 * wet * math.tanh(slip_f * 13)
        force_r = -grip * 0.5 * (1.35 * wet - 0.30) * math.tanh(slip_r * 13)
        lateral = force_f * math.cos(steer) + force_r
        pull = (speed - along) * 1.5 - 0.6 * abs(slide)
        slide += (lateral - along * turn) * STEP
        turn += (force_f * front - force_r * rear) / 1.45 * STEP
        along += (pull + slide * turn) * STEP
        heading += turn * STEP
        x += (-math.sin(heading) * along - math.cos(heading) * slide) * STEP
        y += (math.cos(heading) * along - math.sin(heading) * slide) * STEP
        # Springs: the body lags its wheels.
        rate, damp = (2 * math.pi * np.array([1.9, 1.7, 1.6, 1])) ** 2, 2 * 0.26 * 2 * math.pi * np.array([1.9, 1.7, 1.6, 1])
        goal = np.array([0.016 * bumps[i], 0.010 * pull + 0.006 * bumps[max(0, i - 33)], -0.0105 * lateral + 0.012 * tilts[i], 0])
        dz += (rate * (goal - z) - damp * dz) * STEP
        z += dz * STEP
        z[0] = max(-0.12, min(0.16, z[0]))
        spin += along / Hero.WHEEL * STEP
        for k, v in (("x", x), ("y", y), ("s", s), ("side", off), ("heading", heading), ("heave", z[0]), ("pitch", z[1]), ("roll", z[2]), ("steer", steer), ("spin", spin), ("speed", along), ("slip", beta), ("turn", turn)):
            out[k][i] = v
    return out


def _wrap(a):
    return (a + math.pi) % (2 * math.pi) - math.pi


def pose(hero, run, frame, i):
    """Sets the hero's keys at `frame` to step `i` of a run."""
    from mathutils import Euler, Quaternion, Vector
    at = {k: v[min(i, len(v) - 1)] for k, v in run.items()}
    stand = hero.radius - hero.WHEEL + hero.STANDS
    q = Euler((0, 0, at["heading"])).to_quaternion() @ Quaternion((1, 0, 0), at["pitch"]) @ Quaternion((0, 1, 0), at["roll"])
    hero.body.location = (at["x"], at["y"], DECK + 0.045 + stand + at["heave"])
    hero.body.rotation_quaternion = q
    hero.body.keyframe_insert("location", frame=frame)
    hero.body.keyframe_insert("rotation_quaternion", frame=frame)
    for k, (hub, spin, side) in enumerate(hero.wheels):
        x, y = hub.location.x, hub.location.y
        # The wheel stays on the ground while the body moves over it.
        lift = (q @ Vector((x, y, 0))).z + at["heave"]
        hub.location.z = hero.WHEEL - hero.STANDS - max(-0.09, min(0.13, lift))
        hub.rotation_euler = (0, 0, at["steer"] if k < 2 else 0)
        spin.rotation_euler = (-at["spin"] * hero.WHEEL / hero.radius, 0, 0)
        hub.keyframe_insert("location", frame=frame)
        hub.keyframe_insert("rotation_euler", frame=frame)
        spin.keyframe_insert("rotation_euler", frame=frame)
