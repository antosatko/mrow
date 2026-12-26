"""The tunes, harmony and bar grid of the trailer score, and where each line of the story falls."""

FPS = 24
BEAT = 13 / FPS  # 13 frames, 110.77 to the minute
BAR = 4 * BEAT  # 12/8: twelve quavers, 52 frames
Q = BEAT / 3
ORIGIN = 0.5  # the picture's first 12 frames, before bar 0
BARS = 42
LENGTH = ORIGIN + BARS * BAR
SPIRES = 32  # the bar on which the Spires open

# Half tones from B, quavers. The hero dips a fourth and leaps past where it
# stood; it ends on the second step, as a question.
THEME = [
    [(0, 2), (-5, 1), (3, 3), (2, 2), (0, 1), (7, 3)],
    [(9, 2), (7, 1), (5, 3), (7, 6)],
    [(0, 2), (-5, 1), (3, 3), (2, 2), (0, 1), (10, 3)],
    [(9, 3), (7, 3), (2, 6)],
]
ANSWER = [
    [(12, 2), (7, 1), (15, 3), (14, 2), (12, 1), (10, 3)],
    [(9, 2), (10, 1), (12, 3), (7, 6)],
]
# The clue: up a tritone, and back to half a step below where it began.
CLUE = (7, 13, 6)

# Chord: bass, then the notes above it, in half tones from B.
CHORDS = {
    "Bm": (0, (0, 7, 15)), "E": (-7, (5, 9, 12)), "D": (3, (3, 7, 10)), "A": (-2, (-2, 7, 14)),
    "G": (-4, (0, 7, 15)), "F#": (-5, (-5, 2, 7)), "C": (1, (1, 8, 13)), "Fdim": (-6, (1, 6, 12)),
}  # fmt: skip

LINES = [
    ("Once upon a time, the cars woke up.", 0),
    ("Nobody knows why.", 4),
    ("One of them drove off to find out.", 6),
    ("It met a ghost.", 10),
    ("So it found a gun.", 13),
    ("It met an old knight, half blind. His squire.", 15),
    ("A dragon.", 18),
    ("And a bird the size of a storm.", 21),
    ("That was the end of manners.", 24),
    ("And where the land ended, the road did not.", SPIRES - 100 / 52),
    ("Something out there was waiting.", 36),
    ("The end is up to you.", 39),
]
CLUES = [(3, 6), (5, 0), (9, 6), (12, 0), (17, 6), (20, 6), (22, 6), (35, 9), (36, 6), (37, 0), (37, 6), (38, 0), (38, 3), (38, 6)]


def at(bar, quaver=0.0):
    return ORIGIN + bar * BAR + quaver * Q


def sung(bars, bar, octave=71, vel=0.7, start=0.0, hold=1.0):
    """A tune as `(time, seconds, midi, velocity)` from quaver `start` of `bar`.
    The highest and longest notes lean in a little."""
    out = []
    for i, notes in enumerate(bars):
        q = start
        for step, n in notes:
            lean = 0.06 * (n >= 3) + 0.05 * (step >= 9) - 0.07 * (n == 1)
            out.append((at(bar + i, q), n * Q * hold, octave + step, min(1, vel + lean)))
            q += n
    return out
