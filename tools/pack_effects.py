"""Builds the textures of particles in assets/textures/effects/.

Usage: python tools/pack_effects.py [fire] [puffs]

- fire.webp: explosions, fireballs and flames from Unity Labs' CC0 flipbooks
  (https://unity.com/blog/engine-platform/free-vfx-image-sequences-flipbooks).
  Four quarters: two explosions of 5x5 frames above, then a rolling fireball
  of 8x8 frames and a flame of 8x4 tall ones. Alpha is how thick it is.
- puff_sides.png, puff_ends.png: two smoke puffs of 32 frames each (8x8 in
  all), made here: turbulent volumes that swell and tear, lit from six sides.
  `sides` holds the light that arrives from the right, left, above and below;
  `ends` from the viewer's side and from behind, how thick the puff is, and
  how deep in it the eye gets.
"""

import io
import multiprocessing
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

OUT = Path(__file__).resolve().parent.parent / "assets" / "textures" / "effects"
UNITY = "https://unity3d.com/files/labs/downloads/vfx/assets01"
QUARTER = 1024


def flipbook(name, sheet):
    request = urllib.request.Request(
        f"{UNITY}/{name}/{name}-flipbooks.zip", headers={"User-Agent": "Mozilla/5.0"}
    )
    with urllib.request.urlopen(request) as answer:
        files = zipfile.ZipFile(io.BytesIO(answer.read()))
    return Image.open(io.BytesIO(files.read(sheet)))


def straight(image, size):
    """Shrinks with colour weighed by alpha, so no edge turns dark."""
    pixels = np.asarray(image.convert("RGBA"), np.float32) / 255
    alpha = pixels[..., 3]
    planes = [pixels[..., i] * alpha for i in range(3)] + [alpha]
    planes = [np.asarray(Image.fromarray(p).resize(size, Image.LANCZOS)) for p in planes]
    alpha = np.clip(planes[3], 0, 1)
    color = np.stack(planes[:3], -1) / np.maximum(alpha, 1 / 255)[..., None]
    # Colour runs on past the edge, for filtering.
    weight = gaussian_filter(alpha, 2) + 1e-4
    run = np.stack([gaussian_filter(p, 2) / weight for p in planes[:3]], -1)
    color = np.where(alpha[..., None] > 0.02, color, run)
    return np.dstack([np.clip(color, 0, 1), alpha])


def fire():
    whole = (QUARTER, QUARTER)
    sheet = np.zeros((QUARTER * 2, QUARTER * 2, 4), np.float32)
    first = flipbook("Explosion02HD", "Explosion02HD_5x5.tga")
    sheet[:QUARTER, :QUARTER] = straight(first, whole)
    second = flipbook("Explosion00", "Explosion00_5x5.tga")
    sheet[:QUARTER, QUARTER:] = straight(second, whole)
    # On black: its light is its alpha.
    ball = np.asarray(flipbook("FireBall01", "FireBall01_8x8.tga").convert("RGB"))
    alpha = ball.max(-1)
    color = ball / np.maximum(alpha, 1)[..., None] * 255
    ball = Image.fromarray(np.dstack([color, alpha]).astype(np.uint8), "RGBA")
    sheet[QUARTER:, :QUARTER] = straight(ball, whole)
    # Every other of its 64 frames.
    flame = flipbook("Flame02", "Flame02_16x4.tga").convert("RGBA")
    wide, high = flame.width // 16, flame.height // 4
    kept = Image.new("RGBA", (wide * 8, high * 4))
    for frame in range(32):
        x, y = frame * 2 % 16 * wide, frame * 2 // 16 * high
        kept.paste(flame.crop((x, y, x + wide, y + high)), (frame % 8 * wide, frame // 8 * high))
    sheet[QUARTER:, QUARTER:] = straight(kept, whole)
    image = Image.fromarray((sheet * 255 + 0.5).astype(np.uint8), "RGBA")
    image.save(OUT / "fire.webp", quality=90, alpha_quality=95, method=6, exact=True)


CELL = 128
DEEP = 80
FRAMES = 32


def noise(seed, n=96):
    """A box of noise that repeats, much like turbulence."""
    rng = np.random.default_rng(seed)
    k = np.stack(np.meshgrid(*[np.fft.fftfreq(n) * n] * 3, indexing="ij"))
    size = np.sqrt((k**2).sum(0))
    shape = np.where((size >= 2.5) & (size < 34), np.maximum(size, 1) ** -2.15, 0)
    box = np.fft.ifftn(np.fft.fftn(rng.standard_normal((n, n, n))) * shape).real
    return (box / box.std()).astype(np.float32)


def sample(box, p):
    return map_coordinates(box, p * box.shape[0], order=1, mode="grid-wrap")


def puff(seed):
    x = np.linspace(-1, 1, CELL, dtype=np.float32)
    z = np.linspace(-1, 1, DEEP, dtype=np.float32)
    # Row 0 is the top.
    p = np.stack(np.meshgrid(-x, x, z, indexing="ij"))
    lumps, swirl_a, swirl_b, swirl_c = (noise(seed + i) for i in range(4))
    ahead = 2 / DEEP
    frames = []
    for frame in range(FRAMES):
        t = frame / (FRAMES - 1)
        reach = 0.46 + 0.22 * t**0.6
        # The lumps ride outward with the puff and curl more as it ages.
        q = p / (0.75 + 0.6 * t) * 0.36 + 0.5
        curl = 0.012 + 0.030 * t
        slow = q * 0.8 + 0.06 * t
        warped = q + curl * np.stack([sample(b, slow) for b in (swirl_a, swirl_b, swirl_c)])
        warped[0] -= 0.05 * t
        n = sample(lumps, warped) * 0.72 + sample(swirl_a, warped * 2 + 0.31) * 0.28
        r = np.sqrt((p**2).sum(0))
        body = 1 - r / reach + n * (0.30 + 0.16 * t)
        edge = 0.12 + 0.55 * t
        dense = np.clip(body / edge, 0, 1) ** (1 + t)
        dense *= np.clip((0.97 - r) / 0.15, 0, 1)
        thick = dense * (13 * (1 - t) ** 1.5 + 2.4)

        def reached(axis, back):
            box = np.flip(thick, axis) if back else thick
            step = 2 / thick.shape[axis]
            passed = np.cumsum(box, axis) * step - box * step * 0.5
            passed = np.flip(passed, axis) if back else passed
            # Light that bounced within the puff gets further in.
            return 0.62 * np.exp(-passed) + 0.38 * np.exp(-passed * 0.22)

        inward = np.cumsum(thick, 2) * ahead
        seen = np.exp(-(inward - thick * ahead * 0.5))
        share = seen * thick * ahead
        alpha = 1 - np.exp(-inward[..., -1])
        total = np.maximum(share.sum(2), 1e-4)
        # x grows to the right, rows grow downward, z away from the eye.
        lights = [(1, True), (1, False), (0, False), (0, True), (2, False), (2, True)]
        lit = [(share * reached(*way)).sum(2) / total for way in lights]
        depth = (share * (z + 1) / 2).sum(2) / total
        # Past the edge the values run on, for filtering.
        soft = gaussian_filter(alpha, 3) + 1e-4
        planes = []
        for plane in lit + [depth]:
            run = gaussian_filter(plane * alpha, 3) / soft
            planes.append(np.where(alpha > 0.03, plane, run))
        frames.append((planes[:4], [planes[4], planes[5], alpha, planes[6]]))
    return frames


def puffs():
    sides = np.zeros((CELL * 8, CELL * 8, 4), np.float32)
    ends = np.zeros_like(sides)
    with multiprocessing.Pool(2) as pool:
        both = pool.map(puff, (11, 47))
    for which, frames in enumerate(both):
        for frame, (side, end) in enumerate(frames):
            cell = which * FRAMES + frame
            at = np.s_[cell // 8 * CELL :, cell % 8 * CELL :]
            sides[at][:CELL, :CELL] = np.stack(side, -1)
            ends[at][:CELL, :CELL] = np.stack(end, -1)
    for name, sheet in (("sides", sides), ("ends", ends)):
        pixels = (np.clip(sheet, 0, 1) * 255 + 0.5).astype(np.uint8)
        Image.fromarray(pixels, "RGBA").save(OUT / f"puff_{name}.png", optimize=True)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    kinds = {"fire": fire, "puffs": puffs}
    for kind in sys.argv[1:] or kinds:
        kinds[kind]()
