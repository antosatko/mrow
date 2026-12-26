"""Bowed, blown and sung sections of the trailer score: many players, each with their own pitch, timing and tone."""

import numpy as np
from dsp import R, curve_ir, fade, hz, seconds, through
from numba import njit
from scipy.ndimage import uniform_filter1d

# Players, spread of timing (s) and tuning (cents), attack, low-pass at rest
# and at full force (Hz), noise, vibrato (cents), vibrato rate, stage position.
SECTIONS = {
    "violins": (9, 0.016, 6.0, 0.09, 1500, 6500, 0.05, 15, 5.8, -0.45),
    "violas": (6, 0.016, 6.0, 0.10, 1100, 4600, 0.05, 13, 5.5, 0.15),
    "cellos": (5, 0.014, 5.0, 0.09, 800, 3800, 0.05, 12, 5.2, 0.4),
    "basses": (4, 0.012, 4.0, 0.10, 420, 2000, 0.04, 6, 4.6, 0.5),
    "cello": (1, 0.0, 1.5, 0.11, 900, 4200, 0.07, 17, 5.1, 0.08),
    "horns": (5, 0.012, 4.0, 0.06, 420, 2600, 0.02, 4, 4.8, -0.25),
    "trombones": (4, 0.010, 4.0, 0.045, 420, 5200, 0.02, 3, 4.6, 0.3),
    "women": (9, 0.03, 9.0, 0.17, 3500, 5500, 0.10, 20, 5.6, -0.2),
    "men": (8, 0.03, 9.0, 0.17, 2800, 4500, 0.10, 16, 5.2, 0.2),
}
_FIDDLE = ((60, -30), (180, -10), (280, 3), (400, -1), (520, 3), (900, 0), (1300, -3), (2500, 2), (3500, -1), (6000, -10), (14000, -30))
_CELLO = ((40, -18), (65, -2), (105, 3), (200, 2), (350, -1), (700, -1), (1200, -3), (2200, 0), (3400, -6), (7000, -18), (14000, -34))
_HORN = ((40, -14), (90, -2), (250, 2), (450, 4), (900, -1), (1800, -6), (4000, -14), (12000, -34))
_BONE = ((40, -10), (90, 0), (300, 1), (650, 3), (1200, 2), (2600, 0), (5000, -8), (12000, -30))
AH = {"women": ((820, 1.0, 110), (1250, 0.6, 130), (2850, 0.30, 220), (3700, 0.18, 300)), "men": ((640, 1.0, 95), (1080, 0.55, 110), (2550, 0.28, 180), (3100, 0.2, 240))}
OO = {"women": ((380, 1.0, 80), (900, 0.22, 110), (2700, 0.05, 220), (3500, 0.03, 300)), "men": ((320, 1.0, 70), (760, 0.22, 100), (2300, 0.05, 180), (3000, 0.03, 240))}


def _bodies(name):
    points = _FIDDLE if name in ("violins", "violas") else _HORN if name == "horns" else _BONE if name == "trombones" else _CELLO
    rough = 1.0 if name in ("horns", "trombones") else 3.4
    return [curve_ir(points, 2048, rough, 40 + i, 0.045) for i in range(3)]


def ease(u):
    """From 1 at `u` = 0 to 0 at 1: quick at first and then slow, as a string or a room dies away."""
    u = np.clip(u, 0, 1)
    return (0.5 + 0.5 * np.cos(np.pi * u)) * np.exp(-1.6 * u)


@njit(cache=True)
def _player(freq, amp, cut, hiss, noise):
    """A saw without aliasing, through a filter that opens with force, and the
    rush of the bow or the breath in time with the string."""
    n = len(freq)
    out, p, s1, s2 = np.empty(n), noise[0] % 1.0, 0.0, 0.0
    for i in range(n):
        d = freq[i] / R
        p += d
        if p >= 1:
            p -= 1
        v = 2 * p - 1
        if p < d:
            q = p / d
            v -= q + q - q * q - 1
        elif p > 1 - d:
            q = (p - 1) / d
            v -= q * q + q + q + 1
        v += hiss * noise[i] * (0.4 + 1.2 * p)
        g = np.tan(np.pi * min(cut[i], 18000.0) / R)
        h = 1 / (1 + 1.5 * g + g * g)
        hp = (v - (1.5 + g) * s1 - s2) * h
        b = g * hp + s1
        s1 = g * hp + b
        l = g * b + s2
        s2 = g * b + l
        out[i] = l * amp[i]
    return out


@njit(cache=True)
def _formant(x, f, bw):
    r = np.exp(-np.pi * bw / R)
    a1, a2 = 2 * r * np.cos(2 * np.pi * f / R), -r * r
    y, y1, y2, k = np.empty(len(x)), 0.0, 0.0, (1 - r * r) * 0.5
    x2, x1 = 0.0, 0.0
    for i in range(len(x)):
        v = k * (x[i] - x2) + a1 * y1 + a2 * y2
        x2, x1, y2, y1 = x1, x[i], y1, v
        y[i] = v
    return y


def play(section, notes, length, seed=0, style="legato", vowel=AH, glide=0.035, swell=0.12):
    """A phrase `(time, seconds, midi, velocity 0..1)` played by a section.
    Styles: legato, short, tremolo. Returns stereo of `length` seconds."""
    players, late, tune, attack, dark, bright, hiss, vib, rate, seat = SECTIONS[section]
    rng, n = np.random.default_rng(seed + len(section) * 977), seconds(length)
    t, out = np.arange(n) / R, np.zeros((n, 2))
    voice, brass = section in AH, section in ("horns", "trombones")
    bodies = None if voice else _bodies(section)
    notes = sorted(notes)
    for who in range(players):
        lag, off = rng.normal(0, late), rng.normal(0, tune)
        pitch, amp = np.zeros(n), np.zeros(n)
        steps_t, steps_m = [0.0], [notes[0][2]]
        for j, (at, dur, m, vel) in enumerate(notes):
            a = max(0.0, at + lag + rng.normal(0, late * 0.5))
            tied = j > 0 and style == "legato" and at - (notes[j - 1][0] + notes[j - 1][1]) < 0.02
            steps_t += [a, a + 1e-4]
            steps_m += [steps_m[-1], m]
            if style == "short":
                x, y = (a, a + 0.014, a + 0.05, a + dur * 0.8, a + dur * 0.8 + 0.09), (0, vel, vel * 0.75, vel * 0.42, 0)
            else:
                rise = attack * rng.uniform(0.8, 1.25) * (1.25 - 0.5 * vel) * (0.5 if tied else 1)
                rise = min(rise, dur * 0.4)
                peak = a + rise + (dur - rise) * 0.45
                x = (a - (0.03 if tied else 0), a + rise, max(peak, a + rise + 0.001), a + dur, a + dur + 0.16, a + dur + 0.6)
                y = (0, vel * (1 - swell), vel, vel * (1 - swell * 0.8), vel * 0.3, 0)
            i, k = max(0, seconds(x[0]) - 1), min(n, seconds(x[-1]) + 1)
            if k > i:
                amp[i:k] = np.maximum(amp[i:k], np.interp(t[i:k], x, y))
                if tied:
                    c = seconds(a)
                    w = min(seconds(0.03), c, n - c)
                    if w > 0:
                        amp[c - w : c + w] *= 1 - 0.3 * np.hanning(2 * w)
        pitch = np.interp(t, steps_t + [length + 1], steps_m + [steps_m[-1]])
        if style != "short":
            for _ in range(3):
                pitch = uniform_filter1d(pitch, seconds(glide * 0.9))
        wander = np.interp(t, np.arange(0, length + 1, 0.23), rng.normal(0, 2.2 if not voice else 4, int(np.ceil((length + 1) / 0.23))))
        depth = vib * rng.uniform(0.7, 1.25) * (0 if style != "legato" else 1)
        speed = rate * rng.uniform(0.94, 1.07)
        cents = off + wander + depth * np.sqrt(np.clip(amp, 0, 1)) * np.sin(2 * np.pi * speed * t + rng.uniform(0, 6.3))
        if style == "tremolo":
            stroke = 12.5 * rng.uniform(0.9, 1.1)
            amp = amp * (0.45 + 0.55 * np.abs(np.sin(np.pi * stroke * t + rng.uniform(0, 3))) ** 0.7)
        amp = amp * (1 + 0.05 * np.interp(t, np.arange(0, length + 1, 0.11), rng.normal(0, 1, int(np.ceil((length + 1) / 0.11)))))
        force = np.clip(amp, 0, 1.1)
        cut = dark + (bright - dark) * force ** (1.9 if brass else 1.3)
        noise = rng.standard_normal(n)
        noise[0] = rng.uniform(0, 1)
        y = _player(hz(pitch + cents / 100), amp, cut, hiss, noise)
        if voice:
            tract = rng.uniform(0.94, 1.07)
            y = sum(g * _formant(y, f * tract, bw) for f, g, bw in vowel[section]) * 2.4
        else:
            y = through(y, bodies[who % 3])
        side = np.clip(0.5 + 0.5 * seat + (who - (players - 1) / 2) / max(players, 2) * 0.42, 0.04, 0.96)
        out += y[:, None] * np.sqrt((1 - side, side))
    return fade(out / np.sqrt(players) * 0.4, 0.001, 0.02)
