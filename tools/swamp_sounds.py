"""Cuts the sounds of the swamp's ghost car: its hooks, engine and voice, the
quest, the blessing, and the marsh by night. Built like `fight_sounds.py`, from
the game's finished sounds and the recordings in `recordings/fights/`, and like
it run in Blender, after the sounds of `make_sounds.py` and `fight_sounds.py`:

    blender -b --factory-startup -P tools/swamp_sounds.py [-- name,name,...]
"""
import functools
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import numpy as np

import fight_music as music
import fight_sounds as cuts
from fight_sounds import GAME, game, swept, write
from sounds import kit
from sounds.kit import RATE as R
from sounds.kit import attack, band, ending, finish, mix, ring_mix, shaped, space, trimmed


def wide(build):
    """What `build()` makes, once for each ear."""
    ears = []
    for ear in (0, 1):
        cuts.ear = kit._side = ear
        ears.append(build())
    cuts.ear, kit._side = 0, None
    return np.stack(ears)


def pan(where):
    """How loud something `where` (-1 left to 1 right) is in this ear."""
    return np.cos((where + 1) * np.pi / 4 - (np.pi / 2 if kit.side() else 0)) * 1.4


def struck(path, rate=1.0, low=None, high=None, long=2.0):
    """A struck thing from `recordings/fights/`."""
    x = music.one(path)[:, 0].astype(float)
    x = np.interp(np.arange(0, min(len(x) - 1, long * rate * R), rate), np.arange(len(x)), x)
    if low or high:
        x = band(np.pad(x, (0, 2000)), low, high)[: len(x)]
    return ending(x, 0.4 * len(x) / R) / (np.abs(x).max() + 1e-9)


def tone(name, k, long, rise=0.01, fall=0.3, high=None):
    """A note of a player of `fight_music`, `k` half tones from D4."""
    at, _, x = min(music.family(name), key=lambda q: abs(q[0] - 62 - k))
    x = x.mean(1)
    rate = 2 ** ((62 + k - at) / 12)
    x = np.interp(np.arange(0, min(len(x) - 1, long * rate * R), rate), np.arange(len(x)), x)
    if high:
        x = band(np.pad(x, (0, 2000)), None, high)[: len(x)]
    x = x * attack(np.arange(len(x)) / R, rise)
    return ending(x, min(fall, len(x) / R)) * 2.5


def pad(name, k, long, high=None):
    """A held note that goes round for `long` whole seconds, for loops."""
    grain = tone(name, k, 4.0, 0.001, 0.001, high)
    grain = np.pad(grain, (0, max(4 * R - len(grain), 0)))[: 4 * R] * np.hanning(4 * R)
    return ring_mix(long, *[(grain, 2 * i, 1) for i in range(long // 2)])


def bed_of(name, rate, start, long, low, high):
    """An even loop of exactly `long` seconds."""
    x = cuts.bed_of(name, rate, start, long + 0.01, low, high)
    n = int(long * R)
    return np.interp(np.arange(n) * len(x) / n, np.arange(len(x) + 1), np.append(x, x[0]))


def curve(points, long):
    """A smooth line through `(when, value)`."""
    t = np.arange(int(long * R)) / R
    y = np.interp(t, *zip(*points))
    w = int(0.05 * R)
    return np.convolve(np.pad(y, (w // 2, w - 1 - w // 2), mode="edge"), np.ones(w) / w, "valid")


# --- the ghost's voice: an old car's horn that has learned to speak
def voice(long, line, reed=0.35, strain=0.0):
    """Follows `line`: (when, half tones from D4, loudness, how open its mouth
    is). It bends from note to note, and its vowel goes from `oo` to `ah`."""
    when, notes, loud, mouth = zip(*line)
    k = curve(list(zip(when, notes)), long)
    t = np.arange(len(k)) / R
    k = k + 0.16 * np.sin(2 * np.pi * 5.1 * t + 0.8 * np.sin(2 * np.pi * 0.7 * t)) * np.minimum(t / 0.6, 1)

    def bent(name, near, off=0.0):
        at, _, x = min(music.family(name), key=lambda q: abs(q[0] - 62 - near))
        x = x.mean(1)[int(0.12 * R) :]
        # Turns round in the steady middle, so that it can go on for long.
        body = x[: int(1.5 * R)]
        body = np.concatenate([body, body[::-1]])
        return np.interp(np.cumsum(2 ** ((62 + k + off - at) / 12)) % (len(body) - 1), np.arange(len(body)), body)

    near = float(np.mean(notes))
    x = bent("trumpet", near) + 0.7 * bent("horn", near, -0.07) + reed * bent("harmonica", near, 0.05)
    if strain:
        x = x + strain * bent("trumpet", near, 1.0)
        x = np.tanh(x * (2 + 6 * strain)) * 0.3
    a = curve(list(zip(when, mouth)), long)
    closed = shaped(x, lambda f: 1.0 / np.sqrt(1 + (f / 420) ** 4) + 0.5 * np.exp(-((np.log(f / 750) / 0.25) ** 2)))
    opened = shaped(x, lambda f: 0.35 + 1.6 * np.exp(-((np.log(f / 900) / 0.3) ** 2)) + 0.9 * np.exp(-((np.log(f / 2300) / 0.2) ** 2)))
    breath = np.resize(game("howl", 2.2, 250, 3500, 3, 9, 0.01), len(x))
    x = band((closed * (1 - a) + opened * a) + 0.05 * breath, 130, 6000)
    return x / np.abs(x).max() * curve(list(zip(when, loud)), long)


# The first notes of its theme, F, E and A, which music and horn share.
PLEA = [(0, 3, 0), (0.12, 3, 0.8, 0.5), (0.85, 3, 0.9, 0.6), (1.0, 2, 0.75, 0.4), (1.3, 2, 0.7, 0.3), (1.5, -5, 0.9, 0.6), (2.5, -5, 0.6, 0.2), (3.0, -5.6, 0, 0)]
PLEA[0] = (0, 2.2, 0, 0)
LINES = [
    PLEA,
    # Asks.
    [(0, -5.5, 0, 0), (0.12, -5, 0.7, 0.2), (0.55, -5, 0.6, 0.2), (0.7, 0, 0.8, 0.4), (1.1, 0, 0.7, 0.4), (1.3, 3, 0.9, 0.8), (1.8, 5, 0.8, 0.9), (2.4, 5.3, 0, 0.5)],
    # Mourns.
    [(0, 3, 0, 0), (0.15, 3, 0.8, 0.6), (0.6, 1, 0.8, 0.5), (1.1, 0, 0.75, 0.3), (1.5, -2, 0.7, 0.4), (2.0, -5, 0.8, 0.3), (2.9, -6, 0.4, 0.1), (3.4, -7.5, 0, 0)],
    # Hums to itself.
    [(0, -5, 0, 0), (0.15, -5, 0.6, 0.1), (0.5, -4, 0.7, 0.2), (0.9, -5, 0.6, 0.1), (1.3, -7, 0.6, 0.1), (1.9, -7, 0, 0)],
]
CRIES = [
    [(0, 1, 0, 0.6), (0.06, 3, 1, 1), (0.5, 3.4, 1, 1), (0.9, 1, 0.9, 0.8), (1.5, -5, 0.8, 0.6), (2.0, -9, 0, 0.3)],
    [(0, -3, 0, 0.5), (0.06, -2, 1, 0.9), (0.28, -2, 0.7, 0.7), (0.36, -2, 0.1, 0.6), (0.44, 3, 1, 1), (1.3, 4, 1, 1), (1.9, -4, 0, 0.4)],
]


def ghost_voice(i):
    long = LINES[i][-1][0]
    return space(voice(long, LINES[i]), 2.6, 0.32, 3200)


def ghost_anger(i):
    long = CRIES[i][-1][0]
    roar = rev(curve([(0, 40), (0.3, 105), (long, 45)], long), 0.25)
    return space(mix(long, (voice(long, CRIES[i], 0.2, 0.6), 0, 1), (roar, 0, 0.55), (game("growl-%d" % i, 0.8, 50, 1800, 0, long, 0.8), 0, 0.3)), 1.8, 0.2, 3800)


# --- its engine: a worn straight six that sounds as if from inside a barrel
# Each loop: one of the game's big engines and one of its small ones, slowed,
# with the speeds they hold, how much of the big one, and the speed wanted.
SIX = [
    (("engine-truck-0", 55.4), ("engine-hatchback-0", 38.2), 0.35, 24.0),
    (("engine-truck-1", 119.1), ("engine-hatchback-0", 38.2), 0.6, 50.0),
    (("engine-truck-2", 131.1), ("engine-hatchback-2", 86.0), 0.7, 78.0),
    (("engine-truck-8", 193.6), ("engine-hatchback-3", 109.6), 0.7, 112.0),
]  # fmt: skip


def hollow(f):
    """A long pipe, shut at one end: it rings at odd steps of its lowest note."""
    return 0.45 + sum(1.7 / n**0.4 * np.exp(-((np.log(f / (88 * n)) / (0.16 / n**0.5)) ** 2)) for n in (1, 3, 5, 7))


@functools.lru_cache(1)
def six():
    """The loops and the speeds they hold."""
    out = []
    for i, (big, small, share, speed) in enumerate(SIX):

        def slowed(name, was, n=None):
            x = cuts._file(name).mean(1).astype(float)
            n = n or int((2 if len(x) / R * was / speed < 3 else 1) * len(x) * was / speed)
            x = np.interp((np.arange(n) * speed / was) % len(x), np.arange(len(x) + 1), np.append(x, x[0]))
            x = shaped(x, hollow)
            return x / np.sqrt((x**2).mean())

        x = slowed(*big)
        n = len(x)
        x = share * x + (1 - share) * kit.seamless(slowed(*small, n + int(0.15 * R)), 0.15)[:n]
        long = n / R
        # One cylinder in six is weak, and one more tires now and then.
        turns = max(round(long * speed / 6), 1)
        phase = np.arange(n) / n * turns
        x = x * (1 - (0.55, 0.42, 0.32, 0.25)[i] * np.exp(-(((phase % 1 - 0.5) / 0.11) ** 2)))
        x = x * (1 - 0.18 * np.sin(np.pi * np.arange(n) / n * max(turns // 7, 1)) ** 2)
        # Air sighs in the pipe, on notes that rise and fall with the engine.
        sigh = np.resize(game("howl", 1.3, 80, 3000, 4 + 5 * i, 9, 0.01), n)
        sigh = kit.seamless(np.concatenate([sigh, sigh[: R // 2]]), 0.5)[:n]
        lines = (6, 9, 12) if speed < 40 else (4, 6, 8) if speed < 70 else (3, 4, 6)
        sigh = shaped(sigh, lambda f: sum(np.exp(-(((f / speed - m) / (0.018 * m)) ** 2)) / (1 + 0.4 * j) for j, m in enumerate(lines)))
        sigh = kit.even(np.tile(sigh, 3), 0.35, 1.0)[n : 2 * n]
        sigh /= np.sqrt((sigh**2).mean())
        # Loose tappets.
        taps = round(long * speed / 2)
        tick = game("rack-1", 1.7, 1300, 7000, 0, 0.05, 0.03)
        ticks = ring_mix(long, *[(tick, k * long / taps, 1 if k % 3 else 0.5) for k in range(taps)])
        x = x + (0.42, 0.34, 0.28, 0.24)[i] * sigh + 0.5 * np.resize(ticks, n)
        x = kit.crisp(x, 0.04)
        out.append((kit.leveled(x, -19.5 + 0.8 * i, 0.92), speed))
    return out


def rev(speeds, misses=0.0, seed=1):
    """The engine as the game plays it, following `speeds`; a share `misses` of
    its turns does not fire."""
    loops = six()
    held = np.log([speed for _, speed in loops])
    wanted = np.clip(np.log(np.maximum(speeds, 1)), held[0], held[-1])
    out = np.zeros(len(speeds))
    for i, (x, speed) in enumerate(loops):
        share = np.interp(wanted, held, np.eye(len(held))[i])
        if share.max() > 0:
            place = np.cumsum(speeds / speed) % len(x)
            out += np.sqrt(share) * np.interp(place, np.arange(len(x) + 1), np.append(x, x[0]))
    if misses is not None and np.max(misses) > 0:
        turn = (np.cumsum(speeds) / R / 3).astype(int)
        dead = np.random.default_rng(seed).random(turn[-1] + 1)[turn] < misses
        w = int(0.012 * R)
        out *= 1 - 0.92 * np.convolve(dead, np.ones(w) / w, "same")
    return out


def bang(i, rate=1.0):
    """Unburnt petrol going off in the pipe."""
    return mix(0.9, (game("cannon-%d" % i, 1.35 * rate, 70, 7000, 0, 0.5, 0.4), 0, 1), (shaped(game("explosion-%d" % i, 1.6 * rate, 60, 5000, 0, 0.5, 0.4), hollow) * 0.6, 0.003, 0.7), (game("steam-0", 0.9, 900, 8000, 0, 0.4, 0.3), 0.03, 0.12))


def misfire(i):
    second = 0.17 + 0.05 * i
    return space(mix(1.6, (bang(i), 0, 1), (bang((i + 1) % 3, 1.25), second, 0.6 if i else 0.35)), 1.3, 0.16, 3500)


def stall(i):
    long = 3.6
    speeds = curve([(0, 62), (0.5, 48), (0.9, 56), (1.7, 30), (2.0, 36), (2.8, 13), (3.0, 7), (long, 3)], long)
    x = rev(speeds, curve([(0, 0.05), (1, 0.35), (2.6, 0.6), (long, 0.8)], long), 4) * curve([(0, 0), (0.05, 1), (2.3, 0.9), (2.95, 0.25), (3.05, 0), (long, 0)], long)
    return space(mix(5.4, (x, 0, 1), (bang(1, 1.1), 1.35, 0.4), (game("hit-metal-1", 0.6, 80, 4000), 2.95, 0.35), (game("steam-1", 0.6, 500, 7000), 3.0, 0.25), (game("groan-0", 1.6, 60, 1500, 1, 2, 1), 2.7, 0.3)), 1.6, 0.15, 3200)


def restart(i):
    """Cranks, coughs, coughs again, and catches."""
    parts = []
    for k in range(9):
        at = 0.02 + 0.2 * k + 0.012 * (k % 2)
        parts += [(cuts.puff(k, 1, 0.19, 1.7), at, 0.55), (game("rack-%d" % (k % 3), 0.8, 200, 6000, 0, 0.12, 0.08), at + 0.03, 0.22)]
    whirr = game("winch", 1.6, 150, 3500, 0, 1.9 * 1.6 if 1.9 * 1.6 < 2 else 1.95, 0.05)
    long = 3.4
    speeds = curve([(0, 14), (0.35, 34), (0.6, 18), (1.0, 40), (1.5, 98), (2.2, 52), (long, 30)], long)
    x = rev(speeds, curve([(0, 0.7), (0.9, 0.5), (1.4, 0.1), (long, 0.04)], long), 9) * curve([(0, 0), (0.05, 0.7), (0.5, 0.6), (0.65, 0.2), (0.9, 0.9), (2.4, 0.9), (long, 0)], long)
    return space(mix(5.2, *parts, (whirr, 0, 0.3), (bang(0, 1.2), 1.0, 0.35), (bang(2, 1.1), 1.72, 0.55), (x, 1.75, 1)), 1.3, 0.12, 3500)


def shed(i):
    """A panel comes off, rings, and ends in the mud."""
    s = (1, 0.86)[i]
    bounces = [(game("hit-metal-%d" % ((k + i) % 5), (0.9 + 0.12 * k) * s, 150, 9000), 0.32 + 0.21 * k - 0.02 * k * k, 0.6 / (1 + 0.5 * k)) for k in range(4)]
    return space(mix(3.8, (game("crash-%d" % (i + 1), 1.05 * s, 90), 0, 0.8), (struck("vcsl/BrakeDrum1_Hammer_v3_rr1_Mid", 0.6 * s, 120, 7000, 1.2), 0.01, 0.5), *bounces, (game("splash-%d" % i, 0.85, 50, 5000), 1.05, 0.55), (game("springs-%d" % i, 0.7), 0.2, 0.3)), 1.2, 0.12, 4200)


# --- the hooks
def launch(i):
    """A spring gun lets go, and the cable runs off its drum."""
    s = (1, 0.93, 1.08)[i]
    run = swept("winch", 2.6 * s, 1.3 * s, 0.75, 1.0, 0.05, 300, 9000)
    air = swept("rocket", 2.6 * s, 1.2 * s, 0.6, 0.8, 0.5 + i, 250, 8000)
    fade = lambda x, hold: x * np.exp(-np.arange(len(x)) / R / hold)
    return space(mix(1.3, (game("mortar-%d" % i, 1.45 * s, 80, 9000, 0, 0.5, 0.3), 0, 1), (game("springs-%d" % (i % 2), 1.25 * s, 200), 0.005, 0.7), (game("rack-%d" % i, 0.8, 250), 0, 0.4), (fade(run, 0.5), 0.04, 0.6), (fade(air, 0.25), 0.03, 0.5)), 1.1, 0.12, 4500)


def caught(i):
    """Iron bites iron, the cable goes taut, and the car is held."""
    s = (1, 0.92)[i]
    string = tone("strum short", -12, 2.2, 0.001, 1.4)
    n = int(1.9 * R)
    bend = np.cumsum(s * 0.5 * (1.12 - 0.12 * np.minimum(np.arange(n) / R / 0.16, 1)))
    taut = np.interp(bend, np.arange(len(string)), string)
    taut = ending(np.tanh(taut / np.abs(taut).max() * 3), 1.3)
    links = [(game("rack-%d" % (k % 3), 0.75 + 0.05 * k, 300, 8000, 0, 0.14, 0.08), 0.1 + 0.045 * k, 0.42 / (1 + 0.12 * k)) for k in range(7)]
    dread = mix(1.8, (tone("cello", -24, 1.6, 0.002, 1.0), 0, 0.8), (tone("cello", -17, 1.6, 0.002, 1.0), 0, 0.6), (tone("cello", -18, 1.6, 0.002, 1.0), 0, 0.45))
    creak = game("hull", 1.9 * s, 150, 4500, 6 + 9 * i, 2.2, 1.2)
    return space(
        mix(2.9, (struck("vcsl/Anvil_Hit%d_v3_rr1_Mid" % (i + 1), 0.62 * s, 150, 2400, 1.4), 0, (0.8, 0.5)[i]), (struck("vcsl/BrakeDrum2_Hammer3_v3_rr1_Mid", 0.7 * s, 100, 3000, 1.0), 0.002, 0.7),
            (game("crash-%d" % i, 0.95 * s), 0, 0.8), (game("cannon-1", 0.9, 35, 300, 0, 0.6, 0.4), 0, 0.7), *links, (taut, 0.4, 0.55), (struck("vcsl/Anvil_Hit3_v3_rr1_Mid", 0.5 * s, 100, 6000, 0.9), 0.4, 0.4), (game("cannon-2", 0.8, 35, 260, 0, 0.6, 0.4), 0.4, 0.55), (dread, 0.42, 0.5), (creak, 0.7, 0.35)),
        1.5, 0.13, 4000)


def strain():
    """The cable, close to breaking."""
    long = 8
    creaks = bed_of("hull", 1.7, 9, long, 200, 6000)
    rng = np.random.default_rng(6)
    slips = [(game("springs-%d" % (k % 2), 0.55 + 0.35 * rng.random(), 250, 5000, 0, 0.3, 0.2), rng.uniform(0, long), 0.16 + 0.14 * rng.random()) for k in range(13)]
    u = np.arange(long * R) / R
    hum = (pad("cellos", -17, long) + 0.8 * pad("cellos", -16.86, long)) * (0.7 + 0.3 * np.sin(2 * np.pi * 7 * u) * np.sin(np.pi * u / long) ** 2)
    return ring_mix(long, (creaks / np.abs(creaks).max(), 0, 0.9), (hum / np.abs(hum).max(), 0, 0.35), *slips)


def snap(i):
    """It parts like a shot, and both ends lash through the reeds."""
    s = (1, 1.1)[i]
    string = tone("strum short", -5, 1.6, 0.001, 0.8)
    n = int(0.9 * R)
    slack = np.interp(np.cumsum(s * (1.5 - 1.1 * (np.arange(n) / n) ** 0.5)), np.arange(len(string)), string)
    lash = lambda f0, f1, long, at: swept("rocket", f0 * s, f1 * s, long, 0.7, at, 300, 10000) * np.sin(np.linspace(0, np.pi, int(long * R))) ** 2
    return space(mix(1.9, (struck("vcsl/slapstick_rr%d" % (i + 1), 0.8 * s, 150), 0, 0.9), (game("cannon-%d" % i, 1.4 * s, 90, 9000, 0, 0.4, 0.3), 0, 0.8), (ending(slack / np.abs(slack).max(), 0.8), 0.01, 0.32), (lash(1.4, 3.0, 0.26, 1.0), 0.06, 0.6), (lash(1.2, 2.4, 0.3, 2.0), 0.36, 0.35), (struck("vcsl/slapstick_rr3", 1.1, 300, None, 0.3), 0.3, 0.3), (game("foliage-%d" % i, 1.0), 0.42, 0.4), (game("splash-1", 1.3, 200, 7000, 0, 0.9, 0.5), 0.55, 0.22)), 1.2, 0.12, 4800)


def turret_break(i):
    s = (1, 0.9)[i]
    small = [(game("hit-metal-%d" % (k % 5), 1.5 + 0.2 * (k * 3 % 5), 700, 11000, 0, 0.3, 0.2), 0.35 + 0.13 * k, 0.26 / (1 + 0.2 * k)) for k in range(6)]
    fades = swept("charge", 1.5 * s, 0.25, 1.5, 0.7, 5.0, 100, 5000) * np.linspace(1, 0, int(1.5 * R)) ** 1.3
    return space(mix(2.9, (game("explosion-%d" % (i + 1), 1.35 * s, 60, 9000, 0, 1.0, 0.7), 0, 0.7), (game("crash-%d" % (i + 2), 1.1 * s), 0, 0.9), (game("hit-wood-%d" % (i + 1), 0.7), 0.02, 0.6), (game("springs-%d" % i, 0.65), 0.12, 0.5), (game("foliage-%d" % (i + 2), 0.8), 0.1, 0.5), (fades, 0.1, 0.4), *small), 1.3, 0.12, 4500)


# --- the marsh by night
def swamp_night():
    """Mist, still water, a bittern far off, and dead wood that leans."""
    long, e = 24, kit.side()
    boom = lambda k: game("ship-horn", 1.55, 60, 420, 1.5, 0.75, 0.5) * attack(np.arange(int(0.75 / 1.55 * R) + 1) / R, 0.12)[: int(np.ceil((int(0.75 * R) - 1) / 1.55))]
    parts = [(boom(k), 15.5 + 1.5 * k, 0.16 * pan(-0.6)) for k in range(3)]
    parts += [(game("groan-1", 3.1, 90, 1500, 1, 7, 3), 5.0, 0.2 * pan(0.7)), (game("hull", 0.8, 150, 1800, 20, 2.4, 1.5) , 10.8, 0.12 * pan(-0.3)), (game("groan-2", 2.7, 90, 1500, 1, 7, 3), 20.5, 0.14 * pan(-0.8))]
    return ring_mix(long, (bed_of("howl", 0.5, 2 + 9 * e, long, 45, 600), 0, 0.5), (bed_of("leaves", 0.45, 0.5 + e, long, 150, 2200), 0, 0.22), (bed_of("water", 0.6, 1 + 3 * e, long, 200, 5000), 0, 0.3), (bed_of("drips", 0.75, 3 + 4 * e, long, 300, 7000), 0, 0.4), *parts)


def glint(k, long=1.4):
    """One firefly's light: a plucked string without its pluck."""
    return tone("strum short", k, long, 0.035, long * 0.8, 3000)


def firefly_shimmer():
    """Few lights, each a string heard backwards: it swells out of nothing and
    is gone. Two notes at a time lie too close together, and the air between
    them is not quite still."""
    long = 24
    rng = np.random.default_rng(21)
    parts = []
    for n, k in enumerate((0, 7, 1, 12, 8, 0, 13, 7, 6, 12, 1)):
        when, where, gain = long / 11 * (n + rng.uniform(0, 0.6)), rng.uniform(-0.9, 0.9), rng.uniform(0.45, 1)
        swell = tone("strum short", k, 2.6, 0.4, 1.6, 1500)[::-1]
        parts += [(swell, when, gain * pan(where)), (tone("strum short", k - 0.22, 2.6, 0.4, 1.6, 1200)[::-1], when + 0.5, 0.5 * gain * pan(-where))]
    u = np.arange(long * R) / R
    drift = lambda turns, at: 0.5 + 0.5 * np.sin(2 * np.pi * (turns * u / long + at))
    air = sum(pad(name, k, long, 1100) * drift(turns, at + 0.2 * kit.side()) for name, k, turns, at in (("violas", 0, 2, 0), ("violas", 0.16, 3, 0.3), ("violins", 7, 1, 0.5), ("violins", 8, 2, 0.6)))
    breath = bed_of("howl", 1.9, 2 + 3 * kit.side(), 12, 350, 1800)
    breath = np.resize(breath, long * R) * drift(3, 0.25 * kit.side())
    return space(ring_mix(long, *parts, (air / np.abs(air).max(), 0, 0.3), (breath / np.abs(breath).max(), 0, 0.22)), 4.5, 0.62, 2600, tail=False)


def mushroom_glow():
    """It breathes, twice in eight seconds."""
    long = 8
    u = np.arange(long * R) / R
    breath = 0.35 + 0.65 * np.sin(np.pi * u / 4) ** 2
    low = pad("cellos", -12, long, 900) + 0.7 * pad("cellos", -5, long, 900) + 0.5 * pad("harmonica", 0, long, 1300) + 0.45 * pad("harmonica", 7.1, long, 1300)
    glow = [(glint(k), at, 0.3) for k, at in ((12, 1.6), (19, 2.1), (15, 5.7), (22, 6.3))]
    return space(ring_mix(long, (low / np.abs(low).max() * breath, 0, 1), *glow), 2.4, 0.35, 3000, tail=False)


# --- what the ghost does
def hush_in(x, start, end):
    """Comes from far off: the air's dullness lifts from `start` to `end`."""
    u = np.clip((np.arange(len(x)) / R - start) / (end - start), 0, 1)
    return band(x, None, 420) * (1 - u) + x * u


def arrive(i):
    long = 8.5
    near = rev(curve([(0, 40), (2, 58), (4, 72), (5.2, 44), (6.6, 25), (long, 24)], long), 0.06)
    near = hush_in(near, 1.5, 5.5) * curve([(0, 0), (1, 0.06), (3.0, 0.45), (5.2, 0.9), (7, 0.75), (long, 0)], long)
    wind = swept("howl", 0.7, 1.7, 7, 1.0, 2, 60, 2500) * np.sin(np.linspace(0, np.pi, 7 * R)) ** 2
    call = space(voice(3.0, PLEA), 4.0, 0.62, 1900)
    return space(mix(10, (near, 0, 1.5), (wind, 0, 0.6), (call, 0.4, 0.5), (tone("cellos", -24, 4.4, 1.5, 2.5), 3.0, 0.3), (tone("cellos", -17, 4.4, 1.5, 2.5), 3.4, 0.22), (game("roll-mud", 0.8, 60, 3000, 0, 2.6, 1.2), 3.6, 0.35), (game("groan-1", 2.0, 60, 1500, 1, 4, 2), 5.6, 0.25)), 2.6, 0.2, 3000)


def flee(i):
    long = 5.5
    away = rev(curve([(0, 45), (0.5, 108), (1.0, 72), (2.2, 112), (2.5, 80), (long, 104)], long), 0.08) * curve([(0, 0.5), (0.4, 1), (1.6, 0.85), (3.2, 0.3), (long, 0)], long)
    away = away[::-1]
    away = hush_in(away, long - 3.5, long - 1.0)[::-1]
    cry = voice(1.9, [(0, 0, 0, 0.5), (0.07, 5, 1, 1), (0.4, 7, 0.95, 1), (0.8, 3, 0.8, 0.7), (1.3, -1, 0.6, 0.4), (1.9, -6, 0, 0.1)])
    spray = game("slide", 0.9, 100, 7000, 0.3, 1.8, 1.2)
    wind = swept("howl", 2.0, 0.6, 4.5, 0.8, 1, 60, 2500) * np.sin(np.linspace(0.6, np.pi, int(4.5 * R))) ** 2
    return space(mix(7, (cry, 0, 0.8), (away, 0.1, 0.85), (spray, 0.35, 0.5), (game("splash-0", 0.9), 0.4, 0.4), (wind, 1.3, 0.5), (space(voice(3.0, PLEA), 3, 0.7, 1500), 3.0, 0.2)), 2.4, 0.2, 3200)


def defeat(i):
    long = 4.5
    speeds = curve([(0, 105), (0.7, 60), (1.3, 74), (2.4, 34), (3.6, 11), (long, 4)], long)
    dying = rev(speeds, curve([(0, 0.2), (2, 0.5), (3.6, 0.8), (long, 0.9)], long), 3) * curve([(0, 1), (2.6, 0.8), (3.7, 0.2), (3.9, 0), (long, 0)], long)
    last = voice(4.0, [(0, 3, 0, 0.3), (0.2, 3, 0.8, 0.8), (0.9, 2, 0.8, 0.5), (1.5, -5, 0.8, 0.5), (2.6, -7, 0.5, 0.2), (4.0, -14, 0, 0)])
    return space(mix(8.5, (bang(0, 0.8), 0, 0.9), (game("explosion-3", 0.9, 40, 6000), 0.02, 0.7), (game("crash-0", 0.7), 0.1, 0.8), (dying, 0.2, 0.8), (last, 2.4, 0.85), (shed(1), 1.7, 0.45), (game("hull", 0.8, 60, 3500, 4, 4, 2.5), 3.4, 0.45), (game("steam-0", 0.5, 400, 7000), 3.9, 0.3), (game("splash-2", 0.6, 40, 3000), 4.8, 0.4), (game("swell-0", 1.1, 40, 1500), 4.6, 0.3)), 3.0, 0.2, 3200)


def peace(i):
    long = 7.0
    settles = rev(curve([(0, 48), (1.5, 34), (3, 26), (long, 24)], long)) * curve([(0, 0), (0.8, 0.5), (5, 0.5), (long, 0)], long)
    word = voice(4.4, [(0, 3.5, 0, 0), (0.2, 4, 0.7, 0.4), (0.9, 4, 0.8, 0.6), (1.1, 2, 0.75, 0.4), (1.5, 2, 0.7, 0.3), (1.8, -5, 0.8, 0.4), (2.5, -5, 0.7, 0.3), (2.8, 0, 0.8, 0.6), (3.7, 0, 0.6, 0.3), (4.4, 0, 0, 0)])
    chord = [(tone(name, k, 4.4, 1.2, 2.4), 2.9 + 0.12 * n, 0.2) for n, (name, k) in enumerate((("cellos", -24), ("cellos", -12), ("violas", 4), ("violins", 7), ("harmonica", 0)))]
    lights = [(glint(k, 2.0), 3.1 + 0.27 * n, 0.4) for n, k in enumerate((0, 4, 7, 12, 16, 19, 24))]
    return space(mix(8.5, (settles, 0, 0.5), (word, 0.5, 0.75), *chord, *lights), 3.0, 0.3, 3800)


# --- the quest
def part_found(i):
    """Iron under moss, and the three notes that ask for it."""
    notes = [(tone("strum short", k, 1.6, 0.002, 1.1, 2600), at, g) for k, at, g in ((15, 0.12, 0.8), (14, 0.34, 0.7), (7, 0.56, 0.9), (0, 0.56, 0.5))]
    return space(mix(2.4, (struck("vcsl/BrakeDrum1_Hammer_v2_rr1_Mid", 0.9, 200, 8000, 0.5), 0, 0.28), (game("splash-1", 1.5, 200, 7000, 0, 0.6, 0.4), 0, 0.2), *notes, (glint(19), 0.8, 0.4), (glint(24), 0.95, 0.3)), 1.8, 0.24, 5000)


def part_fitted(i):
    """Lifted on, bolted down, and a breath of relief."""
    turns = [(struck("vcsl/Ratchet1_Crank_rr1_Mid", 1.3, 400, 9000, 0.3), 0.5 + 0.3 * k, 0.45) for k in range(3)]
    chord = [(tone("harmonica", k, 1.7, 0.25, 1.0, 3500), 1.5, g) for k, g in ((-12, 0.3), (0, 0.3), (4, 0.24), (7, 0.24))]
    return space(mix(3.6, (game("hit-metal-1", 0.75, 90, 8000), 0, 0.7), (game("groan-0", 3.0, 100, 3000, 1, 1.5, 0.8), 0.05, 0.3), (struck("vcsl/BrakeDrum2_Hammer1_v2_rr1_Mid", 0.75, 120, 8000, 0.8), 0.02, 0.4), *turns, (game("hit-metal-3", 1.1, 100, 9000), 1.42, 0.8), (game("shift-1", 0.8), 1.42, 0.5), *chord, (glint(12), 1.6, 0.4), (glint(16), 1.75, 0.4), (glint(19), 1.9, 0.4)), 1.4, 0.16, 4800)


def body_loot(i):
    """The mud lets go of the lid, and something under it wakes."""
    suck = swept("splash-2", 0.5, 1.1, 0.9, 1.0, 0.05, 60, 5000)
    dread = mix(3, *[(tone("cellos", k, 2.8, 0.7, 1.4), 0, g) for k, g in ((-24, 0.7), (-23, 0.55), (-17, 0.3))])
    return space(mix(4.2, (game("roll-mud", 0.7, 60, 4000, 1, 1.2, 0.6), 0, 0.5), (suck, 0.25, 0.7), (game("hull", 1.5, 120, 5000, 12, 1.6, 0.8), 0.5, 0.75), (game("chest-open", 0.8, 90, 7000, 0, 0.9, 0.4), 0.95, 0.6), (game("hit-metal-2", 0.55, 70, 5000), 1.3, 0.55), (dread, 1.3, 0.5), (space(voice(1.9, LINES[3]), 2, 0.7, 1300), 1.7, 0.22)), 1.8, 0.18, 3500)


# --- the blessing
def dusk(i):
    lights = [(glint(k, 2.2), 0.2 + 0.23 * n - 0.006 * n * n, 0.35 + 0.05 * n) for n, k in enumerate((0, 4, 7, 9, 12, 14, 16, 19, 21, 24))]
    bows = [(tone(name, k, 3.6, 1.8, 1.8, 3500), 0.5, g) for name, k, g in (("cellos", -12, 0.35), ("violas", -5, 0.25), ("violins", 4, 0.2), ("violins", 12, 0.16))]
    hum = voice(1.8, [(0, -5, 0, 0), (0.3, -5, 0.6, 0.2), (0.8, 0, 0.7, 0.4), (1.3, 0, 0.6, 0.3), (1.8, 0, 0, 0)])
    return space(mix(5, *lights, *bows, (space(hum, 2.5, 0.6, 1800), 2.2, 0.3)), 2.8, 0.34, 4800)


def dawn(i):
    lights = [(glint(k, 2.0), 0.1 + 0.25 * n + 0.012 * n * n, 0.6 - 0.05 * n) for n, k in enumerate((24, 21, 19, 16, 14, 12, 9, 7))]
    bows = [(tone(name, k, 3.8, 0.5, 3.0, 3000), 0, g) for name, k, g in (("cellos", -12, 0.3), ("violas", -5, 0.25), ("violins", 4, 0.16))]
    return space(mix(4.8, *lights, *bows, (tone("harmonica", 0, 1.6, 0.4, 1.0, 2500), 2.4, 0.14)), 2.8, 0.36, 4200)


def rescue(i):
    """The blow lands on something else; its lights burst, and go out one by one."""
    burst = [(glint(k, 1.6), 0.22 + 0.03 * n, 0.55) for n, k in enumerate((12, 16, 19, 24, 7))]
    dying = [(glint(k, 1.5), 1.6 + 0.28 * n, 0.4 - 0.05 * n) for n, k in enumerate((19, 16, 12, 9, 7, 4))]
    shout = voice(2.2, [(0, -3, 0, 0.6), (0.07, 0, 1, 1), (0.35, 4, 1, 1), (1.0, 7, 0.95, 0.9), (1.5, 7, 0.6, 0.5), (2.2, 4, 0, 0.1)])
    surge = rev(curve([(0, 60), (0.4, 110), (1.6, 40)], 1.6)) * curve([(0, 0), (0.1, 1), (0.8, 0.6), (1.6, 0)], 1.6)
    return space(mix(4.8, (game("crash-3", 0.8, 50, 5000), 0, 0.9), (game("pulse-0", 0.8, 35, 5000), 0.02, 1), (struck("vcsl/Anvil_Hit2_v3_rr1_Mid", 0.6, 150, 7000, 1.2), 0, 0.45), (shout, 0.12, 0.85), (surge, 0.1, 0.5), *burst, *dying), 2.2, 0.2, 4200)


# Each: how many, how loud, and what share lies above 2 kHz.
EFFECTS = {
    "hook-launch": (3, -13, 0.08, launch), "hook-caught": (2, -10, 0.08, caught), "cable-snap": (2, -12, 0.09, snap), "hook-turret-break": (2, -12, 0.08, turret_break),
    **{f"ghost-{word}": (1, -17, 0.05, lambda _, line=line: ghost_voice(line)) for line, word in enumerate(("plea", "ask", "mourn", "hum"))}, "ghost-anger": (2, -13, 0.06, ghost_anger), "ghost-misfire": (3, -12, 0.06, misfire), "ghost-stall": (1, -16, 0.05, stall), "ghost-start": (1, -16, 0.05, restart),
    "ghost-shed": (2, -14, 0.08, shed), "ghost-arrive": (1, -15, 0.04, arrive), "ghost-flee": (1, -14, 0.05, flee), "ghost-defeat": (1, -12, 0.05, defeat), "ghost-peace": (1, -17, 0.04, peace),
    "part-found": (1, -18, 0.05, part_found), "part-fitted": (1, -17, 0.07, part_fitted), "body-loot": (1, -16, 0.06, body_loot),
    "blessing-dusk": (1, -18, 0.03, dusk), "blessing-dawn": (1, -19, 0.03, dawn), "ghost-rescue": (1, -11, 0.06, rescue),
}  # fmt: skip
LOOPS = {"cable-strain": (-20, 0.06, strain), "mushroom-glow": (-27, 0.0, mushroom_glow), "swamp-night": (-28, 0.04, lambda: wide(swamp_night)), "firefly-shimmer": (-35, 0.0, lambda: wide(firefly_shimmer))}


if __name__ == "__main__":
    asked = sys.argv[sys.argv.index("--") + 1].split(",") if "--" in sys.argv else ["engine-ghost", *EFFECTS, *LOOPS]
    for name in asked:
        if name == "engine-ghost":
            for i, (x, speed) in enumerate(six()):
                write(x, GAME / f"{name}-{i}.ogg", 128000)
            print("MADE", name, [speed for _, speed in six()])
        elif name in LOOPS:
            loud, share, build = LOOPS[name]
            write(finish(build(), loud, share), GAME / f"{name}.ogg", 160000)
            print("MADE", name)
        else:
            count, loud, share, build = EFFECTS[name]
            for i in range(count):
                stem = f"{name}-{i}" if count > 1 else name
                write(finish(trimmed(build(i)), loud, share), GAME / f"{stem}.ogg", 128000)
            print("MADE", name)
