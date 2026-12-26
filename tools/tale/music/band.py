"""Plays the recorded instruments that samples.py fetches: picks a take for each note, tunes it, and joins notes into phrases."""

import json
from functools import lru_cache

import numpy as np
import sustained
from dsp import R, fade, high, low, seconds, sound
from samples import HOME

# Recordings per section, how early it must start to sound in time at most
# (s), its seat (0 left, 1 right), how much of the modelled section fills it out.
CHAIRS = {
    "violins": ("violins", 0.09, 0.3, 0.3), "violas": ("violas", 0.09, 0.6, 0.3), "cellos": ("cellos", 0.08, 0.68, 0.25),
    "basses": ("basses", 0.07, 0.72, 0.3), "cello": ("cello", 0.06, 0.54, 0.0), "horns": ("horns", 0.05, 0.36, 0.25),
    "trombones": ("trombones", 0.04, 0.64, 0.25), "tuba": ("tuba", 0.04, 0.6, 0.0), "organ": ("organ", 0.03, 0.5, 0.0),
}  # fmt: skip


@lru_cache(None)
def takes(instrument):
    """`(midi, loudness, file, start)` of every recording of an instrument."""
    notes = json.loads((HOME / "notes.json").read_text(encoding="utf-8"))
    return [(n.get("midi", 0.0), n["rms"], k, n["start"], n["peak"]) for k, n in notes.items() if k.split("/")[0] == instrument]


@lru_cache(160)
def load(name):
    return sound(HOME / name).astype(np.float32)


def choose(instrument, midi, vel, turn=0, away=0):
    """The recording for a note: nearest in pitch (`away` takes the next
    nearest), then by force, then in turn among the equals."""
    every = takes(instrument)
    pitches = sorted({round(t[0] * 2) / 2 for t in every}, key=lambda p: abs(p - midi))
    near = pitches[min(away, len(pitches) - 1)]
    here = sorted((t for t in every if abs(t[0] - near) < 0.26), key=lambda t: t[1])
    k = min(int(vel * len(here)), len(here) - 1)
    # Round robins differ by little; stay within one step of the right force.
    return here[max(0, min(len(here) - 1, k - turn % 2))]


def stretch(x, ratio):
    """Plays at `ratio`, which may be a curve over the output's samples."""
    if np.ndim(ratio) == 0:
        q = np.arange(int((len(x) - 2) / ratio)) * ratio
    else:
        q = np.cumsum(ratio)
        q = q[q < len(x) - 2]
    i = q.astype(int)
    f = (q - i)[:, None]
    a, b, c, d = x[np.maximum(i - 1, 0)], x[i], x[i + 1], x[np.minimum(i + 2, len(x) - 1)]
    return b + 0.5 * f * (c - a + f * (2 * a - 5 * b + 4 * c - d + f * (3 * (b - c) + d - a)))


def longer(x, n):
    """Holds a note past its recording by crossing back into its middle."""
    if len(x) >= n:
        return x[:n]
    a, b = int(len(x) * 0.35), int(len(x) * 0.8)
    w = min((b - a) // 2, seconds(0.35))
    ramp = np.linspace(0, 1, w)[:, None]
    out = x[:b]
    while len(out) < n:
        more = x[a - w : b]
        out = np.concatenate((out[:-w], out[-w:] * np.sqrt(1 - ramp) + more[:w] * np.sqrt(ramp), more[w:]))
    return out[:n]


def note(instrument, midi, dur, vel, turn=0, away=0, bend=None, skip=0.0):
    """One tuned note at a level set by `vel` alone, and the time from its
    start until it speaks."""
    m, rms, name, start, _ = choose(instrument, midi, vel, turn, away)
    x = load(name)[start + seconds(skip) :]
    n = seconds(dur)
    ratio = 2 ** ((midi - m) / 12)
    y = stretch(x, ratio if bend is None else ratio * 2 ** (bend(np.arange(n) / R) / 12))
    y = longer(y, n) if bend is None else y[:n]
    env = np.abs(y[: seconds(0.3)]).max(1)
    speaks = int(np.argmax(np.maximum.accumulate(env) > 0.5 * env.max())) if len(env) else 0
    return y / (rms + 1e-9) * 0.1, speaks / R


def play(section, notes, length, seed=0, style="legato", vowel=None, swell=0.12, **how):
    """A phrase, as `sustained.play` takes it, on recordings where there are any."""
    model = lambda: sustained.play(section, notes, length, seed, style, swell=swell, **({"vowel": vowel} if vowel else {}), **how)  # noqa: E731
    if section not in CHAIRS:
        return model()
    name, early, seat, fill = CHAIRS[section]
    name += {"short": "-short", "tremolo": "-trem"}.get(style, "") if section in ("violins", "violas", "cellos", "basses") else ""
    name = name if takes(name) else name.split("-")[0]
    rng, out = np.random.default_rng(seed + 11), np.zeros((seconds(length), 2))
    solo = section in ("cello", "tuba", "organ")
    notes = sorted(notes)
    for j, (at, dur, m, vel) in enumerate(notes):
        tied = style == "legato" and j > 0 and abs(at - notes[j - 1][0] - notes[j - 1][1]) < 0.02
        follows = style == "legato" and j + 1 < len(notes) and abs(notes[j + 1][0] - at - dur) < 0.02
        for desk in range(1 if solo else 2):
            skip = 0.1 if tied and section != "organ" else 0.0
            y, speaks = note(name, m, dur + 1.0, min(vel, 0.99), j + desk, desk, skip=skip)
            t = np.arange(len(y)) / R
            if style == "short":
                env = np.interp(t, (0, dur * 1.1, dur * 1.1 + 0.2), (1, 1, 0))
            else:
                end = dur - 0.02
                rise = 0.11 if tied else 0.02 + 0.1 * (1 - min(vel, 1))
                env = np.interp(t, (0, rise, max(rise + 0.01, dur * 0.5), end), (0, 1 - swell, 1, 1 - swell * 0.8))
                env *= sustained.ease((t - end) / (0.17 if follows else 0.75))
            y = fade(y * env[:, None] * vel**1.3, 0.001, 0.02)
            at_ = at - min(speaks, early) + (0 if solo else rng.normal(0, 0.007) + 0.009 * desk)
            side = np.clip(seat + (0.22 if desk else -0.12) * (0 if solo else 1), 0, 1)
            y = y * np.sqrt(np.array((1 - side, side))) * 1.41
            k = seconds(at_)
            y = y[max(0, -k) :]
            k = max(0, k)
            y = y[: max(0, len(out) - k)]
            out[k : k + len(y)] += y * (0.7 if desk else 1)
    if fill:
        body = model()
        out += body * fill * out.std() / (body.std() + 1e-9)
    return out


def struck(instrument, vel, turn=0, ratio=1.0, dur=None, close=None):
    """One hit of a drum or cymbal, cut at its start, peak at 1."""
    every = sorted((t for t in takes(instrument) if close is None or close in t[2]), key=lambda t: t[4])
    k = int(np.clip(vel, 0, 0.999) * len(every))
    _, _, name, start, _ = every[max(0, k - turn % 3)]
    x = load(name)[start:]
    x = x if ratio == 1 else stretch(x, ratio)
    x = x[: seconds(dur)] if dur else x
    return fade(x / (np.abs(x).max() + 1e-9), 0.0003, min(0.3, len(x) / R / 3))


def piano(midi, vel, dur, turn=0):
    """The upright, played softly behind felt."""
    y, _ = note("piano", midi, dur + 0.9, vel, turn)
    y = high(y, 0.6 * 440 * 2 ** ((midi - 69) / 12), 3)  # not the thump of the key
    off = seconds(dur)
    y = y * np.interp(np.arange(len(y)), (0, off, off + seconds(0.35)), (1, 1, 0))[:, None]
    return fade(low(y, 900 + 2600 * vel, 1), 0.006, 0.05) * vel**1.2 * 1.6
