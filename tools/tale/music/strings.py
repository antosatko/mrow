"""Guitars and bass of the trailer score: recorded strings, played into modelled amplifiers."""

import band
import numpy as np
from dsp import R, curve_ir, eq, fade, high, low, resample_poly, seconds, through
from numba import njit
from sustained import ease


def pluck(kind, midi, dur, vel, turn=0, bend=None, release=0.03):
    """One recorded string, straight from the pickup, in mono."""
    y = band.note(kind, midi, dur + release, vel, turn, bend=bend)[0].mean(1)
    n = seconds(release)
    y = y * vel**0.7
    y[-n:] *= ease(np.linspace(0, 1, n))
    return fade(y, 0.0005, 0.002)


def guitar_di(events, length, seed):
    """One take of a rhythm part on one guitar: `(time, seconds, midi notes,
    velocity, muted)`. The strings of a chord share the amplifier, as they must."""
    rng = np.random.default_rng(seed)
    out = np.zeros(seconds(length))
    for at, dur, notes, vel, muted in events:
        at = max(0, at + rng.normal(0, 0.0035))
        for j, m in enumerate(notes):
            v = vel * rng.uniform(0.88, 1.06)
            kind = ("mute-" if muted else "guitar-") + ("green", "black")[seed % 2]
            y = pluck(kind, m, dur, min(v, 0.99), rng.integers(2), release=0.14 if muted else 0.16 if dur < 1 else 0.5)
            if muted:  # the palm on the strings
                y *= np.exp(-np.arange(len(y)) / R / 0.11)
            i = seconds(at + j * rng.uniform(0.001, 0.004))
            y = y[: max(0, len(out) - i)]
            out[i : i + len(y)] += y * (1.3 if muted else 1.0)
    return out


def lead_di(notes, length, seed, shift=0):
    """A sung lead line `(time, seconds, midi, velocity)` with late vibrato and small slides."""
    rng = np.random.default_rng(seed)
    out, before = np.zeros(seconds(length)), None
    for j, (at, dur, m, vel) in enumerate(notes):
        m = m + shift
        rate, deep, phase = rng.uniform(5.1, 5.7), rng.uniform(0.2, 0.3), rng.uniform(0, 6)
        slide = 0 if before is None or abs(before - m) > 5 else (before - m) * 0.6

        def bend(t, slide=slide, rate=rate, deep=deep, phase=phase):
            return slide * np.exp(-t / 0.022) + deep * np.clip((t - 0.16) / 0.25, 0, 1) * np.sin(2 * np.pi * rate * t + phase)

        y = pluck(("guitar-green", "guitar-black")[seed % 2], m, dur + 0.02, min(vel, 0.99), seed, bend, 0.9 if j == len(notes) - 1 else 0.14)
        y = y * np.minimum(1, 0.2 + np.arange(len(y)) / R * 13)  # a soft pick
        i = seconds(max(0, at + rng.normal(0, 0.005)))
        y = y[: max(0, len(out) - i)]
        out[i : i + len(y)] += y
        before = m
    return out


def _cab(seed):
    points = ((30, -40), (65, -10), (95, 2), (130, 3), (220, 0), (420, -4.5), (800, -2), (1500, 1), (2600, 4.5), (3800, 3), (5000, -5), (6500, -20), (9000, -42), (16000, -70))
    return curve_ir(points, 2048, 2.2, seed, 0.07)


def amplifier(di, gain=26.0, seed=0, tight=120):
    """A high-gain amplifier: low end cut before the valves, mids pushed into
    them, two stages at four times the rate, a speaker, and a gate."""
    x = high(di, tight, 1)
    x = eq(x, (60, -8), (200, -2), (750, 6), (1600, 4), (4000, 0), (9000, -10))
    x = x / (np.sqrt((x[np.abs(x) > 0.02 * np.abs(x).max()] ** 2).mean()) + 1e-9) * 0.2
    gate = _gate(np.abs(x))
    up = resample_poly(x, 4, 1)
    up = np.tanh(gain * up + 0.25) - np.tanh(0.25)
    fs = 4 * R
    up = high(up, 90 * R / fs, 1)
    up = low(up, 7000 * R / fs, 1)
    up = np.tanh(2.6 * up + 0.12) - np.tanh(0.12)
    y = resample_poly(up, 1, 4)[: len(x)]
    return through(y * gate, _cab(seed))


@njit(cache=True)
def _gate(x):
    y, e, g = np.empty_like(x), 0.0, 0.0
    for i in range(len(x)):
        e = max(x[i], e * 0.9998)
        want = min(1.0, max(0.0, (e - 0.0015) / 0.006))
        g += (want - g) * (0.01 if want > g else 0.0006)
        y[i] = g
    return y


def clean(di, seed=0):
    """A dark clean amplifier with the edge just rounded."""
    y = np.tanh(di * 1.6)
    return through(y, curve_ir(((50, -20), (110, 0), (400, -1), (1500, 0), (2800, 1), (4500, -7), (8000, -30)), 2048, 1.6, seed + 9))


def bass(events, length, seed=1, dirt=0.5):
    """Picked bass: the clean low string and a growl of its mids."""
    rng = np.random.default_rng(seed)
    di = np.zeros(seconds(length))
    for j, (at, dur, m, vel) in enumerate(events):
        y = pluck("bass", m, dur, min(vel, 0.99), j, release=0.12)
        i = seconds(max(0, at + rng.normal(0, 0.003)))
        y = y[: max(0, len(di) - i)]
        di[i : i + len(y)] += y
    under = low(di, 230, 2)
    grit = resample_poly(np.tanh(14 * resample_poly(high(di, 160, 1), 2, 1)), 1, 2)[: len(di)]
    grit = eq(grit, (60, -30), (180, -6), (700, 0), (1400, 2), (2800, 1), (4200, -10), (8000, -40))
    return under / (under.std() + 1e-9) * 0.16 + dirt * grit / (grit.std() + 1e-9) * 0.07

