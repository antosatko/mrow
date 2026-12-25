"""The music of the swamp's ghost car: one theme, a waltz, in five pieces. It
uses the players and the recordings of `fight_music.py`, and like it runs in
Blender:

    blender -b --factory-startup -P tools/swamp_music.py -- <meeting, fight, broken, hunt or peace>

Notes are counted in half tones from D4. A piece may be followed by a file
name, to build it somewhere else than in `assets/audio/`.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import numpy as np

import fight_music as music
from fight_music import ANVIL, COG, CRASH, SNARE, SOFT, R, Song, kettle, one

# The theme: sixteen bars of three beats, `(half tones, beats)`. Its first
# three notes, F, E and A, are what the ghost's horn says (`swamp_sounds.py`).
THEME = [
    ((15, 2), (14, 1)), ((7, 3),), ((8, 2), (10, 1)), ((7, 3),),
    ((12, 2), (10, 1)), ((3, 2), (5, 1)), ((7, 1), (5, 1), (2, 1)), ((-1, 3),),
    ((15, 2), (14, 1)), ((12, 1), (14, 1), (16, 1)), ((17, 2), (15, 1)), ((13, 2), (12, 1)),
    ((7, 2), (3, 1)), ((5, 1), (2, 1), (-1, 1)), ((0, 3),), ((0, 3),),
]  # fmt: skip
# Under each bar: the bass, and the chord.
Dm, Gm, Bb, F, A, D7, Eb = (0, (0, 3, 7)), (-7, (0, 5, 8)), (-4, (0, 3, 8)), (-9, (-2, 3, 7)), (-5, (-1, 2, 7)), (0, (0, 4, 10)), (1, (1, 5, 8))
UNDER = [Dm, Dm, Gm, Dm, Bb, F, A, A, Dm, D7, Gm, Eb, Dm, A, Dm, Dm]
# The same tune once it is at peace: in D major, with one shadow left in it.
SETTLED = [
    ((16, 2), (14, 1)), ((7, 3),), ((9, 2), (11, 1)), ((7, 3),),
    ((12, 2), (11, 1)), ((4, 2), (5, 1)), ((7, 1), (5, 1), (2, 1)), ((2, 3),),
    ((16, 2), (14, 1)), ((12, 1), (14, 1), (16, 1)), ((17, 2), (16, 1)), ((17, 1), (15, 1), (12, 1)),
    ((7, 2), (4, 1)), ((5, 1), (2, 1), (-1, 1)), ((0, 3),), ((0, 3),),
]  # fmt: skip
D, G, Bm, Fsm, gm = (0, (0, 4, 7)), (-7, (-3, 0, 5)), (-3, (0, 4, 9)), (-8, (-1, 4, 7)), (-7, (-4, 0, 5))
HOME = [D, D, G, D, Bm, Fsm, A, A, D, D7, G, gm, D, A, D, D]
# The horn's call over D minor, E flat and A.
CALLS = ((3, 2, -5), (5, 3, -4), (7, 5, -1))
# Hiccups of an old engine: which of a bar's six quavers fire.
LOPE = (0, 2, 3, 5)


def tune(s, who, bars, notes, start, beat, up, gain, pan, rise=0.1, fall=0.35, off=0.0):
    """A bowed or blown melody that starts at bar `start`."""
    for b, line in enumerate(notes):
        at = (start + b) * bars
        for k, long in line:
            s.sing(who, k + up + off, at, long * beat, gain, pan, rise, fall, 0.35 if long >= 2 else 0.1)
            at += long * beat


def played(s, who, bars, notes, start, beat, up, gain, pan, players=1, held=0.95):
    """The same for players with an attack of their own."""
    for b, line in enumerate(notes):
        at = (start + b) * bars
        for k, long in line:
            s.note(who, k + up, at, long * beat * held, gain, pan, players)
            at += long * beat


def low(r):
    """The bass, within reach of a cello's lowest string."""
    return r - 12 if r < -2 else r - 24


# ---- the meeting and the quest: 84 to the minute, 24 bars, 51 s ----
# A mouth organ, as if from the car's own radio, over a waltz that limps: the bass comes, the third
# beat sometimes does not. A violin takes the tune over and does not quite dare to finish it.
def meeting(name="score-ghost"):
    beat = 60 / 84; bar = 3 * beat; s = Song(24 * bar, loop=True)
    order = [Dm, Eb, Dm, Dm] + UNDER + [Dm, Dm, Eb, A]
    for b, (r, c) in enumerate(order):
        t = b * bar; inner = 4 <= b < 20; second = b >= 12; force = 1.0 if inner else 0.6
        s.sing("cellos", low(r), t, bar, 0.3 * force, -0.15, 0.3, 0.6, 0.3)
        if b % 2 == 0: s.sing("cellos", -24, t, 2 * bar, 0.14, 0.2, 0.8, 0.9)
        # Bows that shiver: only where the ground is unsure.
        if not inner or b in (10, 11, 15, 17):
            for i, k in enumerate(c[:2]): s.note("tremolo", k + 12, t, bar, 0.07, (-0.55, 0.55)[i])
        for i, k in enumerate(c):
            if second: s.sing("violas", k, t, bar, 0.12, (0.5, 0.15, 0.35)[i], 0.4, 0.6, 0.3)
            # A lute picks the second and third beats, not always.
            if b % 4 != 3: s.note("strum short", k + 12, t + beat + 0.02 * i, 0.8, 0.13, -0.45)
            if inner and b % 4 in (0, 2): s.note("strum short", k + 12, t + 2 * beat + 0.025 * i, 0.7, 0.1, -0.45)
        s.hit(one("vsco/bdrum_fff_1"), t, 0.16 * force, 0, 0.8, 1.1)
        if b % 2: s.hit(one("vsco/bdrum_fff_1"), t + 2.55 * beat, 0.09 * force, 0, 0.85, 0.8)
        # Three far lights, high on the lute.
        if b % 4 == 3:
            for i, k in enumerate((c[2] + 12, c[1] + 24, c[0] + 24)): s.note("strum short", k, t + (1 + 0.5 * i) * beat, 1.4, 0.11, (-0.7, 0.1, 0.7)[i])
    tune(s, "harmonica", bar, THEME[:8], 4, beat, 0, 0.36, -0.1, 0.08, 0.3, 0.06)
    tune(s, "solo", bar, THEME[8:], 12, beat, 0, 0.44, 0.12, 0.1, 0.45)
    tune(s, "harmonica", bar, [((0, 3),), ((-2, 3),), ((-4, 3),), ((-4, 3),)], 12, beat, 0, 0.13, -0.35)
    # At the ends the horn's three notes come from far away.
    tune(s, "harmonica", bar, [((3, 2), (2, 1)), ((-5, 3),)], 20, beat, 0, 0.2, 0.5, 0.15, 0.6, -0.08)
    tune(s, "solo", bar, [((3, 2), (2, 1)), ((-5, 3),)], 2, beat, 12, 0.15, 0.55, 0.3, 0.7)
    s.hit(one("groan-1"), 1 * bar, 0.16, -0.6, 1.7); s.hit(one("groan-0"), 21 * bar, 0.14, 0.6, 1.5)
    s.master(name, 0.42, 2.8, -19, 0.15, 0.1)


# ---- the fight: 184 to the minute, 48 bars, 47 s ----
# The waltz at a run, each bar of the tune stretched over two. Its lope is an old engine's.
def riot(s, bar, start, b, r, c, force, theme=True):
    """One bar of the fight's engine room."""
    t = (start + b) * bar; q = bar / 6
    for i in range(6):
        acc = i in LOPE
        s.note("cello", low(r) + 12 if low(r) < -24 else low(r), t + i * q, 0.15, (0.5 if i in (0, 3) else 0.36 if acc else 0.16) * force, -0.25)
        if acc and force > 0.7: s.note("viola", c[i % 3], t + i * q, 0.14, 0.26 * force, 0.35)
        s.hit(one(SOFT[i % 3]), t + i * q, (0.12 if acc else 0.05) * force, 0.25, 0.85, 0.18)
    s.hit(one("vsco/bdrum_fff_1"), t, 0.62 * force, 0, 1.0, 0.7); s.hit(one("vsco/bdrum_fff_1"), t + 3 * q, 0.34 * force, 0, 1.1, 0.5)
    kettle(s, low(r) + 12, t, 0.3 * force)
    s.hit(one(SNARE[b % 4]), t + (4 if b % 2 else 3) * q, 0.2 * force, 0.15, 0.85, 0.3)
    if b % 4 == 2: s.hit(one(COG[b // 4 % 3]), t + 5 * q, 0.14 * force, -0.5, 0.8, 0.4)


def fight_song(tempo=184):
    beat = 60 / tempo; bar = 3 * beat; s = Song(48 * bar, loop=True); order = [Dm] * 4 + [Eb] * 2 + [A] * 2
    for b in range(8): riot(s, bar, 0, b, *order[b], 0.75 + 0.03 * b)
    for b in range(32): riot(s, bar, 8, b, *UNDER[b // 2], 1.0)
    tail = [Dm, Dm, Eb, Eb, Dm, Dm, A, A]
    for b in range(8): riot(s, bar, 40, b, *tail[b], 0.85)
    two = 2 * bar
    # First the horns alone, then with the violins above them, and the mouth organ wailing through.
    played(s, "horn", two, THEME, 4, 2 * beat, -12, 0.46, -0.35, 2)
    tune(s, "violins", two, THEME[:8], 4, 2 * beat, 0, 0.3, 0.35, 0.08, 0.3)
    tune(s, "violins", two, THEME[8:], 12, 2 * beat, 0, 0.46, -0.4, 0.08, 0.3); tune(s, "violas", two, THEME[8:], 12, 2 * beat, 0, 0.3, 0.4, 0.08, 0.3)
    played(s, "bone", two, THEME[8:], 12, 2 * beat, -12, 0.28, 0.35)
    tune(s, "harmonica", two, THEME[8:12], 12, 2 * beat, 0, 0.2, 0.05)
    for b in range(16):
        r, _ = UNDER[b]; t = (8 + 2 * b) * bar
        s.note("bass bone", low(r) + 12, t, 2.4 * beat, 0.3, 0.2)
        if b >= 8: s.note("tuba", low(r), t, 2.4 * beat, 0.34, 0.05)
    # The horn's call, thrown back and forth between the brass.
    for n, (who, pan, call) in enumerate((("trumpet", 0.4, CALLS[0]), ("bone", -0.4, CALLS[1]), ("trumpet", 0.4, CALLS[0]), ("bone", -0.4, CALLS[2]))):
        for k, w, long in zip(call, (0, 2, 3), (2, 1, 2.6)): s.note(who, k, ((40 + 2 * n) * bar + w * beat), long * beat, 0.34, pan, 2)
    for b in (0, 2, 4, 6):
        for i, k in enumerate(order[b][1][:2]): s.note("tremolo", k + 12, b * bar, 2 * bar, 0.13, (-0.5, 0.5)[i])
    for b, g in ((8, 0.4), (24, 0.5), (40, 0.4)): s.hit(one(CRASH[b // 16]), b * bar, g, 0.25, 0.9, 2.6)
    for b in (6, 7, 22, 23, 46, 47):
        for i in range(6): s.hit(one(SNARE[i % 4]), b * bar + i * bar / 6, 0.1 + 0.025 * i, 0.15, 0.9, 0.2)
    return s, bar


def fight(name="score-ghost-fight"):
    s, _ = fight_song()
    s.master(name, 0.2, 1.2, -16, 0.3, 0.55)


# ---- the broken ghost: the fight on an engine that dies under it ----
# The band runs down like a gramophone, stands still, is cranked, and is off again a little out of tune.
def broken(name="score-ghost-broken"):
    s, bar = fight_song(172); dry = s.dry
    # A slow warp, as of a bent record.
    #          to bar, speed at its end; a stop of so many seconds after it
    path = [(10, 0.98, 0), (15, 1.0, 0), (16.6, 0.22, 1.05), (17.6, 1.06, 0), (28, 0.96, 0), (29.2, 0.55, 0), (30, 1.02, 0), (38, 1.0, 0), (40.3, 0.12, 1.7), (41.2, 1.1, 0), (48, 1.0, 0)]
    out, stops, at, speed, done = [], [], 0.0, 1.0, 0
    for to, end, rest in path:
        long = (to * bar - at) / ((speed + end) / 2); n = int(long * R); u = np.arange(n) / n
        fall = u**0.8 if end < 0.6 else u ** (0.35 if speed < 0.6 else 1)
        v = speed + (end - speed) * fall; v *= (to * bar - at) * R / v.sum()
        wow = 1 + 0.007 * np.sin(2 * np.pi * (done + np.arange(n)) / R / 1.9) + 0.004 * np.sin(2 * np.pi * (done + np.arange(n)) / R / 0.37)
        v *= wow; v *= (to * bar - at) * R / v.sum()
        where = np.minimum(at * R + np.cumsum(v), len(dry) - 1.001); i = where.astype(int); f = (where - i)[:, None].astype(np.float32); y = dry[i] * (1 - f) + dry[np.minimum(i + 1, len(dry) - 1)] * f
        if speed < 0.6 and not rest and len(stops): y[: int(0.03 * R)] *= np.linspace(0, 1, int(0.03 * R))[:, None]
        if rest: y *= np.clip((1 - u) / 0.12, 0, 1)[:, None]
        out.append(y); done += n; at, speed = to * bar, end
        if rest:
            stops.append((done / R, rest)); out.append(np.zeros((int(rest * R), 2))); done += int(rest * R)
    s.dry = np.concatenate(out).astype(np.float32); s.n = len(s.dry)
    for n, (when, rest) in enumerate(stops):
        # It backfires as it dies, a mouth organ sighs, and a crank turns.
        s.hit(one("cannon-%d" % n), when - 0.25, 0.5, -0.2, 1.2, 0.5); s.hit(one("hit-metal-1"), when + 0.05, 0.3, 0.3, 0.6, 0.8)
        s.sing("harmonica", -5.15, when - 0.5, rest * 0.75, 0.24, 0.2, 0.25, 0.5); s.sing("harmonica", 1 - 0.1, when - 0.5, rest * 0.75, 0.16, -0.2, 0.25, 0.5)
        turns = int(rest / 0.17)
        for k in range(turns): s.hit(one("vcsl/Ratchet1_Crank_rr1_Mid"), when + rest - (turns - k) * 0.17 + 0.05, 0.12 + 0.02 * k, -0.3, 0.8, 0.14); s.hit(one("vsco/bdrum_fff_1"), when + rest - (turns - k) * 0.17 + 0.05, 0.12, 0, 1.4, 0.12)
        s.hit(one("cannon-2"), when + rest, 0.5, 0.2, 1.3, 0.4)
    # Things that have come loose.
    for k in range(18): s.hit(one("hit-metal-%d" % (k % 5)), float(s.rng.uniform(0, s.n / R)), 0.09, float(s.rng.uniform(-0.7, 0.7)), float(s.rng.uniform(0.8, 1.5)), 0.4)
    s.master(name, 0.22, 1.3, -16, 0.25, 0.5)


# ---- the hunt for the raider: 138 to the minute in four, 28 bars, 49 s ----
# The ghost's tune sits up straight. The lute strums as bands did when the car was new, the bows drive as in
# the ambush, and the horn's call is now a hunting call.
def hunt(name="score-ghost-hunt"):
    beat = 60 / 138; bar = 4 * beat; q = beat / 4; s = Song(28 * bar, loop=True)
    order = [Dm, Dm, Bb, A] + UNDER + [Gm, Gm, Dm, Dm, Eb, Eb, A, A]
    wide = [tuple((k, long + (1 if i == 0 else 0)) for i, (k, long) in enumerate(line)) for line in THEME]
    for b, (r, c) in enumerate(order):
        t = b * bar; part = 0 if b < 4 else 1 if b < 12 else 2 if b < 20 else 3; root = low(r) + 12 if low(r) < -24 else low(r)
        for i in range(16):
            acc = i in (0, 3, 6, 8, 11, 14)
            if acc or i % 2 == 0: s.note("cello", root + (12 if i == 14 else 0), t + i * q, 0.15, 0.46 if acc else 0.2, -0.25)
            if part and acc: s.note("viola", c[i % 3], t + i * q, 0.13, 0.2 + 0.04 * part, 0.35)
            s.hit(one(SOFT[i % 3]), t + i * q, 0.12 if i % 4 == 2 else 0.05, 0.25, 0.9, 0.18)
        for i in range(4):
            # The pump: short on two and four.
            for n, k in enumerate(c): s.note("strum short", k + 12, t + i * beat + 0.012 * n, 0.12 if i % 2 else 0.3, 0.24 if i % 2 else 0.15, -0.5)
        for i, g in ((0, 1), (6, 0.5), (8, 0.8), (11, 0.4)): s.hit(one("vsco/bdrum_fff_1"), t + i * q, 0.55 * g, 0, 1.05, 0.6)
        kettle(s, root, t, 0.3)
        for i in (4, 12): s.hit(one(SNARE[b % 4]), t + i * q, 0.2 + 0.03 * part, 0.15, 0.9, 0.3)
        if part >= 2: s.note("bass bone", root, t, 1.8 * beat, 0.3, 0.2)
        if b % 2 == 0 and part == 3: s.hit(one(ANVIL[b // 2 % 2]), t, 0.12, -0.4, 0.8, 0.9)
        if b in (3, 11, 19, 27):
            for i in range(6): s.hit(one(SNARE[i % 4]), t + (10 + i) * q, 0.1 + 0.03 * i, 0.15, 0.9, 0.2)
    tune(s, "harmonica", bar, wide[:8], 4, beat, 0, 0.3, -0.1, 0.06, 0.25); tune(s, "solo", bar, wide[:8], 4, beat, 0, 0.34, 0.25, 0.07, 0.3)
    played(s, "horn", bar, wide[8:], 12, beat, -12, 0.46, -0.35, 2); tune(s, "violins", bar, wide[8:], 12, beat, 0, 0.44, 0.35, 0.08, 0.3); played(s, "trumpet", bar, wide[8:], 12, beat, -12, 0.2, 0.1)
    for n in range(4):
        at = (20 + 2 * n) * bar; call = ((8, 7, 0), *CALLS)[n]
        for k, w, long in zip(call, (0, 3, 4), (3, 1, 3)):
            s.note("horn", k, at + w * beat, long * beat * 0.95, 0.42, -0.35, 2)
            if n % 2: s.note("trumpet", k, at + w * beat, long * beat * 0.95, 0.26, 0.3)
    for b, g in ((0, 0.3), (12, 0.45), (20, 0.35)): s.hit(one(CRASH[b % 3]), b * bar, g, 0.25, 0.95, 2.4)
    s.master(name, 0.2, 1.1, -16, 0.3, 0.55)


# ---- peace: 76 to the minute, 20 bars, 47 s ----
def peace(name="score-ghost-peace"):
    beat = 60 / 76; bar = 3 * beat; s = Song(20 * bar, loop=True); order = [D, gm] + HOME + [gm, D]
    for b, (r, c) in enumerate(order):
        t = b * bar; full = 10 <= b < 18; force = 1.0 if full else 0.7
        s.sing("cellos", low(r), t, bar, 0.28 * force, -0.15, 0.3, 0.7, 0.3)
        for i, k in enumerate(c):
            s.sing("violas", k, t, bar, 0.13 * force, (0.5, 0.1, 0.35)[i], 0.4, 0.7, 0.3)
            if full: s.sing("violins", k + 12, t, bar, 0.07, (-0.6, 0.6, 0)[i], 0.6, 0.8, 0.3)
        # The lights: a lute that goes up through the chord and comes down again.
        up = (c[0], c[1], c[2], c[0] + 12, c[2], c[1])
        for i, k in enumerate(up): s.note("strum short", k + 12, t + i * beat / 2, 1.2, 0.15 if i else 0.19, 0.6 * np.sin(b * 1.3 + i * 0.7))
        if full: s.note("horn", c[1] - 12, t, bar * 0.95, 0.12, -0.35); s.note("horn", c[2] - 12, t, bar * 0.95, 0.12, -0.25)
    tune(s, "harmonica", bar, SETTLED[:8], 2, beat, 0, 0.32, -0.12, 0.08, 0.35)
    tune(s, "solo", bar, SETTLED[8:], 10, beat, 0, 0.42, 0.15, 0.1, 0.45); tune(s, "violins", bar, SETTLED[8:], 10, beat, 0, 0.2, -0.4, 0.14, 0.45)
    # The mouth organ answers the violin, a third or a sixth below.
    under = [((7, 3),), ((4, 3),), ((9, 3),), ((8, 3),), ((4, 3),), ((-1, 3),), ((-5, 3),), ((-8, 3),)]
    tune(s, "harmonica", bar, under, 10, beat, 0, 0.17, -0.4, 0.15, 0.5)
    tune(s, "harmonica", bar, [((4, 2), (2, 1)), ((-5, 3),)], 18, beat, 0, 0.16, 0.4, 0.2, 0.7)
    s.master(name, 0.42, 2.8, -19, 0.14, 0.1)


PIECES = {"meeting": meeting, "fight": fight, "broken": broken, "hunt": hunt, "peace": peace}

if __name__ == "__main__":
    asked = sys.argv[sys.argv.index("--") + 1 :]
    PIECES[asked[0]](*asked[1:2])
