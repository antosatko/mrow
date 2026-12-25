"""Fetches the recordings the score is played on, all of them CC0, into
recordings/trailer/<library>/. What is there already is kept.

    python3 tools/trailer/samples.py

- FreePats synth sets (lately-bass, synth-bass-1, synth-strings-1,
  synth-brass-1, synth-square, sweep-pad, new-age, synthesizer-percussion)
  and the distorted electric guitar: <https://github.com/freepats>
- Big Rusty Drums, Karoryfer Samples:
  <https://github.com/sfzinstruments/karoryfer.big-rusty-drums>
"""

import concurrent.futures
import json
import urllib.parse
import urllib.request
from pathlib import Path

HOME = Path(__file__).resolve().parents[2] / "recordings" / "trailer"
SETS = ("lately-bass", "synth-bass-1", "synth-strings-1", "synth-brass-1", "synth-square", "sweep-pad", "new-age", "synthesizer-percussion")
GUITAR = "electric-guitar-FSBS-dist1"
DRUMS = "sfzinstruments/karoryfer.big-rusty-drums"


def drums():
    hits = [f"kick_24/kick/{mic}/k_vl{{v}}_rr{{r}}" for mic in ("kick", "oh")]
    hits += [f"snare_14/rimshot/{mic}/*" for mic in ("top", "btm", "oh")]
    hits += [f"tom_14/center/{mic}/*" for mic in ("cl", "oh")] + [f"tom_1[0-9]/center/{mic}/*" for mic in ("cl", "oh")]
    hits += [f"hihat_14/{way}/{mic}/*" for way in ("cl", "open") for mic in ("cl", "oh")] + [f"crash_17/cr/{mic}/*" for mic in ("cl", "oh")]
    return [h.replace("{v}", "[0-9]").replace("{r}", "[0-9]") + ("" if h.endswith("*") else ".flac") for h in hits]


def ask(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "sample-fetcher"}), timeout=60).read()


def listed(repo):
    return [x["path"] for x in json.loads(ask(f"https://api.github.com/repos/{repo}/git/trees/HEAD?recursive=1"))["tree"]]


def loudest(paths, layers=2, takes=4):
    """The hardest strikes of each folder."""
    import re

    out = {}
    for p in paths:
        m = re.search(r"_vl(\d+)_rr(\d+)", p)
        if m and int(m[2]) <= takes:
            out.setdefault(p.rsplit("/", 1)[0], {}).setdefault(int(m[1]), []).append(p)
    return [p for by in out.values() for v in sorted(by)[-layers:] for p in by[v]]


def main():
    from fnmatch import fnmatch

    jobs = []
    for name in SETS:
        jobs += [(f"freepats/{name}", p, HOME / name / Path(p).name) for p in listed(f"freepats/{name}") if p.startswith("samples/")]
    jobs += [(f"freepats/{GUITAR}", p, HOME / "guitar" / Path(p).name.replace("_soft", "-soft")) for p in listed(f"freepats/{GUITAR}") if fnmatch(p, "samples/bridge/*_0[12].flac") and Path(p).name[0:3] in ("C2_", "E2_", "F2_", "A2_", "C3_", "D3_", "E3_", "G3_")]
    wanted = drums()
    found = [p for p in listed(DRUMS) if any(fnmatch(p, f"Samples/{w}") for w in wanted)]
    jobs += [(DRUMS, p, HOME / "drums" / "-".join(Path(p).parts[1:])) for p in loudest(found)]
    jobs = [j for j in jobs if not j[2].exists()]

    def fetch(job):
        repo, path, to = job
        to.parent.mkdir(parents=True, exist_ok=True)
        part = to.with_suffix(".part")
        part.write_bytes(ask(f"https://raw.githubusercontent.com/{repo}/HEAD/{urllib.parse.quote(path)}"))
        part.rename(to)

    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        list(pool.map(fetch, jobs))
    print("FETCHED", len(jobs))


if __name__ == "__main__":
    main()
