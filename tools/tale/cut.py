"""Cuts the trailer: cut.py FRAMES SEA_ROAD_FRAMES OUT.mp4 [height] [MUSIC.wav]

Run with plain Python. Missing frames are left black, so an unfinished film can
be cut too; without music it is silent."""

import ast
import re
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
FPS = 24


def order():
    """Every shot and its length, as film.py has them, with the sea road before the flight."""
    text = re.search(r"^SHOTS = (\{.*?^\})", (HERE / "film.py").read_text(encoding="utf-8"), re.S | re.M).group(1)
    shots = [(name, count) for name, (_, count) in ast.literal_eval(text).items()]
    at = [name for name, _ in shots].index("flight")
    return shots[:at] + [("sea_road", 156)] + shots[at:]


def main():
    frames, sea, out = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    h = int(sys.argv[4]) if len(sys.argv) > 4 else 536
    w = 2 * round(h * 1920 / 804 / 2)
    sound = ["-i", sys.argv[5], "-map", "0:v", "-map", "1:a", "-c:a", "aac", "-b:a", "256k", "-shortest"] if len(sys.argv) > 5 else []
    shots = order()
    total = sum(n for _, n in shots)
    pipe = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(FPS), "-i", "-", *sound,
                             "-c:v", "libx264", "-crf", "17", "-preset", "medium", "-threads", "4", "-pix_fmt", "yuv420p", out], stdin=subprocess.PIPE)
    at, missing = 0, 0
    for shot, count in shots:
        for f in range(count):
            path = sea / f"{f:04}.png" if shot == "sea_road" else frames / f"{shot}-{f:04}.png"
            if path.exists():
                picture = np.asarray(Image.open(path).convert("RGB").resize((w, h), Image.LANCZOS), float)
            else:
                picture, missing = np.zeros((h, w, 3)), missing + 1
            picture = picture * min(1, (total - at) / FPS / 1.2)
            pipe.stdin.write(np.clip(picture, 0, 255).astype(np.uint8).tobytes())
            at += 1
    # Dark while the music rings out.
    pipe.stdin.write(bytes(w * h * 3 * 36))
    pipe.stdin.close()
    pipe.wait()
    print("TALE cut", total, "frames,", missing, "missing,", round(total / FPS, 2), "s")


main()
