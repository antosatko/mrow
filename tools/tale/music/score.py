"""The trailer score itself: who plays what in every bar of the story."""

import numpy as np
from dsp import R, db, low
from parts import Stage
from sustained import OO as OOH
from theme import ANSWER, BAR, BARS, BEAT, CHORDS, CLUE, CLUES, FPS, LENGTH, LINES, ORIGIN, Q, SPIRES, THEME, at, sung

FOLDER, DESK = "music", {}
# The whole mix, in dB, at quavers of the piece: the quiet stays quiet enough
# for engines, and the two peaks stand above the rest.
RIDE = [
    ((0, 0), 0), ((3, 0), 0), ((4, 0), -1.5), ((5, 11), -1.5), ((6, 0), -1), ((9, 10), -0.5), ((10, 0), -5), ((12, 7), -3), ((12, 10.5), -7),
    ((13, 0), 0), ((14, 11), 0), ((15, 0), -1.5), ((17, 11), -1), ((18, 0), -0.5), ((20, 11), 0), ((21, 0), -4), ((23, 8.5), 1), ((24, 0), 1.6),
    ((31, 6.8), 1.6), ((31, 9), -8), ((31, 11.6), -3), ((32, 0), 0.8), ((35, 10), 0.8), ((36, 5), -5), ((37, 0), -5), ((38, 8.8), 0),
    ((38, 10.2), -9), ((38, 11.9), -14), ((39, 0), 1.4), ((42, 0), 1.4),
]  # fmt: skip
GALLOP = "X.m.mmX.m.mmX.mmX.mmX.mm"  # semiquavers in threes, threes, twos: 3+3+2+2+2
DRIVE = "X.mmmmX.mmmmX.mmX.mmX.mm"
LOW = 35  # the B under the guitars' lowest open string


def voices(names, bar, octave, vel, each=12.0):
    """Chords as separate lines, so that every voice moves smoothly."""
    lines = [[], [], []]
    for i, name in enumerate(names):
        for v, n in enumerate(CHORDS[name][1]):
            lines[v].append((at(bar, i * each), each * Q, octave + n, vel if isinstance(vel, float) else vel[i]))
    return lines


def riff(bar, pattern, roots, vel=0.95, power=True):
    """Guitar events of one bar; `roots` are the notes of its accents."""
    out, k, root = [], -1, 0
    for i, c in enumerate(pattern):
        if c in ".-":  # a dot holds the chord, a dash is silence
            continue
        if c == "X":
            k += 1
            root = roots[k % len(roots)]
            n = len(pattern[i + 1 :]) - len(pattern[i + 1 :].lstrip("."))
            shape = (0, 7, 12) if power else (0,)
            out.append((at(bar, i / 2), (n + 1) * Q / 2 * 0.93, tuple(LOW + root + s for s in shape), vel, False))
        else:
            out.append((at(bar, i / 2), Q / 2 * 0.9, (LOW + min(root, 0),), vel * 0.85, True))
    return out


def follow(events, vel=0.85):
    """The bass under a guitar part."""
    return [(t, d * 1.04, notes[0], vel if not muted else vel * 0.75) for t, d, notes, _, muted in events]


def feet(events):
    return [(t, "kick", 0.95 if not muted else 0.72, 0.5) for t, _, _, _, muted in events]


def compose():
    s = Stage(LENGTH)
    storybook(s)
    ghost_and_gun(s)
    knight(s)
    dragon(s)
    bird(s)
    manners(s)
    spires(s)
    waiting(s)
    title(s)
    clues(s)
    return s


def storybook(s):
    """Bars 0 to 9: one finger on a piano; then it sets off."""
    tune = sung(THEME, 0, 71, 0.42, hold=1.15)
    tune += [(at(b), 11 * Q, m, 0.26) for b, m in ((2, 47), (3, 45), (3, 52))]
    tune += sung([THEME[0][:3]], 4, 71, 0.34, hold=1.6) + [(at(4, 8), 10 * Q, 59, 0.2)]
    s.play("piano", "piano", tune, 1)
    s.play("pad", "phrase", [(at(1), 3 * BAR, 47, 0.22), (at(4), 2 * BAR, 47, 0.2)], "violas", swell=0.7)
    s.play("pad", "phrase", [(at(2), 2 * BAR, 78, 0.16), (at(4), 2 * BAR, 78, 0.16)], "violins", 3, swell=0.8)

    s.play("cello", "phrase", sung(THEME, 6, 59, 0.62), "cello", 5)
    for line in voices(("Bm", "E", "D", "A"), 6, 47, 0.32):
        s.play("pad", "phrase", line, "violas", 6, swell=0.35)
    steps = []
    for i, (root, notes) in enumerate(CHORDS[c] for c in ("Bm", "E", "D", "A")):
        a, b, c = (47 + n for n in notes)
        for q, m in enumerate((47 + root, a, b, c, b, a, a, b, c, c, b, a)):
            steps.append((at(6 + i, q), 2.2 * Q, m, (0.5 if q % 6 == 0 else 0.3) + 0.04 * i))
    s.play("clean", "clean_guitar", steps, 7)
    s.play("piano", "piano", [(at(6 + i), 11 * Q, 35 + CHORDS[c][0] + 12, 0.34) for i, c in enumerate(("Bm", "E", "D", "A"))], 8)
    s.play("boom", "hits", [(at(b, q), "boom", v, 0.5) for b in range(6, 10) for q, v in ((0, 0.42), (6, 0.27))], 9)
    s.play("low", "phrase", [(at(8), BAR, 38, 0.35), (at(9), BAR * 0.95, 33, 0.42)], "basses", 10)


def ghost_and_gun(s):
    """Bars 10 to 14: the tune comes back wrong; then the first shot."""
    s.play("pad", "phrase", [(at(10), 3 * BAR - 3 * Q, 59, 0.42)], "violas", 11, style="tremolo", swell=0.6)
    s.play("pad", "phrase", [(at(10, 6), 1.5 * BAR, 78, 0.3), (at(12), BAR - 3 * Q, 84, 0.45)], "violins", 12, style="tremolo", swell=0.7)
    s.play("pad", "phrase", [(at(11), 2 * BAR - 3 * Q, 77, 0.36)], "violins", 13, style="tremolo", swell=0.7)
    s.play("low", "phrase", [(at(10), BAR, 35, 0.4), (at(11), BAR, 36, 0.5), (at(12), BAR - 3 * Q, 29, 0.62)], "basses", 14)
    s.play("piano", "piano", [(at(10, 3), 4 * Q, 59, 0.4), (at(10, 5), 3 * Q, 54, 0.3), (at(10, 6), 6 * Q, 62, 0.42), (at(11, 6), 3 * Q, 60, 0.4), (at(11, 8), 3 * Q, 54, 0.3), (at(11, 9), 6 * Q, 65, 0.44)], 15)
    s.play("choir", "phrase", [(at(11), 2 * BAR - 4 * Q, 54, 0.3)], "men", 16, vowel=OOH, swell=0.8)
    s.add("texture", at(10, 9), "tape", "INSTRU STRING Double Bass_ Bowed_ Harmonic_ Low_ Slide_ Whale Call 01.wav", 2.6, ratio=0.7, gain=0.5)
    s.add("texture", at(11, 9), "tape", "EFX SD Cymbal MEINL 22 China Bowl Bowed 04 B.wav", 2.4, ratio=0.6, fade_in=0.7, fade_out=0.5, gain=0.4)
    beat = [(at(b, q), "boom", 0.42 + 0.1 * (b - 10) - 0.12 * (q % 6 > 0), 0.5) for b in (10, 11, 12) for q in (0, 1, 6, 7) if (b, q) not in ((12, 7),)]
    s.play("boom", "hits", beat, 17)

    # The first shot stands alone, then the tune is a riff for the first time.
    s.play("boom", "hits", [(at(13), "boom", 0.95, 0.5), (at(14), "boom", 0.8, 0.5)], 18)
    s.play("metal", "hits", [(at(13), "iron:0", 0.9, 0.4), (at(14), "iron:2", 0.6, 0.62)], 19)
    line = [(at(b, q), n * Q * 0.93, (LOW + 12 + m,), v, False) for b, v in ((13, 0.8), (14, 0.95)) for q, n, m in ((3, 2, 0), (5, 1, -5), (6, 3, 3), (9, 2, 2), (11, 1, 0))]
    s.play("guitars", "rhythm_guitars", line, 20, gain=0.55)
    s.play("bass", "bass_guitar", [(t, d, n[0] - 12 if n[0] > 45 else n[0], 0.85) for t, d, n, _, _ in line])
    kit = [(at(13, q), "kick", 0.85, 0.5) for q in (0, 6)] + [(at(14, q), "kick", 0.9, 0.5) for q in (0, 5, 6)]
    kit += [(at(14, q), "snare", v, 0.5) for q, v in ((9, 0.8), (10, 0.45), (10.5, 0.55), (11, 0.7), (11.5, 0.85))]
    s.play("kit", "hits", kit, 21)


def knight(s):
    """Bars 15 to 17: an old soldier's march; brass takes the tune."""
    tune = [THEME[0], THEME[1], [(0, 2), (-5, 1), (3, 3), (2, 6)]]
    s.play("brass", "phrase", sung(tune, 15, 59, 0.66), "horns", 22)
    s.play("brass", "phrase", sung(tune, 15, 47, 0.55), "trombones", 23)
    walk = [(at(b, q), Q * 0.8, 47 + CHORDS[c][0] + (12 if q % 6 == 5 else 0), 0.75 if q % 3 == 0 else 0.5) for b, c in ((15, "Bm"), (16, "E"), (17, "D")) for q in range(12)]
    s.play("spiccato", "phrase", walk, "cellos", 24, style="short")
    s.play("spiccato", "phrase", [(t, d, m - 12, v) for t, d, m, v in walk if v > 0.6], "basses", 25, style="short")
    drum = [(at(b, q), f"tom:{f}", v, p) for b in (15, 16, 17) for q, f, v, p in ((0, 62, 0.8, 0.45), (3, 62, 0.5, 0.45), (5, 84, 0.5, 0.65), (6, 62, 0.7, 0.45), (9, 62, 0.5, 0.45), (10, 84, 0.45, 0.65), (11, 84, 0.6, 0.65))]
    s.play("toms", "hits", drum, 26)
    s.play("boom", "hits", [(at(b, q), "boom", v, 0.5) for b in (15, 16, 17) for q, v in ((0, 0.7), (6, 0.5))], 27)
    s.play("metal", "hits", [(at(b, 9), "iron:1", 0.5, 0.7) for b in (15, 16, 17)], 28)
    chugs = [e for b, r in ((15, 0), (16, -7 + 12), (17, 3)) for e in riff(b, "X.....X.....X.....X.....", (r,), 0.6, False)]
    s.play("bass", "bass_guitar", follow(chugs, 0.7))
    s.play("choir", "phrase", [(at(15), BAR, 47, 0.45), (at(16), BAR, 52, 0.5), (at(17), BAR, 50, 0.5)], "men", 29, vowel=OOH)


def dragon(s):
    """Bars 18 to 20: iron on rails. The guitars wake."""
    train = [e for b, r in ((18, (0,)), (19, (0, 1)), (20, (0, 3, -2, 5))) for e in riff(b, "X.mm.mX.mm.mX.mm.mX.mm.m", r, 0.8)]
    s.play("guitars", "rhythm_guitars", train, 30, gain=0.72)
    s.play("bass", "bass_guitar", follow(train))
    s.play("brass", "phrase", [(at(18), 5 * Q, 35, 0.95), (at(18, 6), 5 * Q, 36, 0.9), (at(19), 8 * Q, 35, 0.95), (at(19, 9), 3 * Q, 36, 1.0), (at(20), 5 * Q, 38, 1.0), (at(20, 6), 3 * Q, 33, 1.0), (at(20, 9), 3 * Q, 40, 1.0)], "trombones", 31)
    s.play("brass", "phrase", sung([THEME[2], THEME[0]], 19, 59, 0.78), "horns", 32)
    s.play("strings", "phrase", sung([THEME[2], THEME[0]], 19, 71, 0.6), "violins", 33)
    rails = [(at(b, q), f"iron:{k}", v, p) for b in (18, 19, 20) for q, k, v, p in ((0, 1, 0.9, 0.35), (2, 0, 0.35, 0.7), (3, 1, 0.6, 0.35), (6, 1, 0.8, 0.35), (8, 0, 0.35, 0.7), (9, 2, 0.6, 0.6))]
    s.play("metal", "hits", rails, 34)
    kit = [(at(b, q), "kick", 0.9, 0.5) for b in (18, 19, 20) for q in (0, 3, 6, 9)] + [(at(b, 6), "snare", 0.75, 0.5) for b in (19, 20)]
    kit += [(at(20, 9 + i / 2), "snare", 0.4 + i * 0.08, 0.5) for i in range(6)] + [(at(18), "cymbal:crash", 0.6, 0.5)]
    s.play("kit", "hits", kit, 35)
    s.play("boom", "hits", [(at(b), "boom", 0.8, 0.5) for b in (18, 19, 20)], 36)
    s.add("texture", at(18) - 0.6, "tape", "heavy sheet metal low groan 13.wav", 6.5, start=1.0, ratio=0.9, fade_in=0.3, fade_out=1.5, gain=0.35)


def bird(s):
    """Bars 21 to 23: blades, rising; then a beat of nothing."""
    blades = []
    for b, c in ((21, "Bm"), (22, "C"), (23, "Fdim")):
        a, m, z = CHORDS[c][1]
        stop = 18 if b == 23 else 24
        blades += [(at(b, i / 2), Q * 0.42, 59 + (a, m, z, m)[i % 4], 0.5 + 0.04 * (b - 21) * 3 + (0.18 if i % 4 == 0 else 0)) for i in range(stop)]
    s.play("spiccato", "phrase", blades, "violins", 37, style="short")
    s.play("spiccato", "phrase", [(t, d, m - 12, v) for t, d, m, v in blades], "violas", 38, style="short")
    climb = [(at(21), BAR, 71, 0.5), (at(22), BAR, 73, 0.65), (at(23), 9 * Q, 78, 0.9)]
    s.play("strings", "phrase", climb, "violins", 39, style="tremolo", swell=0.4)
    s.play("brass", "phrase", [(at(21), BAR, 47, 0.6), (at(22), BAR, 48, 0.75), (at(23), 9 * Q, 53, 1.0)], "trombones", 40, swell=0.55)
    s.play("brass", "phrase", [(at(21, 6), BAR, 54, 0.6), (at(22, 6), BAR, 60, 0.75), (at(23, 6), 3 * Q, 65, 1.0)], "horns", 41, swell=0.5)
    s.play("low", "phrase", [(at(21), BAR, 35, 0.6), (at(22), BAR, 36, 0.7), (at(23), 9 * Q, 29, 0.9)], "basses", 42)
    s.play("choir", "phrase", [(at(22), BAR, 72, 0.5), (at(23), 9 * Q, 77, 0.8)], "women", 43, swell=0.6)
    drum = [(at(21 + i // 24, (i % 24) / 2), f"tom:{(62, 62, 84, 62, 84, 110)[i % 6]}", min(1, 0.3 + i / 66 * 0.55 + 0.2 * (i % 6 == 0)), 0.3 + 0.08 * (i % 6)) for i in range(66)]
    s.play("toms", "hits", drum, 44)
    s.play("kit", "hits", [(at(23, i / 2), "snare", 0.3 + i * 0.034, 0.5) for i in range(18)] + [(at(22, q), "kick", 0.8, 0.5) for q in (0, 3, 6, 9)] + [(at(23, q), "kick", 0.9, 0.5) for q in range(9)], 45)
    s.add("texture", at(23, 9) - 5.4, "tape", "Bluezone-BC0212-rise-001.wav", 5.4, start=9.8, fade_in=2.0, fade_out=0.22, gain=0.6)
    s.play("bass", "bass_guitar", [(at(21, q), Q * 0.9, 35, 0.6) for q in range(12)] + [(at(22, q), Q * 0.9, 36, 0.75) for q in range(12)] + [(at(23, q), Q * 0.9, 41, 0.9) for q in range(9)])


def manners(s):
    """Bars 24 to 31: the fight. Two bars of riff, two of drive, the tune over
    it; a stop for the cannon; the wave falls on the ninth quaver of bar 31."""
    roots = {24: (0, 0, 6, 5, 3), 25: (0, 0, 3, 1, -2), 26: (0,), 27: (5,), 28: (0, 0, -2, -2, 3), 29: (-2, -2, 7, 7, 7), 30: (8, 8, 8), 31: (5, 10, 10, 7)}
    part = []
    for b, r in roots.items():
        pattern = GALLOP if b < 26 else DRIVE
        pattern = "X.mmmmX.mm.mX.--X...----" if b == 30 else "X.mmX.mmX.mmX..........." if b == 31 else pattern
        part += riff(b, pattern, r, 0.97)
    s.play("guitars", "rhythm_guitars", part, 46)
    s.play("bass", "bass_guitar", [(t, d, m - 12 if m > 41 else m, v) for t, d, m, v in follow(part, 0.95)])
    tune = sung(THEME, 26, 71, 0.8) + sung([ANSWER[0], ANSWER[1][:3]], 30, 71, 0.9)
    s.play("lead", "lead_guitar", tune, 0)
    third = {0: 3, -5: -2, 3: 7, 2: 5, 7: 10, 9: 14, 5: 9, 10: 14, 12: 15, 15: 19, 14: 17}
    s.play("lead", "lead_guitar", [(t, d, 71 - 12 + third[m - 71], v) for t, d, m, v in tune], 1, gain=0.6)
    s.play("brass", "phrase", [(t, d, m - 12, 0.9) for t, d, m, _ in tune], "horns", 47)
    s.play("brass", "phrase", [(at(b, q), 2.2 * Q, 35 + n + 12, 1.0) for b, q, n in ((24, 0, 0), (24, 6, 6), (24, 8, 5), (24, 10, 3), (25, 0, 0), (25, 6, 3), (25, 8, 1), (25, 10, -2))], "trombones", 48)
    s.play("strings", "phrase", [(t, d, m + 12, 0.85) for t, d, m, _ in tune[-9:]], "violins", 49)

    kit = feet(part)
    kit += [(at(b, 6), "snare", 1.0, 0.5) for b in (24, 25)]
    kit += [(at(b, q), "snare", 1.0, 0.5) for b in range(26, 30) for q in (3, 9)] + [(at(30, 3), "snare", 1.0, 0.5)]
    kit += [(at(25, q), "snare", v, 0.5) for q, v in ((10, 0.7), (10.5, 0.75), (11, 0.85), (11.5, 0.95))]
    kit += [(at(31, i / 2), "snare", 0.55 + i * 0.04, 0.5) for i in range(12)]
    kit += [(at(b), "cymbal:crash", 0.9, p) for b, p in ((24, 0.3), (25, 0.7), (26, 0.3), (28, 0.7), (30, 0.3), (31, 0.6))]
    kit += [(at(b, q), "cymbal:china", 0.65, 0.8) for b in (24, 25) for q in (3, 6, 8, 10)]
    kit += [(at(b, q), "cymbal:open" if q % 3 == 0 else "cymbal:hat", 0.62 if q % 3 == 0 else 0.45, 0.35) for b in (26, 27) for q in range(12)]
    kit += [(at(b, q), "cymbal:ride" if b < 30 else "cymbal:open", 0.7 if q % 3 == 0 else 0.5, 0.68) for b in (28, 29) for q in range(12)]
    s.play("kit", "hits", kit, 50)
    fill = [(at(27, 9 + i / 2), f"tom:{f}", 0.85, p) for i, (f, p) in enumerate(((130, 0.3), (130, 0.3), (104, 0.45), (104, 0.45), (78, 0.65), (78, 0.65)))]
    fill += [(at(29, 9 + i / 2), f"tom:{f}", 0.95, p) for i, (f, p) in enumerate(((130, 0.3), (104, 0.4), (104, 0.4), (78, 0.55), (78, 0.55), (62, 0.7)))]
    s.play("toms", "hits", fill, 51)
    s.play("metal", "hits", [(at(b, 6), "iron:0", 0.8, 0.3) for b in (24, 25)] + [(at(b, 9), "iron:2", 0.55, 0.7) for b in (26, 27, 28, 29)] + [(at(30, 8), "iron:1", 1.0, 0.5)], 52)
    s.play("boom", "hits", [(at(24), "boom", 1.0, 0.5), (at(26), "boom", 0.7, 0.5), (at(30, 8), "boom", 1.0, 0.5)], 53)
    # The wave: everything lands, and the air goes out of the room.
    s.play("boom", "hits", [(at(31, 6), "slam", 1.0, 0.5)], 54)
    s.play("kit", "hits", [(at(31, 6), "cymbal:crash", 1.0, 0.25), (at(31, 6), "cymbal:china", 0.8, 0.8), (at(31, 6), "kick", 1.0, 0.5), (at(31, 6), "snare", 1.0, 0.5)], 55)
    breath = [(0.0, 1.0, m, 0.8) for m in (71, 78, 86)]
    s.add("choir", at(SPIRES) - 2.4, "inhale", "women", breath, 2.4, 56, gain=1.6)


def spires(s):
    """Bars 32 to 35: the hero's tune at its full width, on chords it has not
    had before."""
    b, names = SPIRES, ("G", "E", "Bm", "A")
    s.play("strings", "phrase", sung(THEME, b, 83, 0.95), "violins", 57)
    s.play("strings", "phrase", sung(THEME, b, 71, 0.95), "violins", 58)
    s.play("choir", "phrase", sung(THEME, b, 71, 0.95), "women", 59)
    s.play("lead", "lead_guitar", sung(THEME, b, 71, 0.9), 2, gain=0.8)
    s.play("brass", "phrase", sung([[(7, 6), (10, 6)], [(9, 3), (12, 9)], [(7, 6), (3, 6)], [(5, 3), (2, 9)]], b, 59, 0.85), "horns", 60)
    for i, line in enumerate(voices(names, b, 47, 0.85)):
        s.play("brass", "phrase", line, "trombones", 61 + i, swell=0.25)
        s.play("choir", "phrase", [(t, d, m + (0 if m > 48 else 12), v) for t, d, m, v in line], "men", 64 + i)
        s.play("strings", "phrase", [(t, d, m + 12, v) for t, d, m, v in line], "violas", 67 + i)
    under = [(at(b + i), BAR * 0.98, 35 + CHORDS[c][0] + (12 if CHORDS[c][0] < -5 else 0), 0.95) for i, c in enumerate(names)]
    s.play("low", "phrase", under, "basses", 70)
    s.play("low", "phrase", [(t, d, m + 12, v) for t, d, m, v in under], "cellos", 71)
    s.play("bass", "bass_guitar", [(t + k * 6 * Q, 5.8 * Q, m, 0.9) for t, _, m, _ in under for k in (0, 1)])
    wall = [(t + k * 6 * Q, 5.9 * Q, (m, m + 7, m + 12), 0.95, False) for t, _, m, _ in under for k in (0, 1)]
    s.play("guitars", "rhythm_guitars", wall, 72, gain=0.8, tail=2.0)
    glitter = []
    for i, c in enumerate(names):
        a, m, z = CHORDS[c][1]
        glitter += [(at(b + i, q / 2), Q * 0.45, 71 + (a, m, z, m + 12, z, m)[q % 6], 0.55 + 0.15 * (q % 6 == 0)) for q in range(24)]
    s.play("spiccato", "phrase", glitter, "violins", 73, style="short", gain=0.7)
    for i, line in enumerate(voices(names, b, 59, 0.9)):
        s.play("organ", "phrase", line, "organ", 100 + i, swell=0.05)
    s.play("organ", "phrase", under, "organ", 103, swell=0.05)
    s.play("low", "phrase", under, "tuba", 104)
    s.play("timpani", "hits", [(at(b + i, q), f"timpani:{d}", v, 0.6) for i, d in enumerate((3, 2, 4, 3)) for q, v in ((0, 1.0), (10, 0.5), (11, 0.75))], 105)
    kit = [(at(b + i, q), "kick", v, 0.5) for i in range(4) for q, v in ((0, 1.0), (5, 0.8), (9, 0.85), (11, 0.7))] + [(at(b + i, 6), "snare", 1.0, 0.5) for i in range(4)]
    kit += [(at(b + i, k * 6), "cymbal:crash", 0.95 - 0.25 * k, 0.3 + 0.4 * k) for i in range(4) for k in (0, 1)]
    kit += [(at(b + i, q), "cymbal:ride", 0.6, 0.65) for i in range(4) for q in range(0, 12, 3)]
    s.play("kit", "hits", kit, 74)
    rolls = [(at(b + i, 9 + k / 2), f"tom:{f}", 0.85, p) for i in (1, 3) for k, (f, p) in enumerate(((130, 0.3), (104, 0.4), (104, 0.45), (78, 0.55), (78, 0.6), (62, 0.7)))]
    s.play("toms", "hits", rolls, 75)
    s.play("boom", "hits", [(at(b + i), "boom", 1.0 if i == 0 else 0.8, 0.5) for i in range(4)] + [(at(b), "slam", 0.7, 0.5)], 76)


def waiting(s):
    """Bars 36 to 38: the clue from every side, faster and faster, over a
    floor that will not settle."""
    s.play("low", "phrase", [(at(36), BAR, 35, 0.6), (at(37), BAR, 36, 0.75), (at(38), 9 * Q, 29, 1.0)], "basses", 77, swell=0.5)
    s.play("low", "phrase", [(at(36), 2.75 * BAR, 47, 0.7)], "cellos", 78, style="tremolo", swell=0.8)
    s.play("pad", "phrase", [(at(36, 6), 1.5 * BAR, 84, 0.5), (at(38), 9 * Q, 89, 0.8)], "violins", 79, style="tremolo", swell=0.8)
    s.play("pad", "phrase", [(at(37), 1.75 * BAR, 77, 0.6)], "violins", 80, style="tremolo", swell=0.8)
    s.play("choir", "phrase", [(at(36), BAR, 47, 0.45), (at(37), 1.75 * BAR, 48, 0.8)], "men", 81, vowel=OOH, swell=0.7)
    s.play("choir", "phrase", [(at(37), 1.75 * BAR, 54, 0.75)], "men", 82, vowel=OOH, swell=0.7)
    brass = [(at(37, 6 + i * 2), 2 * Q, 47 + n, 0.6 + 0.1 * i) for i, n in enumerate(CLUE)] + [(at(38, 3 + i * 2), 2 * Q, 47 + n, 0.85 + 0.07 * i) for i, n in enumerate(CLUE)]
    s.play("brass", "phrase", brass, "trombones", 83)
    beat = [(at(b, q), "boom", v, 0.5) for b, q, v in ((36, 0, 0.8), (36, 6, 0.4), (36, 7, 0.5), (37, 0, 0.6), (37, 1, 0.7), (37, 6, 0.65), (37, 7, 0.75), (38, 0, 0.75), (38, 1, 0.8), (38, 3, 0.8), (38, 4, 0.85), (38, 6, 0.9), (38, 7, 0.95), (38, 8, 1.0))]
    s.play("boom", "hits", beat, 84)
    s.add("texture", at(36, 6), "tape", "INSTRU STRING Double Bass_ Bowed_ Harmonic_ Low_ Slide_ Whale Call 01.wav", 3.4, ratio=0.5, gain=0.8)
    s.add("texture", at(38, 9) - 3.6, "tape", "EFX SD Cymbal MEINL 22 China Bowl Bowed 04 B.wav", 3.6, start=0.4, backwards=False, ratio=0.8, fade_in=2.4, fade_out=0.7, gain=0.6)
    s.add("texture", at(37), "tape", "metal_ heavy creaks_ shipwreck_ submarine deformation under pressure 07.wav", 3.6, ratio=0.8, fade_in=0.6, fade_out=0.1, gain=0.6)


def title(s):
    """Bar 39: the tune's first bar as six blows. Then the piano again, one
    finger, and the last note of the tune is not played."""
    b, blows = 39, [(0, 2, 0), (2, 1, -5), (3, 3, 3), (6, 2, 2), (8, 1, 0), (9, 5, 7)]
    wall = [(at(b, q), n * Q * (0.96 if n < 5 else 1), (LOW + m + (12 if m < 0 else 0), LOW + 7 + m + (12 if m < 0 else 0), LOW + 12 + m + (12 if m < 0 else 0)), 1.0, False) for q, n, m in blows]
    s.play("guitars", "rhythm_guitars", wall, 85)
    s.play("bass", "bass_guitar", [(t, d, n[0], 0.95) for t, d, n, _, _ in wall])
    for section, octave, track in (("horns", 59, "brass"), ("trombones", 47, "brass"), ("violins", 83, "strings"), ("violas", 71, "strings"), ("women", 71, "choir"), ("men", 59, "choir"), ("basses", 35, "low")):
        s.play(track, "phrase", [(at(b, q), n * Q, octave + m, 1.0) for q, n, m in blows], section, 86)
    kit = [(at(b, q), n, 1.0, 0.5) for q, _, _ in blows for n in ("kick", "snare")] + [(at(b, q), "cymbal:crash", 0.95, p) for q, p in ((0, 0.3), (3, 0.7), (9, 0.5))]
    s.play("kit", "hits", kit, 87)
    s.play("toms", "hits", [(at(b, q), f"tom:{f}", 0.9, 0.5) for q, f in ((0, 62), (2, 62), (3, 78), (6, 78), (8, 62), (9, 62))], 88)
    s.play("boom", "hits", [(at(b), "slam", 1.0, 0.5), (at(b), "boom", 1.0, 0.5), (at(b, 9), "boom", 1.0, 0.5), (at(b, 9), "slam", 0.6, 0.5)], 89)
    s.play("timpani", "hits", [(at(b, q), "timpani:4", 1.0, 0.6) for q in (0, 3, 9)], 106)
    s.play("low", "phrase", [(at(b, q), n * Q, 35 + m, 1.0) for q, n, m in blows], "tuba", 107)
    s.play("pad", "phrase", [(at(40), 1.6 * BAR, 47, 0.3)], "violas", 90, swell=0.2)
    s.play("piano", "piano", [(at(40, 6), 3.4 * Q, 80, 0.42), (at(40, 9), 9 * Q, 78, 0.36), (at(40, 6), 12 * Q, 47, 0.24)], 91)
    s.add("clue", at(41), "glass", 65, 1.9, gain=0.8)


def clues(s):
    """The clue at its places, on glass; early ones distant, late ones close."""
    for i, (bar, q) in enumerate(CLUES):
        near = bar >= 36
        step = 1.5 if bar == 38 else 2 if near else 3
        # The last time, the title's silence takes its third note.
        tune = list(enumerate(CLUE[:2] if (bar, q) == (38, 6) else CLUE))
        for k, n in tune:
            long = 2.2 if k == 2 and not near else step * Q * 1.5
            s.add("clue", at(bar, q + k * step) - 0.05, "glass", 71 - 12 * (i % 2 == 1 and near) + n, round(long * 1.3, 3), gain=(0.55 if not near else 0.8) * (1, 0.9, 1.05)[k])
        if bar in (5, 12, 35) or near:
            s.play("piano", "piano", [(at(bar, q + k * step), (1.2 if bar == 38 else 5) * Q, 71 + n + (12 if near else 0), 0.3 + 0.12 * near) for k, n in tune], 95 + i)


def shape(stems):
    """The rise and fall of the whole mix, and the dive between the wave and the Spires."""
    t = np.arange(len(stems["theme"])) / R
    ride = db(np.interp(t, [at(*p) for p, _ in RIDE], [g for _, g in RIDE]))
    hit, out = at(31, 6), at(SPIRES)
    drown = np.interp(t, (hit + 0.12, hit + 0.4, out - 0.12, out - 0.01), (0, 0.85, 0.85, 0))[:, None]
    end = np.interp(t, (0, 0.05, LENGTH - 0.9, LENGTH), (0, 1, 1, 0))
    dive = lambda k, x: x if k == "atmosphere" else x * (1 - drown) + low(x, 380) * drown  # noqa: E731
    return {k: dive(k, x) * (ride * end)[:, None] for k, x in stems.items()}


def cues():
    lines = [{"line": text, "bar": round(b, 4), "start": round(at(b), 3), "frame": round(at(b) * FPS)} for text, b in LINES]
    for a, b in zip(lines, [*lines[1:], {"start": round(LENGTH, 3)}]):
        a["length"] = round(b["start"] - a["start"], 3)
    shot = at(LINES[9][1])
    return {
        "length": round(LENGTH, 3), "tempo": round(60 / BEAT, 3), "beat_is": "dotted quarter, 13 frames", "metre": "12/8",
        "fps": FPS, "first_bar": ORIGIN, "beat": round(BEAT, 6), "bar": round(BAR, 6), "quaver": round(Q, 6), "bars": BARS,
        "lines": lines,
        "sea_road": {
            "shot_start": round(shot, 3), "shot_end": round(shot + 6.5, 3),
            "cannon": round(at(30, 8), 3), "wave": round(at(31, 6), 3), "spires_open": round(at(SPIRES), 3),
            "in_shot": {"cannon": round(at(30, 8) - shot, 3), "wave": round(at(31, 6) - shot, 3), "spires_open": round(at(SPIRES) - shot, 3)},
        },
        "accents": {"first_shot": round(at(13), 3), "held_breath": round(at(23, 9), 3), "fight": round(at(24), 3), "tune_over_fight": round(at(26), 3), "silence_before_title": round(at(38, 9), 3), "title_hit": round(at(39), 3), "last_piano": round(at(40, 6), 3)},
        "clues": [round(at(*c), 3) for c in CLUES],
        "bar_starts": [round(at(b), 3) for b in range(BARS + 1)],
    }  # fmt: skip
