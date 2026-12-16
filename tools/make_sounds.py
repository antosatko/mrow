"""Builds the game's sounds in assets/audio/ (see assets/audio/CREDITS.md).

Sources, all CC0:

- Freesound (freesound.org) recordings, named `<id>_<user>.mp3` as
  `FREESOUND` lists: the engine, tyres, wind, impacts and explosions.
- The Free Firearm Sound Library, "Prepared SFX" (freefirearmsfx.com, via
  OpenGameArt): every gunshot.
- Kenney kits (kenney.nl): sci-fi railgun, pickup chime, metal hits, the
  scattergun rack and menu clicks.
- `rail-charge`, `steam`, `rain` and `thunder` are synthesized here.

The engine is four loops: an idle recording and three cuts from one dyno
pull (`ENGINE_CUTS`), each time-warped to hold a steady pitch and
crossfaded end into start. The game crossfades them by RPM and sets their
speed so their pitch follows the engine (`ENGINE_LAYERS` in
`audio/loops.rs` holds these pitches).

Usage:
    python tools/make_sounds.py <freesound dir> <firearm "Prepared SFX Library" dir> <kenney dir>

The Kenney dir holds the unpacked Impact, Sci-fi and Interface Sounds kits
in any layout. ffmpeg must be on PATH.
"""

import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

RATE = 44100
OUT = Path(__file__).resolve().parent.parent / "assets" / "audio"

FREESOUND = {
    "engine": "496171_editboy23",  # car revved up through the gears on a dyno
    "idle": "522225_Nox_Sound",  # car idling, exterior
    "squeal": ["71736_audible-edge", "71737_audible-edge", "71738_audible-edge"],
    "wind": "82267_ra_gun",
    "explosion": ["879283_Qvantor", "324277_Kostrava", "320788_Kostrava", "517747_danlucaz"],
    "wood": ["452109_kyles", "669457_EricsSoundschmiede", "637912_kyles"],
    "rock": ["567701_Nox_Sound", "385938_P%C3%B3l"],
    "crash": ["151624_qubodup", "332058_qubodup", "703247_xkeril"],
    "land": "504626_leonelmail",
}

# name, start and end (s) in the dyno pull, and the engine's pitch (Hz) at
# the start and end of the cut.
ENGINE_CUTS = [
    ("engine-1", 11.6, 13.2, 160.2, 166.9),
    ("engine-2", 21.2, 22.2, 230.0, 262.0),
    ("engine-3", 24.0, 25.0, 364.7, 405.1),
]

# Gunshots: stem -> (library folder, file, [shot times in s], speed, length in s).
# Speed below 1 plays a shot slower and deeper.
GUNS = {
    "machine-gun": ("AK-47", "C_28P.wav", [0.6, 3.24, 6.01], 1.0, 0.9),
    "cannon": ("Mosin Nagant", "M_21P.wav", [1.02, 5.0], 0.78, 2.2),
    "scattergun": ("Mossberg", "N_30P.wav", [1.68, 4.95], 1.0, 1.6),
    "mortar": ("Tikka", "W_29P.wav", [0.56, 5.65], 0.6, 2.4),
}

# Kenney: stem -> file name prefix to copy, first five in sorted order.
KENNEY = {
    "hit-metal": "impactMetal_medium_",
    "rack": "impactMetal_light_",
    "rail-fire": "laserLarge_",
    "pickup": "confirmation_",
    "ui-click": "click_",
}


def decode(path: Path) -> np.ndarray:
    """Any audio file as mono float samples at RATE."""
    raw = subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"],
        check=True,
        capture_output=True,
    ).stdout
    return np.frombuffer(raw, np.float32).astype(np.float64)


def encode(name: str, signal: np.ndarray, scratch: Path):
    wav = scratch / f"{name}.wav"
    with wave.open(str(wav), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes((np.clip(signal, -1, 1) * 32767).astype(np.int16).tobytes())
    target = OUT / f"{name}.ogg"
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-c:a", "libvorbis", "-q:a", "6", str(target)],
        check=True,
    )
    print(f"wrote audio/{target.name} ({len(signal) / RATE:.2f} s)")


def level(signal, rms_db, peak=0.95):
    """Scales to an RMS level (dB below full scale) and limits peaks softly."""
    rms = np.sqrt(np.mean(signal**2)) + 1e-9
    scaled = signal * 10 ** (rms_db / 20) / rms
    return np.tanh(scaled / peak) * peak


def envelope(signal, window=0.01):
    hop = int(window * RATE)
    frames = len(signal) // hop
    return np.abs(signal[: frames * hop]).reshape(frames, hop).max(1), hop


def event(signal, longest, floor_db=-36):
    """The loudest single event: from just before its attack until it decays
    below `floor_db` under its peak, at most `longest` seconds."""
    env, hop = envelope(signal)
    peak = int(np.argmax(env))
    floor = env[peak] * 10 ** (floor_db / 20)
    start = peak
    while start > 0 and env[start - 1] > floor and peak - start < 20:
        start -= 1
    end = peak
    limit = min(len(env), start + int(longest * RATE / hop))
    quiet = 0
    while end < limit and quiet < 15:
        quiet = quiet + 1 if env[end] < floor else 0
        end += 1
    out = signal[max(start * hop - int(0.004 * RATE), 0) : end * hop].copy()
    return fade_out(out, min(0.25, len(out) / RATE / 3))


def fade_out(signal, seconds):
    n = min(int(seconds * RATE), len(signal))
    signal[-n:] *= np.linspace(1, 0, n) ** 2
    return signal


def filtered(signal, low=None, high=None):
    """Gentle high- and low-pass (second order) in the frequency domain."""
    spectrum = np.fft.rfft(signal)
    freqs = np.maximum(np.fft.rfftfreq(len(signal), 1 / RATE), 1e-3)
    if low:
        spectrum *= 1 / np.sqrt(1 + (low / freqs) ** 4)
    if high:
        spectrum *= 1 / np.sqrt(1 + (freqs / high) ** 4)
    return np.fft.irfft(spectrum, len(signal))


def resample(signal, speed):
    """Plays `signal` at `speed` (pitch and tempo together)."""
    positions = np.arange(0, len(signal) - 1, speed)
    return np.interp(positions, np.arange(len(signal)), signal)


def flatten_pitch(signal, f_start, f_end):
    """Time-warps a cut whose pitch glides from f_start to f_end so it holds
    f_start throughout. Reading input position u at a rate of f_start / f(u),
    with f(u) = a + b u, gives a u + b u^2 / 2 = a k for output sample k."""
    n = len(signal)
    a, b = f_start, (f_end - f_start) / n
    total = a * n + b * n * n / 2
    k = np.arange(int(total / a))
    u = (-a + np.sqrt(a * a + 2 * b * a * k)) / b if b else k.astype(float)
    return np.interp(np.clip(u, 0, n - 1), np.arange(n), signal)


def seamless(signal, fade=0.15):
    """Crossfades the end into the start with equal power, for looping."""
    n = int(fade * RATE)
    body = signal[n:].copy()
    ramp = np.linspace(0, np.pi / 2, n)
    body[-n:] = body[-n:] * np.cos(ramp) + signal[:n] * np.sin(ramp)
    return body


def freesound(folder: Path, name: str) -> np.ndarray:
    return decode(folder / f"{name}.mp3")


def engine(folder: Path, scratch: Path):
    idle = freesound(folder, FREESOUND["idle"])[RATE : 5 * RATE]
    encode("engine-0", level(seamless(filtered(idle, low=30), 0.3), -18), scratch)
    pull = freesound(folder, FREESOUND["engine"])
    for name, start, end, f_start, f_end in ENGINE_CUTS:
        cut = flatten_pitch(pull[int(start * RATE) : int(end * RATE)], f_start, f_end)
        encode(name, level(seamless(filtered(cut, low=30)), -18), scratch)


def loops(folder: Path, scratch: Path):
    # The steadiest two seconds of each squeal, joined into one loop.
    parts = []
    for source in FREESOUND["squeal"]:
        squeal = freesound(folder, source)
        env, hop = envelope(squeal, 0.05)
        centre = int(np.argmax(np.convolve(env, np.ones(40), "same"))) * hop
        parts.append(squeal[max(centre - RATE, 0) : centre + RATE])
    joined = parts[0]
    for part in parts[1:]:
        # Equal-power crossfade between parts.
        n = int(0.1 * RATE)
        ramp = np.linspace(0, np.pi / 2, n)
        overlap = joined[-n:] * np.cos(ramp) + part[:n] * np.sin(ramp)
        joined = np.concatenate([joined[:-n], overlap, part[n:]])
    encode("skid", level(seamless(filtered(joined, low=250), 0.25), -18), scratch)
    wind = freesound(folder, FREESOUND["wind"])[: 10 * RATE]
    encode("wind", level(seamless(filtered(wind, low=40), 0.6), -20), scratch)


def impacts(folder: Path, scratch: Path):
    for group, stem, rms, longest in [
        ("explosion", "explosion", -14, 4.0),
        ("wood", "hit-wood", -16, 1.5),
        ("rock", "hit-rock", -16, 1.2),
        ("crash", "crash", -14, 1.5),
    ]:
        for i, source in enumerate(FREESOUND[group]):
            encode(f"{stem}-{i}", level(event(freesound(folder, source), longest), rms), scratch)
    encode("land", level(event(freesound(folder, FREESOUND["land"]), 1.0), -14), scratch)


def shot_start(signal, guess):
    """The first sample of the shot near `guess` seconds, less 3 ms."""
    lo = max(int((guess - 0.08) * RATE), 0)
    window = np.abs(signal[lo : lo + int(0.25 * RATE)])
    first = np.flatnonzero(window > 0.3 * window.max())[0]
    return max(lo + first - int(0.003 * RATE), 0)


def guns(library: Path, scratch: Path):
    for stem, (folder, file, times, speed, length) in GUNS.items():
        recording = decode(library / folder / file)
        for i, time in enumerate(times):
            start = shot_start(recording, time)
            shot = recording[start : start + int(length * speed * RATE)].copy()
            shot = fade_out(resample(shot, speed), length * 0.4)
            if speed < 1:
                shot = filtered(shot, high=4000)
            encode(f"{stem}-{i}", level(shot, -14), scratch)


def kenney(folder: Path, scratch: Path):
    for stem, prefix in KENNEY.items():
        sources = sorted(folder.rglob(f"{prefix}*.ogg"))[:5]
        if not sources:
            sys.exit(f"no Kenney file starts with {prefix}")
        for i, source in enumerate(sources):
            encode(f"{stem}-{i}", level(decode(source), -16), scratch)


def synthesized(scratch: Path):
    rng = np.random.default_rng(7)
    # Railgun charge: a loop of detuned tones with tremolo over hiss; the
    # game raises its speed with the charge.
    t = np.arange(RATE) / RATE
    tone = np.sin(2 * np.pi * 220 * t) + 0.6 * np.sin(2 * np.pi * 331 * t) + 0.3 * np.sin(2 * np.pi * 662 * t)
    tremolo = 0.75 + 0.25 * np.sin(2 * np.pi * 12 * t)
    hiss = filtered(rng.standard_normal(len(t)), low=3000, high=9000) * 0.15
    encode("rail-charge", level(tone * tremolo + hiss, -22), scratch)
    # Steam: a burst of high hiss that dies away.
    t = np.arange(int(1.4 * RATE)) / RATE
    hiss = filtered(rng.standard_normal(len(t)), low=1800, high=10000)
    encode("steam", level(hiss * np.minimum(t / 0.02, 1) * np.exp(-t * 2.2), -18), scratch)


def weather(scratch: Path):
    rng = np.random.default_rng(11)
    # Rain: a bed of hiss with many small drops pattering over it.
    n = 8 * RATE
    bed = filtered(rng.standard_normal(n), low=500, high=6500)
    patter = np.zeros(n)
    for _ in range(5200):
        length = int(rng.uniform(0.003, 0.012) * RATE)
        at = rng.integers(0, n - length)
        t = np.arange(length) / RATE
        ping = np.sin(2 * np.pi * rng.uniform(900, 4200) * t) * np.exp(-t * 500)
        patter[at : at + length] += ping * rng.exponential(1.0)
    bed /= np.std(bed)
    patter /= np.std(patter)
    encode("rain", level(seamless(bed + 0.7 * patter, 0.5), -21), scratch)
    # Thunder: a few overlapping claps, then a long low rumble that rolls.
    for i in range(3):
        n = int(6.5 * RATE)
        t = np.arange(n) / RATE
        roll = np.interp(t, np.linspace(0, 6.5, 27), rng.uniform(0.25, 1.0, 27))
        rumble = filtered(rng.standard_normal(n), low=28, high=110)
        rumble *= roll * np.minimum(t / 0.15, 1) * np.exp(-t * 0.55) / np.std(rumble)
        crack = np.zeros(n)
        for _ in range(4):
            at = int(rng.uniform(0.0, 0.5) * RATE)
            clap = rng.standard_normal(n - at) * np.exp(-t[: n - at] * rng.uniform(5, 11))
            crack[at:] += clap * rng.uniform(0.4, 1.0)
        crack = filtered(crack, low=60, high=650)
        crack /= np.std(crack)
        encode(f"thunder-{i}", fade_out(level(rumble + 0.6 * crack, -15), 1.5), scratch)


def main():
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    folder, library, kenney_dir = map(Path, sys.argv[1:])
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.glob("*.ogg"):
        old.unlink()
    with tempfile.TemporaryDirectory() as scratch:
        scratch = Path(scratch)
        engine(folder, scratch)
        loops(folder, scratch)
        impacts(folder, scratch)
        guns(library, scratch)
        kenney(kenney_dir, scratch)
        synthesized(scratch)
        weather(scratch)


if __name__ == "__main__":
    main()
