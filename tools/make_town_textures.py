"""Builds the textures of town buildings in assets/textures/towns/, from
nothing but noise, so they are the project's own and repeat without a seam.

Usage: python tools/make_town_textures.py [name ...]

<name>_{color,normal,surface}.webp, `surface` holding roughness in green as
glTF does. Colours are light and near neutral where the game tints them by
vertex (plaster, brick, ashlar, tiles, slate, paint). How many metres a tile
covers is in `Surface::tile` (`gameplay/terrain/towns/canvas.rs`).
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "assets" / "textures" / "towns"
SIZE = 1024
Y, X = np.mgrid[0:SIZE, 0:SIZE] / SIZE


def noise(rng, slope=1.6, low=1, high=400, stretch=(1.0, 1.0)):
    """Seamless noise from 0 to 1 whose waves from `low` to `high` per tile
    weaken by `slope`."""
    k = np.fft.fftfreq(SIZE, 1 / SIZE)
    length = np.hypot(k[None, :] * stretch[0], k[:, None] * stretch[1])
    power = np.where((length >= low) & (length <= high), 1 / np.maximum(length, 1) ** slope, 0)
    field = np.real(np.fft.ifft2(np.fft.fft2(rng.standard_normal((SIZE, SIZE))) * power))
    field = (field - field.mean()) / field.std()
    return np.clip(0.5 + field / 5, 0, 1)


def smooth(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def courses(rng, across, rows, shift=0.5, uneven=0.0):
    """Blocks laid in courses: each texel's place in its block (0 to 1 both
    ways) and a random number per block, three times over."""
    row = np.floor(Y * rows).astype(int)
    down = Y * rows - row
    u = np.zeros_like(X)
    pick = np.zeros((SIZE, SIZE, 3))
    for r in range(rows):
        cuts = (np.arange(across) + rng.uniform(-uneven, uneven, across)) / across
        lines = np.sort((cuts + shift * (r % 2) / across) % 1)
        x = X[0]
        at = (np.searchsorted(lines, x, side="right") - 1) % across
        start, end = lines[at], lines[(at + 1) % across]
        width = (end - start) % 1
        inside = ((x - start) % 1) / width
        own = rng.random((across, 3))
        mask = row[:, 0] == r
        u[mask] = inside
        pick[mask] = own[at]
    return u, down, pick


def normal(height, depth):
    """The normal map of `height` (0 to 1) `depth` texels deep."""
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * depth / 2
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * depth / 2
    n = np.dstack([-dx, dy, np.ones_like(dx)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return n * 0.5 + 0.5


def grey(level, tint=(1, 1, 1)):
    return level[..., None] * np.array(tint)


def plaster(rng):
    broad, trowel, grain = noise(rng, 1.8, 1, 24), noise(rng, 1.2, 8, 90, (1, 2.2)), noise(rng, 0.3, 90, 500)
    stains = smooth(0.62, 0.9, noise(rng, 1.7, 2, 200, (3.5, 0.8)))
    level = 0.9 + 0.12 * (broad - 0.5) + 0.07 * (trowel - 0.5) + 0.06 * (grain - 0.5) - 0.09 * stains
    height = 0.55 * trowel + 0.45 * grain
    return grey(level, (1, 0.99, 0.965)), height, 5, 0.86 + 0.12 * grain


def brick(rng):
    u, v, pick = courses(rng, 8, 26)
    wide, tall = 1 / 8, 1 / 26
    ragged = (noise(rng, 0.8, 20, 300) - 0.5) * 0.006
    edge = np.minimum(np.minimum(u, 1 - u) * wide, np.minimum(v, 1 - v) * tall) + ragged
    face = smooth(0.0022, 0.0048, edge)
    grain, blotch = noise(rng, 0.5, 40, 500), noise(rng, 1.3, 6, 120)
    level = 0.76 + 0.24 * (pick[..., 0] - 0.5) + 0.2 * (blotch - 0.5) + 0.14 * (grain - 0.5)
    warm = (pick[..., 1] - 0.5) * 0.08
    colour = np.dstack([level * (1 + warm), level, level * (1 - warm)])
    mortar = grey(0.86 + 0.16 * (grain - 0.5), (1.0, 0.985, 0.95)) * 0.97
    colour = mortar + (colour - mortar) * face[..., None]
    return colour, face * (0.75 + 0.2 * pick[..., 2]) + 0.12 * grain, 7, 0.95 - 0.12 * face * (1 - grain)


def ashlar(rng):
    u, v, pick = courses(rng, 4, 8, 0.5, 0.14)
    edge = np.minimum(np.minimum(u, 1 - u) / 4, np.minimum(v, 1 - v) / 8)
    face = smooth(0.0016, 0.0062, edge + (noise(rng, 0.9, 20, 200) - 0.5) * 0.002)
    grain, blotch = noise(rng, 0.4, 40, 500), noise(rng, 1.5, 2, 90)
    level = 0.86 + 0.13 * (pick[..., 0] - 0.5) + 0.17 * (blotch - 0.5) + 0.1 * (grain - 0.5)
    level = level * (0.66 + 0.34 * face)
    warm = 0.04 * (pick[..., 1] - 0.5)
    return np.dstack([level * (1 + warm), level * 0.985, level * (0.95 - warm)]), 0.8 * face + 0.2 * grain, 9, 0.84 + 0.14 * grain


def tiles(rng):
    """Clay pantiles: rolls running down the roof, each course over the next."""
    across, rows = 10, 6
    column = np.floor(X * across).astype(int)
    row = np.floor(Y * rows).astype(int)
    pick = rng.random((rows, across, 3))[row, column]
    u, v = X * across - column, Y * rows - row
    v = np.clip(v + (pick[..., 2] - 0.5) * 0.05, 0, 1)
    roll = 0.5 + 0.5 * np.cos((u - 0.3) * 2 * np.pi)
    roll = roll**0.8
    # Each tile's lower end (down the picture) lies over the next course.
    lip = smooth(0.0, 0.05, v)
    height = 0.62 * roll + 0.38 * v * lip
    shade = (0.5 + 0.5 * smooth(0.0, 0.16, v)) * (0.66 + 0.34 * roll)
    grain, moss = noise(rng, 0.6, 30, 500), noise(rng, 1.5, 3, 160)
    level = (0.92 + 0.32 * (pick[..., 0] - 0.5) + 0.14 * (grain - 0.5)) * shade
    warm = 0.07 * (pick[..., 1] - 0.5)
    colour = np.dstack([level * (1 + warm), level, level * (1 - warm)])
    age = smooth(0.62, 0.9, moss)[..., None] * 0.28
    colour = colour * (1 - age) + age * grey(0.62 * shade, (0.85, 0.95, 0.7))
    return colour, height, 34, 0.78 + 0.18 * grain


def slate(rng):
    u, v, pick = courses(rng, 8, 10, 0.5, 0.05)
    gap = smooth(0.0, 0.05, np.minimum(u, 1 - u))
    lip = smooth(0.0, 0.07, v)
    grain = noise(rng, 0.7, 20, 500, (1, 2.5))
    level = (0.8 + 0.26 * (pick[..., 0] - 0.5) + 0.16 * (grain - 0.5)) * (0.45 + 0.55 * lip) * (0.55 + 0.45 * gap)
    cool = 0.04 * (pick[..., 1] - 0.5)
    colour = np.dstack([level * (1 - cool), level, level * (1.03 + cool)])
    return colour, (0.5 * v + 0.35 * gap + 0.15 * grain) * lip, 12, 0.55 + 0.25 * grain


def paint(rng):
    """Painted wood and render trim: faint brush marks along V."""
    brush, wear = noise(rng, 0.7, 10, 400, (1, 9)), noise(rng, 1.5, 2, 200)
    level = 0.93 + 0.07 * (brush - 0.5) + 0.09 * (wear - 0.5)
    return grey(level), brush, 4, 0.5 + 0.3 * wear


def iron(rng):
    cast, wear = noise(rng, 0.5, 40, 400), noise(rng, 1.5, 3, 200)
    level = 0.8 + 0.2 * (wear - 0.5) + 0.1 * (cast - 0.5)
    return grey(level), cast, 4, 0.45 + 0.35 * wear


MAKERS = [plaster, brick, ashlar, tiles, slate, paint, iron]


def main():
    wanted = sys.argv[1:] or [maker.__name__ for maker in MAKERS]
    makers = {maker.__name__: maker for maker in MAKERS}
    if any(name not in makers for name in wanted):
        sys.exit(__doc__)
    OUT.mkdir(parents=True, exist_ok=True)
    for name in wanted:
        # A stream of its own, so remaking one leaves the others alone.
        colour, height, depth, rough = makers[name](np.random.default_rng(sum(name.encode())))
        surface = np.dstack([np.ones_like(rough), np.clip(rough, 0, 1), np.zeros_like(rough)])
        for kind, pixels in (("color", colour), ("normal", normal(height, depth)), ("surface", surface)):
            image = Image.fromarray((np.clip(pixels, 0, 1) * 255).round().astype(np.uint8), "RGB")
            size = 512 if kind == "surface" or name in ("paint", "iron") else SIZE
            image.resize((size, size), Image.Resampling.BOX).save(OUT / f"{name}_{kind}.webp", quality=86, method=6)
        print(name)


if __name__ == "__main__":
    main()
