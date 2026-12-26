"""Struck and plucked strings of the trailer score: felt piano, clean and distorted guitar, bass."""

import numpy as np
from dsp import R, curve_ir, eq, fade, high, hz, low, resample_poly, seconds, through
from numba import njit


def piano(midi, vel=0.5, dur=2.0, seed=0):
    """A felted upright: three slightly unequal strings to a note, a soft
    hammer, the thud of the key. Stereo."""
    rng = np.random.default_rng(seed + int(midi) * 131)
    f0, n = float(hz(midi)), seconds(dur + 1.2)
    t = np.arange(n) / R
    stiff = 0.00035 * 2 ** ((midi - 60) / 14)
    cut = 750 + 2600 * vel**1.6
    out = np.zeros((n, 2))
    for k in range(1, 40):
        f = k * f0 * np.sqrt(1 + stiff * k * k)
        if f > 9000:
            break
        a = np.abs(np.sin(np.pi * k * 0.118)) / k**0.7 * np.exp(-((f / cut) ** 1.1))
        if a < 1e-5:
            continue
        fast, slow = 1.5 * (f0 / 260) ** -0.5 / (1 + f / 2500), 7.0 * (f0 / 260) ** -0.55 / (1 + f / 1500)
        for s in (-1, 0, 1):
            w = f * 2 ** ((s * 0.55 + rng.normal(0, 0.2)) / 1200)
            env = 0.72 * 10 ** (-3 * t / fast) + 0.28 * 10 ** (-3 * t / slow)
            tone = a * env * np.sin(2 * np.pi * w * t + rng.uniform(0, 0.8))
            side = 0.5 + 0.16 * s + rng.uniform(-0.12, 0.12) + (midi - 72) * 0.004
            out += tone[:, None] * np.sqrt((1 - side, side))
    rise = np.clip(t / (0.0045 - 0.002 * vel), 0, 1)
    out *= (rise * rise * (3 - 2 * rise))[:, None]
    off = seconds(dur)
    out[off:] *= np.exp(-np.arange(n - off) / R / 0.16)[:, None]
    thud = low(rng.standard_normal((n, 2)), 240, 3) * np.exp(-t / 0.028)[:, None] * 0.55
    felt = high(low(rng.standard_normal((n, 2)), 2400), 500) * np.exp(-t / 0.012)[:, None] * 0.05
    return fade(through(out + thud + felt, WOOD) * (0.25 + vel), 0.0005, 0.1)


WOOD = curve_ir(((30, -14), (70, -2), (150, 1), (400, 0), (1200, -1), (3000, -3), (7000, -9), (16000, -24)), ripple=2.6, seed=3)


@njit(cache=True)
def _string(freq, noise, damp, loss):
    n = len(freq)
    out, line = np.zeros(n), np.zeros(8192)
    w, lp, dc = 0, 0.0, 0.0
    for i in range(n):
        d = R / freq[i] - damp / (1 - damp) - 0.5
        k = int(d)
        fr = d - k
        a, b = line[(w - k) & 8191], line[(w - k - 1) & 8191]
        x = a + fr * (b - a)
        lp = (1 - damp) * x + damp * lp
        dc += 0.0008 * (lp - dc)
        v = lp * loss[i] - dc * 0.02 + (noise[i] if i < len(noise) else 0.0)
        w = (w + 1) & 8191
        line[w] = v
        out[i] = v
    return out


def pluck(midi, dur, vel=0.8, ring=3.0, damp=0.25, pick=0.13, bend=None, rng=None, release=0.03):
    """A plucked string. `damp` darkens it, `ring` is its decay in seconds,
    `bend` moves the pitch in half tones over time."""
    rng = rng or np.random.default_rng(0)
    n = seconds(dur + release)
    t = np.arange(n) / R
    cents = 14 * vel * np.exp(-t / 0.05) + rng.normal(0, 2.5)
    freq = hz(midi) * 2 ** (cents / 1200 + (0 if bend is None else bend(t) / 12))
    period = R / float(hz(midi))
    burst = rng.standard_normal(int(period)) + 1.5 * np.linspace(1, -1, int(period))
    burst = low(np.concatenate((burst, np.zeros(int(period)))), 1800 + 7500 * vel, 1)
    comb = np.zeros(len(burst) + int(period * pick) + 1)
    comb[: len(burst)] += burst
    comb[int(period * pick) : int(period * pick) + len(burst)] -= burst
    loss = np.full(n, 10 ** (-3 / float(hz(midi)) / ring))
    y = _string(freq, comb * vel, damp, loss)
    return fade(y / 2.5, 0.0005, release)


def guitar_di(events, length, seed):
    """One take of a rhythm part on one guitar: `(time, seconds, midi notes,
    velocity, muted)`. The strings of a chord share the amplifier, as they must."""
    rng = np.random.default_rng(seed)
    out = np.zeros(seconds(length))
    for at, dur, notes, vel, muted in events:
        at = max(0, at + rng.normal(0, 0.0035))
        for j, m in enumerate(notes):
            v = vel * rng.uniform(0.88, 1.06)
            y = pluck(m, dur, v, 0.32 if muted else 5.5, 0.5 if muted else 0.2, rng.uniform(0.09, 0.15), rng=rng, release=0.012 if muted else 0.03)
            i = seconds(at + j * rng.uniform(0.001, 0.004))
            y = y[: max(0, len(out) - i)]
            out[i : i + len(y)] += y * (1.25 if muted else 0.8)
    return out


def lead_di(notes, length, seed, shift=0):
    """A sung lead line `(time, seconds, midi, velocity)` with late vibrato and small slides."""
    rng = np.random.default_rng(seed)
    out, before = np.zeros(seconds(length)), None
    for at, dur, m, vel in notes:
        m = m + shift
        rate, deep, phase = rng.uniform(5.1, 5.7), rng.uniform(0.2, 0.3), rng.uniform(0, 6)
        slide = 0 if before is None or abs(before - m) > 5 else (before - m) * 0.6

        def bend(t, slide=slide, rate=rate, deep=deep, phase=phase):
            return slide * np.exp(-t / 0.022) + deep * np.clip((t - 0.16) / 0.25, 0, 1) * np.sin(2 * np.pi * rate * t + phase)

        y = pluck(m, dur + 0.02, vel, 14, 0.12, 0.2, bend, rng, 0.04)
        y = y * np.minimum(1, 0.75 + np.arange(len(y)) / R * 2)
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
        e = max(x[i], e * 0.9993)
        g += (min(1.0, max(0.0, (e - 0.004) / 0.01)) - g) * 0.01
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
    for at, dur, m, vel in events:
        y = pluck(m, dur, vel, 3.5, 0.32, 0.1, rng=rng, release=0.025)
        i = seconds(max(0, at + rng.normal(0, 0.003)))
        y = y[: max(0, len(di) - i)]
        di[i : i + len(y)] += y
    under = low(di, 230, 2)
    grit = resample_poly(np.tanh(14 * resample_poly(high(di, 160, 1), 2, 1)), 1, 2)[: len(di)]
    grit = eq(grit, (60, -30), (180, -6), (700, 0), (1400, 2), (2800, 1), (4200, -10), (8000, -40))
    return under / (under.std() + 1e-9) * 0.16 + dirt * grit / (grit.std() + 1e-9) * 0.07

