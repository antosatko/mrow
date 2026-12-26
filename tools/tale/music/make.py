"""Mixes and masters the trailer score, and writes the mix, its stems and the cue sheet.

python tools/tale/music/make.py [name]     into trailer/new/music/
python tools/tale/music/check.py           measures what was written

Needs numpy, scipy, numba, matplotlib and ffmpeg, the files of recordings/ and,
once, `samples.py` for the instruments.
"""

import json
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import score
from dsp import OUT, R, db, eq, follow, high, limit_gain, loudness, low, seconds, squash, wet, write
from theme import BAR, BARS, BEAT, CLUES, FPS, LENGTH, LINES, ORIGIN, SPIRES, Q, at

TARGET = -14.0
# Track: stem, loudness of its louder passages (LUFS), hall, stage and room
# sends, and an equaliser as (Hz, dB) points.
DESK = {
    "piano": ("theme", -26, 0.32, 0.18, 0, ((30, -12), (90, -1), (300, 1), (1200, 0), (2500, -4), (12000, -8))),
    "cello": ("theme", -21.5, 0.34, 0.22, 0, ((50, -12), (110, 1), (350, 1), (900, -1), (1500, -7), (2200, -14), (3500, -19), (12000, -24))),
    "brass": ("theme", -20, 0.32, 0.25, 0, ((50, -14), (110, -2), (300, -1), (1500, 1), (12000, 0))),
    "strings": ("theme", -20, 0.36, 0.22, 0, ((80, -20), (220, -1), (500, 0), (1500, -1), (3000, -5), (12000, -5))),
    "lead": ("theme", -18.5, 0.16, 0.14, 0, ((80, -24), (300, 0), (900, 0), (2500, -3), (12000, -8))),
    "kit": ("rhythm", -17, 0.05, 0.06, 0.24, ((28, -18), (55, 1), (300, -2), (3000, 1.5), (10000, 2))),
    "toms": ("rhythm", -21, 0.16, 0.2, 0.15, ((35, -14), (75, 1), (350, -3), (3000, 2), (12000, 0))),
    "metal": ("rhythm", -26, 0.28, 0.2, 0.1, ((80, -20), (250, -2), (1500, 0), (12000, -2))),
    "guitars": ("rhythm", -17.5, 0.03, 0.05, 0.12, ((50, -30), (85, -3), (120, 0), (350, -2), (1600, 1), (4000, 0), (12000, -4))),
    "clean": ("rhythm", -27, 0.26, 0.2, 0, ((60, -16), (130, -1), (2000, 0), (12000, 0))),
    "spiccato": ("rhythm", -24, 0.22, 0.25, 0, ((50, -14), (110, 0), (400, -1), (3000, 2), (12000, 0))),
    "bass": ("low", -17.5, 0, 0, 0.04, ((28, -20), (45, 0), (75, 1), (250, -3), (900, 0), (12000, -6))),
    "timpani": ("rhythm", -24, 0.3, 0.2, 0, ((45, -10), (80, 0), (300, -1), (12000, -3))),
    "organ": ("atmosphere", -25, 0.3, 0.15, 0, ((36, -12), (70, -3), (300, 0), (3000, -1), (12000, -4))),
    "low": ("low", -23, 0.14, 0.18, 0, ((26, -20), (42, -1), (90, 0), (300, -2), (12000, 0))),
    "boom": ("low", -21, 0.2, 0.12, 0, ((24, -24), (36, -2), (60, 0), (200, -2), (2000, 0), (12000, 0))),
    "pad": ("atmosphere", -27, 0.4, 0.2, 0, ((80, -16), (200, -2), (1000, 0), (12000, 0))),
    "choir": ("atmosphere", -22, 0.5, 0.2, 0, ((90, -20), (200, -3), (900, 0), (5000, 1), (12000, 2))),
    "clue": ("atmosphere", -28.5, 0.55, 0.2, 0, ((150, -20), (300, 0), (12000, 0))),
    "texture": ("atmosphere", -26, 0.3, 0.2, 0, ((35, -20), (90, -4), (300, 0), (12000, 0))),
}  # fmt: skip
STEMS = ("theme", "rhythm", "low", "atmosphere")
# The whole mix, in dB, at quavers of the piece: the quiet stays quiet enough
# for engines, and the two peaks stand above the rest.
RIDE = [
    ((0, 0), 0), ((3, 0), 0), ((4, 0), -1.5), ((5, 11), -1.5), ((6, 0), -1), ((9, 10), -0.5), ((10, 0), -5), ((12, 8), -3), ((12, 10), -9),
    ((13, 0), 0), ((14, 11), 0), ((15, 0), -1.5), ((17, 11), -1), ((18, 0), -0.5), ((20, 11), 0), ((21, 0), -4), ((23, 8.5), 1), ((24, 0), 1.6),
    ((31, 6.8), 1.6), ((31, 8.5), -11), ((31, 11.6), -3), ((32, 0), 0.8), ((35, 10), 0.8), ((36, 1), -5), ((37, 0), -5), ((38, 8.8), 0),
    ((38, 9.6), -14), ((38, 11.9), -20), ((39, 0), 1.4), ((42, 0), 1.4),
]  # fmt: skip


def channel(name, x, kicks):
    """One track through its own equaliser, level and compressor."""
    level, points = DESK[name][1], DESK[name][5]
    x = eq(high(x, 26), *points)
    if name in ("bass", "guitars", "low"):
        x = x * kicks[:, None] ** (1.0 if name == "bass" else 0.35)
    x = x * db(level - loudness(x))
    if name in ("kit", "bass", "lead", "brass", "toms"):
        x = squash(x, level + 3, 2.5, 0.012, 0.1)
    if name in ("kit", "toms", "boom", "metal"):  # round off the odd spike
        top = 0.55 * np.abs(x).max()
        x = np.tanh(x / top) * top
    if name in ("bass", "boom", "low"):  # one centre below 110 Hz
        x = x - low(x, 110) + low(x.mean(1), 110)[:, None]
    return x


def desk(tracks):
    stems = {k: np.zeros((seconds(LENGTH), 2)) for k in STEMS}
    sends, kicks = {}, _duck(tracks["kit"])
    with ThreadPoolExecutor(2) as pool:
        for name, x in zip(tracks, pool.map(lambda n: channel(n, tracks[n], kicks), tracks)):
            stem = DESK[name][0]
            stems[stem] += x
            for kind, g in zip(("hall", "stage", "room"), DESK[name][2:5]):
                if g:
                    sends[stem, kind] = sends.get((stem, kind), 0) + x * g
        for (stem, _), y in zip(sends, pool.map(lambda k: wet(sends[k], k[1]), sends)):
            stems[stem] += y
    return stems


def _duck(kit):
    """The kick makes room for itself under the bass."""
    e = follow(np.abs(low(kit.mean(1), 90)), np.exp(-1 / (0.002 * R)), np.exp(-1 / (0.07 * R)))
    return 1 - 0.55 * np.minimum(1, e / (np.percentile(e, 99.5) + 1e-9))


def master(stems):
    """Every step is one gain or one filter for all stems, so they add up to the mix."""
    n = seconds(LENGTH)
    t = np.arange(n) / R
    ride = db(np.interp(t, [at(*p) for p, _ in RIDE], [g for _, g in RIDE]))
    # Under water between the wave and the Spires.
    hit, out = at(31, 6), at(SPIRES)
    drown = np.interp(t, (hit + 0.12, hit + 0.4, out - 0.12, out - 0.01), (0, 0.85, 0.85, 0))[:, None]
    end = np.interp(t, (0, 0.05, LENGTH - 0.9, LENGTH), (0, 1, 1, 0))
    for k, x in stems.items():
        if k != "atmosphere":
            x = x * (1 - drown) + low(x, 380) * drown
        stems[k] = x * (ride * end)[:, None]
    mix = sum(stems.values())
    glue = squash(np.abs(mix).max(1)[:, None] * np.ones(2), 20 * np.log10(np.abs(mix).max()) - 11, 1.6, 0.03, 0.25)
    glue = glue[:, 0] / (np.abs(mix).max(1) + 1e-12)
    glue = np.where(np.abs(mix).max(1) > 1e-7, glue, 1)
    gain = db(TARGET - loudness(mix * glue[:, None]))
    for _ in range(4):
        g = glue * gain
        g = g * limit_gain(mix * g[:, None])
        gain *= db(TARGET - loudness(mix * g[:, None]))
    print(f"limiter: deepest {20 * np.log10((g / (glue * gain)).min()):.1f} dB")
    return mix * g[:, None], {k: x * g[:, None] for k, x in stems.items()}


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


def main():
    name = sys.argv[1] if len(sys.argv) > 1 else "tale"
    tracks = score.compose().render()
    mix, stems = master(desk(tracks))
    write(OUT / f"{name}.wav", mix)
    write(OUT / f"{name}.mp3", mix)
    for k, x in stems.items():
        write(OUT / f"{name}-{k}.wav", x)
    (OUT / "cues.json").write_text(json.dumps(cues(), indent=1), encoding="utf-8")
    print(f"{LENGTH:.3f} s, {loudness(mix):.2f} LUFS, into {OUT}")


if __name__ == "__main__":
    main()
