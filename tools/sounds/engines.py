"""Cuts engine recordings into loops, one per engine speed, that the game
bends and blends (`audio/engine/voice.rs`). Speeds are cylinders fired per
second."""

import numpy as np

from .kit import RATE, band, bed, crisp, recording

# Each engine: its recording, the lines its spectrum has per firing, how
# to `soften` a microphone in the engine bay or `lift` one in the exhaust's
# boom (Hz), and stretches `(from, to, about how fast)` in rising order of the speed they turn out to
# hold. The game lists those speeds, printed here, in the same order.
ENGINES = {
    "engine-hatchback": ("Alfa", 4, {"soften": (700, 5000)}, [
        (25.7, 28.5, 37), (101, 109, 61), (123.5, 130.5, 81), (142.5, 149, 104),
        (155.5, 165, 127), (167, 179, 151), (180, 186, 163),
    ]),
    "engine-rally": ("Porsche", 6, {"lift": 170}, [
        (219, 223, 54), (100, 102.8, 97), (84, 89, 120), (158, 165, 125), (20, 27, 137),
        (249, 261, 164), (184, 196, 180), (362, 368.5, 208), (301.5, 304.5, 223),
        (451, 454.5, 256),
    ]),
    "engine-truck": ("Jeep", 4, {"soften": (2500,)}, [
        (11.2, 13.1, 55), (55.8, 59, 116), (51.5, 54.5, 128), (97, 101, 146),
        (26.2, 28, 150), (102, 105.5, 156), (113.5, 116, 176), (111, 112.8, 180),
        (66.3, 67.8, 170),
    ]),
}  # fmt: skip


def pitch(signal, lines, guess, span=0.13, choices=161):
    """Follows the engine's speed through `signal`: times and firings per
    second, near `guess`. Each moment is scored by how far the engine's lines
    stand above the gaps between them, and the best smooth path wins."""
    shrink = 10
    rate = RATE / shrink
    y = signal[: len(signal) // shrink * shrink].reshape(-1, shrink).mean(1)
    window, hop, size = int(0.3 * rate), int(0.04 * rate), 32768
    spacing = guess / lines * np.exp(np.linspace(-span, span, choices))
    line = np.arange(2, int(650 / (guess / lines)))
    on = (spacing[:, None] * line / (rate / size)).round().astype(int)
    off = (spacing[:, None] * (line + 0.5) / (rate / size)).round().astype(int)
    scores = []
    for i in range((len(y) - window) // hop):
        heard = y[i * hop : i * hop + window] * np.hanning(window)
        power = np.log(np.abs(np.fft.rfft(heard, size)) + 1e-5)
        scores.append((power[on] - power[off]).mean(1))
    steps = np.arange(-5, 6)
    best, back = scores[0], []
    for score in scores[1:]:
        moved = np.stack([np.roll(best, s) - 0.02 * abs(s) for s in steps])
        for row, s in zip(moved, steps):
            row[:s] = -1e9
            row[choices + s if s < 0 else choices :] = -1e9
        back.append(np.arange(choices) - steps[moved.argmax(0)])
        best = moved.max(0) + score
    path = [int(best.argmax())]
    for came in reversed(back):
        path.append(int(np.clip(came[path[-1]], 0, choices - 1)))
    speeds = np.pad(spacing[path[::-1]] * lines, 3, mode="edge")
    times = np.arange(len(scores)) * hop / rate + window / rate / 2
    return times, np.convolve(speeds, np.ones(7) / 7, "valid")


def steadied(signal, times, speeds):
    """Bends out the drift in speed, and says what speed is left."""
    speed = np.median(speeds)
    along = np.cumsum(np.interp(np.arange(len(signal)) / RATE, times, speeds) / speed)
    return np.interp(np.arange(int(along[-1])), along, signal), speed


def joined(signal, speed, fade=0.12, longest=2.6):
    """Loops the signal where its end best matches its start."""
    n = int(fade * RATE)
    start = signal[:n]
    last = min(int(longest * RATE), len(signal) - n - 2)
    first = max(int(last * 0.6), last - int(12 * RATE / speed))

    def match(i):
        end = signal[i : i + n]
        return (start @ end) / np.sqrt((start @ start) * (end @ end) + 1e-12)

    scores = [match(i) for i in range(first, last)]
    at, alike = first + int(np.argmax(scores)), max(max(scores), 0)
    out = signal[:at].copy()
    rising = np.linspace(0, 1, n)
    falling = 1 - rising
    # Equal loudness through the join, however alike the two sides are.
    level = np.sqrt(rising**2 + falling**2 + 2 * rising * falling * alike)
    out[:n] = (start * rising + signal[at : at + n] * falling) / level
    return out


def engine(stem):
    """Yields each loop of an engine and its speed."""
    name, lines, tone, stretches = ENGINES[stem]
    whole = recording(name)
    for start, end, guess in stretches:
        x = band(whole[int(start * RATE) : int(end * RATE)], 24, None, 3)
        x, speed = steadied(x, *pitch(x, lines, guess))
        x = joined(x, speed)
        if "lift" in tone:
            x = x + 3.5 * band(x, tone["lift"], None, 1)
        for high in tone.get("soften", ()):
            x = band(x, None, high, 1)
        x = crisp(x, 0.05)
        yield x / np.max(np.abs(x)) * 0.9, speed


def train():
    """A freight locomotive pulling past: one loop, already even."""
    x = bed("Train_", 43, 9, 28, 7000, fade=1.5)
    return x / np.max(np.abs(x)) * 0.9
