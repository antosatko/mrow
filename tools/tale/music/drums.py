"""The kit of the trailer score: recorded drums and cymbals, stiffened with modelled skins and the project's gun and metal recordings."""

from functools import lru_cache

import band
import numpy as np
from dsp import R, fade, high, low, pitched, recording, seconds
from dsp import band as between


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
    wires = between(rng.standard_normal(len(t)), 1300, 9500) * (0.75 * np.exp(-t / 0.055) + 0.25 * np.exp(-t / 0.15))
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
    stick = between(rng.standard_normal(n), 700, 5000) * np.exp(-np.arange(n) / R / 0.008)
    skin = _at_hit(recording("03 Hit Big Drum.wav"))[: seconds(0.8)]
    skin = pitched(fade(high(skin, 45), 0.001, 0.4), midi_hz / 62)
    return _norm(np.tanh(1.3 * _stack((body, 0.9), (_norm(stick), 0.2), (_norm(skin), 0.45))))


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


TOMS = ((74, "tom_floor"), (96, "tom_mlow"), (120, "tom_xmed"), (999, "tom_vhi"))


@lru_cache(400)
def strike(kind, arg, vel, turn):
    """Any hit of the kit by name. The recording gives it air and life, the
    model below it the weight and the edge that a loud mix asks for."""
    layer = lambda *a, **k: band.struck(a[0], vel, turn, **k)  # noqa: E731
    both = lambda *parts: _mix([(p if p.ndim == 2 else np.stack([p, p], 1), g) for p, g in parts])  # noqa: E731
    take = turn % 3
    if kind == "kick":
        return both((layer("kick-in", close="dirty"), 0.55), (layer("kick-oh", close="dirty"), 0.2), (kick(take), 0.6))
    if kind == "snare":
        top = "rimshot" if vel > 0.8 else "basic"
        return both((layer("snare-top", close=top), 0.6), (layer("snare-oh", close=top), 0.5), (snare(take), 0.45))
    if kind == "tom":
        name = next(n for top, n in TOMS if int(arg) < top)
        return both((layer(name), 0.75), (tom(int(arg), take), 0.5))
    if kind == "cymbal":
        return layer({"hat": "hat_closed", "open": "hat_open"}.get(arg, arg), dur=3.5)
    if kind == "timpani":
        return layer("timpani", close=f"Timpani{arg}_")
    if kind == "gong":
        return layer("gong", dur=6.0)
    if kind == "swell":  # a mallet roll, cut to end at its height
        x = layer("swell", dur=8.0)
        top = int(np.argmax(np.convolve(np.abs(x).max(1), np.ones(4800) / 4800, "same")))
        return x[max(0, top - seconds(1.35)) : top]
    if kind == "boom":
        return both((layer("bigdrum"), 0.5), (boom(take), 0.6))
    if kind == "slam":
        return both((slam(), 0.8), (layer("gong", dur=5.0), 0.25))
    return iron(int(arg))


def _mix(parts):
    out = np.zeros((max(len(p) for p, _ in parts), 2))
    for p, g in parts:
        out[: len(p)] += p * g
    return out / np.abs(out).max()
