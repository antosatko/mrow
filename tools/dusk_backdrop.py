"""Draws assets/ui/backdrops/dusk.png, the land behind the menus. Needs numpy and Pillow."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

W, H = 1920, 1080
OUT = Path(__file__).resolve().parent.parent / "assets/ui/backdrops/dusk.png"
# The sky from the top down, the light round the sun, the sun, and the hills
# from the farthest.
SKY = [(28, 21, 19), (58, 39, 34), (116, 68, 58), (185, 105, 74), (207, 133, 87)]
GLOW = (66, 40, 10)
SUN = (248, 201, 140)
HILLS = [(132, 82, 63), (91, 58, 48), (59, 40, 35), (28, 21, 19)]
rng = np.random.default_rng(11)


def blend(stops, t):
    at = [s[0] for s in stops]
    return np.stack([np.interp(t, at, [s[1][i] for s in stops]) for i in range(3)], -1)


def ridge(base, height, detail):
    """Height of a line of hills across the picture, in px from the top."""
    x = np.linspace(0, 1, W)
    line = np.zeros(W)
    for octave in range(detail):
        n = 3 * 2**octave
        line += np.interp(x, np.linspace(0, 1, n + 1), rng.uniform(-1, 1, n + 1)) * 0.55**octave
    kernel = np.hanning(25) / np.hanning(25).sum()
    line = np.convolve(np.pad(line, 12, mode="edge"), kernel, mode="valid")
    return base - line * height


y = np.linspace(0, 1, H)[:, None]
sky = blend(list(zip((0, 0.35, 0.58, 0.72, 1), SKY)), y)
sky = np.repeat(sky, W, 1)
yy, xx = np.mgrid[0:H, 0:W]
far = np.hypot(xx - 1370, (yy - 700) * 1.25)
sky += np.exp(-far / 330)[..., None] * np.array(GLOW)
sun = Image.new("L", (W, H))
sun.putdata(((np.hypot(xx - 1370, yy - 672) < 74) * 255).astype(np.uint8).ravel())
sun = np.asarray(sun.filter(ImageFilter.GaussianBlur(1.5)))[..., None] / 255
sky = sky * (1 - sun) + np.array(SUN) * sun
for (base, height, detail), color in zip([(735, 60, 5), (800, 62, 5), (880, 58, 6), (985, 50, 6)], HILLS):
    line = ridge(base, height, detail)[None, :]
    cover = np.clip(yy - line, 0, 1)[..., None]
    depth = np.clip((yy - line) / 260, 0, 1)[..., None]
    sky = sky * (1 - cover) + (np.array(color) * (1 - 0.28 * depth)) * cover
sky += rng.uniform(-1.2, 1.2, (H, W, 1))  # against banding
OUT.parent.mkdir(parents=True, exist_ok=True)
Image.fromarray(np.clip(sky, 0, 255).astype(np.uint8)).save(OUT, optimize=True)
