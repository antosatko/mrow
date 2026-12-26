"""The score of the wordless trailer: two notes, the call, played to the frames of the picture.

144 to the minute, 24 frames a second: a beat is 10 frames, a bar 40. The call
is C and the B flat above it: a light far out at sea, the hero's answer, the
tune of the fight, and at the end what replies from under the water.
"""

import numpy as np
from dsp import R, db, low
from parts import Stage
from sustained import OO

FOLDER, FPS, FRAMES, LENGTH = "music-2", 24, 1600, 1600 / 24 + 1.5
C = 36  # the C under the guitars' lowest string
# Where the picture hits: played on the frame. Between them time breathes.
HITS = (0, 78, 160, 256, 266, 290, 300, 406, 420, 480, 526, 566, 606, 660, 676, 692, 706, 726, 740, 770, 780, 800, 815, 841, 867, 885, 889, 955, 1062, 1080, 1113, 1156, 1171, 1356, 1366, 1396, 1406, 1416, 1426, 1440, 1456, 1480)
# Round these the drummer leaves his hands still, so that the blow stands alone.
ALONE = (78, 406, 480, 566, 606, 726, 841, 867, 889, 1062, 1113, 1156, 1171)
DESK = {
    "far": ("theme", -31, 0.7, 0.2, 0, ((150, -20), (300, 0), (3000, -3), (12000, -8))),
    "near": ("theme", -26.5, 0.2, 0.12, 0.1, ((60, -12), (200, 0), (2500, -3), (12000, -8))),
    "deep": ("theme", -14, 0.3, 0.2, 0, ((24, -2), (34, 12), (60, 7), (90, 2), (400, 0), (2000, -3), (12000, -8))),
    "lead": ("theme", -16.5, 0.24, 0.14, 0, ((80, -24), (300, 0), (900, 0), (2500, -3), (12000, -8))),
    "strings": ("theme", -19.5, 0.36, 0.22, 0, ((80, -20), (220, -1), (500, 0), (1500, -1), (3000, -5), (12000, -5))),
    "spiccato": ("rhythm", -21, 0.1, 0.22, 0.1, ((50, -14), (110, 0), (400, -1), (3000, 0), (12000, -3))),
    "clue": ("atmosphere", -30, 0.55, 0.2, 0, ((150, -20), (300, 0), (12000, 0))),
}  # fmt: skip
# Loudness of the whole mix over the frames, in dB.
RIDE = (
    (0, 1.5), (148, 1.5), (160, 0), (175, -3), (245, -3), (252, 0), (303, 0), (319, 0), (320, 2.5), (403, 2.5), (406, 0.5), (478, 0.5), (484, -0.5), (555, -1),
    (566, 0), (640, 0), (644, -1.5), (718, 0.3), (739, 0), (744, -5), (768, 0), (783, 0), (797, -5), (799, -5), (800, 1.5), (930, 1.5), (955, 0.3), (1047, 0.3),
    (1062, 1.5), (1155, 1), (1160, 0.5), (1168, -5), (1171, 2.6), (1250, 2), (1320, -3), (1340, -2), (1430, -2), (1438, -6), (1440, 1), (1479, 1.8), (1600, 0.5),
)  # fmt: skip


def when(beat):
    """Seconds at a beat of the piece. All players lean on and hold back
    together, by up to 14 ms, and are exact where the picture hits."""
    f = beat * 10
    loose = min(1.0, min(abs(f - h) for h in HITS) / 14)
    drift = 0.009 * np.sin(beat * 0.83 + 0.4) + 0.005 * np.sin(beat * 2.17 + 2)
    return max(0.0, f / FPS + loose * drift)


def sec(beats):
    return beats * 10 / FPS


class Player:
    """Writes events in beats, and lets no repeat be quite the same."""

    def __init__(self):
        self.s, self.rng = Stage(LENGTH), None
        self.kit, self.toms, self.boom, self.metal, self.timpani = [], [], [], [], []

    def soft(self, v, by=0.07):
        return float(np.clip(v + self.rng.normal(0, by), 0.08, 1))

    def hit(self, bus, beat, name, vel, side=0.5, exact=False):
        t = beat * 10 / FPS if exact else when(beat)
        if not exact and any(-0.13 < t - h / FPS < 0.07 for h in ALONE):
            return
        getattr(self, bus).append((round(t, 5), name, round(vel if exact else self.soft(vel, 0.05), 3), side))

    def line(self, track, who, notes, octave, vel, seed, gain=1.0, **how):
        """A phrase of `(beat, beats, half tones from C[, force])`."""
        out = []
        for n in notes:
            a, b = when(n[0]), when(n[0] + n[1])
            out.append((a, max(0.05, b - a), octave + n[2], self.soft(vel * (n[3] if len(n) > 3 else 1), 0.03)))
        # Notes that touch stay joined.
        self.s.play(track, "phrase", out, who, seed, gain=gain, **how)

    def riff(self, bars, seed, gain=1.0, root=C, bass=True):
        """Guitars and bass: `(first beat, pattern of semiquavers, accents)`.
        X rings until the next sign, m is muted, a dash is silence."""
        guitar, low_ = [], []
        for start, pattern, roots in bars:
            k = -1
            for i, c in enumerate(pattern):
                if c in ".-":
                    continue
                b = start + i / 4
                rest = pattern[i + 1 :]
                n = 1 + len(rest) - len(rest.lstrip("."))
                if c == "X":
                    k += 1
                    m = root + roots[k % len(roots)]
                    d = sec(n / 4) * 0.94
                    guitar.append((when(b), d, (m, m + 7, m + 12), self.soft(0.94, 0.03), False))
                    low_.append((when(b) + 0.006, d, m - 12, self.soft(0.92, 0.04)))
                elif self.rng.random() > 0.07:  # now and then the hand leaves one out
                    v = 0.62 + 0.2 * (i % 2 == 0)
                    guitar.append((when(b), 0.085, (root,), self.soft(v, 0.08), True))
                    low_.append((when(b) + 0.006, 0.09, root - 12, self.soft(v, 0.06)))
        self.s.play("guitars", "rhythm_guitars", guitar, seed, gain=gain)
        if bass:
            self.s.play("bass", "bass_guitar", low_, gain=gain)

    def groove(self, start, beats, feet, cymbal="hat", back=(1, 3), hard=1.0, fill=True, crash=True):
        """A drummer: `feet` marks the bass drum's semiquavers in each bar."""
        end = start + beats
        if crash:
            self.hit("kit", start, "cymbal:crash", 0.9 * hard, 0.3)
        for i in range(int(beats * 4)):
            b, q = start + i / 4, i % 16
            last = fill and b >= end - 1
            if feet[q % len(feet)] == "x":
                self.hit("kit", b, "kick", (0.95 if q % 4 == 0 else 0.8) * hard)
            if last:
                name = ("snare", "tom:130", "tom:104", "tom:78")[min(3, int((b - end + 1) * 4))]
                self.hit("kit" if name == "snare" else "toms", b, name, 0.75 + 0.07 * (i % 4), 0.35 + 0.1 * (i % 4))
                if self.rng.random() < 0.4:
                    self.hit("kit", b + 0.125, "snare", 0.42)
                continue
            if q % 4 == 0 and q // 4 in back:
                self.hit("kit", b, "snare", 1.0 * hard)
            elif q % 4 == 3 and self.rng.random() < 0.3:
                self.hit("kit", b, "snare", 0.26)
            if q % 2 == 0 and cymbal:
                strong = q % 4 == 0
                name = "open" if cymbal == "hat" and q == 14 else cymbal
                self.hit("kit", b + (0 if strong else 0.02), f"cymbal:{name}", (0.68 if strong else 0.44) * hard, 0.34 if cymbal == "hat" else 0.68)

    def slam(self, frame, vel=1.0, iron=1, big=False):
        """Something heavy lands, on the frame."""
        b = frame / 10
        self.hit("boom", b, "slam" if big else "boom", vel, exact=True)
        self.hit("kit", b, "kick", vel, exact=True)
        self.hit("metal", b, f"iron:{iron}", vel, 0.45, exact=True)
        if big:
            self.hit("kit", b, "cymbal:crash", vel, 0.3, exact=True)
            self.hit("kit", b, "cymbal:china", vel * 0.8, 0.75, exact=True)

    def close(self):
        for bus, seed in (("kit", 1), ("toms", 2), ("boom", 3), ("metal", 4), ("timpani", 5)):
            # In pieces of some seconds, so that an edit renders little again.
            events = getattr(self, bus)
            for k in range(0, int(LENGTH), 8):
                part = [e for e in events if k <= e[0] < k + 8]
                if part:
                    self.s.play(bus, "hits", sorted(part), seed + k, tail=2.5)
        return self.s


def compose():
    p = Player()
    for i, scene in enumerate((hunted, hide, ghost, knight, dragon, bird, standoff, fight, leap, sea, spires, pier, title)):
        p.rng = np.random.default_rng((144, i))  # an edit to one scene leaves the others as they were
        scene(p)
    return p.close()


def ostinato(p, start, beats, notes, seed, vel=0.8, who=("cellos", "violas"), octaves=(48, 60), groups=(3, 3, 2, 3, 3, 2), gain=1.0):
    """Short bows in uneven groups; every group's first stroke bites. `notes`
    are the accents' pitches, the rest repeat the first of them."""
    accents, i = {}, 0
    while i < beats * 4:
        for g in groups:
            accents[i] = notes[len(accents) % len(notes)]
            i += g
    for w, o in zip(who, octaves):
        line = []
        for i in range(int(beats * 4)):
            if i not in accents and p.rng.random() < 0.06:
                continue
            swell = 0.08 * np.sin(np.pi * (i % 16) / 16)
            line.append((start + i / 4, 0.2, accents.get(i, notes[0]), (1.15 if i in accents else 0.68) + swell))
        p.line("spiccato", w, line, o, vel, seed, gain, style="short")


def hunted(p):
    """Frames 0 to 160: already running, and hit from the side."""
    p.slam(0, 0.95)
    ostinato(p, 0, 7.75, (0, 0, 1, 0, 3, -1), 1, 0.85)
    ostinato(p, 0, 7.75, (0, 0, 1), 2, 0.8, ("basses",), (36,))
    ostinato(p, 8.5, 6.5, (0, 1, 3, 6, 5, 3), 3, 0.92, ("cellos", "violas", "violins"), (48, 60, 72))
    p.riff([(0, "X..m..m.X..m..m.", (0, 0)), (4, "X..m.mm.X..m----", (1, 0))], 10, 0.55)
    p.riff([(8.5, "X.mmX.mmX.mmX.mm", (0, 1, 3, 6)), (12.5, "X.mmX.mX..------", (5, 3, 1))], 11, 0.7)
    for i in range(62):
        b = i / 4 + (0.75 if i > 30 else 0)
        if 7.6 < b < 8.5 or b > 15:
            continue
        strong = i % 8 in (0, 3, 6)
        if strong or p.rng.random() < 0.72:
            p.hit("toms", b, f"tom:{(62, 62, 78, 62, 84, 62, 78, 104)[i % 8]}", 0.9 if strong else 0.5, 0.35 + 0.05 * (i % 8))
        if i % 4 == 0 or i % 8 == 3:
            p.hit("kit", b, "kick", 0.85)
    for b in (2, 6, 9.5, 11.5, 13.5):
        p.hit("kit", b, "snare", 0.85)
    for b, n in ((3, 13), (5.5, 13), (6.5, 14), (9, 13), (11, 15), (13, 18)):
        p.line("strings", "violins", [(b, 0.35, n), (b + 0.5, 0.45, n - 1)], 72, 0.8, 20 + int(b))
    p.slam(78, 1.0, 1, big=True)
    p.line("brass", "trombones", [(7.8, 1.6, 1), (11, 0.8, 0), (12, 0.8, 1), (13, 1.8, 6)], 36, 0.95, 30)
    # Over the bank: the ground goes, the strings with it.
    fall = [(14.5 + i * 0.25, 0.27, n) for i, n in enumerate((13, 12, 9, 6, 3, 0))]
    p.line("strings", "violas", fall, 60, 0.8, 31)
    for i, f in enumerate((130, 104, 104, 78, 62)):
        p.hit("toms", 14.8 + i * 0.24, f"tom:{f}", 0.8 - i * 0.09, 0.3 + i * 0.1)


CALL = (0, 10)


def hide(p):
    """Frames 160 to 320: a heart, a breath, and a light."""
    for b, v in ((16.6, 0.62), (18.4, 0.56), (20.2, 0.5), (22.2, 0.46), (24.4, 0.38), (27.2, 0.32), (29.6, 0.4), (30.6, 0.55)):
        p.hit("boom", b, "boom", v)
        p.hit("boom", b + 0.42, "boom", v * 0.72)
    p.line("low", "basses", [(16.5, 8, 0), (24.5, 5.5, 0)], 24, 0.34, 40, swell=0.6)
    p.line("pad", "violas", [(17, 4.6, 7), (21.4, 3.6, 8, 1.4)], 60, 0.3, 41, style="tremolo", swell=0.8)
    p.line("pad", "violins", [(19.6, 4.2, 13), (30.2, 1.8, 18, 2)], 72, 0.26, 42, style="tremolo", swell=0.85)
    # The hunters' lamps pass over.
    p.line("brass", "trombones", [(19.6, 3.0, 1)], 36, 0.3, 43, swell=0.9)
    p.s.add("texture", 7.9, "tape", "EFX SD Cymbal MEINL 22 China Bowl Bowed 04 B.wav", 3.2, ratio=0.5, fade_in=1.2, fade_out=1.6, gain=0.35)
    call(p, "far", (25.6, 26.6), 72, last=0.55)
    call(p, "near", (29.0, 30.0), 60, 0.62)
    p.s.add("texture", 320 / FPS - 1.35, "hits", [(0.0, "swell", 1.0, 0.5)], 1.35, gain=1.1)
    for i in range(6):
        p.hit("toms", 30.5 + i / 4, f"tom:{(62, 62, 78, 78, 104, 130)[i]}", 0.4 + 0.1 * i)


def call(p, track, beats, octave, vel=0.5, last=3.0):
    """The two notes. Far: glass and a horn over water. Near: one finger, one string."""
    a, b = (x * 10 / FPS for x in beats)
    ring = ((a, (b - a) * 1.25, octave + CALL[0]), (b, last, octave + CALL[1]))
    if track == "far":
        for t, d, m in ring:
            p.s.add(track, t, "glass", m, round(d, 3), gain=0.9)
        p.s.play(track, "phrase", [(t + 0.06, d * 0.7, m - 12, vel * 0.7) for t, d, m in ring], "horns", 50, gain=1.3)
    else:
        p.s.play(track, "piano", [(t, d, m, vel) for t, d, m in ring], 51)
        p.s.play(track, "clean_guitar", [(t + 0.012, d, m, vel) for t, d, m in ring for _ in (0, 1)], 52, gain=0.5)


def ghost(p):
    """Frames 320 to 480: chased by something wrong; then the gun lands and the riff is ours."""
    ostinato(p, 32, 8.25, (0, 1, 0, 6, 0, 3), 60, 0.7, ("violas", "violins"), (60, 72), groups=(3, 3, 3, 3, 4))
    p.line("low", "basses", [(32, 3.9, 0), (35.9, 2.1, 1), (38, 2.4, -1)], 24, 0.8, 61)
    p.line("pad", "violins", [(32.5, 3, 18), (35.5, 2.5, 19, 1.2), (38, 2.4, 21, 1.5)], 72, 0.45, 62, style="tremolo", swell=0.6)
    p.line("choir", "women", [(33, 2.4, 13), (35.4, 2.2, 12), (37.6, 2.9, 18)], 60, 0.5, 63, vowel=OO, swell=0.5)
    p.s.add("texture", when(34.4), "tape", "INSTRU STRING Double Bass_ Bowed_ Harmonic_ Low_ Slide_ Whale Call 01.wav", 2.4, ratio=0.8, gain=0.6)
    for bar in (32, 36):
        for q, v in ((0, 0.9), (0.75, 0.6), (1.5, 0.75), (2.5, 0.65), (3.25, 0.6)):
            p.hit("kit", bar + q, "kick", v)
            p.hit("toms", bar + q, "tom:62", v * 0.8, 0.4)
        p.hit("metal", bar + 2, "iron:0", 0.5, 0.7)
        p.hit("kit", bar + 2, "snare", 0.7)
    p.slam(406, 1.0, 1, big=True)
    p.line("brass", "trombones", [(40.6, 1.1, 0)], 36, 1.0, 64)
    p.hit("kit", 41.5, "snare", 0.6)
    p.hit("kit", 41.75, "snare", 0.8)
    p.riff([(42, "X.mmXmX.mmX.X.X.", (0, 3, 0, 10, 8, 7)), (46, "X.mmX.X.", (0, 1, 10))], 65, 1.0)
    p.groove(42, 6, "x.xxx.x..xx.x.x.", "china", fill=True)
    p.line("brass", "horns", [(42, 1, 0), (43, 1.9, 10), (45, 0.5, 8), (45.5, 0.5, 7), (46, 1.9, 5)], 48, 0.85, 66)


def knight(p):
    """Frames 480 to 560: a gun as big as the car, and a bow."""
    p.slam(480, 1.0, 0, big=True)
    p.riff([(48, "X.......--------", (0,))], 70, 0.9)
    p.line("low", "basses", [(48.2, 4.2, 1)], 24, 0.5, 71, swell=0.5)
    p.line("pad", "violas", [(48.6, 3.9, 6)], 60, 0.4, 72, style="tremolo", swell=0.7)
    p.line("pad", "violins", [(50, 2.4, 13)], 72, 0.3, 73, style="tremolo", swell=0.8)
    for b, v in ((49.6, 0.4), (50.9, 0.34), (51.9, 0.3)):
        p.hit("timpani", b, "timpani:3", v, 0.6)
    p.line("brass", "horns", [(52.6, 1.0, 0), (53.6, 1.9, 10)], 48, 0.66, 74)
    p.line("brass", "trombones", [(52.6, 2.9, -4), ], 48, 0.6, 75)
    p.line("low", "tuba", [(52.6, 2.9, 8)], 24, 0.75, 76)
    p.line("low", "cellos", [(52.6, 2.9, 3)], 48, 0.55, 77)
    p.hit("boom", 52.6, "boom", 0.6, exact=True)


def dragon(p):
    """Frames 560 to 640: iron on rails, straight across our road."""
    for i in range(3):
        p.hit("toms", 56 + i * 0.2, "tom:78", 0.6 + 0.12 * i)
    p.slam(566, 1.0, 2)
    p.riff([(56.6, "X.m.X-", (0, 1))], 80, 1.0)
    p.riff([(58, "XmmXmmXm", (0, 1, 0)), (60, "X-", (6,)), (60.6, "X.....X.mmX.mm", (0, 1, 3))], 81, 1.0)
    for i in range(12):  # the wheels over the joints of the track
        b = 58 + i * 0.5
        if abs(b - 60.5) > 0.3:
            p.hit("metal", b + (0.0 if i % 2 else 0.04), f"iron:{(1, 0, 2)[i % 3]}", 0.75 if i % 2 == 0 else 0.45, 0.35 + 0.3 * (i % 2))
            p.hit("kit", b, "kick", 0.9)
    for b in (59, 62, 63):
        p.hit("kit", b, "snare", 0.95)
    p.slam(606, 1.0, 1, big=True)
    p.hit("boom", 60.6, "gong", 1.0, 0.5, exact=True)
    p.line("brass", "trombones", [(58, 1.4, 0), (59.4, 1.0, 1), (60.6, 1.7, 0), (62.3, 1.7, 1)], 36, 1.0, 82)
    p.line("brass", "trombones", [(60.6, 1.7, 7), (62.3, 1.7, 6)], 36, 1.0, 83)
    p.line("brass", "horns", [(60.6, 1.7, 1), (62.3, 1.6, 0)], 60, 0.95, 84)
    for i, n in enumerate((0, 7, 13)):
        p.line("organ", "organ", [(60.6, 1.7, n), (62.3, 1.6, n - 1)], 48, 0.9, 85 + i)
    p.line("low", "tuba", [(58, 2.4, 0), (60.6, 3.3, 0)], 24, 0.95, 88)
    ostinato(p, 58, 6, (0, 1, 3), 89, 0.85, ("cellos",), (48,), (3, 3, 2))


def bird(p):
    """Frames 640 to 720: rain, a searchlight, and rockets walking after us."""
    steps = (0, 1, 3, 5)
    for bar, n in enumerate(steps):
        ostinato(p, 64 + bar * 2, 1.92, (n, n + 6, n + 1), 100 + bar, 0.6 + 0.1 * bar, ("violins", "violas"), (72, 60), (3, 3, 2))
    p.line("strings", "violins", [(64.5, 1.6, 12), (66.1, 1.9, 13), (68, 2, 15), (70, 1.9, 18)], 72, 0.72, 104, style="tremolo", swell=0.4)
    p.line("brass", "trombones", [(64, 2, 0, 0.6), (66, 2, 1, 0.7), (68, 2, 3, 0.85), (70, 1.9, 6)], 36, 0.95, 105)
    p.line("brass", "horns", [(65, 2, 7, 0.6), (67, 2, 8, 0.75), (69, 1.4, 10, 0.9), (70.4, 1.5, 13)], 48, 0.95, 106)
    p.line("choir", "women", [(66.5, 2.5, 13, 0.7), (69, 2.9, 18)], 60, 0.8, 107)
    p.riff([(64, "m.mmm.mmm.mmm.mm", (0,)), (68, "X.mmX.mmX.mmX...", (3, 5, 6, 6))], 108, 0.75)
    for i in range(31):
        b = 64 + i / 4
        if min(abs(b * 10 - f) for f in (660, 676, 692, 706)) < 2:
            continue  # room for the rockets
        p.hit("toms", b, f"tom:{(62, 78, 62, 104, 62, 78, 130, 104)[i % 8]}", 0.42 + i * 0.015 + 0.15 * (i % 4 == 0), 0.3 + 0.06 * (i % 8))
    for f, v in ((660, 0.75), (676, 0.8), (692, 0.9), (706, 1.0)):
        p.hit("boom", f / 10, "boom", v, exact=True)
        p.hit("kit", f / 10, "cymbal:crash", v * 0.8, 0.25 if f % 4 else 0.75, exact=True)
    for i in range(8):
        p.hit("kit", 71 + i / 8, "snare", 0.4 + 0.07 * i)


def standoff(p):
    """Frames 720 to 800: armed. It stops, and says it again."""
    p.slam(726, 1.0, 1, big=True)
    p.riff([(72, "XX", (6, 5)), (72.6, "X...mX-", (0, 0))], 110, 1.0)
    p.line("brass", "trombones", [(72.6, 1.3, 0)], 36, 1.0, 111)
    p.hit("kit", 73.6, "kick", 0.9)
    p.hit("kit", 73.6, "snare", 1.0)
    p.line("low", "basses", [(74.6, 3.2, 0)], 24, 0.3, 112, swell=0.5)
    a, b = 770 / FPS, 780 / FPS
    notes = [(a, b - a - 0.06, C, 0.8), (b, 0.62, C + 10, 0.99)]
    p.s.play("deep", "phrase", [(t + 0.045, d, m, v) for t, d, m, v in notes], "trombones", 113, gain=0.5)  # brass speaks early
    p.s.play("deep", "phrase", [(t, d, m - 12 if m > C else m, v) for t, d, m, v in notes[:1]], "tuba", 114, gain=0.5)
    p.s.play("deep", "clean_guitar", [(t, d, m, 0.9) for t, d, m, _ in notes for _ in (0, 1)], 115, gain=0.45)
    p.s.play("deep", "piano", [(t, d, m, 0.8) for t, d, m, _ in notes], 116, gain=0.6)


# The call grows a tail: this is what the band sings. `(beat, beats, note)`.
SONG = [(0, 1, 0), (1, 1.75, 10), (2.75, 0.5, 8), (3.25, 0.75, 7), (4, 1.5, 5), (5.5, 0.5, 7), (6, 1.8, 3)]
REPLY = [(0, 1, 0), (1, 1.75, 10), (2.75, 0.75, 12), (3.5, 0.5, 10), (4, 1.0, 8), (5, 1.0, 7), (6, 1.8, 2)]


def moved(tune, start, stop=99.0):
    return [(start + b, min(d, stop - b), n) for b, d, n in tune if b < stop]


def fight(p):
    """Frames 800 to 955: the band, whole, with the call for a tune."""
    p.slam(800, 1.0, 0, big=True)
    bars = [
        (80, "XmmmX.X.mmXmmmX.", (0, 0, 10, 0, 7)), (84, "X.mmXmX.m-", (-4, -4, -2)), (86.7, "X.X.X", (5, 3, 1)),
    ]  # fmt: skip
    p.riff(bars + [(88, "XmX-", (0, 6))], 120)
    p.groove(80, 4, "x.xxx.x.xxx.x.xx", "open", fill=False)
    p.groove(84, 4, "x.xxxxx.x.xxx.x.", "open", fill=False)
    p.hit("toms", 87.5, "tom:104", 0.9, 0.4)
    p.hit("toms", 87.75, "tom:78", 0.95, 0.6)
    song(p, SONG, 80, 121, 8.3)
    for f in (815, 841, 867):  # her cannon: the band only leans on it
        p.hit("boom", f / 10, "boom", 0.8, exact=True)
        p.hit("kit", f / 10, "cymbal:crash", 0.8, 0.7, exact=True)
    p.hit("kit", 88.5, "snare", 1.0, exact=True)
    p.slam(889, 1.0, 1, big=True)
    # The storm comes down.
    p.riff([(88.9, "X.....X...mmX...", (0, -2, -4))], 125, 1.0)
    p.line("strings", "violins", [(88.9 + i * 0.5, 0.52, n) for i, n in enumerate((18, 17, 15, 13, 12, 10, 8, 7))], 72, 0.9, 126)
    p.line("brass", "trombones", [(88.9, 1.5, 0), (90.4, 1.2, -2), (91.6, 1.4, -4)], 48, 1.0, 127)
    for b, name, v in ((89.9, "snare", 1.0), (90.4, "kick", 0.9), (91.4, "kick", 0.8), (91.9, "snare", 1.0), (92.4, "kick", 0.9), (92.65, "kick", 0.8)):
        p.hit("kit", b, name, v)
    for b in (89.9, 90.9, 91.9):
        p.hit("kit", b, "cymbal:china", 0.7, 0.75)
    # The run at the mound.
    p.riff([(93, "mmmmmmmmXX", (3, 5))], 128, 1.0)
    p.line("brass", "horns", [(93, 1, 0), (94, 1.45, 10)], 60, 1.0, 129)
    p.line("strings", "violins", [(93, 1, 12), (94, 1.4, 14)], 72, 0.9, 130, style="tremolo", swell=0.3)
    for i in range(10):
        p.hit("kit", 93 + i / 4, "snare", 0.5 + 0.05 * i)
        p.hit("kit", 93 + i / 4, "kick", 0.85)


def song(p, tune, start, seed, stop=99.0, octave=60, brass=True):
    """The tune on two guitars, horns under them."""
    notes = [(when(b), when(b + d) - when(b), octave + n, p.soft(0.88, 0.04)) for b, d, n in moved(tune, start, stop)]
    p.s.play("lead", "lead_guitar", notes, 0)
    under = {0: 7, 10: 3, 8: 0, 7: 3, 5: 8, 3: 7, 12: 3, 2: 7}  # a second voice below
    p.s.play("lead", "lead_guitar", [(t, d, m - 12 + under[(m - octave)] if under[(m - octave)] > m - octave else octave + under[m - octave], v) for t, d, m, v in notes], 1, gain=0.5)
    if brass:
        p.line("brass", "horns", moved(tune, start, stop), octave - 12, 0.9, seed)


def leap(p):
    """Frames 955 to 1080: off the ground, and time forgets to run."""
    p.hit("boom", 95.5, "boom", 1.0, exact=True)
    p.hit("kit", 95.5, "cymbal:crash", 1.0, 0.4, exact=True)
    air = [(95.5, 1.4, 0), (96.9, 2.6, 10), (99.5, 0.9, 12), (100.4, 0.8, 10), (101.2, 1.8, 8), (103, 1.6, 7)]
    song(p, [(b - 95.5, d, n) for b, d, n in air], 95.5, 140, brass=False)
    p.line("strings", "violins", air, 72, 0.85, 141)
    p.line("choir", "women", air, 60, 0.75, 142)
    for i, line in enumerate((((95.5, 4, 8), (99.5, 2.6, 7), (102.1, 2.5, 5)), ((95.5, 4, 3), (99.5, 2.6, 2), (102.1, 2.5, 2)), ((95.5, 4, 0), (99.5, 2.6, -2), (102.1, 2.5, -1)))):
        p.line("pad", "violas", line, 60, 0.7, 143 + i, swell=0.3)
        p.line("choir", "men", line, 48, 0.6, 146 + i)
    p.line("low", "basses", [(95.5, 4, 8), (99.5, 2.6, 3), (102.1, 2.5, 7)], 24, 0.85, 149)
    p.line("low", "cellos", [(95.5, 4, 8), (99.5, 2.6, 3), (102.1, 2.5, 7)], 36, 0.7, 150)
    for b, v in ((97.6, 0.6), (99.5, 0.65), (101.6, 0.6), (103.4, 0.7)):
        p.hit("boom", b, "boom", v)
    for b, v in ((96.5, 0.4), (97.5, 0.5), (98.4, 0.4), (99.5, 0.6), (100.6, 0.45), (101.6, 0.5), (102.6, 0.55)):
        p.hit("kit", b, "cymbal:ride", v, 0.65)
    # Time comes back, and then the ground does.
    for i in range(5):
        p.hit("toms", 104.75 + i * 0.25, f"tom:{(130, 104, 104, 78, 62)[i]}", 0.75 + 0.05 * i, 0.3 + 0.1 * i)
    p.riff([(104.75, "mmmmm-", (7,))], 151, 0.9)
    p.slam(1062, 1.0, 1, big=True)
    p.riff([(106.2, "X.mX.X-", (0, 10, 7))], 152, 1.0)
    for b, name in ((106.95, "kick"), (107.2, "snare"), (107.45, "kick"), (107.6, "snare"), (107.8, "snare")):
        p.hit("kit", b, name, 0.95)


def sea(p):
    """Frames 1080 to 1171: the road goes on where the land does not, until a wave takes it."""
    p.riff([(108, "X..mmmX..mmmX.mm", (-4, 3, -2)), (112, "X..mmmX..mXXX...", (0, 5, 3, 5, 7))], 160, 0.95)
    p.groove(108, 4, "x..xx.x..xx.x.x.", "ride")
    p.groove(112, 3.5, "x..xx.x..xx.xxx.", "ride", fill=False)
    tune = [(108, 1, 0), (109, 1.8, 10), (111, 0.5, 8), (111.5, 0.5, 10), (112, 1.5, 12), (113.5, 0.5, 10), (114, 0.5, 8), (114.5, 1.1, 7)]
    p.line("strings", "violins", tune, 72, 0.92, 161)
    p.line("strings", "violins", tune, 60, 0.85, 162)
    p.line("brass", "horns", [(108, 1.9, 8), (110, 1.9, 10), (112, 1.9, 12), (114, 1.6, 14)], 48, 0.9, 163)
    ostinato(p, 108, 7.5, (0, 7, 3, 10), 164, 0.75, ("violas", "cellos"), (60, 48))
    p.hit("boom", 111.3, "boom", 0.9, exact=True)
    p.hit("kit", 111.3, "cymbal:crash", 0.85, 0.7, exact=True)
    p.slam(1156, 1.0, 0, big=True)
    p.s.add("choir", 1171 / FPS - 1.3, "inhale", "women", [(0.0, 0.5, m, 0.8) for m in (72, 75, 82)], 1.3, 165, gain=1.2)


def spires(p):
    """Frames 1171 to 1320: the same two notes, and a chord under them that
    nobody expected."""
    o = 117.1
    p.hit("boom", o, "slam", 0.9, exact=True)
    p.hit("kit", o, "cymbal:crash", 0.95, 0.35, exact=True)
    p.hit("timpani", o, "timpani:4", 0.9, 0.6, exact=True)
    tune = [(o, 1.05, 0), (o + 1.05, 2.9, 10), (o + 4, 1.3, 7), (o + 5.3, 0.7, 3), (o + 6, 1.9, 5), (o + 8, 1.1, 0), (o + 9.1, 2.8, 9), (o + 12, 2.6, 8)]
    p.line("strings", "violins", tune, 84, 0.86, 170, swell=0.25)
    p.line("strings", "violins", tune, 72, 0.9, 171, swell=0.25)
    p.line("choir", "women", tune, 72, 0.85, 172)
    first = [n for n in tune if n[0] < o + 8]
    p.s.play("lead", "lead_guitar", [(when(b), when(b + d) - when(b), 60 + n, 0.8) for b, d, n in first], 2, gain=0.6)
    p.line("brass", "horns", [(o + 0.5, 1.5, 3), (o + 2, 1.95, 7), (o + 4, 3.8, 10), (o + 8, 2, 9), (o + 10, 1.9, 12)], 48, 0.75, 173, swell=0.3)
    # A flat, E flat, F with its bright third, D flat.
    chords = ((o, 4, 8, (0, 3, 7)), (o + 4, 4, 3, (-2, 3, 7)), (o + 8, 4, 5, (-3, 0, 5)), (o + 12, 2.8, 1, (-4, 0, 5)))
    for v in range(3):
        line = [(b, d, n[v], 1 - 0.13 * i) for i, (b, d, _, n) in enumerate(chords)]
        p.line("choir", "men", line, 60, 0.75, 174 + v)
        p.line("strings", "violas", line, 60, 0.8, 177 + v, swell=0.25)
        p.line("organ", "organ", line, 60, 0.8, 180 + v)
    roots = [(b, d, n, 1 - 0.15 * i) for i, (b, d, n, _) in enumerate(chords)]
    p.line("low", "basses", roots, 24, 0.95, 183)
    p.line("low", "cellos", roots, 36, 0.9, 184)
    p.line("low", "tuba", roots[:3], 24, 0.85, 185)
    p.line("organ", "organ", roots, 36, 0.85, 186)
    guitar = [(when(b), sec(d) * 0.97, (m, m + 7, m + 12), 0.9, False) for b, d, m in ((o, 2, C + 8), (o + 2, 2, C + 8), (o + 4, 2, C + 3), (o + 6, 2, C + 3))]
    p.s.play("guitars", "rhythm_guitars", guitar, 187, gain=0.75, tail=2.5)
    p.s.play("bass", "bass_guitar", [(t, d, n[0] - 12, 0.85) for t, d, n, _, _ in guitar], gain=0.9)
    for i in range(4):  # half as fast as the road was, and lighter each time
        b = o + 2 * i
        p.hit("kit", b, "kick", 1.0 - 0.09 * i)
        p.hit("kit", b + 0.98, "snare", 1.0 - 0.13 * i)
        p.hit("kit", b + 1.5, "kick", 0.6 - 0.05 * i)
        p.hit("kit", b + 0.02, "cymbal:crash" if i % 2 == 0 else "cymbal:ride", 0.8 - 0.12 * i, 0.6)
    p.hit("boom", o + 4, "boom", 0.7)
    p.hit("boom", o + 8, "boom", 0.5)
    sparks = []
    for i, (b, d, _, n) in enumerate(chords[1:]):
        for k in range(int(d * 2)):
            sparks.append((when(b + k / 2), 1.4, 72 + (*n, n[1] + 12)[(k * 3 + i) % 4], p.soft(0.42 - 0.07 * i, 0.06)))
    p.s.play("clean", "clean_guitar", sparks, 188)


def pier(p):
    """Frames 1320 to 1480: the road ends. Four lanterns, four voices of one
    chord, each gone with its light. Then the reply."""
    p.line("pad", "violas", [(131, 3.8, 8)], 60, 0.26, 190, swell=0.7)
    call(p, "near", (135.6, 136.6), 60, 0.5, 2.2)
    for i, (f, n) in enumerate(((1396, 27), (1406, 22), (1416, 15), (1426, 8))):
        p.s.play("pad", "phrase", [(1372 / FPS, (f - 1372) / FPS, 48 + n, 0.4)], "violins" if n > 12 else "violas", 191 + i, swell=0.3)
        p.s.play("near", "piano", [(f / FPS, 0.5, 48 - (0, 2, 4, 5)[i], 0.32)], 195 + i, gain=0.6)
    a, b, end = 1440 / FPS, 1456 / FPS, 1481 / FPS
    for who, octave, gain in (("tuba", 24, 1.0), ("trombones", 36, 0.8), ("basses", 24, 1.0), ("organ", 36, 0.8), ("organ", 24, 1.0), ("cellos", 36, 0.6), ("men", 36, 0.7), ("horns", 48, 0.4)):
        p.s.play("deep", "phrase", [(a, b - a, octave, 1.0), (b, end - b, octave + 10, 1.0)], who, 200, gain=gain, swell=0.05)
    p.s.play("deep", "bass_guitar", [(a, b - a, 24, 0.95), (b, end - b, 34, 0.95)], gain=0.7)
    for f, v in ((1440, 1.0), (1456, 1.0)):
        p.hit("boom", f / 10, "slam", v, exact=True)
        p.hit("boom", f / 10, "gong", v * 0.7, exact=True)
    p.s.add("texture", a + 0.1, "tape", "metal_ heavy creaks_ shipwreck_ submarine deformation under pressure 07.wav", 1.7, ratio=0.7, fade_in=0.3, fade_out=0.4, gain=0.8)


def title(p):
    """Frames 1480 to 1600: one blow, the call once more, and the sea takes it."""
    p.slam(1480, 1.0, 1, big=True)
    p.hit("kit", 148, "snare", 1.0, exact=True)
    p.hit("timpani", 148, "timpani:4", 1.0, 0.6, exact=True)
    p.riff([(148, "X.......--------", (0,)), (152, "X...X...........", (8, 0))], 210)
    say = [(150, 1, 0), (151, 1, 10), (152, 1, 7), (153, 3.6, 0, 1.0)]
    for who, octave, track in (("horns", 48, "brass"), ("trombones", 36, "brass"), ("violins", 72, "strings"), ("violas", 60, "strings"), ("women", 60, "choir"), ("men", 48, "choir")):
        p.line(track, who, [(148, 1.9, 0), *say], octave, 0.95, 211)
    p.line("low", "basses", [(148, 3.9, 0), (152, 1, 8), (153, 3.4, 0)], 24, 0.95, 212)
    p.line("low", "tuba", [(148, 3.9, 0), (152, 1, 8), (153, 3.4, 0)], 24, 0.95, 213)
    for b, v in ((151, 0.7), (152, 0.9), (153, 1.0)):
        p.hit("kit", b, "kick", v)
        p.hit("timpani", b, "timpani:4", v, 0.6)
    p.hit("kit", 153, "cymbal:crash", 0.95, 0.4)
    p.hit("boom", 153, "boom", 1.0)
    for i in range(3):
        p.hit("toms", 152.25 + i / 4, f"tom:{(104, 78, 62)[i]}", 0.8, 0.35 + 0.15 * i)


def shape(stems):
    """The rise and fall of the whole mix, and the wave closing over it."""
    f = np.arange(len(stems["theme"])) / R * FPS
    ride = db(np.interp(f, [a for a, _ in RIDE], [g for _, g in RIDE]))
    under = np.interp(f, (1159, 1164, 1167, 1171), (0, 0.9, 0.9, 0))[:, None]
    end = np.interp(f / FPS, (LENGTH - 1.2, LENGTH), (1, 0))
    dive = lambda k, x: x if k == "atmosphere" else x * (1 - under) + low(x, 350) * under  # noqa: E731
    return {k: dive(k, x) * (ride * end)[:, None] for k, x in stems.items()}


SCENES = (("hunted", 0), ("hide", 160), ("the call", 240), ("ghost", 320), ("the gun", 406), ("knight", 480), ("dragon", 560), ("bird", 640), ("cannon", 720), ("standoff", 740), ("fight", 800), ("leap", 955), ("sea road", 1080), ("spires", 1171), ("pier", 1320), ("answer", 1440), ("title", 1480))


def cues():
    lines = [{"line": n, "frame": f, "start": round(f / FPS, 4), "length": round((g - f) / FPS, 4)} for (n, f), g in zip(SCENES, [f for _, f in SCENES[1:]] + [LENGTH * FPS])]
    return {
        "length": round(LENGTH, 3), "frames": FRAMES, "tempo": 144, "metre": "4/4", "fps": FPS, "frames_a_beat": 10, "frames_a_bar": 40, "first_bar": 0,
        "lines": lines, "hits": list(HITS),
        "call": {"far": [256, 266], "near": [290, 300], "knight": [526, 536], "standoff": [770, 780], "fight": [800, 810], "leap": [955, 969], "spires": [1171, 1182], "pier": [1356, 1366], "answer": [1440, 1456], "title": [1500, 1510]},
        "silences": [[784, 800], [1380, 1395], [1430, 1440]],
    }  # fmt: skip
