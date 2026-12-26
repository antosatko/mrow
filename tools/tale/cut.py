"""Cuts the trailer to its music: cut.py FRAMES SEA_ROAD_FRAMES OUT.mp4 [height]

Run with plain Python. The lines on screen and their times come from the music's
`cues.json`; missing frames are left black, so an unfinished film can be cut too."""

import json
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
MUSIC = ROOT / "trailer/new/music"
FPS = 24
# Every shot in order, with its length in frames; the same as SHOTS in film.py.
ORDER = [("meadow", 220), ("farm", 104), ("lighthouse", 208), ("swamp", 156), ("first_shot", 104), ("knight", 156), ("dragon", 156), ("bird", 156),
         ("chase", 104), ("falling_bird", 52), ("leap", 160), ("sea_road", 156), ("flight", 152), ("pier", 156), ("title", 156)]


def main():
    frames, sea, out = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    h = int(sys.argv[4]) if len(sys.argv) > 4 else 536
    w = 2 * round(h * 1920 / 804 / 2)
    lines = json.loads((MUSIC / "cues.json").read_text(encoding="utf-8"))["lines"]
    font = ImageFont.truetype("C:/Windows/Fonts/georgiai.ttf", round(h * 0.062))
    cards = []
    for line in lines:
        card = Image.new("L", (w, h), 0)
        draw = ImageDraw.Draw(card)
        draw.text((w / 2, h * 0.885), line["line"], font=font, fill=255, anchor="mm")
        soft = card.resize((w // 8, h // 8), Image.BOX).resize((w, h), Image.BICUBIC)
        first = line["start"] + 0.35
        cards.append((first, first + min(line["length"] - 0.7, 4.2), np.asarray(card, float)[..., None] / 255, np.asarray(soft, float)[..., None] / 255))
    total = sum(n for _, n in ORDER)
    pipe = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(FPS), "-i", "-", "-i", str(MUSIC / "tale.wav"),
                             "-map", "0:v", "-map", "1:a", "-c:v", "libx264", "-crf", "16", "-preset", "medium", "-threads", "4", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "256k", "-shortest", out], stdin=subprocess.PIPE)
    at, missing = 0, 0
    for shot, count in ORDER:
        for f in range(count):
            path = sea / f"{f:04}.png" if shot == "sea_road" else frames / f"{shot}-{f:04}.png"
            t = at / FPS
            if path.exists():
                picture = np.asarray(Image.open(path).convert("RGB").resize((w, h), Image.LANCZOS), float)
            else:
                picture, missing = np.zeros((h, w, 3)), missing + 1
            for first, last, text, shade in cards:
                if first < t < last:
                    k = min(1, (t - first) / 0.45, (last - t) / 0.45)
                    picture = picture * (1 - 0.75 * k * shade) * (1 - k * text) + np.array([244, 234, 212]) * k * text
            # Out of the dark, and back into it.
            picture *= min(1, t / 1.6, (total - at) / FPS / 1.3)
            pipe.stdin.write(np.clip(picture, 0, 255).astype(np.uint8).tobytes())
            at += 1
    pipe.stdin.close()
    pipe.wait()
    print("TALE cut", total, "frames,", missing, "missing,", round(total / FPS, 2), "s")


main()
