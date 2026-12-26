"""The kit of the trailer score: modelled drums and cymbals under the project's real drum, gun and metal recordings."""

from functools import lru_cache

import numpy as np
from dsp import R, band, fade, high, low, pitched, recording, seconds


def _norm(x):
    return x / np.abs(x).max()


def _stack(*parts):
    n = max(len(p) for p, _ in parts)
    out = np.zeros(n)
    for p, g in parts:
        out[: len(p)] += p * g
    return out


def _at_hit(x, before=0.002, share=0.25):
    """Trims a recording to just before its strike."""
    i = int(np.argmax(np.abs(x) > share * np.abs(x).max()))
    return x[max(0, i - seconds(before)) :]


def _head(f0, sweep, fall, decay, dur, seed, modes=((1, 1.0),)):
    """A struck skin: its pitch falls as the tension leaves it."""
    t, rng = np.arange(seconds(dur)) / R, np.random.default_rng(seed)
    out = np.zeros(len(t))
    for ratio, g in modes:
        phase = 2 * np.pi * np.cumsum(f0 * ratio * (1 + sweep * np.exp(-t / fall))) / R
        out += g * np.sin(phase + rng.uniform(0, 0.4)) * np.exp(-t / (decay / ratio**0.8))
    return fade(out, 0.0008, 0.02)


@lru_cache(None)
def kick(take=0):
    rng = np.random.default_rng(100 + take)
    body = _head(51, 2.6, 0.02, 0.13, 0.5, take)
    n = seconds(0.03)
    click = high(rng.standard_normal(n), 2500) * np.exp(-np.arange(n) / R / 0.004)
    skin = _at_hit(recording("Impact_Drum Hit_03.wav"))[: seconds(0.35)]
    skin = fade(high(skin, 70), 0.001, 0.15)
    return _norm(np.tanh(1.5 * _stack((body, 0.95), (click, 0.16), (_norm(skin), 0.32))))


@lru_cache(None)
def snare(take=0):
    rng = np.random.default_rng(200 + take)
    shell = _head(182 * rng.uniform(0.99, 1.01), 0.5, 0.012, 0.075, 0.4, take, ((1, 1.0), (1.59, 0.55), (2.14, 0.3), (2.92, 0.2)))
    t = np.arange(seconds(0.45)) / R
    wires = band(rng.standard_normal(len(t)), 1300, 9500) * (0.75 * np.exp(-t / 0.055) + 0.25 * np.exp(-t / 0.15))
    crack = _at_hit(recording("Model 12 K_17P.wav"))[: seconds(0.16)]
    crack = fade(high(crack, 250), 0.0005, 0.12)
    steel = _at_hit(recording("Metal_Sheets_Sledgehammer_Hit_02.wav"))[: seconds(0.25)]
    steel = fade(high(steel, 500), 0.0005, 0.2)
    return _norm(np.tanh(1.7 * _stack((_norm(shell), 0.7), (_norm(wires), 0.55), (_norm(crack), 0.5), (_norm(steel), 0.16))))


@lru_cache(None)
def tom(midi_hz, take=0):
    rng = np.random.default_rng(300 + take + int(midi_hz))
    body = _head(midi_hz, 0.45, 0.035, 0.24, 0.9, take, ((1, 1.0), (1.59, 0.35), (2.14, 0.18)))
    n = seconds(0.05)
    stick = band(rng.standard_normal(n), 700, 5000) * np.exp(-np.arange(n) / R / 0.008)
    skin = _at_hit(recording("03 Hit Big Drum.wav"))[: seconds(0.8)]
    skin = pitched(fade(high(skin, 45), 0.001, 0.4), midi_hz / 62)
    return _norm(np.tanh(1.3 * _stack((body, 0.9), (_norm(stick), 0.2), (_norm(skin), 0.45))))


@lru_cache(None)
def cymbal(kind, take=0):
    """Hundreds of unrelated modes, the high ones dying first, blurred by the
    wash that builds after the stick. Stereo."""
    dur, count, lo, hi, long, bow = {
        "crash": (4.0, 520, 330, 15500, 1.25, 0.9), "china": (2.6, 420, 420, 13000, 0.6, 1.2), "ride": (2.2, 300, 480, 13500, 0.7, 0.35),
        "hat": (0.22, 260, 2300, 15500, 0.035, 0.5), "open": (0.9, 300, 1500, 15500, 0.26, 0.8),
    }[kind]  # fmt: skip
    rng = np.random.default_rng(400 + take * 17 + len(kind))
    n = seconds(dur)
    t = np.arange(n, dtype=np.float32) / R
    out = np.zeros((n, 2), np.float32)
    for f in np.exp(rng.uniform(np.log(lo), np.log(hi), count)):
        g = rng.exponential(1) * (f / 3000) ** -0.25 * min(1.0, (f / (lo * 2)) ** 1.2)
        life = long * (f / 3000) ** -0.55 * rng.uniform(0.6, 1.5)
        y = g * np.sin(np.float32(2 * np.pi * f) * t + rng.uniform(0, 6.28)) * np.exp(-t / np.float32(life))
        s = rng.uniform(0.2, 0.8)
        out += y[:, None] * np.sqrt(np.array((1 - s, s), np.float32))
    wash = high(rng.standard_normal((n, 2)), 3500) * ((1 - np.exp(-t / 0.012)) * np.exp(-t / (long * 0.55)))[:, None]
    tick = high(rng.standard_normal((n, 2)), 5000) * np.exp(-t / 0.003)[:, None]
    out = out / np.abs(out).max() + bow * 0.09 * wash + 0.12 * tick
    return _norm(fade(high(out, lo * 0.8), 0.0004, dur * 0.25))


@lru_cache(None)
def boom(take=0):
    """The big concert drum: a recorded strike over a sinking tone."""
    a = _at_hit(recording("03 Hit Big Drum.wav"))[: seconds(4)]
    b = _at_hit(recording("Impact_Drum Hit_03.wav"))[: seconds(3)]
    sub = _head(37, 0.9, 0.06, 0.55, 2.5, take)
    return _norm(fade(_stack((_norm(a), 0.7), (_norm(b), 0.6), (sub, 0.55)), 0.0005, 1.0))


@lru_cache(None)
def iron(take=0):
    """Struck steel: plate, barrel or sheet, in turn."""
    name = ("Bluezone_BC0251_heavy_metal_impact_metal_plate_medium.wav", "Bluezone_BC0251_heavy_metal_impact_steel_barrel_01.wav", "Metal_Sheets_Sledgehammer_Hit_02.wav")[take % 3]
    return _norm(fade(high(_at_hit(recording(name)), 160), 0.0005, 0.4))


@lru_cache(None)
def slam():
    """The hit under the title."""
    a = _at_hit(recording("Trailer Hit Cavernous 10 Filtered_ Low End.wav"))
    b = _at_hit(recording("Boom 091.wav"))[: seconds(3.5)]
    return _norm(fade(_stack((_norm(a), 0.7), (_norm(b), 0.5), (_norm(low(iron(1), 3000)), 0.3)), 0.0005, 1.5))
