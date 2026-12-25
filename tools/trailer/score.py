"""The trailer's own music, played on the recorded notes `fight_music.py`
uses: 100 to the minute, 45 bars of 2.4 s, in D minor until the title turns
it to D major. Every bar is 72 frames of the picture (`cut.py`).

    blender -b --factory-startup -P tools/trailer/score.py -- [out.wav]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import numpy as np  # noqa: E402
from fight_music import CRASH, SNARE, R, Song, aud, big, eq, files, kettle, one  # noqa: E402

B = 0.6
BAR = 4 * B
BARS = 45
# The theme: a fifth up, a sigh, and on. Half tones from D4, beats.
THEME = [
    ((0, 1.5), (7, 0.5), (8, 1), (7, 1)), ((3, 2), (5, 1), (2, 1)), ((0, 1.5), (7, 0.5), (10, 1), (12, 1)), ((7, 4),),
    ((12, 1.5), (10, 0.5), (8, 1), (7, 1)), ((5, 1.5), (7, 0.5), (8, 2)), ((7, 1), (5, 1), (3, 1), (2, 1)), ((0, 4),),
]
MAJOR = [((0, 1.5), (7, 0.5), (9, 1), (7, 1)), ((12, 3), (14, 1)), ((16, 1.5), (14, 0.5), (12, 1), (9, 1)), ((12, 4),)]
CHORD = {"Dm": (-24, (0, 3, 7)), "Bb": (-28, (-4, 0, 3)), "F": (-21, (-2, 3, 7)), "C": (-26, (-2, 2, 5)), "Gm": (-19, (-4, 0, 5)), "A": (-29, (-1, 2, 7)), "D": (-24, (0, 4, 7)), "G": (-19, (-3, 0, 5)), "Ds": (-24, (0, 5, 7))}


def sweep(seconds, low, high, up=True, seed=3):
    """Air that rises to a blow, or falls away from one."""
    n = int(seconds * R)
    noise = np.random.default_rng(seed).standard_normal((n, 2)).astype(np.float32)
    out, size = np.zeros((n, 2), np.float32), 4096
    f = np.fft.rfftfreq(size, 1 / R)
    window = np.hanning(size)[:, None]
    for a in range(0, n - size, size // 4):
        p = a / n if up else 1 - a / n
        centre = low * (high / low) ** p
        gain = np.exp(-((np.log(np.maximum(f, 1) / centre)) ** 2) / 0.5)
        out[a : a + size] += np.fft.irfft(np.fft.rfft(noise[a : a + size] * window, axis=0) * gain[:, None], size, axis=0) * window
    t = np.linspace(0, 1, n)[:, None]
    out *= t**2.6 if up else (1 - t) ** 2.6
    return out / np.abs(out).max()


def drop(seconds=2.6, start=82, end=29, drive=1.6):
    """A falling blow under everything."""
    t = np.arange(int(seconds * R)) / R
    f = end + (start - end) * np.exp(-t * 7)
    x = np.tanh(np.sin(2 * np.pi * np.cumsum(f) / R) * drive) * np.exp(-t * 2.0 / seconds * 1.6) * np.minimum(t / 0.004, 1) * np.minimum((seconds - t) / 0.2, 1)
    return np.repeat(x[:, None], 2, 1).astype(np.float32)


def saw(k, seconds, open_=(200, 2600), voices=5, seed=1, rise=0.03):
    """A thick, slowly opening buzz beneath the brass."""
    n = int(seconds * R)
    t = np.arange(n) / R
    rng = np.random.default_rng(seed)
    f = 293.66 * 2 ** (k / 12)
    x = np.zeros((n, 2), np.float32)
    top = int(min(3200 / f, 60))
    cut = open_[0] + (open_[1] - open_[0]) * np.minimum(t / (0.25 * seconds), 1) * np.exp(-t / seconds * 2)
    for v in range(voices):
        d = 2 ** (rng.normal(0, 0.11) / 12)
        pan = rng.uniform(0.25, 0.75)
        phase = 2 * np.pi * f * d * t + rng.uniform(0, 6.28)
        y = sum(np.sin(h * phase) / h * np.exp(-((h * f) / cut) ** 2) for h in range(1, top + 1))
        x += np.stack([y * (1 - pan), y * pan], 1).astype(np.float32)
    e = np.minimum(t / rise, 1) * np.minimum((seconds - t) / (0.35 * seconds), 1)
    x = np.tanh(x * e[:, None] * 0.9)
    return x / (np.abs(x).max() + 1e-9)


class Trailer:
    def __init__(self):
        self.s = Song(BARS * BAR, tail=3)

    def at(self, bar, beat=0.0):
        return (bar * 4 + beat) * B

    # Voices

    def tune(self, who, bar, bars, up=0, g=0.5, pan=0.0, theme=THEME, first=0, sing=True, held=0.95, players=1):
        for j in range(bars):
            beat = 0.0
            for k, long in theme[(first + j) % len(theme)]:
                w = self.at(bar + j, beat)
                if sing:
                    self.s.sing(who, k + up, w, long * B * held, g, pan, 0.10, 0.35, 0.25)
                else:
                    self.s.note(who, k + up, w, long * B * held, g, pan, players)
                beat += long

    def pad(self, names, chord, bar, bars=1.0, g=0.3, up=0, rise=0.5, fall=0.9, swell=0.2):
        root, ks = CHORD[chord]
        for i, k in enumerate(ks):
            self.s.sing(names[i % len(names)], k + up, self.at(bar), bars * BAR, g, (-0.45, 0.4, 0.0)[i % 3], rise, fall, swell)

    def bass(self, chord, bar, beats=4, beat=0.0, g=0.5, who="cellos"):
        self.s.sing(who, CHORD[chord][0] if CHORD[chord][0] > -27 else CHORD[chord][0] + 12, self.at(bar, beat), beats * B, g, 0.1, 0.12, 0.5)

    def strike(self, chord, bar, beat, long=0.4, g=0.8, high=True):
        """Brass all together."""
        root, ks = CHORD[chord]
        w = self.at(bar, beat)
        low = root if root > -27 else root + 12
        self.s.note("tuba", low, w, long, g * 0.9, 0.05)
        self.s.note("bass bone", low + 0 if low > -27 else low + 12, w, long, g * 0.8, 0.3)
        for i, k in enumerate(ks):
            self.s.note("bone", k - 12, w, long, g * 0.55, (0.35, 0.5, 0.2)[i], 2)
            self.s.note("horn", k, w, long, g * 0.5, (-0.4, -0.2, -0.5)[i], 2)
            if high:
                self.s.note("trumpet short" if long < 0.7 else "trumpet", k + (12 if k < 3 else 0), w, long, g * 0.36, (0.15, 0.3, 0.05)[i])
        self.s.hit(saw(low, max(long * 1.6, 0.5), (240, 3000), 4), w, g * 0.14)

    def braam(self, bar, beat=0.0, k=-24, long=2.4, g=1.0):
        w = self.at(bar, beat)
        for d, who in ((0, "tuba"), (0, "bass bone"), (7, "bone"), (12, "bone"), (12, "horn")):
            for n in range(2):
                self.s.note(who, k + d + (0.12 if n else -0.05), w + 0.012 * n, long, g * 0.62, 0.35 * (n * 2 - 1), 1)
        self.s.hit(saw(k, long * 1.35, (160, 2100), 7), w, g * 0.32)
        self.s.hit(saw(k + 0.13, long * 1.35, (160, 1500), 5, 9), w, g * 0.2, 0.3)
        self.blow(bar, beat, g)

    def blow(self, bar, beat=0.0, g=1.0, long=2.6):
        w = self.at(bar, beat)
        self.s.hit(drop(long), w, 0.62 * g)
        big(self.s, w, 1.1 * g)
        self.s.hit(one("vsco/bdrum3_fff_1"), w, 0.8 * g, 0, 0.85)

    def cymbal(self, bar, beat=0.0, g=0.5):
        self.s.hit(one(CRASH[bar % 3]), self.at(bar, beat), g, 0.2, 0.96, 3.2)

    def swell(self, bar, beat=0.0, g=0.5, long=2.4):
        """A cymbal roll and rising air that end on this beat."""
        w = self.at(bar, beat)
        self.s.hit(sweep(long, 260, 6500), w - long, g * 0.4)
        x = one("vsco/susp_hit_softmall_roll2_cresc")
        n = min(int(long * R), len(x))
        x = x[:n] * np.linspace(0, 1, n)[:, None] ** 1.8
        self.s.hit(x.astype(np.float32), w - n / R, g)

    def run(self, bar, chord, g=0.4, step=0.25, who=("viola", "violin", "cello"), shape=(0, 0, 7, 0, 0, 8, 7, 0), beats=4, up=0, start=0.0):
        """Bows driving in short strokes."""
        root, ks = CHORD[chord]
        base = ks[0]
        for i in range(int(beats / step)):
            k = shape[i % len(shape)]
            k = {0: 0, 7: ks[2] - base, 8: ks[1] - base + 12, 3: ks[1] - base, 12: 12}.get(k, k)
            accent = 1.25 if i % 4 == 0 else 0.85
            w = self.at(bar, start + i * step)
            for j, name in enumerate(who):
                octave = {"cello": -12, "viola": 0, "violin": 12}[name]
                self.s.note(name, base + k + octave + up, w, step * B * 0.8, g * accent * (1, 0.8, 0.9)[j], (-0.25, -0.5, 0.35)[j])

    def drums(self, bar, g=1.0, fill=False, half=False, tick=True):
        s, w = self.s, lambda q: self.at(bar, q)
        deep = (0, 2.5) if half else (0, 0.75, 2, 2.75, 3.5)
        for q in deep:
            big(s, w(q), (0.95 if q in (0, 2) else 0.6) * g)
        for q in ((2,) if half else (1, 3)):
            s.hit(one(SNARE[bar % 4]), w(q), 0.55 * g, 0.1, 0.78, 0.6)
            s.hit(one("vsco/brake_fff"), w(q), 0.16 * g, 0.4, 0.6, 0.7)
        if tick:
            toms = files("vsco/tenor_ff_*") + files("vsco/tenorH_ff_*")
            for i in range(16):
                if i % 4 or half:
                    s.hit(one(toms[(i * 5 + bar) % len(toms)]), w(i / 4), (0.34 if i % 2 == 0 else 0.22) * g, (-0.6, 0.6)[i % 2], 0.9, 0.35)
        if fill:
            for i in range(8):
                s.hit(one(SNARE[i % 4]), w(2 + i / 4), (0.2 + 0.07 * i) * g, 0.15, 0.9, 0.3)
                kettle(s, -24 + (0, 7, 12)[i % 3], w(2 + i / 4), (0.3 + 0.05 * i) * g)

    def pluck(self, bar, chord, g=0.4, up=0, beats=4):
        _, ks = CHORD[chord]
        line = (ks[0] - 12, ks[1], ks[2], ks[1] + 12, ks[2], ks[1], ks[2], ks[0])
        for i in range(beats * 2):
            self.s.note("strum short", line[i % 8] + up, self.at(bar, i / 2), 1.1, g * (1.15 if i % 4 == 0 else 0.85), -0.25 + 0.1 * (i % 3))

    # Acts

    def morning(self):
        s = self.s
        s.sing("tremolo", 12, self.at(0, 2), 6.5 * BAR / 2.4, 0.10, -0.3, 2.2, 1.5)
        s.sing("violins", 24 - 5, self.at(1), 3 * BAR, 0.10, 0.4, 1.8, 1.0)
        for b, c in enumerate(("Dm", "F", "Bb", "A")):
            self.pluck(1 + b, c, 0.36 + 0.03 * b)
            if b < 3:
                self.pad(("violas", "cellos", "violas"), c, 1 + b, 1, 0.2 + 0.05 * b, 0, 0.7)
                self.bass(c, 1 + b, g=0.30 + 0.05 * b)
        self.tune("solo", 1, 3, 0, 0.42, -0.1)
        self.swell(4, 0, 0.34)
        for b, c in enumerate(("Bb", "Gm")):
            bar = 4 + b
            if b:
                self.pluck(bar, c, 0.4)
            self.run(bar, c, 0.30, 0.5, ("viola", "violin", "cello"), (0, 7, 8, 7))
            self.pad(("violins", "violas", "violas"), c, bar, 1, 0.3)
            self.bass(c, bar, g=0.5)
            for q in range(4):
                big(s, self.at(bar, q), 0.34 + 0.05 * (q % 2 == 0))
                s.hit(one("vcsl/Tamb1_Hit_v2_rr1_Mid"), self.at(bar, q + 0.5), 0.10, 0.5)
            self.tune("violins", bar, 1, 12, 0.42, -0.35, first=4 + b)
            self.tune("horn", bar, 1, 0, 0.3, -0.2, first=4 + b, sing=False)
        self.swell(6, 0, 0.6)
        self.cymbal(6, 0, 0.42)
        self.blow(6, 0, 0.5)
        for b, c in enumerate(("F", "C")):
            bar = 6 + b
            self.pad(("violins", "violins", "violas"), c, bar, 1, 0.42, 0, 0.25)
            self.pad(("violins",), c, bar, 1, 0.24, 12, 0.3)
            self.bass(c, bar, g=0.6)
            s.sing("cellos", CHORD[c][0] + 12, self.at(bar), BAR, 0.4, 0.2)
            self.run(bar, c, 0.3, 0.5, ("viola", "violin"), (0, 7, 12, 7))
            for q in (0, 2, 3):
                kettle(s, CHORD[c][0] + (12 if CHORD[c][0] < -21 else 0), self.at(bar, q), 0.35)
        lift = [((3, 1.5), (7, 0.5), (10, 1), (12, 1)), ((14, 2), (10, 1), (7, 1))]
        self.tune("horn", 6, 2, 0, 0.6, -0.3, theme=lift, sing=False, players=2)
        self.tune("trumpet", 6, 2, 0, 0.28, 0.2, theme=lift, sing=False)
        self.tune("violins", 6, 2, 12, 0.4, 0.3, theme=lift)
        # The evening: one chord that will not settle.
        self.pad(("violas", "cellos", "violas"), "Ds", 8, 1.6, 0.3, 0, 0.3, 1.6)
        s.sing("solo", 12, self.at(8), 1.6 * BAR, 0.26, -0.2, 0.3, 1.5)
        s.sing("tremolo", 13, self.at(9), 0.95 * BAR, 0.16, 0.2, 1.4, 0.3)
        s.hit(saw(-36, 2 * BAR, (90, 420), 5, 4, 1.8), self.at(8, 2), 0.3)
        for q in (0, 1, 2, 2.75, 3.25):
            s.hit(one("vsco/bdrum3_fff_1"), self.at(9, q), 0.42, 0, 0.7, 0.8)

    def hunted(self):
        s = self.s
        self.braam(10, 0, -24, 2.3, 1.05)
        # Tank: a foundry in slow four.
        anvils, brakes = files("vcsl/Anvil_*"), files("vcsl/BrakeDrum*")
        for bar in (11, 12):
            for q in range(4):
                if bar == 12 and q == 3:
                    break
                w = self.at(bar, q)
                big(s, w, 0.7 if q % 2 == 0 else 0.42)
                s.hit(one(brakes[q % len(brakes)]), w + B / 2, 0.24, 0.5, 0.7, 0.8)
                s.hit(one(anvils[(bar + q) % len(anvils)]), w, 0.20 if q % 2 else 0.3, -0.5, 0.62, 1.4)
                s.note("bass bone", -24 + (0, 0, 1, 0)[q], w, 0.42, 0.55, 0.3)
                s.note("tuba", -24 + (0, 0, 1, 0)[q], w, 0.42, 0.6, 0.0)
            s.sing("tremolo", 12 + (bar == 12), self.at(bar), BAR * (1 if bar == 11 else 0.7), 0.2 + 0.08 * (bar == 12), -0.3, 0.5, 0.2)
            s.sing("tremolo", 18, self.at(bar), BAR * (1 if bar == 11 else 0.7), 0.12, 0.4, 0.5, 0.2)
        self.swell(12, 3, 0.6, 2.0)
        self.blow(12, 3, 1.0)
        # Helicopter: it circles.
        for bar, c in ((13, "Dm"), (14, "Bb")):
            self.run(bar, c, 0.36, 0.25, ("viola", "cello"), (0, 0, 7, 0, 8, 0, 7, 0))
            self.bass(c, bar, g=0.6)
            for i in range(16):
                s.hit(one(files("vsco/tenorH_f_*")[i % 3]), self.at(bar, i / 4), 0.26 if i % 4 == 0 else 0.13, (-0.5, 0.5)[i % 2], 0.8, 0.3)
            for q in (0, 1.5, 3):
                big(s, self.at(bar, q), 0.62)
        call = [((0, 1), (7, 0.5), (8, 1.5), (7, 1)), ((3, 1.5), (5, 0.5), (8, 2))]
        self.tune("horn", 13, 2, 0, 0.62, -0.3, theme=call, sing=False, players=2)
        self.tune("bone", 13, 2, -12, 0.4, 0.4, theme=call, sing=False)
        self.swell(15, 0, 0.6)
        # Train: everything rolls.
        self.cymbal(15, 0, 0.45)
        for bar, c in ((15, "Gm"), (16, "A")):
            self.run(bar, c, 0.42, 0.25, ("viola", "violin", "cello"), (0, 7, 8, 7, 0, 7, 12, 7))
            self.bass(c, bar, g=0.7)
            self.drums(bar, 0.8, tick=False)
            chug = files("vsco/snare1_f_*")
            for i in range(16):
                s.hit(one(chug[i % 3]), self.at(bar, i / 4), (0.3, 0.1, 0.18, 0.14)[i % 4], 0.15, 0.85, 0.2)
            for q in (0, 1.5, 3) if bar == 15 else (0, 1.5):
                self.strike(c, bar, q, 0.3, 0.7)
        self.blow(16, 2, 1.0)
        self.strike("A", 16, 2, 1.0, 0.9)

    def arming(self):
        s = self.s
        # Two beats for every gun.
        for k in range(4):
            bar, q = 17 + k // 2, (k % 2) * 2
            self.blow(bar, q, 0.6 + 0.08 * k, 1.0)
            self.strike(("Dm", "Dm", "Bb", "A")[k], bar, q, 0.22, 0.6 + 0.08 * k, high=k > 1)
            s.hit(one(files("vcsl/Anvil_*")[k]), self.at(bar, q), 0.3, 0.4, 0.9, 1.0)
            self.run(bar, ("Dm", "Dm", "Bb", "A")[k], 0.18 + 0.07 * k, 0.25, ("viola", "cello") if k < 2 else ("viola", "violin", "cello"), (0, 0, 7, 0), 2, start=q)
        for i in range(24):
            s.hit(one(SNARE[i % 4]), self.at(18, 1 + i / 8), 0.06 + 0.018 * i, 0.1, 0.95, 0.2)
        self.swell(19, 0, 0.95, 4.2)

    def war(self):
        s = self.s
        plan = "Dm Dm Bb F C".split()  # 19 to 23
        self.blow(19, 0, 1.2)
        self.cymbal(19, 0, 0.7)
        for j, c in enumerate(plan[:3]):
            bar = 19 + j
            self.drums(bar, 1.0, fill=j == 2)
            self.run(bar, c, 0.46, 0.25, shape=(0, 0, 7, 0, 8, 0, 7, 12))
            self.bass(c, bar, g=0.7)
            for q in (0, 1.5, 3):
                self.strike(c, bar, q, 0.26, 0.55, high=False)
        self.tune("horn", 19, 3, 0, 0.72, -0.35, sing=False, players=2)
        self.tune("bone", 19, 3, -12, 0.6, 0.4, sing=False, players=2)
        self.tune("trumpet", 19, 3, 0, 0.42, 0.15, sing=False)
        self.cymbal(21, 0, 0.7)
        self.blow(21, 0, 1.1)
        # In the air: the drums fall away and the strings hold it up.
        self.cymbal(22, 0, 0.4)
        s.hit(sweep(2.2, 200, 4000, False), self.at(22), 0.3)
        for bar, c in ((22, "F"), (23, "C")):
            self.pad(("violins", "violins", "violas"), c, bar, 1, 0.48, 0, 0.3, 1.0)
            self.pad(("violins",), c, bar, 1, 0.34, 12, 0.4, 1.0)
            self.bass(c, bar, g=0.6)
            self.pluck(bar, c, 0.3, 12)
        air = [((10, 3), (12, 1)), ((14, 2), (12, 1), (10, 1))]
        self.tune("solo", 22, 2, 12, 0.5, -0.1, theme=air)
        self.tune("horn", 22, 2, 0, 0.42, -0.3, theme=air, sing=False, players=2)
        self.swell(24, 0, 0.8)
        # The woods.
        for bar, c in ((24, "Dm"), (25, "Bb")):
            self.drums(bar, 1.05, fill=bar == 25)
            self.run(bar, c, 0.48, 0.25, shape=(0, 1, 0, 7, 0, 1, 0, 8) if c == "Dm" else (0, 0, 7, 0, 8, 0, 7, 12))
            self.bass(c, bar, g=0.7)
            for q in (0, 0.75, 1.5, 2.5):
                self.strike(c, bar, q, 0.24, 0.62)
        self.blow(24, 0, 1.0)
        self.tune("trumpet", 24, 2, 0, 0.5, 0.2, theme=[((12, 0.75), (13, 0.75), (12, 1), (7, 1.5)), ((8, 0.75), (10, 0.75), (12, 1), (15, 1.5))], sing=False)
        # Over the train: up by steps, a held breath, and down.
        self.cymbal(26, 0, 0.6)
        for q, c in enumerate(("Bb", "Bb", "C", "C")):
            self.strike(c, 26, q, 0.4, 0.6 + 0.07 * q)
            self.run(26, c, 0.44, 0.25, shape=(0, 7, 8, 12), beats=1, start=q, up=0 if q < 2 else 0)
        self.drums(26, 1.0, fill=True)
        self.pad(("violins", "violins", "violins"), "D", 27, 0.96, 0.42, 12, 0.06, 0.5)
        s.sing("solo", 31, self.at(27), 0.95 * BAR, 0.28, 0, 0.1, 0.3)
        s.hit(sweep(2.2, 300, 5000, False, 8), self.at(27), 0.32)
        s.hit(saw(-24, 2.2, (100, 700), 5, 6, 0.6), self.at(27), 0.2)
        self.swell(28, 0, 1.0, 2.2)
        self.blow(28, 0, 1.3)
        self.cymbal(28, 0, 0.8)
        self.strike("D", 28, 0, 1.8, 1.0)
        self.drums(28, 1.0, fill=True)
        self.run(28, "D", 0.45, 0.25, shape=(0, 7, 8, 12))
        # The wrecks and the race.
        for bar, c in ((29, "Dm"), (30, "Gm"), (31, "A")):
            self.drums(bar, 1.1, fill=bar == 31)
            self.run(bar, c, 0.5, 0.25, shape=(0, 7, 8, 7, 12, 7, 8, 7))
            self.bass(c, bar, g=0.75)
            for q in (0, 1.5, 3) if bar < 31 else (0, 1, 2, 3):
                self.strike(c, bar, q, 0.28, 0.7)
        end = [((12, 1.5), (10, 0.5), (8, 1), (7, 1)), ((5, 1), (7, 1), (8, 1), (12, 1)), ((14, 1), (11, 1), (14, 1), (19, 1))]
        for who, up, g, pan in (("trumpet", 0, 0.55, 0.2), ("horn", 0, 0.6, -0.35), ("bone", -12, 0.55, 0.4)):
            self.tune(who, 29, 3, up, g, pan, theme=end, sing=False, players=2)
        self.cymbal(29, 0, 0.7)
        self.blow(29, 0, 1.0)
        self.cymbal(31, 0, 0.6)
        self.blow(32, 0, 1.25, 3.4)
        self.strike("Dm", 32, 0, 0.3, 1.0)

    def ghost(self):
        s = self.s
        # A mouth organ limps through the theme, alone in the reeds.
        s.sing("tremolo", 12, self.at(32, 2.5), 3.4 * BAR, 0.12, -0.4, 2.0, 1.4)
        s.sing("tremolo", 15, self.at(33, 2), 2.8 * BAR, 0.08, 0.4, 2.0, 1.2)
        s.sing("cellos", -24, self.at(33), 3.4 * BAR, 0.3, 0, 1.5, 1.2)
        lonely = [((0, 1.75), (7, 0.5), (8, 1), (7, 0.75)), ((3, 2.2), (5, 0.8), (2, 1)), ((0, 1.75), (7, 0.5), (8, 1.75))]
        self.tune("harmonica", 33, 3, 0, 0.30, 0.1, theme=lonely, sing=False)
        for bar in (33, 34, 35):
            s.note("strum short", -12, self.at(bar), 1.5, 0.28, -0.4)
            s.note("strum short", 0, self.at(bar, 2), 1.2, 0.2, -0.3)
            s.hit(one("vsco/bdrum3_fff_1"), self.at(bar), 0.3, 0, 0.62, 1.0)
        s.sing("tremolo", 13, self.at(35, 2), 1.4 * BAR, 0.24, 0.2, 1.4, 0.15)
        s.sing("tremolo", 19, self.at(36), 0.95 * BAR, 0.24, -0.2, 1.4, 0.15)
        for i, q in enumerate((0, 1, 2, 2.5, 3, 3.25, 3.5, 3.75)):
            s.hit(one("vsco/bdrum3_fff_1"), self.at(36, q), 0.35 + 0.06 * i, 0, 0.75, 0.6)
        self.swell(37, 0, 1.0, 3.0)
        self.braam(37, 0, -24, 1.5, 1.15)
        self.braam(37, 2, -23, 1.2, 1.1)

    def storm(self):
        s = self.s
        for bar, chords in ((38, "Dm Dm Bb Bb".split()), (39, "C C A A".split())):
            self.drums(bar, 1.15, fill=bar == 39)
            for q, c in enumerate(chords):
                self.strike(c, bar, q, 0.34, 0.85)
                self.run(bar, c, 0.52, 0.25, shape=(0, 7, 8, 12), beats=1, start=q)
                big(s, self.at(bar, q + 0.5), 0.6)
            self.bass(chords[0], bar, 2, 0, 0.8)
            self.bass(chords[2], bar, 2, 2, 0.8)
        peak = [((12, 1), (15, 1), (12, 1), (15, 1)), ((14, 1), (17, 1), (19, 1), (23, 1))]
        for who, up, g, pan in (("trumpet", 0, 0.6, 0.2), ("horn", -12, 0.7, -0.35), ("violins", 0, 0.5, -0.2)):
            self.tune(who, 38, 2, up, g, pan, theme=peak, sing=who == "violins", players=2)
        self.cymbal(38, 0, 0.7)
        self.swell(40, 0, 1.1, 2.4)

    def title(self):
        s = self.s
        self.blow(40, 0, 1.5, 4.0)
        self.cymbal(40, 0, 0.9)
        s.hit(one("vsco/gong_hit_ff"), self.at(40), 0.45, 0, 0.8, 5)
        for j, c in enumerate(("D", "G", "A", "D")):
            bar = 40 + j
            last = j == 3
            self.pad(("violins", "violins", "violas"), c, bar, 1 if not last else 0.9, 0.5 if not last else 0.36, 0, 0.12 if j == 0 else 0.25, 0.9 if not last else 2.2)
            self.pad(("violins",), c, bar, 1 if not last else 0.9, 0.36 if not last else 0.24, 12, 0.15, 0.9 if not last else 2.2)
            self.bass(c, bar, g=0.75 if not last else 0.5)
            self.bass(c, bar, g=0.6 if not last else 0.35, who="tuba")
            root, ks = CHORD[c]
            for i, k in enumerate(ks):
                s.note("bone", k - 12, self.at(bar), 2.2, 0.42 if not last else 0.24, 0.4, 2)
            if not last:
                for q in (0, 1.5, 2, 3):
                    kettle(s, root + (12 if root < -21 else 0), self.at(bar, q), 0.5)
                    big(s, self.at(bar, q), 0.7 if q in (0, 2) else 0.4)
                self.run(bar, c, 0.34, 0.25, ("viola", "violin"), (0, 7, 8, 7, 12, 7, 8, 7))
        for who, up, g, pan in (("horn", 0, 0.75, -0.35), ("trumpet", 0, 0.55, 0.2), ("violins", 12, 0.45, 0), ("bone", -12, 0.5, 0.4)):
            self.tune(who, 40, 4, up, g, pan, theme=MAJOR, sing=who == "violins", players=2)
        self.cymbal(42, 0, 0.5)
        self.blow(43, 0, 0.7, 3)

    def cat(self):
        s = self.s
        for i, k in enumerate((0, 7, 9, 7)):
            s.note("strum short", k, self.at(44, i * 0.5), 1.0, 0.42, -0.2)
        s.note("strum short", 12, self.at(44, 2.5), 2.0, 0.45, 0.2)
        s.note("strum short", 0, self.at(44, 2.5), 2.0, 0.4, -0.2)

    def write(self, path):
        x = self.s.dry
        n = int(2.6 * R)
        rng = np.random.default_rng(8)
        t = np.arange(n) / R
        hall = (rng.standard_normal((n, 2)) * (10 ** (-3 * t / 2.4) * np.minimum(t / 0.02, 1))[:, None]).astype(np.float32)
        hall = eq(hall, (20, -40), (170, -16), (400, 0), (4500, -1), (9000, -9), (16000, -20))
        hall = np.roll(hall, int(0.022 * R), 0)
        hall /= np.sqrt((hall**2).sum(0))
        size = len(x) + n
        wet = np.fft.irfft(np.fft.rfft(x, size, axis=0) * np.fft.rfft(hall, size, axis=0), size, axis=0).astype(np.float32)[: len(x)]
        x = x + 0.24 * wet
        x = eq(x, (18, -40), (30, 0), (55, 2.5), (110, 1.5), (220, -1.5), (400, -2.5), (900, -1), (2500, 1.5), (5000, 3.5), (9000, 5), (16000, 4))
        # Gentle glue: the quiet stays quiet.
        w = int(0.05 * R)
        level = (x**2).mean(1)
        c = np.cumsum(np.pad(level, (w, w), mode="edge"))
        level = np.sqrt((c[2 * w :] - c[: -2 * w]) / (2 * w))[: len(x)] + 1e-6
        x *= 0.17 / np.sqrt((x**2).mean())
        level *= 0.17 / np.sqrt((level**2).mean())
        x *= (np.minimum(1, 0.22 / level) ** 0.42)[:, None].astype(np.float32)
        a = np.abs(x)
        x = np.where(a > 0.72, np.sign(x) * (0.72 + 0.23 * np.tanh((a - 0.72) / 0.23)), x)
        aud.Sound.buffer(np.ascontiguousarray(x.astype(np.float32)), R).write(str(path), R, 2, aud.FORMAT_FLOAT32, aud.CONTAINER_WAV, aud.CODEC_PCM)
        for bar in range(0, BARS):
            p = x[int(bar * BAR * R) : int((bar + 1) * BAR * R)]
            print("BAR", bar, round(float(10 * np.log10((p**2).mean() + 1e-12)), 1), round(float(np.abs(p).max()), 2))


if __name__ == "__main__":
    out = sys.argv[-1] if sys.argv[-1].endswith(".wav") else str(Path.home() / ".cache/mrow-trailer/score.wav")
    t = Trailer()
    for act in (t.morning, t.hunted, t.arming, t.war, t.ghost, t.storm, t.title, t.cat):
        act()
        print("PLAYED", act.__name__, flush=True)
    t.write(out)
    print("DONE", out)
