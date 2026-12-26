"""Fetches the recorded instruments of the trailer score, all CC0, into recordings/tale/ and measures each one.

python tools/tale/music/samples.py list    what would be fetched
python tools/tale/music/samples.py         fetches what is missing, then writes notes.json

- VSCO 2 Community Edition, Versilian Studios: <https://github.com/sgossner/VSCO-2-CE>
- Karoryfer Samples (cello with bigcat, black and green guitars, growlybass,
  frankensnare, unruly and swirly drums): <https://github.com/sfzinstruments>
"""

import json
import re
import sys
import urllib.parse
import urllib.request
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from fnmatch import fnmatch
from pathlib import Path

HOME = Path(__file__).resolve().parents[3] / "recordings" / "tale"
VSCO, K = "sgossner/VSCO-2-CE", "sfzinstruments/karoryfer"
# Instrument: repository, files, and whether it plays notes.
WANTED = {
    "violins": (VSCO, "Strings/Violin Section/susVib/*", True),
    "violins-trem": (VSCO, "Strings/Violin Section/Trem/*", True),
    "violins-short": (VSCO, "Strings/Violin Section/Spic/*_v2_*", True),
    "violas": (VSCO, "Strings/Viola Section/susvib/*", True),
    "violas-trem": (VSCO, "Strings/Viola Section/trem/*", True),
    "violas-short": (VSCO, "Strings/Viola Section/spic/*", True),
    "cellos": (VSCO, "Strings/Cello Section/susvib/*", True),
    "cellos-trem": (VSCO, "Strings/Cello Section/trem/*", True),
    "cellos-short": (VSCO, "Strings/Cello Section/spic/*_v2_*", True),
    "basses": (VSCO, "Strings/Solo Contrabass/SusVib/*", True),
    "basses-short": (VSCO, "Strings/Solo Contrabass/Spic/*", True),
    "horns": (VSCO, "Brass/F Horn/sus/*", True),
    "trombones": (VSCO, "Brass/Tenor Trombone/sus/*", True),
    "tuba": (VSCO, "Brass/Tuba/sus/*", True),
    "piano": (VSCO, "Keys/Upright Piano/*.wav", True),
    "organ": (VSCO, "Keys/Organ/Loud/*", True),
    "timpani": (VSCO, "Percussion/Timpani/Timpani*_v[34]_*", False),
    "bigdrum": (VSCO, "VSCO 1 Percussion/drums/bass/bdrum_f*", False),
    "gong": (VSCO, "VSCO 1 Percussion/varMetal/Gong/gong_hit_f*.wav", False),
    "swell": (VSCO, "VSCO 1 Percussion/varMetal/Cymbals/susp/susp_hit_*mall_roll*cresc.wav", False),
    "cello": (K + "-bigcat.cello", "Samples/sus/*", True),
    "guitar-green": (K + ".black-and-green-guitars", "Samples/green/ord/*_f_rr[12].wav", True),
    "guitar-black": (K + ".black-and-green-guitars", "Samples/black/ord/*_f_rr[12].wav", True),
    "mute-green": (K + ".black-and-green-guitars", "Samples/green/stac/*[efg]3_rr*", True),
    "mute-black": (K + ".black-and-green-guitars", "Samples/black/stac/*[efg]3_rr*", True),
    "bass": (K + ".growlybass", "sustain/*_ff_rr*", True),
    "snare-top": (K + ".frankensnare", "Samples/14a_*/top/s[rn]_vl*", False),
    "snare-oh": (K + ".frankensnare", "Samples/14a_*/oh/s[rn]_vl*", False),
    "kick-in": (K + ".unruly-drums", "Samples/k20/in/*/*", False),
    "kick-oh": (K + ".unruly-drums", "Samples/k20/oh/*/*", False),
    **{n: (K + ".swirly-drums", f"Samples/{n}/*", False) for n in ("crash", "china", "ride", "hat_closed", "hat_open", "tom_floor", "tom_mlow", "tom_xmed", "tom_vhi")},
}  # fmt: skip


def ask(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "sample-fetcher"}), timeout=90).read()


def plan():
    out = []
    trees = {r: json.loads(ask(f"https://api.github.com/repos/{r}/git/trees/HEAD?recursive=1"))["tree"] for r in {w[0] for w in WANTED.values()}}
    for name, (repo, glob, _) in WANTED.items():
        depth = glob.count("/")
        for x in trees[repo]:
            p = x["path"]
            if p.count("/") == depth and fnmatch(p, glob) and p.lower().endswith((".wav", ".flac")):
                prefix = p.split("/")[-3] + "-" if name.startswith("snare") else ""
                out.append((name, repo, p, x["size"], HOME / name / (prefix + Path(p).name)))
    return out


def fetch(job):
    _, repo, path, size, to = job
    if to.exists() and to.stat().st_size == size:
        return
    to.parent.mkdir(parents=True, exist_ok=True)
    data = ask(f"https://raw.githubusercontent.com/{repo}/HEAD/{urllib.parse.quote(path)}")
    if len(data) != size:
        raise OSError(f"{path}: {len(data)} bytes, not {size}")
    part = to.with_suffix(".part")
    part.write_bytes(data)
    part.replace(to)


def measure(path):
    """Where a recording starts, how loud it is, and the note it holds."""
    import numpy as np
    from dsp import R, sound

    x = sound(path, 5).mean(1)
    peak = np.abs(x).max()
    start = max(0, int(np.argmax(np.abs(x) > 0.05 * peak)) - 96)
    y = x[start : start + 2 * R]
    out = {"start": start, "peak": float(peak), "rms": float(np.sqrt((y**2).mean()))}
    if WANTED[path.parent.name][2]:
        out["midi"] = pitch(x[start + min(R // 8, (len(x) - start) // 8) :][: int(1.4 * R)], named(path))
    return out


def named(path):
    """The note a file's name says; every library counts octaves its own way."""
    kind, last = path.parent.name, path.stem.split("_")[-1]
    if kind == "piano":
        return min(108, 21 + 2 * int(last))
    if kind == "organ":
        return (23 if "Pedal" in path.stem else 35) + int(last)
    letter, flat, octave = re.search(r"(?:^|_)([A-Ga-g])([b#]?)(\d)_", path.name).groups()
    step = {"c": 0, "d": 2, "e": 4, "f": 5, "g": 7, "a": 9, "b": 11}[letter.lower()] + {"b": -1, "#": 1, "": 0}[flat]
    return step + 12 * int(octave) + (0 if kind.startswith(("guitar", "mute", "bass")) and kind[:6] != "basses" else 24)


def pitch(x, near):
    """The fundamental within half a tone of `near`: the candidate whose
    multiples hold most of the sound, minus those that would halve it."""
    import numpy as np
    from dsp import R

    n = 1 << 18
    s = np.abs(np.fft.rfft(x * np.hanning(len(x)), n)) ** 0.5
    m = near + np.arange(-0.6, 0.61, 0.02)
    k = np.arange(1, 13)
    f = 440 * 2 ** ((m - 69) / 12)
    pick = lambda q: s[np.minimum((q * n / R).astype(int), len(s) - 1)]  # noqa: E731
    on = (pick(f[:, None] * k) * 0.86**k).sum(1)
    off = (pick(f[:, None] * (k - 0.5)) * 0.86**k).sum(1)
    found = float(m[(on - off).argmax()])
    return found if abs(found - near) <= 0.25 else float(near)  # further off, it is the guess that is wrong


def main():
    jobs = plan()
    total = {}
    for name, _, _, size, _ in jobs:
        n, b = total.get(name, (0, 0))
        total[name] = (n + 1, b + size)
    print(", ".join(f"{k} {n}/{b / 1e6:.0f}MB" for k, (n, b) in total.items()))
    print(f"{len(jobs)} files, {sum(j[3] for j in jobs) / 1e6:.0f} MB; missing: {[k for k in WANTED if k not in total]}")
    if sys.argv[1:] == ["list"]:
        return
    with ThreadPoolExecutor(8) as pool:
        list(pool.map(fetch, jobs))
    with ProcessPoolExecutor(2) as pool:
        notes = dict(zip([f"{j[0]}/{j[4].name}" for j in jobs], pool.map(measure, [j[4] for j in jobs], chunksize=20)))
    (HOME / "notes.json").write_text(json.dumps(notes, indent=0), encoding="utf-8")


if __name__ == "__main__":
    main()
