"""Lays the game's own sounds under the score, on the clock of the cut, and
writes the trailer's sound to ~/.cache/mrow-trailer/mix.wav.

    blender -b --factory-startup -P tools/trailer/mix.py
"""

import sys
from pathlib import Path

import aud
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cut import BAR, LENGTH, START  # noqa: E402

R = 48000
AUDIO = Path(__file__).resolve().parents[2] / "assets" / "audio"
CACHE = Path.home() / ".cache" / "mrow-trailer"


def ramp(points, t):
    return np.interp(t, *zip(*points)).astype(np.float32)


def soften(x, low=None, high=None):
    """A plain filter: keeps what lies between `low` and `high` Hz."""
    f = np.fft.rfftfreq(len(x), 1 / R)
    g = np.ones(len(f))
    if high:
        g /= np.sqrt(1 + (f / high) ** 4)
    if low:
        g *= 1 / np.sqrt(1 + (low / np.maximum(f, 1e-3)) ** 4)
    return np.fft.irfft(np.fft.rfft(x, axis=0) * g[:, None], len(x), axis=0).astype(np.float32)


class Desk:
    def __init__(self):
        self.n = int(LENGTH / 30 * R)
        self.out = np.zeros((self.n, 2), np.float32)
        self.sounds = {}
        self.rng = np.random.default_rng(4)

    def sound(self, name):
        if name not in self.sounds:
            x = aud.Sound.file(str(AUDIO / f"{name}.ogg")).resample(R, 3).data()
            x = np.asarray(x, np.float32)
            x = x.repeat(2, 1) if x.shape[1] == 1 else x[:, :2]
            loud = np.sqrt((x**2).mean() + 1e-12)
            # Loops are levelled by their loudness and strikes by their peak.
            self.sounds[name] = x, 0.1 / loud, 0.9 / (np.abs(x).max() + 1e-6)
        return self.sounds[name]

    def lay(self, x, at, gain, pan):
        i = int(at * R)
        a, b = max(-i, 0), min(len(x), self.n - i)
        if b > a:
            side = np.array([min(1, 1 - pan), min(1, 1 + pan)], np.float32)
            self.out[i + a : i + b] += x[a:b] * side * gain

    def hit(self, name, at, gain=0.5, pan=0.0, rate=1.0, high=None, low=None, length=None):
        """A strike at `at` seconds."""
        x, _, peak = self.sound(name)
        if rate != 1:
            k = np.arange(0, len(x) - 1, rate)
            x = np.stack([np.interp(k, np.arange(len(x)), x[:, c]) for c in (0, 1)], 1).astype(np.float32)
        if length:
            x = x[: int(length * R)].copy()
            e = min(int(0.15 * R), len(x))
            x[-e:] *= np.linspace(1, 0, e, dtype=np.float32)[:, None]
        if high or low:
            x = soften(x, low, high)
        self.lay(x, at, gain * peak, pan)

    def loop(self, name, at, length, gain=1.0, pan=0.0, rate=1.0, shape=None, pans=None, fade=0.06, high=None):
        """A loop from `at` for `length` seconds. `rate`, `shape` (a gain)
        and `pans` may be lists of (second, value) from its start."""
        x, level, _ = self.sound(name)
        n = int(length * R)
        t = np.arange(n) / R
        pace = ramp(rate, t) if isinstance(rate, (list, tuple)) else np.full(n, rate, np.float32)
        w = min(int(0.12 * R), len(x) // 5)
        body = len(x) - w
        x = x.copy()
        up = np.linspace(0, 1, w, dtype=np.float32)[:, None]
        x[:w] = x[:w] * np.sqrt(up) + x[body:] * np.sqrt(1 - up)
        k = (np.cumsum(pace, dtype=np.float64) + self.rng.uniform(0, body)) % body
        i = k.astype(int)
        f = (k - i).astype(np.float32)[:, None]
        y = x[i] * (1 - f) + x[(i + 1) % body] * f
        e = np.minimum(np.minimum(t / fade, (length - t) / fade), 1).clip(0, 1).astype(np.float32)
        if shape:
            e = e * ramp(shape, t)
        y = y * e[:, None]
        if pans:
            p = ramp(pans, t)
            y = y * np.stack([np.minimum(1, 1 - p), np.minimum(1, 1 + p)], 1)
        if high:
            y = soften(y, None, high)
        self.lay(y, at, gain * level, pan)


def sounds(d):
    # Seconds from a shot's first frame, or from a bar and a beat.
    at = lambda shot, frame=1: (START[shot] + frame - 1) / 30
    bar = lambda b, q=0.0: b * BAR / 30 + q * 0.6

    # Dark: it catches, and settles.
    d.loop("wind", 0, 9.6, 0.35, shape=[(0, 0), (1.2, 1), (7, 0.7), (9.6, 0)])
    d.hit("springs-0", 0.35, 0.22)
    d.loop("engine-hatchback-0", 0.9, 1.9, 0.9, shape=[(0, 0), (0.12, 1.5), (0.6, 0.8), (1.9, 0.9)], rate=[(0, 0.4), (0.18, 1.5), (0.7, 0.9), (1.9, 1.05)])
    d.loop("birds", bar(1), 7.2, 0.35, fade=1.2)
    d.loop("engine-hatchback-2", bar(1), 7.2, 0.5, rate=[(0, 0.85), (7.2, 1.05)], shape=[(0, 1.3), (4, 0.7), (7.2, 0.45)], fade=0.3)
    d.loop("roll-asphalt", bar(1), 7.2, 0.35, fade=0.4)

    s = at("rushing")
    d.loop("engine-hatchback-4", s, 4.8, 0.95, rate=[(0, 0.86), (2.1, 1.14), (2.2, 0.88), (4.8, 1.12)])
    d.hit("shift-0", s + 2.12, 0.3)
    d.loop("roll-asphalt", s, 4.8, 0.95, rate=1.1)
    for i, q in enumerate(np.arange(0.35, 4.7, 0.62)):
        d.hit(f"foliage-{i % 4}", s + q, 0.16, (-0.6, 0.5)[i % 2], 0.8)

    s = at("coast")
    d.loop("surf", s, 5.0, 0.85, fade=0.35)
    d.loop("seabirds", s, 4.8, 0.45, 0.3, fade=0.4)
    d.loop("wind", s, 4.8, 0.35, fade=0.3)
    d.loop("engine-hatchback-3", s, 4.8, 0.32, -0.15, high=2600)

    s = at("crest")
    d.loop("engine-hatchback-2", s, 3.0, 0.7, rate=[(0, 1), (2.6, 0.55), (3, 0.5)], shape=[(0, 1), (2.4, 0.6), (3, 0.0)])
    d.loop("roll-gravel", s, 2.9, 0.6, shape=[(0, 1), (1.4, 0.8), (2.8, 0)], rate=[(0, 1), (2.8, 0.6)])
    d.loop("insects", s, 5.4, 0.35, fade=0.5)
    d.loop("engine-hatchback-0", s + 2.5, 2.6, 0.35, fade=0.5)
    d.hit("springs-1", s + 2.75, 0.2)
    for i, (q, p) in enumerate(((2.75, -0.4), (3.05, 0.2), (3.6, -0.1), (4.1, 0.5))):
        d.hit(f"far-boom-{i % 3}", s + q + 0.16, 0.55, p, 0.9)
    d.hit("far-gun-1", s + 3.25, 0.25, 0.5)

    # Something large, before it is seen.
    d.hit("far-boom-2", bar(10), 0.6, 0, 0.7)
    d.loop("tank-tracks", bar(10, 1), 2.0, 0.6, shape=[(0, 0), (2.0, 0.9)], high=900)
    s = at("tank")
    d.loop("tank-engine", s, 4.9, 0.95, rate=[(0, 0.9), (2, 1.1), (4.9, 0.95)])
    d.loop("tank-tracks", s, 4.7, 0.9, shape=[(0, 1), (3.4, 1), (4.1, 0.15), (4.7, 0.1)])
    d.hit("tree-fall-0", s + 0.1, 0.45, 0.4)
    d.hit("tree-fall-1", s + 1.3, 0.35, -0.5)
    d.loop("winch", s + 2.5, 1.6, 0.35, rate=0.7, fade=0.2)
    d.hit("tank-gun-0", at("tank", 126), 1.0)
    d.hit("explosion-0", at("tank", 126), 0.45, 0, 0.8)

    s = at("heli")
    d.loop("helicopter", s, 4.9, 1.5, shape=[(0, 0.5), (1.6, 1), (4.9, 1.25)], rate=[(0, 1.04), (4.9, 0.97)])
    d.loop("wind", s, 4.8, 0.4, rate=1.3)
    for i in range(14):
        q = at("heli", 90 + i * 4)
        d.hit(f"machine-gun-{i % 5}", q, 0.42, -0.15, 0.82)
        d.hit(f"hit-rock-{i % 4}", q + 0.12, 0.2, -0.4 + i * 0.05)

    s = at("train")
    d.loop("engine-train-0", s, 4.9, 1.0, shape=[(0, 0.4), (1.4, 1), (4.9, 1.1)])
    d.loop("rails", s, 4.8, 1.0, shape=[(0, 0.5), (1.2, 1.2), (4.8, 1)])
    d.loop("engine-steam", s, 4.8, 0.45, 0.2)
    d.hit("train-whistle-0", s + 0.15, 0.6, -0.15, length=3.2)
    d.hit("naval-gun-0", at("train", 108), 1.0)
    d.hit("explosion-1", at("train", 108), 0.4, 0, 0.8)

    # One gun after another is locked to the roof.
    s = at("guns")
    d.loop("wind", s, 4.8, 0.3)
    for i in range(4):
        q = s + i * 1.2
        d.hit(f"rack-{i % 3}", q, 0.6, (-0.2, 0.2)[i % 2], 1 - 0.06 * i)
        d.hit("part-fitted", q + 0.02, 0.4, 0, 0.85)
        d.loop("winch", q + 0.05, 0.5, 0.3, rate=1.2)
        d.hit(f"hit-metal-{i}", q + 0.55, 0.28, 0.1)
    d.hit("charge", s + 3.65, 0.6)

    s = at("chase")
    d.hit("engine-truck-8", s, 0.2)
    d.loop("engine-rally-7", s, 4.8, 1.0, rate=[(0, 0.8), (1.5, 1.05), (1.6, 0.85), (3.4, 1.08), (3.5, 0.9), (4.8, 1.05)])
    d.loop("engine-truck-5", s, 3.8, 0.55, 0.35)
    d.loop("roll-gravel", s, 4.8, 0.9)
    d.loop("slide", s + 0.6, 1.9, 0.4, fade=0.3)
    for i, f in enumerate(range(5, 113, 3)):
        d.hit(f"machine-gun-{i % 5}", at("chase", f), 0.42, 0.05, d.rng.uniform(0.95, 1.05))
        if i % 3 == 0:
            d.hit(f"hit-metal-{i % 5}", at("chase", f) + 0.08, 0.13, 0.3)
    for i, f in enumerate((11, 47, 83)):
        d.hit(f"cannon-{i}", at("chase", f), 0.5, 0.3)
        d.hit(f"explosion-{i + 2}", at("chase", f) + 0.12, 0.7, (-0.3, 0.3, -0.2)[i])
    d.hit("explosion-0", at("chase", 113), 1.0, 0.1)
    d.hit("crash-0", at("chase", 124), 0.5, 0.2)

    s = at("boom")
    d.loop("engine-rally-8", s, 1.4, 0.8, -0.2, rate=[(0, 0.95), (1.4, 0.8)], shape=[(0, 1), (0.8, 0.5), (1.4, 0)])
    d.loop("engine-truck-7", s, 0.62, 0.8, 0.1)
    d.hit("cannon-1", at("boom", 17), 0.95, -0.2)
    d.hit("explosion-3", at("boom", 19), 1.0)
    d.hit("crash-1", at("boom", 20), 0.6)
    d.hit("explosion-4", at("boom", 46), 0.8)
    for i, f in enumerate((52, 60, 66)):
        d.hit(f"hit-metal-{i}", at("boom", f), 0.4, (-0.6, 0.5, 0.2)[i], 0.7)

    # Slow: the world holds its breath under the engine.
    s = at("jump")
    d.loop("engine-rally-8", s, 4.8, 0.6, rate=[(0, 0.75), (0.5, 0.45), (4.2, 0.4), (4.8, 0.6)], high=1500)
    d.loop("wind", s, 4.8, 0.8, rate=0.7, fade=0.3)
    d.hit("bump-0", s, 0.6, 0, 0.6)
    for i in range(9):
        d.hit(f"hit-dirt-{i % 4}", s + 0.2 + i * 0.23, 0.14, d.rng.uniform(-0.7, 0.7), 0.6)
    d.hit("land-0", at("jump", 128), 0.6, 0.2, 0.7)

    s = at("woods")
    d.loop("engine-rally-9", s, 4.8, 1.0, rate=[(0, 0.8), (1.1, 1.02), (1.2, 0.84), (2.6, 1.04), (2.7, 0.86), (4.8, 1.06)])
    d.loop("roll-gravel", s, 4.8, 0.9)
    for q in (1.1, 2.6):
        d.hit("shift-1", s + q, 0.3)
    for i, f in enumerate((27, 63, 99)):
        side = (-0.5, 0.5, -0.4)[i]
        d.hit(f"incoming-{i % 2}", at("woods", f) - 0.55, 0.35, side, 1.1, length=0.6)
        d.hit(f"explosion-{i + 1}", at("woods", f), 0.95, side)
        d.hit(f"tree-fall-{i}", at("woods", f) + 0.1, 0.5, side)
        for j in range(3):
            d.hit(f"hit-wood-{i + j}", at("woods", f) + 0.2 + j * 0.11, 0.25, side)
    d.hit("rail-fire-0", at("woods", 123), 1.0)
    d.hit("explosion-0", at("woods", 124) + 0.05, 0.6, 0.1)

    s = at("leap")
    d.loop("engine-train-0", s, 7.2, 0.9, shape=[(0, 0.5), (1.6, 1.1), (2.4, 0.35), (4.5, 0.3), (4.8, 0.6), (7.2, 0)])
    d.loop("rails", s, 7.2, 0.8, shape=[(0, 0.6), (1.6, 1.1), (2.4, 0.2), (4.5, 0.2), (4.8, 0.5), (7.2, 0)])
    d.hit("train-whistle-1", s + 0.2, 0.55, 0.4)
    d.loop("engine-rally-9", s, 1.75, 0.7, rate=[(0, 0.8), (1.6, 1.15), (1.75, 1.3)])
    d.hit("rocket-fire-0", at("leap", 15), 0.7)
    d.loop("rocket", at("leap", 15), 4.4, 1.0, shape=[(0, 1), (1.5, 1.2), (2.1, 0.35), (3.6, 0.3), (4.3, 1.1)], rate=[(0, 1), (1.4, 1.1), (2.0, 0.5), (3.6, 0.5), (4.3, 1.1)])
    # Up there only the air is left.
    d.loop("wind", s + 1.9, 2.8, 1.1, rate=0.8, fade=0.35)
    d.hit("land-1", at("leap", 144), 1.0)
    d.hit("crash-2", at("leap", 144), 0.55, 0, 0.8)
    d.hit("springs-0", at("leap", 146), 0.5)
    d.hit("explosion-0", at("leap", 144), 0.4, 0, 0.6, high=400)
    d.loop("engine-rally-9", at("leap", 146), 2.35, 1.1, rate=[(0, 0.8), (1.0, 1.1), (1.1, 0.9), (2.35, 1.0)], pans=[(0, 0.1), (0.9, 0.1), (1.3, -0.6), (2.35, -0.7)], shape=[(0, 0.9), (1.05, 1.4), (1.6, 0.8), (2.35, 0.4)])
    d.loop("roll-gravel", at("leap", 146), 2.3, 1.0, shape=[(0, 1), (1.1, 1.3), (2.3, 0.4)])

    s = at("wreck")
    d.loop("rain", s, 4.8, 0.7)
    d.loop("surf", s, 4.8, 1.2, rate=0.9)
    d.loop("wind", s, 4.8, 0.7, rate=1.2)
    d.loop("hull", s, 4.8, 0.6)
    d.hit("ship-horn", s, 0.5, -0.2, 0.9, length=3.5)
    d.hit("thunder-0", s, 0.55)
    d.hit("thunder-2", s + 2.7, 0.5, 0.3)
    for i, f in enumerate((19, 55, 91, 127)):
        d.hit(f"naval-gun-{i % 3}", at("wreck", f), 1.0, (-0.25, 0.15)[i % 2])
    for i, f in enumerate((37, 73, 109)):
        d.hit(f"splash-{i}", at("wreck", f), 0.6, (-0.4, 0.4, 0)[i], 0.8)
    for i, f in enumerate(range(31, 141, 5)):
        d.hit(f"far-gun-{i % 3}", at("wreck", f), 0.12, 0.6)

    s = at("race")
    d.loop("engine-rally-8", s, 2.4, 1.1, rate=[(0, 1.05), (1.45, 1.1), (1.85, 0.84), (2.4, 0.85)], shape=[(0, 0.35), (1.6, 1.4), (1.9, 1.2), (2.4, 0.5)], pans=[(0, 0), (1.5, 0.1), (1.9, 0.7), (2.4, 0.5)])
    d.loop("engine-rally-6", s, 2.4, 0.9, rate=[(0, 1.1), (1.7, 1.14), (2.1, 0.88), (2.4, 0.86)], shape=[(0, 0.3), (1.8, 1.4), (2.4, 0.7)])
    d.loop("roll-grass", s, 2.4, 0.9, shape=[(0, 0.2), (1.7, 1.4), (2.4, 0.4)])
    d.hit("slide", s + 0.8, 0.4, length=1.4)

    # The swamp. It is nearly quiet, and then it is not.
    d.loop("wind", bar(32), 2.8, 0.25, fade=0.6)
    s = at("swamp")
    d.loop("swamp-night", bar(32, 1), 11.4, 0.6, fade=1.2)
    d.loop("frogs", s, 8.2, 0.4, fade=0.8)
    d.loop("firefly-shimmer", s, 9.6, 0.45, fade=1.5)
    d.loop("mushroom-glow", s, 9.6, 0.25, fade=1.5)
    d.loop("engine-hatchback-1", s, 5.8, 0.42, rate=[(0, 0.9), (4, 0.75), (5.8, 0.6)], fade=0.4)
    d.loop("roll-mud", s, 5.0, 0.4, shape=[(0, 1), (3.6, 0.7), (5, 0)])
    d.loop("engine-hatchback-0", s + 5.4, 1.5, 0.3, shape=[(0, 1), (1.0, 0.7), (1.5, 0)], rate=[(0, 1), (0.9, 0.9), (1.5, 0.45)], fade=0.15)
    d.hit("lamp-shutter-1", at("swamp", 213), 0.45)
    d.loop("ghost-hum", at("swamp", 190), 3.4, 0.5, shape=[(0, 0), (3.2, 1)], fade=0.2)
    d.hit("ghost-start", at("swamp", 238), 0.7, 0.15)
    d.hit("ghost-arrive", at("swamp", 246), 0.45, 0, length=1.4)
    s = at("ghost")
    d.loop("engine-ghost-2", s, 2.4, 1.2, rate=[(0, 0.7), (2.2, 1.35), (2.4, 1.4)], shape=[(0, 0.5), (2.2, 1.5), (2.4, 1.5)])
    d.hit("ghost-anger-0", s + 0.1, 0.8)
    d.hit("roar-0", s + 1.2, 0.5, 0, 0.8)

    # Eight blows.
    for i, (name, rate) in enumerate((("tank-gun-1", 1), ("explosion-2", 1), ("cannon-2", 0.9), ("land-1", 1), ("naval-gun-1", 1), ("crash-3", 1), ("rail-fire-1", 1), ("explosion-0", 0.9))):
        q = bar(38) + i * 0.6
        d.hit(name, q, 0.8, (-0.2, 0.2)[i % 2], rate, length=0.75)
        d.loop(("engine-rally-9", "engine-rally-7")[i % 2], q, 0.6, 0.6, rate=0.85 + 0.05 * i, fade=0.02)

    s = at("title")
    d.hit("explosion-0", s, 0.8, 0, 0.6)
    d.hit("thunder-1", s, 0.5)
    d.hit("breach-0", s, 0.45, 0, 0.7)
    d.loop("wind", s, 9.8, 0.3, fade=1.0)
    d.loop("engine-hatchback-3", s + 0.8, 8.8, 0.24, shape=[(0, 0), (1.5, 1), (6, 0.6), (8.8, 0)], high=2400)
    d.loop("birds", s + 5, 8.0, 0.35, fade=1.2)

    s = at("cat")
    d.loop("engine-hatchback-0", s, 3.0, 0.4, fade=0.12)
    d.loop("wind", s, 3.0, 0.2, fade=0.1)
    for i in range(5):
        d.hit("springs-1", s + 0.3 + i * 0.6, 0.06, 0.1, 1.9)
    d.hit("bell-high", s + 1.5, 0.12, 0.1, 1.3)


def main():
    d = Desk()
    sounds(d)
    fx = d.out
    score = np.asarray(aud.Sound.file(str(CACHE / "score.wav")).resample(R, 3).data(), np.float32)
    music = np.zeros_like(fx)
    k = min(len(score), len(fx))
    music[:k] = score[:k]
    fx = np.tanh(fx * 0.9) * 0.62
    fx = soften(fx, 28, None)
    # The music leans back under the loudest blows, and only there.
    w = int(0.09 * R)
    level = np.cumsum(np.pad((fx**2).mean(1), (w, w), mode="edge"), dtype=np.float64)
    level = np.sqrt(np.maximum(level[2 * w :] - level[: -2 * w], 0) / (2 * w))[: len(fx)]
    duck = 1 - 0.45 * np.clip((level - 0.10) / 0.18, 0, 1)
    x = music * duck[:, None].astype(np.float32) + fx * 0.8
    # Out with a breath.
    e = int(0.7 * R)
    x[-e:] *= np.linspace(1, 0, e, dtype=np.float32)[:, None] ** 1.5
    for name, y in (("music", music), ("sounds", fx), ("both", x)):
        rows = [float(10 * np.log10((y[int(b * 2.4 * R) : int((b + 1) * 2.4 * R)] ** 2).mean() + 1e-12)) for b in range(int(LENGTH / BAR))]
        print("LEVEL", name, " ".join(f"{v:.0f}" for v in rows))
    print("PEAK", round(float(np.abs(x).max()), 2))
    aud.Sound.buffer(np.ascontiguousarray(x * 0.8), R).write(str(CACHE / "mix.wav"), R, 2, aud.FORMAT_FLOAT32, aud.CONTAINER_WAV, aud.CODEC_PCM)
    print("DONE")


main()
