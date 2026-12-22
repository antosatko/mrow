"""The tools every sound is cut and mixed with."""

import functools
import subprocess
from pathlib import Path

import numpy as np

RATE = 44100
RECORDINGS = Path(__file__).resolve().parents[2] / "recordings"


@functools.lru_cache(4)
def recording(start):
    """The recording whose file name begins with `start`, as one channel."""
    found = [f for f in sorted(RECORDINGS.iterdir()) if f.name.startswith(start)]
    if not found:
        raise FileNotFoundError(f"no recording named {start}* in {RECORDINGS}")
    command = ["ffmpeg", "-loglevel", "error", "-i", str(found[0])]
    command += ["-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"]
    raw = subprocess.run(command, capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).astype(float)


def shaped(signal, gain):
    """Filters by `gain(frequency)`, circularly, so loops stay seamless."""
    n = signal.shape[-1]
    freqs = np.maximum(np.fft.rfftfreq(n, 1 / RATE), 1e-3)
    return np.fft.irfft(np.fft.rfft(signal) * gain(freqs), n)


def band(signal, low=None, high=None, order=2):
    """A gentle high-pass at `low` and low-pass at `high`."""

    def gain(f):
        g = np.ones_like(f)
        if low:
            g /= np.sqrt(1 + (low / f) ** (2 * order))
        if high:
            g /= np.sqrt(1 + (f / high) ** (2 * order))
        return g

    return shaped(signal, gain)


def attack(t, rise):
    return np.minimum(t / rise, 1.0)


def ending(signal, length):
    """Fades out the last `length` seconds."""
    n = min(int(length * RATE), len(signal))
    signal = signal.copy()
    signal[-n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
    return signal


def trimmed(signal, floor_db=-56):
    """Drops the silent end and smooths both edges."""
    loud = np.flatnonzero(np.abs(signal) > np.max(np.abs(signal)) * 10 ** (floor_db / 20))
    signal = ending(signal[: loud[-1] + 1], 0.03)
    # Half a millisecond in, so nothing starts on a click.
    return signal * attack(np.arange(len(signal)) / RATE, 0.0005)


def weight(f):
    """Roughly how loud the ear finds each frequency."""
    f2 = f * f
    return (
        (12194**2 * f2 * f2)
        / ((f2 + 20.6**2) * np.sqrt((f2 + 107.7**2) * (f2 + 737.9**2)) * (f2 + 12194**2))
        * 1.26
    )


def loudness(signal):
    """Perceived level in dB: the loudest 0.2 s, weighted like the ear."""
    mono = signal if signal.ndim == 1 else signal.mean(0)
    heard = shaped(np.pad(mono, (0, RATE // 10)), weight) ** 2
    window = min(RATE // 5, len(heard))
    sums = np.cumsum(heard)
    return 10 * np.log10(
        np.max(sums[window - 1 :] - np.pad(sums, (1, 0))[: len(sums) - window + 1]) / window + 1e-12
    )


def leveled(signal, loud, peak=0.89):
    """Brings a sound to a perceived level, easing any peaks over `peak`."""
    for _ in range(4):
        signal = signal * 10 ** ((loud - loudness(signal)) / 20)
        over = np.abs(signal) > peak * 0.7
        knee = peak * 0.7
        eased = np.sign(signal) * (
            knee + (peak - knee) * np.tanh((np.abs(signal) - knee) / (peak - knee))
        )
        signal = np.where(over, eased, signal)
    return signal


def cut(name, start=0.0, length=None, rate=1.0, low=None, high=None, fade=None, rise=0.001):
    """`length` seconds of a recording from `start`, played at `rate`, kept
    between `low` and `high` Hz, and brought to full level."""
    x = recording(name)
    x = x[int(start * RATE) : None if length is None else int((start + length) * RATE)]
    if rate != 1:
        source = band(x, None, 19000 / rate) if rate > 1 else x
        x = np.interp(np.arange(0, len(x) - 1, rate), np.arange(len(x)), source)
    if low or high:
        x = band(np.pad(x, (0, 2000)), low, high)[: len(x)]
    x = x * np.minimum(np.arange(len(x)) / (rise * RATE), 1)
    x = ending(x, fade if fade else 0.3 * len(x) / RATE)
    return x / (np.max(np.abs(x)) + 1e-9)


def mix(length, *parts):
    """`length` seconds of `(sound, when, gain)` laid over each other."""
    out = np.zeros(int(length * RATE))
    for piece, when, gain in parts:
        start = int(when * RATE)
        n = min(len(piece), len(out) - start)
        out[start : start + n] += piece[:n] * gain
    return out


def even(signal, window=0.6, amount=0.8):
    """Rides the level, so a loop has no bump that gives it away."""
    w = int(window * RATE)
    total = np.cumsum(np.pad(signal**2, (w // 2 + 1, w - w // 2), mode="reflect"))
    power = np.maximum(total[w : w + len(signal)] - total[: len(signal)], 0) / w
    level = np.sqrt(power) + 1e-6
    return signal * (np.median(level) / level) ** amount


def seamless(signal, fade=0.8):
    """Blends the end into the start, so it repeats without a join."""
    n = min(int(fade * RATE), len(signal) // 3)
    turn = np.linspace(0, np.pi / 2, n)
    out = signal[:-n].copy()
    out[:n] = out[:n] * np.sin(turn) + signal[-n:] * np.cos(turn)
    return out


def bed(name, start, length, low, high, rate=1.0, amount=0.8, fade=0.8):
    """A stretch of a recording as an even, seamless loop."""
    piece = cut(name, start, length, rate, low, high, fade=0.002, rise=0.002)
    return seamless(even(piece, amount=amount), fade)


def encode(signal, path):
    """Writes one channel as Ogg Vorbis."""
    command = ["ffmpeg", "-y", "-loglevel", "error", "-threads", "1"]
    command += ["-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-"]
    command += ["-c:a", "libvorbis", "-q:a", "5", str(path)]
    subprocess.run(command, input=signal.astype(np.float32).tobytes(), check=True)


def crisp(signal, share, most=16):
    """Lifts everything over about 1.5 kHz, by `most` dB at most, until `share`
    of the sound's energy lies above 2 kHz. Without it, sounds seem to come
    through a wall."""
    power = np.abs(np.fft.rfft(signal)) ** 2
    freqs = np.fft.rfftfreq(len(signal), 1 / RATE)
    rise = (freqs / 1500) ** 2 / (1 + (freqs / 1500) ** 2)
    for lift in range(0, most + 1):
        gain = 1 + (10 ** (lift / 20) - 1) * rise
        lifted = power * gain**2
        if lifted[freqs > 2000].sum() >= share * lifted.sum():
            break
    return np.fft.irfft(np.fft.rfft(signal) * gain, len(signal))


def finish(signal, loud, share=0.0):
    """Brings a sound to its level, with `share` of it above 2 kHz."""
    return np.clip(leveled(band(crisp(signal, share), 24, 16000), loud), -1, 1)
