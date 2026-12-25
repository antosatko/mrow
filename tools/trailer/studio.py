"""The studio of the trailer's score: a sampler for the recordings that
`samples.py` fetches, their filters, a drum kit, echoes and a room. Notes are
counted in half tones from D4."""

import functools
import os
import re
from pathlib import Path

import aud
import numpy as np

R = 48000
ROOT = Path(__file__).resolve().parents[2]
HOME = ROOT / "recordings" / "trailer"
KEPT = Path.home() / ".cache/mrow-trailer/samples"
NAMES = {"C": 0, "C#": 1, "D": 2, "D#": 3, "E": 4, "F": 5, "F#": 6, "G": 7, "G#": 8, "A": 9, "A#": 10, "B": 11}
# The files of this set are named an octave above what they play.
SHIFT = {"lately-bass": -12}


def raw(path):
    """A recording in stereo at `R`. Resampling is slow, so it is kept."""
    kept = KEPT / ("-".join(Path(path).parts[-3:]) + ".npy")
    if kept.exists() and kept.stat().st_mtime > Path(path).stat().st_mtime:
        return np.load(kept)
    x = np.array(aud.Sound.file(str(path)).limit(0, 14).resample(R, 3).data(), np.float32)
    x = x.repeat(2, 1) if x.shape[1] == 1 else x[:, :2]
    KEPT.mkdir(parents=True, exist_ok=True)
    part = kept.with_suffix(f".{os.getpid()}.npy")
    np.save(part, x)
    part.rename(kept)
    return x


@functools.lru_cache(400)
def read(path):
    """The same, from its first sound."""
    x = raw(path)
    a = np.abs(x).max(1)
    return x[max(int(np.argmax(a > a.max() * 0.03)) - 24, 0) :]


@functools.lru_cache(30)
def keys(name):
    """The notes of a set: (half tones from D4, takes)."""
    out = {}
    for p in sorted((HOME / name).iterdir()):
        m = re.match(r"([A-G]#?)(\d)(.*)", p.stem)
        if "soft" not in m[3]:
            out.setdefault(12 * (int(m[2]) + 1) + NAMES[m[1]] - 62 + SHIFT.get(name, 0), []).append(p)
    return sorted(out.items())


@functools.lru_cache(4000)
def note(name, k, length, take=0, cents=0.0, release=0.06, vibrato=0.0, bright=None, dark=None, fall=0.1):
    """Note `k` of a set, levelled. With `bright` and `dark` (Hz) its top
    falls away over `fall` seconds, as behind a synth's filter."""
    at, takes = min(keys(name), key=lambda q: abs(q[0] - k) + (0.4 if q[0] > k else 0))
    x = read(takes[take % len(takes)])
    x = x * (0.2 / (np.sqrt((x[: int(0.4 * R)] ** 2).mean()) + 1e-9))
    n = int((length + release) * R)
    t = np.arange(n) / R
    rate = 2 ** ((k - at + cents / 100 + vibrato * np.clip((t - 0.3) / 0.4, 0, 1) * np.sin(2 * np.pi * 5.2 * t)) / 12)
    q = np.cumsum(rate) - rate[0]
    n = min(n, int(np.searchsorted(q, len(x) - 4)))
    q = q[:n]
    # Four-point curves keep the top of the recording clean.
    i = np.maximum(q.astype(int), 1)
    f = (q - i)[:, None].astype(np.float32)
    a, b, c, d = x[i - 1], x[i], x[i + 1], x[i + 2]
    y = b + 0.5 * f * (c - a + f * (2 * a - 5 * b + 4 * c - d + f * (3 * (b - c) + d - a)))
    if bright:
        low = tone(y, (dark * 0.8, 0), (dark * 2, -18), (dark * 6, -50))
        top = tone(y, (bright * 0.8, 0), (bright * 2, -18), (bright * 6, -50))
        y = low + (top - low) * np.exp(-t[:n] / fall)[:, None].astype(np.float32)
    e = min(int(release * R), n)
    y[-e:] *= (np.cos(np.linspace(0, np.pi / 2, e)) ** 2)[:, None].astype(np.float32)
    y[:48] *= np.linspace(0, 1, 48, dtype=np.float32)[:, None]
    return y.astype(np.float32)


def slope(f, cut, res):
    """How a resonant 24 dB filter at `cut` passes `f`."""
    q = f / np.maximum(cut, 20)
    return (1 + res * np.exp(-((np.log2(np.maximum(q, 1e-4)) / 0.22) ** 2))) / np.sqrt(1 + q**8)


def filtered(x, cut, res=0.0, high_pass=False):
    """Moves a filter over `x`; `cut` is a number or one value a sample."""
    size, hop = 2048, 512
    n = len(x)
    x = np.pad(x, ((size, size), (0, 0)))
    win = np.sin(np.pi * (np.arange(size) + 0.5) / size) ** 2 / 2
    f = np.maximum(np.fft.rfftfreq(size, 1 / R), 1)
    starts = np.arange(0, len(x) - size, hop)
    cut = np.full(len(starts), cut, float) if np.isscalar(cut) else np.interp(starts - size / 2, np.arange(n), cut)
    out = np.zeros_like(x)
    for i, c in zip(starts, cut):
        g = 1 / np.sqrt(1 + (c / f) ** 8) if high_pass else slope(f, c, res)
        out[i : i + size] += np.fft.irfft(np.fft.rfft(x[i : i + size] * win[:, None], axis=0) * g[:, None], size, axis=0)
    return out[size : size + n].astype(np.float32)


def tone(x, *points):
    """An equaliser through (Hz, dB) points."""
    f = np.fft.rfftfreq(len(x), 1 / R)
    g = 10 ** (np.interp(np.log(np.maximum(f, 1)), np.log([p[0] for p in points]), [p[1] for p in points]) / 20)
    return np.fft.irfft(np.fft.rfft(x, axis=0) * g[:, None], len(x), axis=0).astype(np.float32)


def layer(*parts):
    """Recordings on top of each other, each (sound, gain)."""
    out = np.zeros((max(len(x) for x, _ in parts), 2), np.float32)
    for x, g in parts:
        out[: len(x)] += x * g
    return out


def pad(notes, seconds, bright, attack=0.3, release=0.5, sets=(("synth-strings-1", 1.0), ("sweep-pad", 0.6))):
    """A held chord, each note played twice, a little apart to either side.
    `bright` lists (second, Hz) for the filter over it."""
    n = int((seconds + release) * R)
    t = np.arange(n) / R
    out = np.zeros((n, 2), np.float32)
    for k in notes:
        for name, gain in sets:
            for cents, side in ((-7, (1, 0.3)), (7, (0.3, 1))):
                y = note(name, k, seconds + release, 0, cents, 0.05)[:n]
                out[: len(y)] += y * gain * np.array(side, np.float32)
    out = filtered(out / len(notes) ** 0.5, np.interp(t, *zip(*bright)), 0.25)
    return out * (np.minimum(t / attack, 1) ** 1.5 * np.clip((seconds + release - t) / release, 0, 1) ** 1.5)[:, None].astype(np.float32)


# Drums


@functools.lru_cache(None)
def kit(name):
    """The takes of one drum, its microphones laid together untrimmed."""
    near, mics = {"kick": ("kick_24-kick-kick", (("kick_24-kick-kick", 2.2), ("kick_24-kick-oh", 1.6))), "snare": ("snare_14-rimshot-top", (("snare_14-rimshot-top", 0.9), ("snare_14-rimshot-btm", 0.5), ("snare_14-rimshot-oh", 0.8))),
        "tom1": ("tom_14-center-cl", (("tom_14-center-cl", 1.4), ("tom_14-center-oh", 0.6))), "tom2": ("tom_15-center-cl", (("tom_15-center-cl", 1.4), ("tom_15-center-oh", 0.6))), "tom3": ("tom_18-center-cl", (("tom_18-center-cl", 1.1), ("tom_18-center-oh", 0.6))),
        "hat": ("hihat_14-cl-cl", (("hihat_14-cl-cl", 0.8), ("hihat_14-cl-oh", 0.35))), "open": ("hihat_14-open-cl", (("hihat_14-open-cl", 1.2), ("hihat_14-open-oh", 0.4))), "crash": ("crash_17-cr-cl", (("crash_17-cr-cl", 0.5), ("crash_17-cr-oh", 1.0)))}[name]  # fmt: skip
    out = []
    for p in sorted((HOME / "drums").glob(f"{near}-*")):
        x = layer(*((raw(HOME / "drums" / p.name.replace(near, mic)), g) for mic, g in mics))
        out.append(x / np.abs(x).max())
    return out


def machine(name):
    x = read(HOME / "synthesizer-percussion" / f"{name}.flac")
    return x / np.abs(x).max()


def cut(x, seconds, fade=0.03):
    x = x[: int(seconds * R)].copy()
    e = min(int(fade * R), len(x))
    x[-e:] *= np.linspace(1, 0, e, dtype=np.float32)[:, None]
    return x


def slammed(x, gate=0.26):
    """A drum in a big room whose door slams shut."""
    x = np.concatenate([x, np.zeros((max(int(0.6 * R) - len(x), 0), 2), np.float32)])[: int(0.6 * R)]
    return cut(room(x, 1.6, 0.0, 7000, 5), gate, 0.035)


def slowed(x, rate):
    q = np.arange(0, len(x) - 1, rate)
    return np.stack([np.interp(q, np.arange(len(x)), c) for c in x.T], 1).astype(np.float32)


def blow(seconds=3.0):
    """An orchestra's bass drum, a tom and the game's own explosion, slowed."""
    boom = read(ROOT / "recordings/fights/vsco/bdrum_fff_1.wav")
    blast = read(ROOT / "assets/audio/explosion-0.ogg")
    parts = [(slowed(boom / np.abs(boom).max(), 0.62), 1.0), (slowed(kit("tom3")[0], 0.55), 0.7), (tone(slowed(blast / np.abs(blast).max(), 0.5), (900, 0), (5000, -24), (20000, -50)), 0.5)]
    # The slowed skins take a frame to swing out, which would sound late.
    x = np.tanh(1.3 * layer(*parts))[int(0.034 * R) :]
    x[:96] *= np.linspace(0, 1, 96, dtype=np.float32)[:, None]
    return cut(x, seconds, seconds * 0.6)


def riser(seconds, k=None):
    """A crash played backwards, and a string chord if given, opening up."""
    n = int(seconds * R)
    t = np.arange(n) / n
    x = cut(kit("crash")[0], seconds, seconds * 0.5)[::-1]
    y = np.zeros((n, 2), np.float32)
    y[n - len(x) :] += x * 0.8
    if k is not None:
        for j, v in ((0, 1), (7, 0.7), (12, 0.8)):
            z = note("synth-strings-1", k + j, seconds, 0, 0, 0.02)[:n]
            y[: len(z)] += z * v
        y = filtered(y, 350 * 30**t, 0.6)
    return y * (t**2)[:, None].astype(np.float32)


# Space


def room(x, seconds=2.6, before=0.02, dark=5200, seed=8):
    """Convolves with a long plate."""
    n = int(seconds * R)
    t = np.arange(n) / R
    h = np.random.default_rng(seed).standard_normal((n, 2)).astype(np.float32) * (10 ** (-3 * t / seconds) * np.minimum(t / 0.012, 1))[:, None].astype(np.float32)
    h = np.roll(tone(h, (20, -40), (220, -9), (500, 0), (dark, -3), (dark * 2, -16), (20000, -40)), int(before * R), 0)
    h /= np.sqrt((h**2).sum(0))
    size = len(x) + n
    return np.fft.irfft(np.fft.rfft(x, size, axis=0) * np.fft.rfft(h, size, axis=0), size, axis=0)[: len(x)].astype(np.float32)


def echo(x, seconds, back=0.45, times=6):
    """Repeats that cross from side to side and grow darker."""
    out, d = np.zeros_like(x), int(seconds * R)
    y = x.mean(1, keepdims=True)
    for i in range(1, times + 1):
        if i * d >= len(x):
            break
        side = np.array([1, 0.25] if i % 2 else [0.25, 1], np.float32)
        out[i * d :] += y[: len(x) - i * d] * side * back**i
    return tone(out, (20, -40), (300, -2), (900, 0), (3500, -4), (9000, -20), (20000, -40))


def chorus(x, depth=0.0028, speed=0.6):
    t = np.arange(len(x)) / R
    i = np.arange(len(x))
    wet = [np.interp(i - R * (0.009 + depth * np.sin(2 * np.pi * speed * t + a)), i, x[:, c]) for c, a in ((0, 0), (1, 2.1))]
    return (0.72 * x + 0.6 * np.stack(wet, 1)).astype(np.float32)


def save(x, path):
    aud.Sound.buffer(np.ascontiguousarray(x.astype(np.float32)), R).write(str(path), R, 2, aud.FORMAT_FLOAT32, aud.CONTAINER_WAV, aud.CODEC_PCM)
