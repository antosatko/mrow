"""The score of the Spires, played on recordings: drums, a double bass, a
choir, a rubbed glass and slow drones. All in D minor, but for the choir, at
96 beats a minute, in loops of whole bars, so that `audio/score.rs` can lay them over each
other in any combination."""

import numpy as np

from .effects import DULL, loop
from .kit import RATE as R
from .kit import attack, band, cut, ending, held, ring_mix, side, space, wide

BAR = 2.5
STEP = BAR / 16
BARS = 8
# The root under each bar, in half tones from D, and the cello's chord: D
# minor, G minor or A minor.
ROOTS = [0, 0, -4, -4, -7, -7, -5, -5]
CHORDS = [0, 0, 5, 5, 5, 5, -5, -5]
# The choir sings no chord but a crowd of notes, which climbs.
CLIMB = [0, 0, 1, 1, 3, 3, 4, 4]
DULL |= {f"score-{name}" for name in ("bed", "pulse", "voices")}

# What brings the bass (a C), and the cello (a whole E flat minor chord), to D.
BASS_D = 73.42 / 64.7
CELLO_D = 2 ** (-1.2 / 12)

BIG = "03 Hit Big Drum"
TOM = "Impact_Drum Hit"
SNAP = "TextureThunderDrum"
BASS = "INSTRU STRING Double Bass_ Hit"
SCREECH = "INSTRU STRING Double Bass_ Screech"
CELLO = "sick6_stinger_cellone"
CHOIR = "Church Choir"
GLASS = "Crystal_ Glass_ Huge"
RISE = "Bluezone-BC0212-rise"
CYMBAL = "EFX SD Cymbal"


def semis(k):
    return 2 ** (k / 12)


def at(bar, step):
    return (bar * 16 + step) * STEP


def panned(where):
    """How loud a sound `where` (-1 left to 1 right) is in this ear."""
    return np.cos((where + 1) * np.pi / 4 - (np.pi / 2 if side() else 0))


class Hand:
    """Never strikes twice quite alike."""

    def __init__(self, seed):
        self.rng = np.random.default_rng(seed)

    def hit(self, name, when, gain, rate, where=0.0, length=3.0, low=None, high=None, start=0.0):
        rate *= self.rng.uniform(0.985, 1.015)
        when += self.rng.uniform(0, 0.009)
        gain *= self.rng.uniform(0.86, 1.0) * panned(where)
        return cut(name, start, length * rate, rate, low, high, fade=length * 0.6), when, gain


def held_note(name, start, length, seconds, rate, **more):
    """A held sound that swells and goes."""
    note = held(name, start, length, seconds, rate, **more)
    return ending(note * attack(np.arange(len(note)) / R, seconds * 0.4), seconds * 0.5)


# --- the place's own music
def bed():
    long = 2 * BARS * BAR
    parts = []
    # Two drones, each laid over itself so that it never ends.
    for k in range(4):
        start = 4 + 11 * k + 5 * side()
        piece = cut("Atmospheric Drone", start, 9, 0.5, 50, 1300, fade=7, rise=7)
        parts.append((piece, k * long / 4, 0.8))
        piece = cut("Drone_Resonant", 3 + 13 * k + 3 * side(), 13, 0.667, 40, 1500, fade=6, rise=6)
        parts.append((piece, k * long / 4 + 5, 0.55))
        piece = cut("Abnormal_Experimental", 2 + 12 * k + side(), 12, 1.122, 35, 420, fade=5, rise=5)
        parts.append((piece, k * long / 4 + 2, 0.4))
    # Now and then the glass: D, A, F, far away.
    for when, half, gain, where in [(3, -10, 0.16, -0.6), (13, -3, 0.12, 0.6), (23, -7, 0.13, -0.3), (32, -10, 0.12, 0.5)]:
        rate = 293.66 / 258.4 * semis(half + 10 - 12)
        note = cut(GLASS, 3 + when / 4, 8 * rate, rate, fade=4, rise=3.5)
        parts.append((note, when, gain * panned(where)))
    return space(ring_mix(long, *parts), 5, 0.45, 2200, tail=False)


# --- something is out there
def pulse():
    hand = Hand(3)
    parts = []
    for bar in range(BARS):
        parts.append(hand.hit(BIG, at(bar, 0), 1.0, 1.1, 0, 1.6, high=240))
        parts.append(hand.hit(BIG, at(bar, 3), 0.6, 1.2, 0, 1.4, high=240))
        root = semis(ROOTS[bar]) * BASS_D
        parts.append(hand.hit(BASS, at(bar, 0), 0.5, root * 0.5, -0.2, 2.2, high=700))
        if bar % 2:
            parts.append(hand.hit(BASS, at(bar, 10), 0.3, root, 0.3, 1.4, high=900))
            parts.append(hand.hit(BASS, at(bar, 12), 0.22, root * semis(1), 0.4, 1.4, high=900))
    screech = cut(SCREECH, 0.2, 1.2, 0.5, 150, 1500, fade=1.6, rise=0.6)
    parts.append((screech, at(6, 8), 0.12 * panned(0.7)))
    return space(ring_mix(BARS * BAR, *parts), 3.5, 0.3, 1800, tail=False)


# --- the ships
def drums():
    hand = Hand(5)
    parts = []
    for bar in range(BARS):
        fill = bar % 4 == 3
        for step, gain in [(0, 1), (6, 0.8), (10, 0.9)] + ([(13, 0.7)] if fill else []):
            parts.append(hand.hit(BIG, at(bar, step), gain, 1.35, 0, 0.75, low=38))
            parts.append(hand.hit(TOM, at(bar, step), gain * 0.8, 1.15, 0.1, 0.7, low=45))
        # The rolling hands on top, from left to right.
        rolling = {2: 0.35, 3: 0.55, 5: 0.3, 7: 0.5, 8: 0.65, 9: 0.3, 12: 0.6, 14: 0.45, 15: 0.5}
        if fill:
            rolling = {2: 0.35, 3: 0.55, 5: 0.3, 7: 0.5} | {k: 0.4 + 0.07 * (k - 7) for k in range(8, 16)}
        for step, gain in rolling.items():
            tuning = [1.9, 2.3, 1.65][(step + bar) % 3]
            where = [-0.65, 0.6, -0.2][(step + bar) % 3]
            parts.append(hand.hit(TOM, at(bar, step), gain * 0.8, tuning, where, 0.4, low=90))
        # A crack on the backbeat.
        for step in (4, 12):
            parts.append(hand.hit(SNAP, at(bar, step), 0.5, 0.8, 0.25, 0.9, low=250, start=0.38))
            parts.append(hand.hit("Metal_Sheets", at(bar, step), 0.22, 0.8, 0.3, 0.5, low=200))
    parts.append((cut(CYMBAL, 0.1, 2, 0.8, 500, fade=2), at(0, 0), 0.25 * panned(-0.4)))
    parts.append((cut(CYMBAL, 0.1, 2, 0.7, 500, fade=2), at(4, 0), 0.18 * panned(0.4)))
    return space(ring_mix(BARS * BAR, *parts), 1.5, 0.13, 4500, tail=False)


def strings():
    """The bass drives, three and three and two."""
    hand = Hand(7)
    parts = []
    tuned = BASS_D
    for bar, root in enumerate(ROOTS):
        for step in range(16):
            strong = step in (0, 3, 6, 8, 11, 14)
            if not strong and step % 2 == 0 and step not in (2, 10):
                continue
            # A half tone up at the end of a phrase, back down with the bar.
            note = root + (12 if step in (6, 14) else 0) + (1 if bar % 4 == 3 and step > 11 else 0)
            gain = 0.95 if strong else 0.35
            rate = tuned * semis(note)
            parts.append(hand.hit(BASS, at(bar, step), gain, rate, -0.35, 0.42, high=6000))
            if strong:
                parts.append(hand.hit(BASS, at(bar, step), gain * 0.6, rate * 2, 0.35, 0.3, high=7000))
    for bar, gain in [(3, 0.2), (7, 0.32)]:
        scream = cut(SCREECH, 0, None, 1.0 if bar == 7 else 0.749, 180, 7000, fade=0.6)
        parts.append((scream, at(bar, 8), gain * panned(0.5)))
    for bar, half in ((0, 0), (4, -7)):
        rate = CELLO_D * semis(half)
        parts.append((cut(CELLO, 0, 4, rate, 40, 4000, fade=2.5), at(bar, 0), 0.4))
    return space(ring_mix(BARS * BAR, *parts), 1.5, 0.15, 4500, tail=False)


# --- what comes after
def voices():
    parts = []
    for bar in range(0, BARS, 2):
        chord = CLIMB[bar]
        for octave, gain, seed in [(-12, 1, 1), (0, 0.55, 2), (-24, 0.5, 3)]:
            rate = semis(chord + octave)
            note = held_note(CHOIR, 0.08, 0.3, 2 * BAR + 1.2, rate, seed=seed + bar, grain=0.4)
            parts.append((note, at(bar, 0) - 0.3, gain))
        # Shouted on the bar, and pushed before the next.
        for step, gain in [(0, 0.8), (6, 0.45), (16, 0.6), (30, 0.4)]:
            shout = cut(CHOIR, 0, 1.2, semis(chord - 12 if step else chord), 100, 7000, fade=1)
            parts.append((shout, at(bar, step), gain * panned(0.3 if step % 4 else -0.3)))
    return space(ring_mix(BARS * BAR, *parts), 4, 0.45, 4200, tail=False)


def deep():
    """Blows too big for a drum, hulls and stone, and a long horn made of
    bass and cello."""
    hand = Hand(9)
    parts = []
    for bar in range(BARS):
        blows = [(0, 1.0)] + ([(10, 0.7)] if bar % 2 == 0 else [(7, 0.6), (13, 0.8)])
        for step, gain in blows:
            parts.append(hand.hit("CHT2_Cinematic_Hit_096", at(bar, step), gain * 0.4, 1.3, 0, 1.3, low=40, start=2.6))
            parts.append(hand.hit(BIG, at(bar, step), gain, 0.95, 0, 1.2, low=32))
            parts.append(hand.hit("Boom 036", at(bar, step), gain * 0.4, 1.0, 0, 0.9, low=36))
        parts.append(hand.hit("Metal_Sheets", at(bar, 0), 0.5, 0.55, -0.4, 1.4, low=160, high=12000))
        if bar % 2 == 0:
            chord = CHORDS[bar] - 12 if CHORDS[bar] > 0 else CHORDS[bar]
            rate = CELLO_D * semis(chord)
            parts.append((cut(CELLO, 0, 2.6, rate / 2, 35, 4000, fade=1.8), at(bar, 0), 0.95))
            parts.append((cut(CELLO, 0, 3.4, rate, 60, 6000, fade=2.4), at(bar, 0), 0.5))
        else:
            hull = cut("metal_ heavy creaks_ shipwreck_ ship", 2 + bar * 3, 3, 1, 60, 3000, fade=2, rise=0.5)
            parts.append((hull, at(bar, 4), 0.22 * panned(0.6 - bar * 0.2)))
    parts.append((cut("Monster_Roar_Growl", 0, 3, 0.55, 40, 1500, fade=3, rise=0.4), at(4, 0), 0.3))
    # Climbs into the first bar.
    climb = cut(RISE, 8.6, 7, 1, 80, 9000, fade=0.06, rise=5)
    parts.append((climb, at(8, 0) - len(climb) / R, 0.35))
    return space(ring_mix(BARS * BAR, *parts), 2.4, 0.15, 4000, tail=False)


loop("score-bed", -28, lambda: wide(bed))
loop("score-pulse", -26, lambda: wide(pulse))
loop("score-drums", -19, lambda: wide(drums))
loop("score-strings", -22, lambda: wide(strings))
loop("score-voices", -22, lambda: wide(voices))
loop("score-deep", -20, lambda: wide(deep))
