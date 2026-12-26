"""Sound basics of the trailer score: files, filters, rooms, loudness and the limiter."""

import os
import subprocess
from functools import lru_cache
from pathlib import Path

for _k in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS", "NUMBA_NUM_THREADS"):
    os.environ.setdefault(_k, "2")  # other work shares this machine

import numpy as np  # noqa: E402
from numba import njit  # noqa: E402
from scipy.ndimage import minimum_filter1d, uniform_filter1d  # noqa: E402
from scipy.signal import butter, lfilter, oaconvolve, resample_poly, sosfilt, sosfiltfilt  # noqa: E402

R = 48000
ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "trailer" / "new" / "music"


def hz(midi):
    return 440.0 * 2 ** ((np.asarray(midi, float) - 69) / 12)


def db(x):
    return 10 ** (x / 20)


def seconds(s):
    return int(round(s * R))


# Files


@lru_cache(None)
def recording(name, start=0.0, length=None, mono=True):
    """A stretch of one of the project's real recordings, peak at 1."""
    cmd = ["ffmpeg", "-v", "error", "-threads", "1", "-ss", str(start)]
    cmd += (["-t", str(length)] if length else []) + ["-i", str(ROOT / "recordings" / name)]
    raw = subprocess.run(cmd + ["-ac", "1" if mono else "2", "-ar", str(R), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    x = np.frombuffer(raw, np.float32).astype(np.float64)
    x = x if mono else x.reshape(-1, 2)
    return x / max(np.abs(x).max(), 1e-9)


def sound(path, most=60):
    """A sound file as stereo at our rate, at its own level."""
    cmd = ["ffmpeg", "-v", "error", "-threads", "1", "-t", str(most), "-i", str(path), "-ac", "2", "-ar", str(R), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.run(cmd, capture_output=True, check=True).stdout, np.float32).reshape(-1, 2).astype(np.float64)


def write(path, x):
    """24-bit WAV, or an MP3, by the file's ending."""
    path.parent.mkdir(parents=True, exist_ok=True)
    kind = ["-c:a", "libmp3lame", "-b:a", "320k"] if path.suffix == ".mp3" else ["-c:a", "pcm_s24le"]
    cmd = ["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(R), "-ac", "2", "-i", "-", *kind, str(path)]
    subprocess.run(cmd, input=x.astype("<f4").tobytes(), check=True)


# Shaping


def fade(x, a=0.002, b=0.01):
    x = np.array(x, float)
    a, b = min(seconds(a), len(x) // 2), min(seconds(b), len(x) // 2)
    shape = (lambda v: v) if x.ndim == 1 else (lambda v: v[:, None])
    if a:
        x[:a] *= shape(0.5 - 0.5 * np.cos(np.pi * np.arange(a) / a))
    if b:
        x[-b:] *= shape(0.5 + 0.5 * np.cos(np.pi * np.arange(1, b + 1) / b))
    return x


def pitched(x, ratio):
    """Plays `x` faster (`ratio` above 1) or slower, like tape."""
    q = np.arange(int(len(x) / ratio)) * ratio
    if ratio > 1:
        x = sosfiltfilt(butter(6, min(0.98, 0.95 / ratio), output="sos"), x, axis=0)
    i = np.arange(len(x))
    return np.interp(q, i, x) if x.ndim == 1 else np.stack([np.interp(q, i, c) for c in x.T], 1)


def high(x, f, order=2):
    return sosfilt(butter(order, f, "high", fs=R, output="sos"), x, axis=0)


def low(x, f, order=2):
    return sosfilt(butter(order, f, "low", fs=R, output="sos"), x, axis=0)


def band(x, a, b, order=2):
    return sosfilt(butter(order, (a, b), "band", fs=R, output="sos"), x, axis=0)


def curve_ir(points, n=4096, ripple=0.0, seed=0, width=0.05):
    """A minimum-phase filter through `(Hz, dB)` points. `ripple` adds the
    random peaks and dips, in dB, that a wooden body or a cabinet has."""
    f = np.maximum(np.fft.rfftfreq(n * 4, 1 / R), 1)
    d = np.interp(np.log(f), np.log([p[0] for p in points]), [p[1] for p in points])
    if ripple:
        rng = np.random.default_rng(seed)
        for c in np.exp(rng.uniform(np.log(90), np.log(9000), 46)):
            d += rng.normal(0, ripple) * np.exp(-0.5 * (np.log(f / c) / (width * rng.uniform(0.5, 1.6))) ** 2)
    c = np.fft.irfft(d * np.log(10) / 20)
    m = len(c)
    c[1 : m // 2] *= 2
    c[m // 2 + 1 :] = 0
    ir = np.fft.irfft(np.exp(np.fft.rfft(c)))[:n]
    ir[n // 2 :] *= np.linspace(1, 0, n - n // 2)
    return ir


def through(x, ir):
    if x.ndim == 1:
        return oaconvolve(x, ir)[: len(x)]
    ir = ir if ir.ndim == 2 else np.stack([ir, ir], 1)
    return np.stack([oaconvolve(x[:, c], ir[:, c])[: len(x)] for c in (0, 1)], 1)


def eq(x, *points):
    return through(x, curve_ir(points))


def squash(x, threshold=-18.0, ratio=3.0, attack=0.01, release=0.12):
    """A compressor on the louder side of both channels."""
    key = np.abs(x) if x.ndim == 1 else np.abs(x).max(1)
    env = follow(key, np.exp(-1 / (attack * R)), np.exp(-1 / (release * R)))
    over = np.maximum(20 * np.log10(env + 1e-9) - threshold, 0)
    g = db(-over * (1 - 1 / ratio))
    return x * (g if x.ndim == 1 else g[:, None])


@njit(cache=True)
def follow(x, a, r):
    y, e = np.empty_like(x), 0.0
    for i in range(len(x)):
        k = a if x[i] > e else r
        e = k * e + (1 - k) * x[i]
        y[i] = e
    return y


# Rooms


@lru_cache(None)
def space(kind):
    """An impulse response with early reflections and a tail whose highs die
    first, different on either side."""
    rt, pre, n_early, spread = {
        "hall": ((3.6, 3.5, 3.1, 2.7, 2.1, 1.4, 0.8), 0.028, 18, 0.085),
        "stage": ((1.5, 1.5, 1.4, 1.2, 1.0, 0.7, 0.45), 0.012, 14, 0.05),
        "room": ((0.55, 0.6, 0.55, 0.5, 0.45, 0.35, 0.25), 0.004, 12, 0.026),
    }[kind]
    rng = np.random.default_rng({"hall": 5, "stage": 6, "room": 7}[kind])
    n = seconds(max(rt) * 1.25 + pre)
    t = np.arange(n) / R
    edges = (60, 180, 360, 720, 1440, 2900, 5800, 14000)
    out = np.zeros((n, 2))
    for c in (0, 1):
        for i, r in enumerate(rt):
            out[:, c] += band(rng.standard_normal(n), edges[i], edges[i + 1]) * 10 ** (-3 * t / r)
        out[:, c] *= np.clip((t - pre) / (spread * 0.8), 0, 1) ** 0.7
    level = np.sqrt((out**2).mean(1)[: seconds(0.3)].max()) * 6
    for c in (0, 1):
        for at in np.sort(rng.uniform(pre, pre + spread, n_early)):
            i = seconds(at)
            out[i : i + 40, c] += level * rng.choice((-1, 1)) * rng.uniform(0.3, 1) * (1 - (at - pre) / spread * 0.6) * np.hanning(40) ** 2
    out = fade(out, 0, 0.3)
    return out / np.sqrt((out**2).sum(0))


def wet(x, kind, floor=170, top=9000):
    """Only the room's answer; its low end is kept out of the mud."""
    return through(low(high(x, floor), top, 1), space(kind))


# Loudness, as in ITU-R BS.1770


def weighted(x):
    y = lfilter((1.53512485958697, -2.69169618940638, 1.19839281085285), (1, -1.69065929318241, 0.73248077421585), x, axis=0)
    return lfilter((1.0, -2.0, 1.0), (1, -1.99004745483398, 0.99007225036621), y, axis=0)


def blocks(x, size=0.4, hop=0.1):
    p = (weighted(x) ** 2).sum(1)
    c = np.concatenate(([0.0], np.cumsum(p)))
    n, h = seconds(size), seconds(hop)
    i = np.arange(0, max(len(p) - n, 1), h)
    return -0.691 + 10 * np.log10((c[np.minimum(i + n, len(p))] - c[i]) / n + 1e-12)


def loudness(x):
    b = blocks(x)
    b = b[b > -70]
    if not len(b):
        return -70.0
    mean = lambda v: 10 * np.log10((10 ** (v / 10)).mean())  # noqa: E731
    return mean(b[b > mean(b) - 10])


def true_peak(x):
    return 20 * np.log10(max(np.abs(resample_poly(x[:, c], 4, 1)).max() for c in (0, 1)) + 1e-12)


def limit_gain(x, ceiling=-1.4, look=0.004, release=0.09):
    """The gain, per sample, that keeps `x` under the ceiling: it moves before
    the peak and is applied to every stem alike, so stems still sum to the mix."""
    over = np.stack([np.abs(resample_poly(x[:, c], 4, 1)).reshape(-1, 4).max(1) for c in (0, 1)]).max(0)
    need = np.minimum(1, db(ceiling) / np.maximum(over, 1e-9))
    n = seconds(look)
    held = minimum_filter1d(need, 2 * n + 1)
    slow = 1 - follow(1 - held, 0.0, np.exp(-1 / (release * R)))
    return uniform_filter1d(np.minimum(held, slow), n)
