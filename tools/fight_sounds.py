"""Cuts the sounds of the fights with the wrecks and the armoured train, of
the tank and the helicopter, and of fuel pumps going up, from the game's finished sounds and free recordings
(both listed in assets/audio/CREDITS.md). It runs in Blender, whose Python
reads and writes sound files:

    blender -b --factory-startup -P tools/fight_sounds.py [-- name,name,...]

The recordings belong in recordings/fights/<library>/.
"""
import sys
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent
D = ROOT / "recordings" / "fights"
GAME = ROOT / "assets" / "audio"
sys.path.insert(0, str(ROOT / "tools"))
import aud, functools
import numpy as np
from sounds import kit
from sounds.kit import RATE as R, attack, band, ending, finish, mix, ring_mix, seamless, space, trimmed
D4 = 293.66
ear = 0


@functools.lru_cache(10)
def _file(name):
    d = aud.Sound.file(str(D / "sse" / f"{name[4:]}.wav" if name.startswith("sse:") else GAME / f"{name}.ogg")); x = np.array(d.data(), np.float32); r = d.specs[0]
    x = x if x.ndim > 1 else x[:, None]
    if r != R:
        n = int(len(x) * R / r); x = np.stack([np.interp(np.arange(n) * r / R, np.arange(len(x)), c) for c in x.T], 1)
    return x


def game(name, rate=1.0, low=None, high=None, start=0.0, length=None, fade=0.1):
    x = _file(name); x = x[:, min(ear, x.shape[1] - 1)]
    x = x[int(start * R): None if length is None else int((start + length) * R)]
    if rate != 1: x = np.interp(np.arange(0, len(x) - 1, rate), np.arange(len(x)), x)
    if low or high: x = band(np.pad(x, (0, 2000)), low, high)[: len(x)]
    return ending(x, fade) / (np.abs(x).max() + 1e-9)


def write(x, path, q=192000):
    x = np.atleast_2d(x).T.astype(np.float32)
    aud.Sound.buffer(np.ascontiguousarray(x), R).write(str(path), R, x.shape[1], aud.FORMAT_FLOAT32, aud.CONTAINER_OGG, aud.CODEC_VORBIS, q)


def env(n, a, r):
    t = np.arange(n) / R; return np.minimum(t / a, 1) * np.clip((n / R - t) / r, 0, 1)
PUFFS = (4.5, 5.94, 6.66, 7.1, 8.18, 9.42)  # single strokes of a steam engine pulling away


def puff(i, gain=1.0, long=0.27, rate=1.0):
    x = game("sse:puffs", rate, 90, 9000, PUFFS[i % 6] - 0.09, long * rate, long * 0.6); return gain * x * attack(np.arange(len(x)) / R, 0.02)
WEB = D / "vsco"


def _note(x, lo, hi):
    """The pitch of a steady stretch, in half tones from D4."""
    y = x[int(0.35 * R): int(0.35 * R) + 32768]; y = (y - y.mean()) * np.hanning(len(y))
    c = np.fft.irfft(np.abs(np.fft.rfft(y, 2 ** 17)) ** 2)[: int(R / lo) + 2]; a = int(R / hi)
    c = c / (1 + np.arange(len(c)) * 2e-4); i = a + int(np.argmax(c[a: int(R / lo)]))
    u, v, w = c[i - 1: i + 2]; i = i + 0.5 * (u - w) / (u - 2 * v + w)
    return 12 * np.log2(R / i / D4)


@functools.lru_cache(12)
def section(stem, lo, hi):
    """Its notes: (pitch, both ears), from their onsets, evenly loud."""
    out = []
    for f in sorted(WEB.glob(stem)):
        d = aud.Sound.file(str(f)); x = np.array(d.data(), np.float32); r = d.specs[0]; x = x if x.shape[1] > 1 else np.repeat(x, 2, 1)
        if r != R: n = int(len(x) * R / r); x = np.stack([np.interp(np.arange(n) * r / R, np.arange(len(x)), c) for c in x.T], 1).astype(np.float32)
        m = np.abs(x).max(1); x = x[max(int(np.argmax(m > m.max() * 0.06)) - 200, 0):]
        x = x[: 5 * R] / (np.sqrt((x[int(0.1 * R): int(0.9 * R)] ** 2).mean()) + 1e-9) * 0.25
        out.append((_note(x.mean(1), lo, hi) if hi else 0.0, x))
    assert out, stem
    return out


def hit(name, g=1.0, rate=1.0, long=4.0):
    x = section(name + ".wav", 1, 0)[0][1][:, ear]; n = int(min(len(x) / rate - 2, long * R)); x = np.interp(np.arange(n) * rate, np.arange(len(x)), x)
    return g * ending(x / np.abs(x).max(), min(0.5, n / R / 2))


def swept(name, f0, f1, long, power=1.5, start=0.0, low=None, high=None):
    """A sound whose speed slides from `f0` to `f1`."""
    n = int(long * R); u = np.arange(n) / n; where = np.cumsum(f0 + (f1 - f0) * u ** power)
    x = game(name, 1, low, high, start, where[-1] / R + 0.05, 0.02); return np.interp(where, np.arange(len(x)), x)


def wake(i):
    """The wrecks come back: hulls groan, water runs off, a dead horn sounds."""
    dead = game("ship-horn", 0.8 - 0.1 * i, 60, 2600)
    return space(mix(7.5, (game("thunder-%d" % i, 0.6, 50, 900, 0, 4, 2), 0, 0.3), (game("groan-%d" % i, 0.75, 40, 3500), 0.1, 0.8), (game("hull", 0.6, 50, 3500, 3 + 5 * i, 4, 1.5), 0.6, 0.7), (game("splash-%d" % i, 0.6), 1.7, 0.5), (game("falls", 0.8, 200, 7000, 1, 3.4, 2.6), 1.8, 0.3), (dead, 2.3, 0.95)), 3.2, 0.24, 3600)


def naval(i):
    s = (1, 0.92, 1.07)[i]
    return space(mix(3.4, (game("cannon-%d" % i, 0.72 * s), 0, 1), (game("explosion-%d" % (i + 1), 0.7 * s, 40, 6000), 0.015, 0.7), (game("explosion-%d" % i, 0.4, 25, 160), 0, 0.8), (game("far-boom-%d" % i, 0.8 * s), 0.12, 0.6), (game("hit-metal-%d" % i, 0.55, 150, 6000), 0.03, 0.25)), 1.8, 0.13, 3200)


def incoming(i):
    """A shell coming down: a jet's blast, its pitch falling as it nears."""
    long = 1.7; u = np.linspace(0, 1, int(long * R))
    x = swept("rocket", 2.6 - 0.3 * i, 0.9, long, 1.6, 0.3 + i, 200, 9000) + 0.5 * swept("howl", 5 - 0.6 * i, 1.8, long, 1.6, 2 + i, 200, 6000)
    return x[: len(u)] * (0.05 + u ** 2.2) * env(len(u), 0.05, 0.03)


def sink(i):
    return space(mix(7.5, (naval(0), 0, 0.9), (game("explosion-4", 0.8), 0.42, 0.7), (game("crash-1", 0.5), 0.6, 0.6), (game("groan-2", 0.62, 35, 3500), 0.9, 1), (game("hull", 0.45, 40, 3000, 8, 3, 1), 1.6, 0.8), (game("swell-0", 0.8), 2.2, 0.7), (game("falls", 0.55, 60, 2500, 2, 4, 3), 2.4, 0.6)), 3, 0.2, 2800)


def winch():
    """The harpoon's line coming in: a ratchet over a diesel."""
    long = 2.0; p = [(game("rack-%d" % (k % 3), 1.35 + 0.05 * (k % 4), 500, 10000, 0, 0.12, 0.05), k * long / 24, 0.5 if k % 4 else 0.75) for k in range(24)]
    motor = np.resize(seamless(game("engine-truck-0", 1.5, 60, 2500, 0, None, 0.005), 0.2), int((long + 0.4) * R)); return ring_mix(long, *p, (seamless(motor, 0.4)[: int(long * R)], 0, 0.3))


def chest(i):
    return space(mix(2.4, (game("rack-0", 0.8), 0, 0.6), (game("hit-metal-2", 1.3), 0.05, 0.4), (game("hit-wood-1", 0.6), 0.28, 0.8), (game("groan-0", 2.2, 200, 7000, 0, 0.8, 0.4), 0.12, 0.4), (game("pickup"), 0.5, 0.7), (game("pickup", 0.85), 0.75, 0.5), (game("purchase-1"), 0.55, 0.35)), 0.9, 0.1, 6500)


def clock_break(i):
    """Metal and a till's bell, a spring that lets go, small parts falling."""
    small = [(game("hit-metal-%d" % (k % 5), 2.0 + 0.25 * (k * 3 % 5), 1200, 14000, 0, 0.3, 0.2), 0.3 + 0.13 * k + 0.05 * (k * 7 % 3), 0.3 / (1 + 0.15 * k)) for k in range(8)]
    return space(mix(2.6, (game("hit-metal-%d" % (i + 1), 0.85), 0, 0.9), (game("sse:glass0", (1.15, 1.35)[i], 300, 15000, 0, 2.6, 1.2), 0.0, 0.9), (game("crash-%d" % i, 1.7, 700, 14000, 0, 0.9, 0.6), 0.01, 0.35), (game("purchase-%d" % i, 0.72), 0.03, 0.5), (hit("flexatone_%s" % ("fast", "slap1")[i], 1, 0.8, 1.2), 0.18, 0.4), (game("springs-%d" % i, 0.8), 0.2, 0.7), (game("springs-%d" % (1 - i), 1.3), 0.62, 0.3), *small), 0.9, 0.09, 7500)


def clock_tick(i):
    """A big case knocking with a beat of its works."""
    return space(mix(0.5, (game("hit-metal-2", 2.3, 900, 12000, 0, 0.12, 0.1), 0, 0.8), (game("hit-wood-1", 1.7, 200, 6000, 0, 0.16, 0.12), 0.002, 1), (game("rack-0", 1.6, 1500, 12000, 0, 0.08, 0.05), 0.02, 0.4)), 0.35, 0.08, 6000)


def train_whistle(i):
    """A steam engine's own whistle."""
    name, start, long = (("sse:whistles", 42.35, 4.9), ("sse:french", 12.4, 2.2))[i]
    return space(mix(long + 1.6, (game(name, (0.94, 0.9)[i], 180, 10000, start, long, 0.5), 0, 1)), 2.2, 0.16, 5200)


def train_brake(i):
    return space(mix(6, (game("sse:brake", 0.8, 80, 9000, 0, None, 0.8), 0, 1), (game("sse:couple", 0.85, 40, 7000, 0.4, 4.5, 2), 1.2, 0.8)), 1.8, 0.12, 5000)


def steam_loop():
    """Four slow strokes a turn of the wheels, over a rolling train."""
    long = 3.2; p = [(puff(k, 1 if k % 4 == 0 else 0.75, 0.4, 0.72), k * long / 8, 0.8) for k in range(8)]
    for k in range(4): p.append((game("sse:couple", 1.1, 100, 6000, 1.35, 0.3, 0.2), (0.3, 0.45, 1.9, 2.05)[k], 0.16))
    roll = seamless(game("sse:fast", 0.6, 35, 5000, 1, (long + 0.8) * 0.6, 0.005), 0.8)[: int(long * R)]
    return ring_mix(long, *p, (roll, 0, 0.3))


def car_blown(i):
    s = (1, 0.88)[i]
    return space(mix(5, (naval(i), 0, 0.7), (game("explosion-%d" % (2 * i), 0.8 * s), 0.05, 1), (game("crash-%d" % i, 0.55 * s), 0.3, 0.8), (game("crash-3", 0.42 * s), 0.8, 0.5), (game("steam-0", 0.8, 300, 9000), 0.35, 0.6), (game("sse:couple", 0.7, 40, 6000, 0.4, 4, 2), 0.7, 0.6), (game("groan-%d" % i, 1.2, 80, 4000), 1.0, 0.45), *[(game("hit-metal-%d" % (k % 5), 0.7 + 0.1 * k), 1.0 + 0.23 * k, 0.32 / (1 + 0.3 * k)) for k in range(6)]), 1.8, 0.12, 3800)


def pump_blast(i):
    """A fuel pump: the pop of the can, then a ball of burning vapour."""
    s = (1, 0.93, 1.08)[i]; fire = game("rocket", 0.45 * s, 40, 5000, 0.5 + 0.4 * i, 0.85, 0.7); t = np.arange(len(fire)) / R
    return space(mix(3.6, (game("hit-metal-%d" % i, 0.7), 0, 0.6), (game("explosion-%d" % (i + 1), 0.95 * s), 0.02, 1), (fire * attack(t, 0.1) * np.exp(-t / 0.5), 0.08, 0.9), (game("crash-%d" % (i + 1), 0.9 * s, 200), 0.5, 0.4)), 1.1, 0.09, 4500)
def tank_gun(i):
    """An 85 mm gun near by: a hard crack, the blast, then the woods ringing."""
    s = (1, 0.94, 1.06)[i]
    return space(mix(3.2, (game("cannon-%d" % i, 0.86 * s), 0, 1), (game("explosion-%d" % (i + 1), 1.05 * s, 60, 9000, 0, 0.9, 0.7), 0.004, 0.7), (game("explosion-%d" % i, 0.5, 25, 180, 0, 1.6, 1), 0, 0.7), (game("hit-metal-%d" % i, 0.8, 300, 9000), 0.02, 0.3), (game("rack-%d" % i, 0.7, 150, 8000), 1.25, 0.22)), 1.5, 0.12, 3600)


def rocket_fire(i):
    """A rocket leaving its pod: a pop, and a jet that falls away."""
    long = 1.3; x = swept("rocket", 1.9 - 0.15 * i, 1.0, long, 0.8, 0.3 + 0.7 * i, 150, 10000); t = np.arange(len(x)) / R
    return space(mix(1.9, (game("hit-metal-%d" % i, 1.3, 300), 0, 0.35), (game("cannon-%d" % i, 1.5, 120, 9000, 0, 0.4, 0.3), 0, 0.4), (x * attack(t, 0.02) * np.exp(-t / 0.42), 0.01, 1)), 0.9, 0.08, 5200)


def tank_engine():
    """A big diesel pulling: a bulldozer's, slowed, under a tank's own."""
    long = 6.0
    low = bed_of("sse:bulldozer", 0.72, 24, long, 30, 900); own = bed_of("sse:tank-short", 0.8, 3.0, 1.9, 60, 3500)
    return mix(long, (low, 0, 1), (np.resize(own, len(low)), 0, 0.6))


def tank_tracks():
    """Links slapping on the road wheels, and their squeal."""
    long = 6.0; rng = np.random.default_rng(3); n = 42
    slaps = [(game("hit-metal-%d" % (k % 5), 0.75 + 0.12 * rng.random(), 200, 7000, 0, 0.16, 0.1), k * long / n + 0.008 * rng.random(), 0.16 + 0.1 * rng.random()) for k in range(n)]
    return ring_mix(long, *slaps, (bed_of("sse:tank-drive", 0.9, 18, long, 140, 9000), 0, 1))


def helicopter():
    """Blades beating the air over a turbine's whine; whole beats, so it loops."""
    rate = 0.85; beat = 13.3 * rate; long = 60 / beat; u = np.arange(int(long * R)) / R
    air = bed_of("sse:heli-hover", rate, 39, long, 45, 7000)[: len(u)]
    chop = np.exp(-(u * beat % 1) / 0.22); low = band(np.random.default_rng(5).standard_normal(len(u)), 45, 260) * chop ** 1.5
    return air / np.abs(air).max() * (0.62 + 0.38 * chop) + 0.75 * low / np.abs(low).max()


def bell(rate, long, crack=0.0):
    """A ship's bell from under water, on its own note; a crack makes it rattle."""
    x = game("sse:bells", rate, 120, 7000, 4.93, 3.2 * rate, 1.6)
    if crack: x = x + crack * np.sin(2 * np.pi * 61 * np.arange(len(x)) / R) * x
    return space(mix(long, (x, 0, 0.9), (game("groan-1", 0.5, 40, 500), 0.05, 0.12)), 3.4, 0.4, 3200)


def bell_deep(i): return bell(0.62, 6.5)
def bell_high(i): return bell(1.12, 5.5)
def bell_cracked(i): return bell(0.93, 5.0, 0.8)


def shutter(i):
    """The slats of a signal lamp."""
    return mix(0.2, (game("hit-metal-%d" % (i + 1), 1.9, 900, 9000, 0, 0.12, 0.08), 0, 0.8), (game("shift-%d" % i, 1.5, 300, 7000, 0, 0.12, 0.08), 0.02, 0.5))


def lament(i):
    """A dead ship's horn for one of its own: it sinks, and the hull with it."""
    return space(mix(8.5, (swept("ship-horn", 0.74, 0.55, 4.6, 1.2, 0.0, 50, 2200), 0, 0.95), (game("groan-2", 0.6, 40, 2500), 1.6, 0.6), (game("groan-0", 0.5, 40, 1800), 3.6, 0.5)), 3.6, 0.35, 3000)


def flare(i):
    """A star shell opening, and its hiss."""
    return mix(3.6, (game("rocket-fire-%d" % i, 1.3, 200, 9000), 0, 0.5), (game("cannon-0", 1.7, 200, 5000), 0, 0.5), (game("steam-0", 1.2, 1500, 11000), 0.15, 0.35))


def bed_of(name, rate, start, long, low, high):
    """`long` seconds of a recording as an even, seamless loop."""
    return seamless(kit.even(game(name, rate, low, high, start, (long + 0.6) * rate, 0.005)), 0.6)[: int(long * R)]


EFFECTS = {"wreck-wake": (2, -17, wake), "naval-gun": (3, -10, naval), "incoming": (2, -17, incoming), "wreck-sink": (1, -11, sink), "chest-open": (1, -17, chest),
           "clock-break": (2, -15, clock_break), "clock-tick": (1, -18, clock_tick), "train-whistle": (2, -14, train_whistle), "train-brake": (1, -16, train_brake), "train-blown": (2, -10, car_blown), "pump-blast": (3, -10, pump_blast),
           "bell-deep": (1, -15, bell_deep), "bell-high": (1, -16, bell_high), "bell-cracked": (1, -16, bell_cracked), "lamp-shutter": (2, -20, shutter), "ship-lament": (1, -13, lament),
           "flare": (2, -16, flare),
           "tank-gun": (3, -10, tank_gun), "rocket-fire": (3, -15, rocket_fire)}
LOOPS = {"winch": (-21, winch), "engine-steam": (-18, steam_loop),
         "tank-engine": (-16, tank_engine), "tank-tracks": (-18, tank_tracks), "helicopter": (-15, helicopter)}


if __name__ == "__main__":
    asked = sys.argv[sys.argv.index("--") + 1].split(",") if "--" in sys.argv else [*EFFECTS, *LOOPS]
    for name in asked:
        if name in LOOPS:
            loud, build = LOOPS[name]
            write(finish(build(), loud, 0.05), GAME / f"{name}.ogg", 128000)
            continue
        count, loud, build = EFFECTS[name]
        for i in range(count):
            stem = f"{name}-{i}" if count > 1 else name
            x = trimmed(build(i))
            if name == "wreck-wake":
                x = np.clip(kit.leveled(band(kit.crisp(x, 0.04), 45, 16000), -17, 0.7), -1, 1)
            else:
                x = finish(x, loud, 0.06)
            write(x, GAME / f"{stem}.ogg", 128000)
