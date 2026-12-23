"""Builds the game's sounds (`assets/audio/`) from the recordings in
`recordings/`. Neither folder is in git: see assets/audio/CREDITS.md.

    python tools/make_sounds.py [--out folder] [names...]

With names, only sounds whose name starts with one of them are built. Needs
numpy and ffmpeg.
"""

import argparse
from pathlib import Path

from sounds import score, spires  # noqa: F401 - they add to SOUNDS
from sounds.effects import DULL, SOUNDS
from sounds.engines import ENGINES, engine, train
from sounds.kit import encode, finish, trimmed

ROOT = Path(__file__).resolve().parent.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--out", type=Path, default=ROOT / "assets" / "audio")
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)

    def wanted(name):
        return not args.names or name.startswith(tuple(args.names))

    for name, (count, loud, build) in SOUNDS.items():
        if not wanted(name):
            continue
        share = 0.0 if name in DULL else 0.09
        if count == 0:
            encode(finish(build(), loud, share), args.out / f"{name}.ogg")
        for i in range(count):
            stem = name if count == 1 else f"{name}-{i}"
            encode(finish(trimmed(build(i)), loud, share), args.out / f"{stem}.ogg")
        print(name)
    for stem in filter(wanted, ENGINES):
        speeds = []
        for i, (loop, speed) in enumerate(engine(stem)):
            encode(loop, args.out / f"{stem}-{i}.ogg")
            speeds.append(round(float(speed), 1))
        print(stem, speeds)
    if wanted("engine-train"):
        encode(train(), args.out / "engine-train-0.ogg")
        print("engine-train")


if __name__ == "__main__":
    main()
