"""Measures the finished score: length, loudness, peaks, clicks, stems, each line's level and balance, and a spectrogram."""

import json
import sys

import numpy as np
from dsp import ROOT, R, blocks, high, loudness, low, true_peak
from scipy.signal import stft


def read(path):
    import subprocess

    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).reshape(-1, 2).astype(float)


def clicks(x):
    """Jumps between samples that nothing around them explains. Drums make
    such jumps by nature, so this is for the stems without them."""
    d = np.abs(np.diff(high(x.mean(1), 6000)))
    n = len(d) // 240
    p = d[: n * 240].reshape(n, 240)
    peak, typical = p.max(1), np.sqrt((p**2).mean(1))
    odd = np.where((peak > 9 * typical) & (peak > 0.004))[0] * 240 / R
    return [round(float(t), 2) for t in odd]


def main():
    name, out = "tale", ROOT / "trailer" / "new" / (sys.argv[1] if len(sys.argv) > 1 else "music-2")
    x, cue = read(out / f"{name}.wav"), json.loads((out / "cues.json").read_text(encoding="utf-8"))
    stems = {k: read(out / f"{name}-{k}.wav") for k in ("theme", "rhythm", "low", "atmosphere")}
    print(f"length {len(x) / R:.3f} s   {loudness(x):.2f} LUFS   true peak {true_peak(x):.2f} dBTP   samples at full scale {int((np.abs(x) >= 0.9999).sum())}")
    print(f"mean offset {np.abs(x.mean(0)).max():.5f}   stems minus mix {20 * np.log10(np.abs(sum(stems.values()) - x).max() + 1e-9):.0f} dB")
    mid, side = x.mean(1), (x[:, 0] - x[:, 1]) / 2
    print(f"left/right likeness {np.corrcoef(x.T)[0, 1]:.2f}, below 110 Hz {np.corrcoef(low(x, 110).T)[0, 1]:.2f}, side/mid {side.std() / mid.std():.2f}")
    for k in ("theme", "atmosphere"):
        planted = stems[k].copy()
        planted[int(40.01 * R)] += 0.05
        print(f"clicks in {k}: {clicks(stems[k]) or 'none'} (one planted at 40.01 is {'found' if 40.01 in clicks(planted) else 'MISSED'})")
    print(f"{'line':46} start  LUFS  crest | sub<60 60-250 250-2k 2k-6k >6k dB | theme rhythm low atmos LUFS")
    for c in cue["lines"]:
        a, b = int(c["start"] * R), int((c["start"] + c["length"]) * R)
        y = x[a:b]
        s = np.abs(np.fft.rfft(y.mean(1) * np.hanning(len(y)))) ** 2
        f = np.fft.rfftfreq(len(y), 1 / R)
        part = [10 * np.log10(s[(f >= lo) & (f < hi)].sum() / s.sum() + 1e-9) for lo, hi in ((20, 60), (60, 250), (250, 2000), (2000, 6000), (6000, 20000))]
        crest = 20 * np.log10(np.abs(y).max() / np.sqrt((y**2).mean()))
        print(f"{c['line'][:46]:46} {c['start']:5.1f} {loudness(y):6.1f} {crest:5.1f} | " + " ".join(f"{p:5.0f}" for p in part) + " | " + " ".join(f"{loudness(v[a:b]):6.1f}" for v in stems.values()))
    picture(x, stems, cue, out / f"{name}.png")


def picture(x, stems, cue, path):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    fig, (a, b) = plt.subplots(2, 1, figsize=(18, 10), height_ratios=(3, 1), sharex=True)
    f, t, z = stft(x.mean(1), R, nperseg=4096, noverlap=2048)
    a.pcolormesh(t, f[1:], 20 * np.log10(np.abs(z[1:]) + 1e-7), vmin=-100, vmax=-25, cmap="magma", shading="auto", rasterized=True)
    a.set_yscale("log")
    a.set_ylim(28, 18000)
    a.set_ylabel("Hz")
    v = blocks(x)
    b.plot(np.arange(len(v)) * 0.1 + 0.2, v, "k", lw=1.6, label="mix")
    for k, y in stems.items():
        v = blocks(y)
        b.plot(np.arange(len(v)) * 0.1 + 0.2, v, lw=0.8, label=k)
    b.set_ylim(-50, -4)
    b.set_ylabel("LUFS, 0.4 s")
    b.legend(ncol=5, fontsize=8, loc="lower right")
    for c in cue["lines"]:
        for ax in (a, b):
            ax.axvline(c["start"], color="c", lw=0.7)
        a.text(c["start"] + 0.2, 14500, c["line"][:22], color="w", fontsize=7, va="top", rotation=90)
    fig.tight_layout()
    fig.savefig(path, dpi=80)


if __name__ == "__main__":
    main()
