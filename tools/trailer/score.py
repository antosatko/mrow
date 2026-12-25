"""The trailer's own music: dark synthwave on the recordings that
`samples.py` fetches, played by `studio.py`. 100 to the minute, 45 bars of
2.4 s, in D minor until the title turns to D major. Every bar is 72 frames of
the picture (`cut.py`).

    blender -b --factory-startup -P tools/trailer/score.py -- [out.wav]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import numpy as np  # noqa: E402
from studio import R, blow, chorus, cut, echo, kit, layer, machine, note, pad, riser, room, save, slammed, tone  # noqa: E402

B, BARS = 0.6, 45
BAR = 4 * B
S = B / 4
# Roots two octaves down, and the chord above, in half tones from D4.
CHORD = {
    "Dm": (-24, (0, 3, 7, 14)), "Bb": (-28, (-4, 0, 3, 10)), "F": (-21, (-2, 3, 7, 12)), "C": (-26, (-2, 2, 5, 10)),
    "Gm": (-31, (-4, 0, 5, 8)), "A": (-29, (-1, 2, 7, 10)), "D": (-24, (0, 4, 7, 14)), "Ds": (-24, (0, 5, 7, 12)),
}  # fmt: skip
HOOK = [
    ((7, 1.5), (12, 0.5), (10, 1), (7, 1)), ((8, 1.5), (10, 0.5), (7, 1), (3, 1)),
    ((7, 1.5), (12, 0.5), (15, 1), (14, 1)), ((14, 1.5), (10, 0.5), (12, 2)),
]  # fmt: skip
TITLE = [((12, 1.5), (15, 0.5), (14, 1), (12, 1)), ((14, 1.5), (17, 0.5), (14, 1), (10, 1)), ((16, 1.5), (14, 0.5), (12, 1), (19, 1)), ((16, 4),)]


class Score:
    def __init__(self):
        self.n = int((BARS * BAR + 0.6) * R)
        self.bus = {k: np.zeros((self.n, 2), np.float32) for k in ("drums", "bass", "arp", "pad", "lead", "air", "guitar")}
        self.kicks, self.made, self.turn = [], {}, 0
        clap, deep, crack = machine("Clap01"), machine("Kick06"), machine("Snare14")
        self.kick = [layer((cut(x, 0.4, 0.2), 0.62), (deep, 0.55)) for x in kit("kick")]
        self.snare = []
        for x in kit("snare"):
            dry = layer((cut(x, 0.45, 0.25), 0.62), (crack, 0.3), (cut(clap, 0.3, 0.1), 0.22))
            self.snare.append(layer((dry, 0.85), (slammed(dry), 0.8)))
        self.hat = [cut(x, 0.16, 0.1) for x in kit("hat")]
        self.open = [cut(x, 0.24, 0.08) for x in kit("open")]
        self.crash = [cut(x, 3.6, 2.5) for x in kit("crash")]
        self.toms = [[layer((cut(x, 0.7, 0.4), 0.7), (slammed(x, 0.3), 0.5)) for x in kit(f"tom{i}")[-4:]] for i in (1, 2, 3, 3)]

    def put(self, bus, x, bar, beat=0.0, gain=1.0, pan=0.0):
        if isinstance(x, list):
            self.turn += 1
            x = x[self.turn % len(x)]
        i = int((bar * BAR + beat * B) * R)
        a, m = max(-i, 0), min(len(x), self.n - i)
        if m > a:
            self.bus[bus][i + a : i + m] += x[a:m] * gain * np.array([min(1, 1 - pan), min(1, 1 + pan)], np.float32)

    def once(self, key, make):
        if key not in self.made:
            self.made[key] = make()
        return self.made[key]

    # Parts

    def beat(self, bar, kicks=(0, 1, 2, 3), snares=(1, 3), hats=True, gain=1.0, fill=False):
        for q in kicks:
            self.put("drums", self.kick, bar, q, 0.95 * gain)
            self.kicks.append(bar * BAR + q * B)
        for q in snares:
            self.put("drums", self.snare, bar, q, 0.72 * gain)
        for i in range(16 if hats else 0):
            q = i / 4
            if i % 4 == 2:
                self.put("drums", self.open, bar, q, 0.5 * gain, 0.15)
            else:
                self.put("drums", self.hat, bar, q, (0.55, 0.3, 0, 0.36)[i % 4] * gain, -0.2 if i % 2 else 0.1)
        for i in range(8 if fill else 0):
            self.put("drums", self.toms[i // 2], bar, 2 + i / 4, 0.75 * gain, (-0.5, -0.2, 0.2, 0.5)[i // 2])

    def bass(self, chord, bar, open_=1.0, gain=1.0, step=1, shape=(0, 0, 0, 12), beats=(0, 4), fifth=None):
        """Rolling sixteenths; `open_` opens the filter."""
        root = CHORD[chord][0] if fifth is None else fifth
        for i in range(int(beats[0] * 4), int(beats[1] * 4), step):
            up = shape[i // step % len(shape)]
            hard = i % 4 == 0
            long = S * step * 0.84
            x = self.once(("bass", root + up, open_, hard, step), lambda: layer(
                (note("lately-bass", root + up, long, 0, 0, 0.03, 0, 2600 * open_ * (1.3 if hard else 1), 420 * open_ + 120, 0.09), 1.0),
                (note("synth-bass-1", root + up, long, 0, 0, 0.03, 0, 1500 * open_, 300, 0.08), 0.55)))  # fmt: skip
            self.put("bass", x, bar, i / 4, gain * (0.95 if hard else 0.74))

    def arp(self, chord, bar, bright=1.0, gain=1.0, up=12, beats=(0, 4), figure=(0, 1, 2, 3, 2, 1, 2, 3, 0, 1, 2, 3, 2, 3, 1, 2)):
        ks = CHORD[chord][1]
        for i in range(int(beats[0] * 4), int(beats[1] * 4)):
            k = ks[figure[i % 16]] + up
            x = self.once(("arp", k, bright), lambda: layer(
                (note("synth-square", k, 0.13, 0, 0, 0.09, 0, 4200 * bright, 420, 0.07), 0.8),
                (note("new-age", k, 0.13, 0, 4, 0.12, 0, 5200 * bright, 900, 0.1), 0.7)))  # fmt: skip
            self.put("arp", x, bar, i / 4, gain * (0.42 if i % 4 else 0.56), (-0.35, 0.35)[i % 2])

    def chord(self, name, bar, bars=1.0, bright=((0, 500), (2.4, 1400)), gain=1.0, attack=0.08, release=0.35, low=True, top=False):
        root, ks = CHORD[name]
        notes = [k - 12 for k in ks[:3]] + list(ks) if low else list(ks)
        if top:
            notes += [ks[1] + 12]
        self.put("pad", pad(notes, bars * BAR, bright, attack, release), bar, 0, gain * 0.34)

    def stab(self, name, bar, q, gain=1.0, length=0.32):
        """Brass and strings struck together, with guitars under them."""
        root, ks = CHORD[name]
        for k in [k - 12 for k in ks[:3]] + list(ks[:3]):
            x = self.once(("stab", k, length), lambda: layer((note("synth-brass-1", k, length, 0, -4, 0.14), 0.7), (note("synth-strings-1", k, length, 0, 5, 0.14), 0.5)))
            self.put("pad", x, bar, q, 0.36 * gain)
        self.chug(name, bar, q, length + 0.1, gain)

    def chug(self, name, bar, q, length, gain=1.0):
        """A power chord, a different take on either side."""
        root = CHORD[name][0]
        root += 12 if root < -26 else 0
        for take, pan in ((0, -0.85), (1, 0.85)):
            for k, g in ((root, 1.0), (root + 7, 0.75), (root + 12, 0.45)):
                self.put("guitar", note("guitar", k, length, take, (-3, 3)[take], 0.05), bar, q, 0.5 * g * gain, pan)

    def riff(self, name, bar, gain=1.0, figure=((0, 0.42), (0.75, 0.2), (1, 0.4), (1.75, 0.2), (2, 0.42), (2.75, 0.2), (3, 0.2), (3.5, 0.42))):
        for q, long in figure:
            self.chug(name, bar, q, long * B, gain)

    def sing(self, tune, bar, up=0, gain=1.0, bright=3400):
        """The tune, on brass and a square lead, the notes just touching."""
        q = 0
        for k, beats in [n for part in tune for n in part]:
            long = beats * B * 0.97
            for name, g, cents, pan in (("synth-brass-1", 0.85, -5, -0.25), ("synth-brass-1", 0.7, 6, 0.3), ("synth-square", 0.45, 0, 0)):
                self.put("lead", note(name, k + up, long, 0, cents, 0.07, 0.14, bright * 1.7, bright * 0.8, 0.35), bar, q, 0.62 * g * gain, pan)
            q += beats

    def bell(self, k, bar, q, gain=0.3, pan=0.0, length=3.2):
        self.put("lead", note("new-age", k, length, 0, 0, 1.6), bar, q, gain * 2.2, pan)

    def roll(self, bar, q0, q1, gain=0.6):
        q, k = q0, 0
        while q < q1 - 1e-6:
            u = (q - q0) / (q1 - q0)
            self.put("drums", self.snare, bar, q, gain * (0.25 + 0.75 * u), 0.1 if k % 2 else -0.1)
            q, k = q + (0.5 if u < 0.4 else 0.25 if u < 0.75 else 0.125), k + 1

    def rise(self, bar, q, beats, gain=0.7, note=None):
        """Ends on beat `q` of `bar`."""
        self.put("air", riser(beats * B, None if note is None else note - 12), bar, q - beats, gain * 1.2)

    def fall(self, bar, q=0.0, gain=1.0, seconds=3.0):
        self.put("air", self.once(("blow", seconds), lambda: blow(seconds)), bar, q, gain)
        if gain > 0.55:
            self.put("drums", self.crash, bar, q, 0.5 * gain)

    # Acts

    def morning(self):
        self.put("pad", pad((-24, -12, -5), 2 * BAR, ((0, 120), (2.4, 320), (4.8, 520)), 1.6, 1.2), 0, 0, 0.5)
        for i, (c, g) in enumerate((("Dm", 0.8), ("Bb", 0.9), ("F", 1.0), ("C", 1.0))):
            self.chord(c, 1 + i, 1.0, ((0, 420 + 220 * i), (2.4, 800 + 380 * i)), g, 0.5 if i < 3 else 0.2, 0.7)
            self.arp(c, 1 + i, 0.22 + 0.17 * i, 0.55 + 0.15 * i)
        self.sing([HOOK[0]], 2, 0, 0.55, 1600)
        for bar, c in ((4, "C"), (5, "Dm")):
            self.beat(bar, snares=() if bar == 4 else (1, 3), hats=True, gain=0.72)
            self.bass(c, bar, 0.5 + 0.2 * (bar - 4), 0.9)
            self.arp(c, bar, 0.8, 0.9)
        self.chord("Dm", 5, 1, ((0, 900), (2.4, 2400)), 0.9)
        self.rise(6, 0, 4, 0.5)
        # The sea opens.
        self.fall(6, 0, 0.6)
        for bar, c in ((6, "Bb"), (7, "F")):
            self.beat(bar, gain=0.85, fill=bar == 7)
            self.bass(c, bar, 0.9)
            self.arp(c, bar, 1.0, 0.95)
            self.chord(c, bar, 1, ((0, 2400), (2.4, 3400)), 1.05, top=True)
        self.sing([HOOK[1], HOOK[2]], 6, 0, 0.95)
        # The engine stops, and so does the beat.
        self.chord("Gm", 8, 1, ((0, 1800), (2.4, 500)), 0.9, release=0.8)
        self.chord("A", 9, 1, ((0, 600), (2.4, 240)), 0.75, 0.3, 1.0)
        self.arp("Gm", 8, 0.35, 0.6)
        self.bell(19, 8, 1, 0.12, -0.3)
        self.bell(14, 9, 0, 0.10, 0.3)

    def hunted(self):
        self.fall(10, 0, 0.9, 3.0)
        self.rise(11, 0, 3, 0.4)
        for bar in range(11, 17):
            u = (bar - 11) / 5
            cut = bar == 12
            self.bass("Dm", bar, 0.26 + 0.5 * u, 1.0, 2 if bar < 13 else 1, (0, 0, 0, 0, 0, 0, 1, 0) if bar < 13 else (0, 0, 12, 0, 0, 1, 0, 3), (0, 3 if cut else 4))
            self.beat(bar, ((0, 2), (0, 2), (0, 1, 2, 3), (0, 1, 2, 3), (0, 1, 2, 3), (0, 1, 2))[bar - 11] if not cut else (0, 2), () if bar < 15 else ((1, 3) if bar == 15 else (1,)), bar >= 13, 0.8)
        for bar, c in ((13, "Dm"), (14, "Bb"), (15, "Gm"), (16, "A")):
            self.chord(c, bar, 1 if bar < 16 else 0.5, ((0, 350 + 250 * (bar - 13)), (2.4, 800 + 420 * (bar - 13))), 0.8, 0.3)
            if bar >= 14:
                self.arp(c, bar, 0.3 + 0.2 * (bar - 14), 0.7, 0, (0, 4 if bar < 16 else 2))
        # The guns of the tank and the train, on their frames.
        self.fall(12, 3, 1.0)
        self.stab("Dm", 11, 0, 1.0, 0.5)
        self.stab("Bb", 13, 0, 0.9, 0.5)
        self.fall(16, 2, 0.9)
        self.stab("A", 16, 2, 1.0, 0.5)

    def arming(self):
        for j, c in enumerate(("Dm", "Dm", "Bb", "A")):
            bar, q = 17 + j // 2, (j % 2) * 2
            self.stab(c, bar, q, 1.0, 0.45)
            self.put("drums", self.kick, bar, q, 0.95)
            self.put("drums", self.snare, bar, q + 1, 0.6)
            self.bass(c, bar, 0.4 + 0.2 * j, 0.95, 1, (0, 0, 12, 0), (q, q + 2 if j < 3 else q + 1))
            self.arp(c, bar, 0.4 + 0.25 * j, 0.7, 12, (q, q + 2 if j < 3 else q + 1))
        self.roll(18, 1, 3.5, 0.6)
        self.rise(19, -0.5, 6, 0.85, 0)

    def war(self):
        full = ("Dm", "Bb", "F")
        self.fall(19, 0, 0.9)
        for i, c in enumerate(full):
            bar = 19 + i
            self.beat(bar, gain=1.0, fill=i == 2)
            self.bass(c, bar, 1.25, 1.05)
            self.arp(c, bar, 1.25, 1.0)
            self.chord(c, bar, 1, ((0, 2600), (2.4, 3600)), 0.95, 0.02, 0.2)
        for bar, c in ((19, "Dm"), (20, "Bb"), (21, "F"), (24, "Dm"), (25, "C"), (26, "Bb"), (28, "Dm"), (29, "Bb"), (30, "F"), (31, "A")):
            self.riff(c, bar, 0.8 if bar < 28 else 1.0)
        self.sing(HOOK[:3], 19, 0, 1.05, 4200)
        self.fall(21, 1, 0.9)
        # In the air: half the pace, twice the room.
        self.fall(22, 0, 0.8)
        for bar, c in ((22, "Gm"), (23, "Bb")):
            self.beat(bar, (0,), (2,), False, 0.8)
            self.chord(c, bar, 1, ((0, 700), (2.4, 2600 if bar == 23 else 1200)), 1.15, 0.1, 0.4, top=True)
            self.bass(c, bar, 0.35, 0.8, 4, (0,))
        self.sing([((15, 3), (14, 1)), ((12, 2), (10, 1), (15, 1))], 22, 0, 0.7, 2200)
        self.roll(23, 2.5, 4, 0.55)
        self.rise(24, 0, 4, 0.7)
        for bar, c in ((24, "Dm"), (25, "C"), (26, "Bb")):
            self.beat(bar, gain=1.0, fill=bar == 25)
            self.bass(c, bar, 1.3 + 0.1 * (bar - 24), 1.05, shape=(0, 0, 12, 0, 0, 7, 0, 12))
            self.arp(c, bar, 1.4, 1.0)
            self.chord(c, bar, 1, ((0, 2400), (2.4, 4200)), 0.95, 0.02, 0.2)
        self.sing([((19, 1.5), (17, 0.5), (15, 1), (14, 1)), ((14, 1.5), (15, 0.5), (17, 2)), ((15, 1), (17, 1), (19, 2))], 24, 0, 0.95, 4200)
        self.rise(27, 0, 4, 0.7, 0)
        # Over the train nothing plays but light, and a heart.
        self.put("pad", pad((0, 7, 14, 19), BAR * 0.95, ((0, 3000), (0.6, 1100), (2.3, 2600)), 0.01, 0.05), 27, 0, 0.24)
        for q in (0, 2):
            self.put("drums", self.kick, 27, q, 0.4)
            self.put("drums", self.kick, 27, q + 0.4, 0.28)
        self.bell(26, 27, 1, 0.12, 0.3)
        self.rise(28, 0, 2, 0.8, 12)
        self.fall(28, 0, 1.15)
        for bar, c in ((28, "Dm"), (29, "Bb"), (30, "F"), (31, "A")):
            self.beat(bar, gain=1.05, fill=bar in (29, 31))
            self.bass(c, bar, 1.5, 1.1, shape=(0, 0, 0, 12) if bar < 31 else (0, 0, 12, 0))
            self.arp(c, bar, 1.5, 1.05)
            self.chord(c, bar, 1, ((0, 3000), (2.4, 4400)), 1.0, 0.02, 0.2, top=True)
        self.sing([HOOK[0], HOOK[1], HOOK[2], ((14, 1), (15, 1), (14, 1), (11, 1))], 28, 0, 1.1, 4800)
        for bar, q in ((29, 0), (30, 0), (31, 0)):
            self.fall(bar, q, 0.5)
        # Cut off; the room answers.
        self.fall(32, 0, 1.0, 3.0)
        self.stab("Dm", 32, 0, 1.2, 0.4)

    def ghost(self):
        for bar, c in ((33, "Dm"), (34, "Gm"), (35, "Bb"), (36, "A")):
            self.chord(c, bar, 1, ((0, 260), (1.2, 520), (2.4, 300)), 0.62, 0.9, 1.2)
        for bar, q, k, p in ((33, 0, 19, -0.5), (33, 1.5, 14, 0.4), (33, 3, 15, 0.1), (34, 1, 20, -0.3), (34, 2.5, 17, 0.5), (35, 0.5, 22, -0.4), (35, 2, 19, 0.3), (35, 3.5, 15, -0.1), (36, 1, 14, 0.4)):
            self.bell(k, bar, q, 0.15, p)
        self.bass("Dm", 36, 0.3, 0.7, 2, (0,), (1.67, 4))
        # The lamps come on behind the wreck.
        self.fall(36, 1.67, 0.7)
        self.bass("Dm", 37, 1.1, 1.1, 1, (0, 0, 1, 0), (0, 3.75))
        self.chord("Ds", 37, 0.93, ((0, 500), (2.2, 5200)), 1.0, 0.3, 0.05)
        self.roll(37, 1, 3.75, 0.65)
        self.rise(38, -0.25, 5, 0.9, 0)

    def storm(self):
        order = ("Dm", "Dm", "Bb", "Bb", "Gm", "Gm", "A", "A")
        for i, c in enumerate(order):
            bar, q = 38 + i // 4, i % 4
            self.stab(c, bar, q, 1.25, 0.3)
            self.put("drums", self.kick, bar, q, 1.0)
            self.kicks.append(bar * BAR + q * B)
            self.put("drums", self.snare, bar, q + 0.5, 0.65)
            self.bass(c, bar, 1.4, 1.1, 1, (0, 0, 12, 0), (q, q + 1))
            self.arp(c, bar, 1.5, 0.9, 12, (q, q + 1))
        self.roll(39, 1, 3.75, 0.7)
        self.rise(40, -0.25, 7, 0.9, 0)

    def title(self):
        self.fall(40, 0, 1.25, 3.0)
        for i, c in enumerate(("Bb", "C", "D", "D")):
            bar = 40 + i
            last = i == 3
            self.chord(c, bar, 1, ((0, 3600), (2.4, 4600 if not last else 500)), 1.15 if not last else 0.95, 0.01, 0.25 if not last else 1.2, top=True)
            self.bass(c, bar, 1.3 if not last else 0.5, 1.05, beats=(0, 4 if not last else 1))
            self.arp(c, bar, 1.4 - 0.3 * i, 1.0 - 0.12 * i)
            if not last:
                self.beat(bar, (0, 1, 2, 3), (1, 3), True, 1.05, fill=i == 2)
            self.chug(c, bar, 0, BAR * 0.97 if not last else 2.0, 0.85)
        self.put("drums", self.kick, 43, 0, 1.0)
        self.put("drums", self.snare, 43, 0, 0.6)
        self.fall(43, 0, 0.7)
        self.sing(TITLE, 40, 0, 1.15, 4600)
        self.sing(TITLE, 40, -12, 0.45, 2600)

    def cat(self):
        toy = lambda k, long: layer((note("new-age", k, long, 0, 0, 0.5), 0.8), (note("synth-square", k, min(long, 0.12), 0, 0, 0.08, 0, 3500, 600, 0.06), 0.4))
        for i, k in enumerate((7, 12, 10, 7)):
            self.put("arp", toy(k + 12, 0.25), 44, i * 0.5, 0.6, (-0.2, 0.2)[i % 2])
        self.put("arp", toy(24, 0.7), 44, 2.5, 0.6)
        self.put("bass", note("lately-bass", -12, 0.5, 0, 0, 0.3), 44, 2.5, 0.5)

    def mix(self):
        b, t = self.bus, np.arange(self.n) / R
        # Everything leans away from the kick.
        dip = np.ones(self.n, np.float32)
        for k in self.kicks:
            i, m = int(k * R), int(0.36 * R)
            u = np.arange(m) / R
            shape = (1 - np.exp(-((u / 0.15) ** 2)) * np.minimum(u / 0.004, 1)).astype(np.float32)
            j = min(m, self.n - i)
            dip[i : i + j] = np.minimum(dip[i : i + j], shape[:j])
        lean = lambda x, much: x * (1 - much * (1 - dip))[:, None]
        drums = np.tanh(b["drums"] * 1.15) * 0.9
        bass = tone(np.tanh(lean(b["bass"], 0.72) * 1.5) * 0.62, (20, -30), (35, 0), (90, 1), (250, -2), (900, 0), (6000, 0), (16000, -8))
        pads = chorus(tone(lean(b["pad"], 0.62), (20, -40), (110, -14), (220, 0), (420, -2), (3000, 1), (12000, 2)))
        arps = lean(b["arp"], 0.35)
        arps = arps + 0.55 * echo(arps, B * 0.75)
        guitars = tone(np.tanh(lean(b["guitar"], 0.3)), (20, -60), (80, -14), (140, 0), (400, -2), (1800, 0), (4500, -2), (7000, -14), (20000, -50))
        lead_ = tone(lean(b["lead"], 0.22), (20, -40), (180, -10), (320, 0), (2800, 1), (9000, 0))
        lead_ = chorus(lead_) + 0.5 * echo(lead_, B * 0.75, 0.42)
        wet = room(0.30 * pads + 0.34 * lead_ + 0.26 * arps + 0.14 * guitars + 0.5 * b["air"] + 0.10 * tone(drums, (20, -60), (250, -20), (700, 0)))
        x = 0.80 * drums + 0.80 * bass + 1.7 * pads + 0.78 * arps + 0.80 * lead_ + 0.85 * guitars + 0.62 * b["air"] + 0.75 * lean(wet, 0.4)
        for name, y in (("drums", drums), ("bass", bass), ("pads", pads), ("arps", arps), ("lead", lead_), ("guitar", guitars), ("air", b["air"]), ("wet", wet)):
            print("BUS", name, " ".join(f"{10 * np.log10((y[int(q * BAR * R) : int((q + 1) * BAR * R)] ** 2).mean() + 1e-9):.0f}" for q in range(BARS)))
        # The lowest octave stays in the middle.
        mid = tone(x.mean(1, keepdims=True).repeat(2, 1), (20, 0), (90, 0), (150, -40), (20000, -80))
        x = mid + tone(x, (20, -80), (90, -40), (150, 0), (20000, 0))
        x = tone(x, (18, -40), (30, 0), (60, 1), (200, -1), (380, -2), (1000, 0), (3500, 0.5), (9000, 2), (16000, 2))
        w = int(0.06 * R)
        c = np.cumsum(np.pad((x**2).mean(1).astype(np.float64), (w, w), mode="edge"))
        level = np.sqrt(np.maximum(c[2 * w :] - c[: -2 * w], 0) / (2 * w))[: self.n] + 1e-6
        x = x * (np.minimum(1, 0.26 / level) ** 0.4)[:, None].astype(np.float32)
        x *= 0.95 / np.percentile(np.abs(x), 99.95)
        a = np.abs(x)
        x = np.where(a > 0.7, np.sign(x) * (0.7 + 0.25 * np.tanh((a - 0.7) / 0.25)), x)
        return x * np.clip((t[-1] - t) / 0.3, 0, 1)[:, None].astype(np.float32)


if __name__ == "__main__":
    out = sys.argv[-1] if sys.argv[-1].endswith(".wav") else str(Path.home() / ".cache/mrow-trailer/score.wav")
    s = Score()
    for act in (s.morning, s.hunted, s.arming, s.war, s.ghost, s.storm, s.title, s.cat):
        act()
        print("PLAYED", act.__name__, flush=True)
    x = s.mix()
    save(x, out)
    for bar in range(BARS):
        p = x[int(bar * BAR * R) : int((bar + 1) * BAR * R)]
        print("BAR", bar, round(float(10 * np.log10((p**2).mean() + 1e-12)), 1), round(float(np.abs(p).max()), 2))
    print("DONE", out)
