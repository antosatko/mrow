"""Renders the parts of the trailer score: jobs placed in time on tracks, worked by two processes, finished ones kept."""

import hashlib
import inspect
import tempfile
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from pathlib import Path

import band
import drums
import dsp
import numpy as np
import strings
import sustained
from dsp import curve_ir, eq, fade, pitched, recording, seconds, through, wet

KEEP = Path(tempfile.gettempdir()) / "mrow-tale-music"


def glass(midi, dur):
    """The clue's voice: a rubbed glass left to ring, tuned. The recording
    throbs while the finger moves, so only what follows is used, its slow
    dying away held up in part."""
    x = recording("Crystal_ Glass_ Huge_ Tone_ Rubbing_ Musical_04.wav", 28.2, 8.0)
    x = x * 10 ** (np.minimum(np.arange(len(x)) / 48000 * 7, 21) / 20)
    s = np.abs(np.fft.rfft(x * np.hanning(len(x)), 1 << 21))
    lo, hi = (int(f * (1 << 21) / 48000) for f in (230, 290))
    f0 = (lo + s[lo:hi].argmax()) * 48000 / (1 << 21)
    y = pitched(x, 440 * 2 ** ((midi - 69) / 12) / f0)
    n = min(len(y) - seconds(0.05), seconds(dur + 0.8))
    y = np.stack((y[:n], y[seconds(0.05) :][:n]), 1)
    return fade(y / y.std(), min(0.25, dur * 0.35), dur * 0.7 + 0.5)


def phrase(section, notes, length, seed=0, **how):
    return band.play(section, notes, length, seed, **how)


def piano(notes, length, seed=0):
    rng, out = np.random.default_rng(seed), np.zeros((seconds(length), 2))
    for i, (t, dur, m, vel) in enumerate(notes):
        y = band.piano(m, min(0.99, vel * rng.uniform(0.92, 1.06)), dur, i)
        k = seconds(max(0, t + rng.normal(0, 0.008)))
        y = y[: max(0, len(out) - k)]
        out[k : k + len(y)] += y
    return out


def rhythm_guitars(events, length, seed=0, gain=26.0):
    """The part played four times, two to each side, through two amplifiers."""
    out = np.zeros((seconds(length), 2))
    for i, side in enumerate((0.02, 0.98, 0.14, 0.86)):
        y = strings.amplifier(strings.guitar_di(events, length, seed + i), gain * (1 if i < 2 else 0.7), i // 2)
        out += y[:, None] * np.sqrt((1 - side, side)) * (1 if i < 2 else 0.6)
    return out


def lead_guitar(notes, length, seed=0, shift=0):
    y = strings.amplifier(strings.lead_di(notes, length, seed, shift), 9, 2 + seed, 160)
    return through(y, curve_ir(((80, -20), (250, -1), (700, 2), (1500, 0), (2500, -5), (4000, -10), (7000, -24))))


def clean_guitar(notes, length, seed=0):
    rng, out = np.random.default_rng(seed), np.zeros((seconds(length), 2))
    for i, side in enumerate((0.22, 0.78)):
        di = np.zeros(len(out))
        for t, dur, m, vel in notes[i::2]:
            y = strings.pluck(("guitar-green", "guitar-black")[i], m, dur, min(0.99, vel * rng.uniform(0.85, 1.1)), release=0.9)
            k = seconds(max(0, t + rng.normal(0, 0.005)))
            y = y[: max(0, len(di) - k)]
            di[k : k + len(y)] += y
        out += strings.clean(di, i)[:, None] * np.sqrt((1 - side, side))
    return out


def bass_guitar(events, length, dirt=0.5):
    return strings.bass(events, length, dirt=dirt)


def hits(events, length, seed=0):
    """Drums `(time, name, velocity, side)`. Softer strikes are also darker,
    and no strike sounds quite like the one before."""
    rng, out = np.random.default_rng(seed), np.zeros((seconds(length), 2))
    for i, (t, name, vel, side) in enumerate(sorted(events)):
        kind, _, arg = name.partition(":")
        vel = float(np.clip(vel * rng.uniform(0.92, 1.05), 0, 1))
        x = drums.strike(kind, arg, vel, i)
        if vel < 0.7 and kind == "iron":
            x = eq(x, (100, 0), (1500, 0), (5000, -14 * (0.7 - vel)), (12000, -26 * (0.7 - vel)))
        x = x if x.ndim == 2 else x[:, None] * np.sqrt((1 - side, side)) * 1.414
        k = seconds(max(0, t + rng.normal(0, 0.003 if vel > 0.6 else 0.005)))
        x = x[: max(0, len(out) - k)]
        out[k : k + len(x)] += x * vel**1.4
    return out


def tape(name, length, start=0.0, take=None, ratio=1.0, fade_in=0.02, fade_out=0.3, backwards=False):
    """A recording, slowed or sped, or run backwards."""
    x = pitched(recording(name, start, take, mono=False), ratio)
    x = x[::-1] if backwards else x
    return fade(x[: seconds(length)], fade_in, fade_out)


def inhale(section, notes, length, seed=0, **how):
    """A chord's own echo in the hall, run backwards into the next downbeat."""
    x = sustained.play(section, notes, length, seed, **how)
    y = wet(x, "hall")[::-1]
    return fade(y * np.linspace(0, 1, len(y))[:, None] ** 1.5, 0.05, 0.012)


@lru_cache(None)
def _code(made):
    """The source a part depends on, so that an edit renders only its own instrument again."""
    take = (band.takes, band.load, band.choose, band.stretch, band.longer, band.note)
    used = {"hits": (drums, *take, band.struck), "phrase": (sustained, *take, band.play), "piano": (*take, band.piano), "inhale": (sustained,)}.get(made, (strings, *take) if made not in ("tape", "glass") else (dsp,))
    return hashlib.sha1(("".join(map(inspect.getsource, used)) + inspect.getsource(globals()[made])).encode()).hexdigest()


def _work(job):
    made, args, kw, path = job
    if not path.exists():
        x = globals()[made](*args, **kw)
        x = x if x.ndim == 2 else np.stack([x, x], 1)
        part = path.with_suffix(".part.npy")
        np.save(part, fade(x, 0.0005, 0.4).astype(np.float32))
        part.replace(path)


class Stage:
    """Collects jobs, then renders them onto tracks as long as the piece."""

    def __init__(self, length):
        self.jobs, self.length = [], length

    def add(self, track, start, made, /, *args, gain=1.0, **kw):
        name = hashlib.sha1(repr((_code(made), made, args, sorted(kw.items()))).encode()).hexdigest()
        self.jobs.append((track, start, gain, (made, args, kw, KEEP / f"{name}.npy")))

    def play(self, track, made, notes, *args, tail=1.5, **kw):
        """Adds a part whose events carry their own times in the piece."""
        t0 = max(0.0, min(n[0] for n in notes) - 0.15)
        end = max(n[0] + (n[1] if not isinstance(n[1], str) else 3.0) for n in notes)
        local = [(round(n[0] - t0, 6), *n[1:]) for n in notes]
        if made in ("phrase", "inhale"):
            self.add(track, t0, made, args[0], local, end - t0 + tail, *args[1:], **kw)
        else:
            self.add(track, t0, made, local, end - t0 + tail, *args, **kw)

    def render(self):
        KEEP.mkdir(exist_ok=True)
        todo = list({j[3][3]: j[3] for j in self.jobs if not j[3][3].exists()}.values())
        if todo:
            with ProcessPoolExecutor(2) as pool:
                list(pool.map(_work, todo))
        tracks = {}
        for track, start, gain, (_, _, _, path) in self.jobs:
            out = tracks.setdefault(track, np.zeros((seconds(self.length), 2)))
            x, i = np.load(path), seconds(start)
            skip = max(0, -i)
            x = x[skip : skip + len(out) - max(i, 0)]
            out[max(i, 0) : max(i, 0) + len(x)] += x * gain
        return tracks
