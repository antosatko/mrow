"""The music of ambushes and of the fights with the wrecks and the armoured
train, played on
recorded notes (listed in assets/audio/CREDITS.md). It runs in Blender, whose
Python reads and writes sound files:

    blender -b --factory-startup -P tools/fight_music.py -- <wrecks, rest, legion, ambush, foundry, rotor or won>

The recordings belong in recordings/fights/<library>/. Notes are counted in
half tones from D4. `tune` instead of a piece lists how far each recording is
from the pitch in its name.
"""
import sys, resource, re, functools, time
resource.setrlimit(resource.RLIMIT_DATA, (1600 << 20,) * 2)
from pathlib import Path
import aud, numpy as np
ROOT = Path(__file__).resolve().parent.parent; W = ROOT / "recordings" / "fights"; GAME = ROOT / "assets" / "audio"; R = 44100
NAMES = {"C": 0, "Cs": 1, "D": 2, "Ds": 3, "E": 4, "F": 5, "Fs": 6, "G": 7, "Gs": 8, "A": 9, "As": 10, "B": 11}


def read(p):
    d = aud.Sound.file(str(p)); x = np.array(d.data(), np.float32); r = d.specs[0]; x = np.repeat(x, 2, 1) if x.shape[1] == 1 else x[:, :2]
    if int(r) != R: n = int(len(x) * R / r); q = np.arange(n) * r / R; x = np.stack([np.interp(q, np.arange(len(x)), c) for c in x.T], 1).astype(np.float32)
    return x


def eq(x, *points):
    """Gains in dB at frequencies, joined smoothly."""
    n = len(x); f = np.maximum(np.fft.rfftfreq(n, 1 / R), 1); g = 10 ** (np.interp(np.log(f), np.log([p[0] for p in points]), [p[1] for p in points]) / 20)
    return np.fft.irfft(np.fft.rfft(x, axis=0) * g[:, None], n, axis=0).astype(np.float32)


def pitch(x, near):
    """The pitch in MIDI, looked for within three half tones of `near`."""
    y = x[int(0.06 * R): int(0.06 * R) + 24576].mean(1); y = y * np.hanning(len(y)); s = np.abs(np.fft.rfft(y, 2 ** 18)); c = np.arange(near - 3, near + 3, 0.02); f = 440 * 2 ** ((c - 69) / 12)
    b = R / 2 ** 18; return float(c[np.argmax(sum(np.log(s[np.minimum((f * h / b).round().astype(int), len(s) - 1)] + 1e-4 * s.max()) for h in range(1, 7)))])


FAMILY = {"horn": ("iowa/Horn_*", 0), "trumpet": ("iowa/BbTrumpet_*", 0), "bone": ("iowa/TenorTrombone_*", 0), "bass bone": ("iowa/BassTrombone_*", 0), "tuba": ("iowa/Tuba_*", 0),
          "trumpet short": ("strings/Sum_SHTrumpet_stac_*", 1), "bone short": ("strings/tenortbn_stac_*", 1),
          "violin": ("strings/VlnEns_Spic_*", 1), "viola": ("strings/Violas_spic_*", 1), "cello": ("strings/spic_*", 1), "solo": ("sus/LLVln_*", 0), "violins": ("sus/VlnEns_*", 1), "violas": ("sus/ViolaEns_*", 1), "cellos": ("sus/susvib_*", 1), "tremolo": ("strings/VlnEns_Trem_*_v2*", 1),
          "harmonica": ("vcsl/Hohner-Super64_*", 1), "strum short": ("vcsl/Strumstick_*", 1)}


@functools.lru_cache(20)
def family(name):
    glob, octave = FAMILY[name]; out = []
    for p in sorted(W.glob(glob)):
        if "iowa" in glob: near = int(p.stem.split("_")[1])
        else: m = re.search(r"_([A-G]s?)(\d)_", p.stem); near = 12 * (int(m[2]) + 1 + octave) + NAMES[m[1]]
        x = read(p); m = np.abs(x).max(1); x = x[max(int(np.argmax(m > m.max() * 0.1)) - 120, 0):][: int(4.5 * R)]
        k = max(int(0.5 * R) if "short" not in name and name not in ("violin", "viola", "cello") else int(0.2 * R), 1)
        x = x / (np.sqrt((x[:k] ** 2).mean()) + 1e-9) * 0.2; out.append((pitch(x, near), near, x))
    assert out, name; return out


class Song:
    def __init__(s, seconds, tail=0.0, loop=False):
        s.n = round(seconds * R); s.loop = loop; s.dry = np.zeros((s.n + (0 if loop else int(tail * R)), 2), np.float32); s.rng = np.random.default_rng(4)

    def lay(s, x, when, gain=1.0, pan=0.0):
        a = int(when * R); x = x * np.array([min(1, 1 - pan), min(1, 1 + pan)], np.float32) * gain
        while len(x):
            a = a % len(s.dry) if s.loop else a
            if a >= len(s.dry): return
            n = min(len(x), len(s.dry) - a); s.dry[a: a + n] += x[:n]; x = x[n:]; a += n

    def note(s, name, k, when, long, gain=1.0, pan=0.0, players=1):
        """`k` half tones from D4."""
        want = 62 + k; near = sorted(family(name), key=lambda q: abs(q[0] - want))
        for p in range(players):
            at, _, x = near[min(p if p else int(s.rng.integers(0, 2)) if abs(near[1][0] - want) < 1.6 else 0, len(near) - 1)]
            rate = 2 ** ((want - at + s.rng.normal(0, 0.035)) / 12); n = int(min((long + 0.09) * R, (len(x) - 2) / rate)); q = np.arange(n) * rate; i = q.astype(int); f = (q - i)[:, None].astype(np.float32)
            y = x[i] * (1 - f) + x[i + 1] * f; r = min(int(0.09 * R), n); y[-r:] *= (np.cos(np.linspace(0, np.pi / 2, r)) ** 2)[:, None].astype(np.float32)
            s.lay(y, max(when + s.rng.uniform(0, 0.008) + p * 0.009, 0), gain * s.rng.uniform(0.92, 1.05) / players ** 0.6, pan + (p - (players - 1) / 2) * 0.35)

    def sing(s, name, k, when, long, gain=1.0, pan=0.0, rise=0.14, fall=0.4, swell=0.0):
        """A bowed note that grows out of the one before it and dies into the next."""
        want = 62 + k; at, _, x = min(family(name), key=lambda q: abs(q[0] - want)); rate = 2 ** ((want - at) / 12); n = int(min((long + fall) * R, (len(x) - 2) / rate))
        q = np.arange(n) * rate; i = q.astype(int); f = (q - i)[:, None].astype(np.float32); y = x[i] * (1 - f) + x[i + 1] * f; t = np.arange(n) / R; end = n / R
        e = np.minimum(t / rise, 1) ** 0.7 * np.sin(np.clip((end - t) / fall, 0, 1) * np.pi / 2) ** 2 * (1 + swell * np.sin(np.clip(t / max(long, 0.1), 0, 1) * np.pi)); s.lay(y * e[:, None].astype(np.float32), when, gain, pan)

    def hit(s, x, when, gain=1.0, pan=0.0, rate=1.0, long=None):
        if rate != 1: q = np.arange(int((len(x) - 2) / rate)) * rate; i = q.astype(int); f = (q - i)[:, None].astype(np.float32); x = x[i] * (1 - f) + x[i + 1] * f
        if long and len(x) > long * R: x = x[: int(long * R)].copy(); r = min(len(x), int(0.4 * long * R)); x[-r:] *= np.linspace(1, 0, r)[:, None] ** 2
        s.lay(x.astype(np.float32), when, gain * s.rng.uniform(0.93, 1.04), pan)

    def master(s, name, wet=0.2, ring=1.3, loud=-15.0, squeeze=0.4, air=1.0):
        """A bright room behind the dry sound, a compressor, and a limiter."""
        n = int(ring * R); rng = np.random.default_rng(8); t = np.arange(n) / R; h = (rng.standard_normal((n, 2)) * (10 ** (-3 * t / ring) * np.minimum(t / 0.012, 1))[:, None]).astype(np.float32)
        h = eq(h, (20, -40), (150, -18), (350, 0), (5000, 0), (9000, -5), (16000, -14)); h = np.roll(h, int(0.014 * R), 0); h /= np.sqrt((h ** 2).sum(0)); size = len(s.dry) + (0 if s.loop else n)
        room = np.fft.irfft(np.fft.rfft(s.dry, size, axis=0) * np.fft.rfft(h, size, axis=0), size, axis=0); x = np.zeros((size, 2), np.float32); x[: len(s.dry)] = s.dry; x += wet * room.astype(np.float32); del room
        x = eq(x, (18, -40), (32, 0), (50, 3), (110, 2.5), (180, 0), (320, -2.5), (700, -1.5), (1600, -1), (3500, 2 * air), (7000, 5 * air), (15000, 6.5 * air))
        for _ in range(2):
            x *= 10 ** ((loud - 10 * np.log10((x ** 2).mean() + 1e-12)) / 20)
            w = int(0.03 * R); lv = (x ** 2).mean(1); c = np.cumsum(np.pad(lv, (w, w), mode="wrap" if s.loop else "edge")); lv = np.sqrt((c[2 * w:] - c[:-2 * w]) / (2 * w)) + 1e-6
            x *= (np.minimum(1, (0.24 / lv)) ** squeeze)[:, None].astype(np.float32)
        a = np.abs(x); x = np.where(a > 0.7, np.sign(x) * (0.7 + 0.24 * np.tanh((a - 0.7) / 0.24)), x)
        if not s.loop: r = int(0.8 * R); x[-r:] *= np.linspace(1, 0, r)[:, None] ** 2
        aud.Sound.buffer(np.ascontiguousarray(x.astype(np.float32)), R).write(str(GAME / f"{name}.ogg"), R, 2, aud.FORMAT_FLOAT32, aud.CONTAINER_OGG, aud.CODEC_VORBIS, 256000)
        p = np.abs(np.fft.rfft(x.mean(1))) ** 2; f = np.fft.rfftfreq(len(x), 1 / R); print("MADE", name, round(len(x) / R, 2), "s rms", round(float(10 * np.log10((x ** 2).mean())), 1), "bands", [round(float(10 * np.log10(p[(f >= l) & (f < g)].sum() / p.sum())), 1) for l, g in ((20, 120), (120, 400), (400, 1000), (1000, 2500), (2500, 6000), (6000, 16000))])


@functools.lru_cache(40)
def one(path):
    x = read(W / f"{path}.wav" if "/" in path else GAME / f"{path}.ogg"); m = np.abs(x).max(1); x = x[max(int(np.argmax(m > m.max() * 0.05)) - 60, 0):]; return x / np.abs(x).max()
def files(glob): return [str(p.relative_to(W).with_suffix("")) for p in sorted(W.glob(glob))]
SNARE = ["vsco/snare1_fff_1", "vsco/snare1_ff_1", "vsco/snare1_fff_2", "vsco/snare1_ff_2"]; SOFT = ["vsco/snare1_f_1", "vsco/snare1_f_2", "vsco/snare1_f_3"]
CRASH = ["vsco/crash_hit_fff_loose", "vsco/crash_hit_fff_loose_2", "vsco/crash_hit_ff_loose"]
def kettle(s, k, when, g):
    P = {"1": -20.5, "2": -15.2, "3": -12.5, "4": -9.6, "5": -7.4}; n = min(P, key=lambda n: abs(P[n] - k)); s.hit(one("vsco/Timpani%s_Hit_v%d_rr1_Sum" % (n, 3 if n == "1" else 4)), when, g, 0.1, 2 ** ((k - P[n]) / 12), 1.4)
def big(s, when, g):
    """Bass drum, with a cannon's crack for its edge."""
    s.hit(one("vsco/bdrum_fff_1"), when, g, 0, 1.1, 0.9); s.hit(one("explosion-%d" % s.rng.integers(0, 3)), when, g * 0.4, 0, 1.3, 0.35); s.hit(one("cannon-%d" % s.rng.integers(0, 3)), when, g * 0.45, 0, 1.25, 0.5)


def chord(s, names, ks, when, long, gain, pans=(-0.4, 0, 0.4)):
    for i, k in enumerate(ks): s.note(names[i % len(names)], k, when, long, gain, pans[i % 3])


# ---- the armoured train: the legion's own band in a goods wagon, 144 to the minute, 24 bars, 40 s ----
# One battered trumpet, trombone and tuba, a fiddle, mouth organs and a home-made lute; for drums
# crates, boots, a rope drum, a brake drum, a rail for an anvil and rifle bolts.
B = 60 / 144
CHORDS = {"Dm": (0, (0, 3, 7)), "Gm": (5, (0, 5, 8)), "Bb": (-4, (0, 3, 8)), "F": (3, (-2, 3, 7)), "A": (-5, (-1, 2, 7)), "C": (-2, (-2, 2, 5)), "Am": (-5, (-2, 2, 7)), "D": (0, (0, 4, 7))}
SONG = "Dm Dm Gm Dm Bb F A Dm F C Dm Am Bb F Gm A Dm Dm Gm Dm Bb F A D".split()
VERSE = [((7, 1), (7, .5), (8, .5), (7, .5), (5, .5), (3, .5), (5, .5)), ((7, 1), (12, 1), (7, 1.5), (5, .5)), ((10, 1), (10, .5), (12, .5), (10, .5), (8, .5), (7, .5), (8, .5)), ((7, 1.5), (5, .5), (3, 1), (0, 1)),
         ((8, .5), (10, .5), (12, 1), (12, .5), (10, .5), (8, 1)), ((7, .5), (8, .5), (10, 1), (10, .5), (8, .5), (7, 1)), ((5, .5), (2, .5), (5, .5), (7, .5), (8, .5), (7, .5), (5, .5), (2, .5)), ((3, .5), (2, .5), (0, 1), (12, 1))]
CALL = [((15, 1.5), (12, .5), (10, 1), (15, 1)), ((14, 1.5), (10, .5), (14, 1), (17, 1)), ((15, 1), (14, .5), (12, .5), (12, 1), (7, 1)), ((10, 3), (7, 1)),
        ((15, 1.5), (12, .5), (8, 1), (15, 1)), ((19, 1.5), (17, .5), (15, 1), (10, 1)), ((17, 1), (15, .5), (14, .5), (12, 1), (8, 1)), ((7, 1), (11, 1), (14, 1), (19, 1))]
#            how far out of tune (half tones), how late (s), where they sit
PLAYER = {"trumpet": (0.09, 0.004, 0.2), "bone": (-0.11, 0.022, 0.42), "tuba": (-0.06, 0.012, 0.05), "solo": (0.05, -0.006, -0.42), "harmonica": (0.0, 0.01, -0.15), "strum short": (0.03, 0.0, -0.55)}


def legion():
    s = Song(40, loop=True); V = lambda *n: files("vcsl/" + n[0]) if len(n) == 1 else [f for g in n for f in files("vcsl/" + g)]
    crate, boots, rope, tap, brake, anvil, claps, tamb, slap = V("Cajon_hit1_*"), V("RopeSnare_low_ns_*"), V("RopeSnare_low_sn_Main_vl3*"), V("RopeSnare_low_sn_Main_vl2*"), V("BrakeDrum*"), V("Anvil_*"), V("Clap_*"), V("Tamb1_*"), V("slapstick*")
    pick = lambda l: one(l[int(s.rng.integers(0, len(l)))])
    def play(who, k, beat, long, g, players=1):
        off, late, pan = PLAYER[who]; s.note(who, k + off, max(beat * B + late + s.rng.normal(0, 0.007), 0), long * B, g, pan, players)
    def line(who, bar, notes, up, g, held=0.86, slide=0):
        at = bar * 4.0
        for i, (k, long) in enumerate(notes):
            lift = 1.12 if at % 2 == 0 else 1.0
            # A trombone falls into its long notes from below.
            if slide and long >= 1: [play(who, k + up - 1.6 + 0.4 * n, at - 0.16 + 0.04 * n, 0.07, g * 0.4) for n in range(4)]
            play(who, k + up, at, long * held, g * lift); at += long
    def knock(l, beat, g, pan=0.0, rate=1.0, long=None): s.hit(pick(l), max(beat * B + s.rng.normal(0, 0.006), 0), g, pan, rate * s.rng.uniform(0.98, 1.02), long)
    for b, name in enumerate(SONG):
        t = b * 4.0; r, c = CHORDS[name]; part = b // 8; stop = b % 8 == 7; n = b % 8
        # Oom on the beat: tuba and a crate. Pah after it: lute, mouth organ, clapping.
        play("tuba", r - 24 + (12 if r < -4 else 0), t, 0.7, 0.62); play("tuba", (r - 24 + 7 if r < 3 else r - 29) if not stop else r - 24 + (12 if r < -4 else 0), t + 2, 0.7 if not stop else 0.45, 0.56)
        for half in range(8):
            if stop and half > 5: break
            down = half % 2 == 0
            for i, k in enumerate((c[0] - 12, *c, c[0] + 12)[:: 1 if down else -1]):
                s.note("strum short", k + 0.03, t * B + half * B / 2 + 0.011 * i, 0.3 if down else 0.24, 0.2 if down else 0.33, -0.55)
            if not down and part != 1:
                for k in c: play("harmonica", k, t + half / 2, 0.28, 0.17 if part == 0 else 0.2)
        if part == 1:
            for k in c: play("harmonica", k, t, 3.6, 0.13)
        # The tune: fiddle and mouth organ, then the brass calls, then everyone.
        if part == 0:
            line("solo", b, VERSE[n], 0 if n < 4 else 0, 0.6); line("harmonica", b, VERSE[n], 12, 0.3 if n < 4 else 0.36)
            if n >= 4: line("bone", b, ((c[1] - 12, 1.5), (c[0] - 12, .5), (c[2] - 12, 1), (c[1] - 12, 1)) if not stop else ((-9, .5), (-10, .5), (-12, 1), (0, 1)), 0, 0.4, 0.75)
        elif part == 1:
            line("trumpet", b, CALL[n], 0, 0.62, 0.9); low = [(max([x + o for x in c for o in (-12, 0, 12) if x + o <= k - 3]), long) for k, long in CALL[n]]; line("bone", b, low, -12 if n < 4 else 0, 0.46, 0.9, 1)
            up = sorted(x + o for x in c for o in (0, 12, 24) if 5 <= x + o <= 24)
            for i in range(8 if n % 4 != 3 else 16):
                w = 0.5 if n % 4 != 3 else 0.25; k = up[(0, 1, 2, 3, 2, 1, 3, 2, 0, 1, 2, 3, 4, 3, 4, 3)[i] % len(up)]; play("solo", k, t + i * w, w * 0.8, 0.34)
        else:
            tune = VERSE[n] if not stop else ((4, .5), (2, .5), (0, 1), (12, 1))
            line("solo", b, tune, 12, 0.52); line("trumpet", b, tune, 0, 0.6, 0.8); line("bone", b, tune, -12, 0.46, 0.82, 1); line("harmonica", b, tune, 12, 0.26)
        # Boots, crates and scrap.
        for beat in range(4):
            if stop and beat == 3: break
            knock(crate, t + beat, (1.0, .0, .85, .0)[beat] or 0.35, 0.05, 0.72); knock(boots, t + beat, 0.55 if beat % 2 == 0 else 0.25, 0.0, 0.62, 0.5)
            if beat % 2: knock(rope, t + beat, 0.62, 0.25, 0.95, 0.45); knock(brake, t + beat, 0.3 if part < 2 else 0.4, 0.5, 1.0, 0.6)
            if beat % 2 and part != 1: knock(claps, t + beat, 0.35, -0.3); knock(claps, t + beat + 0.03, 0.25, 0.4, 0.93)
            for q in (0.5, 0.75) if beat % 2 == 0 else (0.5,): knock(tap, t + beat + q, 0.24, 0.25, 1.0, 0.25)
            # A rifle's bolt, worked in time.
            s.hit(one("rack-%d" % (beat % 3)), (t + beat + 0.5) * B, 0.16, 0.6, 1.5, 0.16)
            if part: knock(tamb, t + beat + 0.5, 0.2, -0.6, 1.0, 0.3)
        if n in (0, 4): knock(anvil, t, 0.36, -0.5, 1.0, 1.2)
        if part == 2: knock(anvil, t + 2, 0.24, -0.5, 1.12, 0.8); knock(anvil, t + 3.5, 0.15, -0.5, 1.25, 0.5)
        if stop:
            for i in range(4): knock(rope, t + 3 + i / 4, 0.3 + 0.12 * i, 0.25, 0.95, 0.3)
            knock(slap, t + 2, 0.5, 0.3)
        elif n == 3:
            for i in range(6): knock(tap, t + 2.5 + i / 4, 0.3 + 0.06 * i, 0.25, 1.0, 0.25)
        # The engine that pulls them, chuffing under it all.
        x = one("sse/puffs")
        for i, a in enumerate((4.41, 5.85, 6.57, 7.01)): y = x[int(a * R): int((a + 0.2) * R)]; s.hit(y * np.linspace(1, 0, len(y))[:, None], (t + i) * B, 0.2, -0.1)
    whistle = one("sse/whistles"); s.hit(whistle[int(42.38 * R): int(43.45 * R)], (15 * 4 + 2) * B, 0.24, -0.5)
    # A wooden wagon: a short, close room.
    s.master("score-legion", 0.3, 0.42, -15.0, 0.3, 0.55)


# ---- the wrecks: a lament, 96 to the minute felt in halves, 32 bars, 80 s ----
# The bass falls by half tones from D to A, as laments have since the 1600s.
FALL = [(0, (0, 3, 7)), (-1, (-1, 2, 7)), (-2, (0, 3, 7)), (-3, (0, 5, 9)), (-4, (0, 3, 8)), (-5, (0, 3, 7)), (-7, (0, 5, 8)), (-5, (-1, 2, 7))]
GRIEF = [((7, 2.5), (8, .5), (7, 1)), ((5, 1), (2, 3)), ((3, 1.5), (5, .5), (7, 2)), ((5, 2.5), (7, .5), (9, 1)), ((10, 1), (8, 3)), ((7, 2), (3, 1), (5, 1)), ((5, 2), (8, 1), (5, 1)), ((3, 1), (2, 3))]
FIGHT = [((7, 1), (12, 2), (10, 1)), ((14, 1), (11, 2), (7, 1)), ((12, 1), (15, 2), (14, .5), (12, .5)), ((17, 1.5), (14, .5), (12, 1), (9, 1)), ((15, 1), (20, 2), (19, 1)), ((19, 3), (17, .5), (15, .5)), ((17, 1), (20, 1), (17, 1), (15, 1)), ((14, 2), (11, 1), (14, 1))]
LAST = [((19, 3), (17, 1)), ((19, 1), (14, 3)), ((15, 1.5), (17, .5), (19, 2)), ((17, 2), (21, 2)), ((22, 1), (20, 3)), ((19, 2), (15, 1), (17, 1))]


def toll(s, when, g, pan=0.25):
    x = one("sse/bells"); s.hit(x[int(4.93 * R): int(8.2 * R)], when, g, pan, 0.901, 3.4)


def wrecks():
    s = Song(80, loop=True); beat = 0.625; q = beat / 4
    for b in range(32):
        part = b // 8; r, c = FALL[b % 8]; t0 = b * 2.5; at = lambda step: t0 + step * q; broken = b >= 30; force = (0.45, 0.7, 1.0, 1.0)[part] * (0.4 if broken else 1)
        # The bass and the chord, bowed.
        s.sing("cellos", r - 12, t0, 2.5, 0.42 * force + 0.1, -0.3, 0.2, 0.5, 0.3); s.sing("cellos", r - 24, t0, 2.5, 0.3 * force + 0.1, 0.1, 0.25, 0.5)
        for i, k in enumerate(c): s.sing("violas", k, t0, 2.5, 0.2 * force + 0.07, (0.5, 0.1, 0.35)[i], 0.35, 0.6, 0.35)
        if part:
            for i, k in enumerate(c): s.note("tremolo", k + 12, t0, 2.45, (0, 0.08, 0.15, 0.17)[part] * (0.4 if broken else 1), (-0.6, 0.5, 0)[i])
        # The tune: one old violin, then all of them, then everyone who is left.
        tune = (GRIEF, GRIEF, FIGHT, LAST + [GRIEF[6], GRIEF[7]])[part][b % 8]; w = t0
        for k, n in tune:
            d = n * beat; sw = 0.4 if n >= 2 else 0.1
            if part == 0 or broken: s.sing("solo", k, w, d, 0.62, -0.1, 0.09, 0.45, sw)
            elif part == 1: s.sing("violins", k, w, d, 0.5, -0.4, 0.14, 0.4, sw); s.sing("violas", k - 12, w, d, 0.38, 0.35, 0.14, 0.4, sw); s.sing("cellos", k - 12, w, d, 0.3, -0.1, 0.14, 0.4, sw)
            else:
                s.sing("violins", k, w, d, 0.62, -0.45, 0.1, 0.35, sw); s.sing("violins", k - 12 if k > 12 else k, w, d, 0.4, 0.4, 0.1, 0.35, sw); s.sing("cellos", k - 12, w, d, 0.42, 0.2, 0.1, 0.35, sw)
                s.note("horn", k - 12, w, d * 0.98, 0.5, -0.35, 2); s.note("bone", k - 12, w, d * 0.98, 0.3, 0.35)
                if part == 3: s.note("trumpet", k if k < 20 else k - 12, w, d * 0.98, 0.34, 0.1, 2)
            w += d
        if part >= 2 and not broken:
            for i, k in enumerate(c): s.note(("bone", "bone", "horn")[i], k - 12, t0, 2.35, 0.24, (0.45, 0.2, -0.5)[i])
            s.note("bass bone", r - 12, t0, 2.3, 0.36, 0.15)
        if part: s.note("tuba", r - 24, t0, 2.3, 0.3 * force, 0.1)
        # A tired heart at first, engines later: short low strings, five beats of eight.
        if not broken:
            for step in range(16):
                acc = step in (0, 3, 6, 10, 13)
                if part == 0 and step not in (0, 3, 8, 11): continue
                if part == 1 and step % 2 and not acc: continue
                s.note("cello", r - 12, at(step), 0.19, (0.16, 0.28, 0.45, 0.48)[part] * (1 if acc else 0.5), -0.3)
                if part >= 2: s.note("viola", r + (12 if step in (6, 13) else 0), at(step), 0.17, 0.28 * (1 if acc else 0.5), 0.35)
        # The funeral drum, and the guns that answer it.
        blows = (((0, .5), (3, .28)), ((0, .7), (3, .4), (8, .5)), ((0, 1), (3, .6), (6, .7), (10, .85), (14, .5)), ((0, 1), (3, .6), (6, .7), (10, .85), (13, .5), (14, .7)))[part]
        for step, g in blows if not broken else ((0, .5),):
            if part < 2 or broken: s.hit(one("vsco/bdrum_fff_1"), at(step), 0.75 * g, 0, 0.9, 1.4)
            else: big(s, at(step), 0.85 * g)
            kettle(s, r - 12, at(step), 0.5 * g)
        if part >= 1 and not broken:
            for step in range(16):
                g = 0.05 + (0.012 * step if b % 2 else 0) + (0.05 if part >= 2 else 0); s.hit(one(SOFT[step % 3]), at(step), g * 1.3, 0.2, 0.8, 0.3)
            if part >= 2: s.hit(one(SNARE[b % 4]), at(8), 0.32, 0.15, 0.8, 0.6)
        if b % 8 == 5: s.hit(one("groan-%d" % (part % 3)), at(6), 0.26, 0.6 * (-1) ** part, 0.9)
    # The ship's bell calls the watch; eight strokes, in pairs, end it.
    for b in (0, 2, 4, 6, 8, 12): toll(s, b * 2.5, 0.42)
    for n in range(8): toll(s, 70 + (n // 2) * 2.5 + (n % 2) * 0.625, 0.4 if n < 4 else 0.5)
    siren = one("sse/siren"); s.hit(siren[int(10.0 * R): int(15.6 * R)], 36.0, 0.13, -0.5, 0.79, 6.5); s.hit(one("ship-horn"), 0, 0.22, -0.4, 0.945); s.hit(one("ship-horn"), 40, 0.4, -0.3, 0.945)
    for b, g in ((16, .5), (20, .35), (24, .6), (28, .4)): s.hit(one(CRASH[b // 4 % 3]), b * 2.5, g, 0.25, 0.9, 3.2)
    for b in (16, 24, 30): s.hit(one("vsco/gong_hit_ff"), b * 2.5, 0.35, 0, 0.8, 6)
    s.dry *= np.interp(np.arange(len(s.dry)) / R, (0, 1, 18, 38, 40, 74, 80), (.72, .72, .8, 1.3, 1, 1, .72))[:, None].astype(np.float32)
    s.master("score-wrecks", 0.34, 2.8, -16, 0.18, 0.55)


# ---- the way home: the wrecks' lament turned to D major, for when their light is lit; 24 bars, 60 s, then it loops ----
HOME = [(0, (0, 4, 7)), (-1, (-1, 2, 7)), (-3, (0, 4, 9)), (-7, (0, 5, 9)), (0, (0, 4, 7)), (-5, (-1, 2, 7)), (-7, (0, 5, 9)), (0, (0, 4, 7))]
CALM = [((7, 2.5), (9, .5), (7, 1)), ((7, 1), (2, 3)), ((4, 1.5), (5, .5), (9, 2)), ((9, 2.5), (7, .5), (5, 1)), ((12, 1), (11, .5), (9, .5), (7, 2)), ((7, 2), (11, 1), (14, 1)), ((12, 2), (9, 1), (5, 1)), ((7, 1), (4, 3))]


def rest():
    s = Song(60, loop=True); beat = 0.625
    for b in range(24):
        part = b // 8; r, c = HOME[b % 8]; t0 = b * 2.5; force = (0.4, 0.75, 0.5)[part]; w = t0
        s.sing("cellos", r - 12, t0, 2.5, 0.4 * force + 0.12, -0.3, 0.3, 0.7, 0.3); s.sing("cellos", r - 24, t0, 2.5, 0.25 * force + 0.08, 0.1, 0.35, 0.7)
        for i, k in enumerate(c): s.sing("violas", k, t0, 2.5, 0.2 * force + 0.08, (0.5, 0.1, 0.35)[i], 0.45, 0.8, 0.35)
        if part:
            for i, k in enumerate(c): s.sing("violins", k + 12, t0, 2.5, 0.13 * force, (-0.6, 0.5, 0)[i], 0.6, 0.8, 0.3)
        for k, n in CALM[b % 8]:
            d = n * beat; sw = 0.4 if n >= 2 else 0.1
            if part == 1: s.sing("violins", k, w, d, 0.45, -0.35, 0.16, 0.5, sw); s.sing("cellos", k - 12, w, d, 0.35, 0.2, 0.16, 0.5, sw); s.note("horn", k - 12, w, d * 0.98, 0.26, -0.3, 2)
            else: s.sing("solo", k, w, d, 0.6, -0.1, 0.1, 0.5, sw)
            w += d
    for n in range(8): toll(s, 47.5 + (n // 2) * 2.5 + (n % 2) * 0.625, 0.3)
    toll(s, 0, 0.35); s.hit(one("ship-horn"), 20, 0.25, -0.3, 0.945)
    s.master("score-rest", 0.4, 3.0, -18, 0.15, 0.5)


# ---- an ambush: 126 to the minute, 24 bars, 45.7 s ----
# Low strings and drums only, with a horn call in the middle: it sits under engines and gunfire.
DRIVE = [0, 0, -4, -2, 0, 0, 5, -5]
STEPS = (0, 3, 6, 8, 11, 14)


def ambush():
    q = 60 / 126 / 4; s = Song(24 * 16 * q, loop=True)
    for b in range(24):
        part = b // 8; r = DRIVE[b % 8]; t = b * 16 * q; at = lambda step: t + step * q; turn = b % 8 == 7
        for step in range(16):
            acc = step in STEPS; k = r - 12 + (3 if step == 14 and r == 0 else 0)
            s.note("cello", k, at(step), 0.17, 0.5 if acc else 0.24, -0.25)
            if part and acc: s.note("viola", r + (7 if step in (6, 14) else 0), at(step), 0.16, 0.3, 0.35)
            if part == 2 and step % 2 == 0: s.note("violin", r + 12 + (0, 0, 3, 0, 2, 0, 3, 7)[step // 2], at(step), 0.15, 0.2, -0.45)
            s.hit(one(SOFT[step % 3]), at(step), 0.13 if step % 4 == 2 else 0.06, 0.25, 0.85, 0.2)
        s.sing("cellos", r - 24 if r > -5 else r - 12, t, 16 * q, 0.26, 0.1, 0.2, 0.4)
        for step, g in ((0, 1), (6, .6), (10, .75)): s.hit(one("vsco/bdrum_fff_1"), at(step), 0.62 * g, 0, 1.0, 0.8); kettle(s, r - 12, at(step), 0.34 * g)
        for step in (4, 12): s.hit(one(SNARE[b % 4]), at(step), 0.2 + 0.05 * part, 0.15, 0.85, 0.35)
        if part == 1:
            for k, step, long in (((7, 0, 6), (8, 6, 2), (7, 8, 8)), ((5, 0, 6), (3, 6, 2), (2, 8, 8)))[b % 2]: s.note("horn", k + (r if r in (-4, -2) else 0) - 12, at(step), long * q, 0.32, -0.35, 2)
        if part == 2 and b % 2 == 0: s.note("bass bone", r - 12, t, 1.2, 0.3, 0.3)
        if turn:
            for i in range(4): s.hit(one(SNARE[i]), at(12 + i), 0.14 + 0.06 * i, 0.15, 0.9, 0.2)
    s.master("score-ambush", 0.2, 1.1, -16, 0.3, 0.5)


# ---- a tank: the ambush in a foundry, 104 to the minute, 24 bars, 55.4 s ----
# A steam hammer for the drum, cogs of brake drums that turn in threes against the four, a ratchet, an
# anvil on the back beat, and low brass that pumps like a beam engine. The horns' call comes at half its pace.
PRESS = [0, 0, 1, 0, 0, -2, 1, -5]
COG = ["vcsl/BrakeDrum1_Hammer_v2_rr1_Mid", "vcsl/BrakeDrum2_Hammer1_v2_rr1_Mid", "vcsl/BrakeDrum2_Hammer3_v2_rr1_Mid"]
ANVIL = ["vcsl/Anvil_Hit1_v3_rr1_Mid", "vcsl/Anvil_Hit2_v3_rr1_Mid", "vcsl/Anvil_Hit3_v3_rr1_Mid"]
CRANK = ["vcsl/Ratchet1_Crank_rr1_Mid", "vcsl/Ratchet1_Crank_rr3_Mid"]


def foundry():
    q = 60 / 104 / 4; s = Song(24 * 16 * q, loop=True)
    for b in range(24):
        part = b // 8; r = PRESS[b % 8]; t = b * 16 * q; at = lambda step: t + step * q; turn = b % 8 == 7
        for step, g in ((0, 1), (8, .8)) + (((14, .5),) if part else ()):
            s.hit(one("vsco/bdrum_fff_1"), at(step), 0.75 * g, 0, 0.82, 1.1); s.hit(one("explosion-%d" % (b % 3)), at(step), 0.24 * g, 0, 0.9, 0.5); s.hit(one(ANVIL[2]), at(step), 0.13 * g, -0.1, 0.5, 0.7)
        for step in (4, 12): s.hit(one(ANVIL[(b + step // 8) % 2]), at(step), 0.2 + 0.04 * part, 0.3, 0.8, 0.9); s.hit(one(SNARE[b % 4]), at(step), 0.2, 0.1, 0.72, 0.4)
        # The cogs turn on over the bar lines, three steps to a tooth.
        for step in range(16):
            tooth = b * 16 + step
            if tooth % 3 == 0: s.hit(one(COG[tooth // 3 % 3]), at(step), (0.19, 0.12, 0.15)[tooth // 3 % 3], (-0.5, 0.45, -0.2)[tooth // 3 % 3], 0.9, 0.35)
            if step % 2 == 0: s.hit(one("rack-%d" % (step // 2 % 3)), at(step), 0.07 if step % 4 else 0.04, 0.55, 0.8, 0.14)
            if step % 4 != 3: s.note("cello", r - 12, at(step), 0.15, 0.46 if step in (0, 6, 10) else 0.24, -0.25)
        if b % 2: s.hit(one(CRANK[b // 2 % 2]), at(12), 0.15, -0.5, 0.85, 4 * q)
        # Up and down goes the beam.
        for step, k, long in ((0, 0, 3), (6, 0, 2), (8, 1 if part else 0, 3), (14, -2, 2)):
            s.note("tuba", r + k - 24, at(step), long * q, 0.62, 0.1); s.note("bass bone", r + k - (12 if part else 24), at(step), long * q, 0.36, 0.35)
        s.sing("cellos", r - 24 if r > -5 else r - 12, t, 16 * q, 0.24, -0.1, 0.2, 0.4)
        if part == 1:
            for k, step, long in (((7, 0, 12), (8, 12, 4)), ((7, 0, 16),), ((5, 0, 12), (3, 12, 4)), ((2, 0, 16),))[b % 4]: s.note("horn", k - 12, at(step), long * q, 0.36, -0.35, 2)
        if part == 2:
            for step in (0, 3, 6, 8, 11, 14): s.note("bone short", r - 5, at(step), 0.2, 0.24, 0.4); s.note("bone short", r, at(step), 0.2, 0.2, -0.4); s.note("viola", r + (12 if step in (6, 14) else 7), at(step), 0.16, 0.26, 0.3)
            for k, step, long in (((12, 0, 8), (13, 8, 8)), ((12, 0, 14),), ((10, 0, 8), (8, 8, 8)), ((7, 0, 14),))[b % 4]: s.note("horn", k - 12, at(step), long * q, 0.34, -0.35, 2); s.note("bone", k - 12, at(step), long * q, 0.2, 0.3)
        if turn:
            for i in range(8): s.hit(one(COG[i % 3]), at(8 + i), 0.1 + 0.02 * i, 0.2, 1 - 0.02 * i, 0.3)
        if b % 8 == 0: s.hit(one(CRASH[part]), t, 0.22, -0.3, 0.7, 2.6)
    s.master("score-ambush-tank", 0.24, 1.5, -16, 0.3, 0.45)


# ---- a helicopter: the ambush at a gallop, 152 to the minute in triplets, 32 bars, 50.5 s ----
# Rotor blades of low drum and bows, strings that circle overhead from ear to ear, and the call on trumpets.
CIRCLE = [0, 0, -4, -2, 0, 3, 5, -5]
GALLOP = (0, 2, 3, 5, 6, 8, 9, 11)
RATTLE = ["RopeSnare_low_ns_Main_vl3_rr1", "RopeSnare_low_sn_Main_vl2_rr1", "RopeSnare_low_sn_Main_vl2_rr2"]


def rotor():
    q = 60 / 152 / 3; s = Song(32 * 12 * q, loop=True)
    for b in range(32):
        part = b // 8; r = CIRCLE[b % 8]; t = b * 12 * q; at = lambda step: t + step * q; turn = b % 8 == 7; third = 4 if r in (-4, -2, 3) else 3
        for step in range(12):
            beat = step % 3 == 0; lean = 0.55 * np.sin(2 * np.pi * (b * 12 + step) / 48)
            s.hit(one("vsco/bdrum_fff_1"), at(step), 0.4 if beat else 0.13, 0, 1.45, 0.16)
            if step in GALLOP: s.note("cello", r - 12, at(step), 0.13, 0.5 if beat else 0.28, -0.2)
            if part != 2: s.note("violin", r + (12, 12 + third, 19, 24, 19, 12 + third)[step % 6], at(step), 0.12, (0.17 if part else 0.12) * (1.3 if beat else 1), lean)
            s.hit(one("vcsl/" + RATTLE[step % len(RATTLE)]), at(step), 0.12 if beat else 0.06, -lean, 1.1, 0.12)
        s.sing("cellos", r - 24 if r > -5 else r - 12, t, 12 * q, 0.24, 0.1, 0.1, 0.3)
        for step in (3, 9): s.hit(one(SNARE[b % 4]), at(step), 0.24 + 0.03 * part, 0.12, 1.0, 0.22)
        if part:
            for step in (0, 5, 6): s.note("viola", r, at(step), 0.14, 0.3, 0.35); s.note("bone short", r - 12, at(step), 0.16, 0.22, 0.3)
        if part in (1, 3):
            for k, step, long in (((7, 0, 5), (8, 5, 1), (7, 6, 6)), ((12, 0, 9), (10, 9, 3)), ((8, 0, 5), (7, 5, 1), (5, 6, 6)), ((7, 0, 11),), ((7, 0, 5), (8, 5, 1), (7, 6, 6)), ((15, 0, 9), (12, 9, 3)), ((12, 0, 5), (10, 5, 1), (8, 6, 6)), ((7, 0, 6), (11, 6, 5)))[b % 8]:
                s.note("horn", k - 12, at(step), long * q, 0.34, -0.35, 2)
                if part == 3: s.note("trumpet", k, at(step), long * q, 0.24, 0.25)
        if part == 2:
            # It hangs still overhead, and looks.
            s.note("tremolo", r + 12, t, 12 * q, 0.2, 0.4); s.note("tremolo", r + 12 + third, t, 12 * q, 0.16, -0.4)
            if b % 2: s.note("bass bone", r - 12, at(6), 6 * q, 0.3, 0.3)
        if turn:
            for i in range(6): s.hit(one(SNARE[i % 4]), at(6 + i), 0.12 + 0.05 * i, 0.15, 1.05, 0.16)
        if b % 8 == 0: s.hit(one(CRASH[part % 3]), t, 0.24, 0.3, 1.0, 2.0)
    s.master("score-ambush-heli", 0.2, 1.1, -16, 0.3, 0.6)


# ---- won: five blows and the echo ----
def won():
    q = 60 / 168 / 4; s = Song(2.9, 1.0)
    for step, r, long, g in ((0, 0, 2.4, .95), (3, 0, 1.4, .7), (5, 0, 1.4, .7), (7, -4, 2.4, .9), (10, -2, 1.6, .9), (12, 0, 26, 1.15)):
        w = step * q; d = long * q; last = step == 12
        for n, k, v, p in (("bass bone", -24, .7, .1), ("bass bone", -12, .5, -.2), ("bone", -12, .6, .35), ("bone", -5, .5, .5), ("horn", -12, .5, -.4), ("horn", -5, .5, -.5), ("horn", 0, .5, -.3), ("tuba", -24, .7, 0)): s.note(n, r + k, w, d, v * g, p, 2 if last and n in ("horn", "bone") else 1)
        for n, k, v, p in (("cello", -24, .6, -.3), ("cello", -12, .6, -.3), ("viola", 0, .4, .35), ("violin", 12, .35, -.45)): s.note(n, r + k, w, 0.25, v * g, p)
        if last:
            s.note("trumpet", 0, w, d, 0.4, -0.1, 2); s.note("trumpet", 7, w, d, 0.35, 0.2)
            for k in (-24, -12, -5): s.sing("cellos", k, w, d, 0.4, -0.2, 0.05, 0.6)
        big(s, w, 1.25 * g); kettle(s, -12 + (r if r > -6 else 0), w, 0.6 * g); s.hit(one(SNARE[step % 4]), w, 0.4 * g, 0.1, 0.85, 0.35); s.hit(one("vsco/brake_fff"), w, 0.16 * g, 0.4, 0.55, 0.8)
    for step, g in ((8.5, .4), (9, .5), (11, .5), (11.5, .65)): s.hit(one(SNARE[int(step) % 4]), step * q, 0.4 * g, 0.1, 0.9, 0.2)
    s.hit(one("naval-gun-0"), 12 * q, 0.5, 0, 0.9, 2.6); s.hit(one(CRASH[0]), 0, 0.45, 0.25, 0.95, 0.9); s.hit(one(CRASH[1]), 12 * q, 0.75, -0.2, 0.92, 3); s.hit(one("vsco/gong_hit_ff"), 12 * q, 0.4, 0, 0.8, 3)
    s.master("score-won", 0.22, 1.8, -13.5)


if __name__ == "__main__":
    t0 = time.time(); what = sys.argv[sys.argv.index("--") + 1]
    if what == "tune":
        for n in FAMILY: print("TUNE", n, [(m, round(p - m, 1)) for p, m, _ in family(n)][:16])
    else: globals()[what]()
    print("DONE", what, round(time.time() - t0, 1), "s")
