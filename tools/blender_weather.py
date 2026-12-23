"""Textures for ships' hulls and decks, made from the photographed ones.

Each runs `LONG` metres along the ship before it repeats, but covers the hull
from keel to rail, or the deck from side to side, only once. So paint, rust
and dirt can lie where they belong: scum at the waterline, streaks under
scuppers and seams, bare paths where people walk.
"""

import math
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blender_surfaces import _linear, _read, _srgb  # noqa: E402

LONG = 12.0
# What a texture covers across the ship: from where, and how far.
SPAN = {"hull-steel": (-1.2, 3.6), "deck-steel": (-3.2, 6.4), "hull-planks": (-1.1, 3.0), "deck-planks": (-2.1, 4.2)}
COLS, ROWS = 4096, 1024
# Textures that run another length before they repeat.
LENGTHS = {}
# Height the red underwater paint reaches.
BOOT = 0.27

RUST, DIRT = _linear((0.36, 0.17, 0.08)), _linear((0.2, 0.17, 0.13))


class Sheet:
    """Layers of one texture. `along` and `over` hold each pixel's place in
    metres; row 0 is the lowest."""

    def __init__(self, kind, folder, seed, cols=COLS, long=LONG):
        self.cols, self.long = cols, long
        self.low, self.high = SPAN[kind]
        self.folder, self.random = Path(folder), np.random.default_rng(seed)
        along = (np.arange(cols) + 0.5) / cols * long
        over = self.low + (np.arange(ROWS) + 0.5) / ROWS * self.high
        self.along, self.over = np.meshgrid(along.astype(np.float32), over.astype(np.float32))
        shape = (ROWS, cols)
        self.colour = np.zeros((*shape, 3), np.float32)
        self.rough, self.metal, self.height = (np.zeros(shape, np.float32) for _ in range(3))

    def cloud(self, size, stretch=1.0, rough=1.6):
        """Seamless noise about 0 with lumps `size` metres along, and
        `stretch` times as much across the ship."""
        fy = np.fft.fftfreq(ROWS, self.high / ROWS)[:, None] * size * stretch
        fx = np.fft.rfftfreq(self.cols, self.long / self.cols)[None] * size
        weight = (1 + (fx * fx + fy * fy) * 6) ** -rough
        white = np.fft.rfft2(self.random.standard_normal((ROWS, self.cols)))
        noise = np.fft.irfft2(white * weight, (ROWS, self.cols))
        return ((noise - noise.mean()) / noise.std()).astype(np.float32)

    def photo(self, name, metres, file="color.jpg", turned=False, shift=0.0):
        """A photographed texture laid over the sheet; `turned` runs its grain
        along the ship. `shift` may differ from pixel to pixel."""
        image = _read(self.folder / name / file, 1024)
        u, v = self.along + shift, self.over + shift * 0.37
        if turned:
            u, v = v, u
        return image[(v / metres * 1024).astype(int) % 1024, (u / metres * 1024).astype(int) % 1024]

    def lay(self, mask, colour, rough=None):
        """Covers what is there, as far as `mask` (0 to 1) says."""
        mask = np.clip(mask, 0, 1)
        self.colour += (np.asarray(colour, np.float32) - self.colour) * mask[..., None]
        if rough is not None:
            self.rough += (rough - self.rough) * mask

    def fall(self, source, keep):
        """What runs down from `source`, keeping `keep` of itself a metre."""
        rate, out, step = keep ** (self.high / ROWS), source.copy(), 1
        # Doubling the distance each time.
        while step < ROWS:
            below = np.zeros_like(out)
            below[:-step] = out[step:]
            out = np.maximum(out, below * rate**step)
            step *= 2
        return out

    def images(self, name):
        step = (LONG / COLS * 2, self.high / ROWS * 2)
        slope = [(np.roll(self.height, 1, axis=a) - np.roll(self.height, -1, axis=a)) / s for a, s in ((1, step[0]), (0, step[1]))]
        normal = np.stack([*slope, np.ones_like(self.height)], axis=2)
        normal = normal / np.linalg.norm(normal, axis=2, keepdims=True) * 0.5 + 0.5
        orm = np.stack([np.ones_like(self.rough), np.clip(self.rough, 0.08, 1), np.clip(self.metal, 0, 1)], axis=2)
        made = []
        for kind, pixels in (("color", _srgb(self.colour)), ("orm", orm), ("normal", normal)):
            image = bpy.data.images.new(f"{name}-{kind}", self.cols, ROWS)
            if kind != "color":
                image.colorspace_settings.name = "Non-Color"
            full = np.ones((ROWS, self.cols, 4), np.float32)
            full[..., :3] = np.clip(pixels, 0, 1)
            image.pixels.foreach_set(full.ravel())
            image.pack()
            made.append(image)
        return made


def step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def grey(pixels):
    light = pixels.mean(axis=2)
    return light / light.mean() - 1


def flaked(sheet, metres, shift=0.0):
    """Where the photographed paint has come off, 0 to 1."""
    pixels = _linear(sheet.photo("chipped", metres, shift=shift))
    return 1 - step(0.1, 0.45, (pixels[..., 1] - pixels[..., 0]) / (pixels[..., 1] + 1e-4))


def lines(value, pitch):
    """Metres to the nearest multiple of `pitch`."""
    return np.abs((value / pitch + 0.5) % 1 - 0.5) * pitch


def plates(sheet, laps, butt, frame):
    """Riveted plating: seams, heads and a course number for each pixel. Laps
    run along the ship at `laps`, butts and frames across it."""
    course = sum((sheet.over > lap).astype(int) for lap in laps)
    lap = np.min([np.abs(sheet.over - at) for at in laps], axis=0)
    shifted = sheet.along + (course % 2) * butt / 2
    end = lines(shifted, butt)
    pitch = 0.075
    row = np.hypot(lines(sheet.along, pitch), lap - 0.03)
    row = np.minimum(row, np.hypot(lines(sheet.over, pitch), end - 0.03))
    row = np.minimum(row, np.hypot(lines(sheet.over, 0.12), lines(sheet.along + frame / 2, frame)))
    heads = np.sqrt(np.clip(1 - (row / 0.012) ** 2, 0, 1))
    seam = np.exp(-((np.minimum(lap, end) / 0.0045) ** 2))
    number = np.floor(shifted / butt) % round(sheet.long / butt) + course * 31
    return seam, heads, np.minimum(lap, end), number


def drowned(sheet, wander, strength=1.0):
    """The red paint below, and what the river leaves about the waterline."""
    z = sheet.over + wander * 0.02
    sheet.lay(step(0.8, 0.1, z) * (sheet.over > BOOT) * (0.2 + 0.12 * wander) * strength, _linear((0.4, 0.37, 0.3)), 0.8)
    sheet.lay(step(0.2, 0.05, z + 0.03 * wander) * 0.25 * strength, _linear((0.3, 0.25, 0.17)), 0.85)


def boot(sheet, tint, clouds):
    """Paints the bottom, sharp at its upper edge."""
    under = step(BOOT + 0.004, BOOT - 0.004, sheet.over)
    faded = _linear(tint) * (1 + 0.22 * clouds)[..., None]
    sheet.lay(under, faded, 0.75)
    return under


def scum(sheet, wander):
    band = step(0.1, 0.03, sheet.over + 0.035 * wander)
    sheet.lay(band * (0.68 + 0.15 * wander), _linear((0.13, 0.15, 0.08)), 0.5)
    line = np.exp(-(((sheet.over - 0.09 - 0.012 * wander) / 0.012) ** 2))
    sheet.lay(line * 0.4, _linear((0.58, 0.55, 0.44)), 0.9)


def hull_steel(folder, tint):
    s = Sheet("hull-steel", folder, 7)
    big, small, wander = s.cloud(2.5), s.cloud(0.35), s.cloud(0.8)
    seam, heads, near, number = plates(s, (-0.55, 0.42, 1.18), 2.4, 0.6)
    own = np.sin(number * 12.9898) * 43758.5453 % 1.0
    surface = grey(s.photo("concrete", 1.5, shift=own * 3))
    s.colour[:] = _linear(tint)
    s.colour *= (1 + 0.07 * big + 0.035 * small + 0.5 * surface + 0.09 * (own - 0.5))[..., None]
    s.rough[:] = 0.56 + 0.05 * small + 0.12 * surface
    # Fresher paint where it was patched.
    patch = step(1.25, 1.4, s.cloud(1.6, 0.5, 2.5)) * step(0.3, 0.5, s.over)
    s.lay(patch * 0.8, _linear(tint) * 1.12, 0.5)
    under = boot(s, (0.46, 0.06, 0.05), 0.5 * big + 0.5 * small)
    # Dirt washed down the side in fine runs, from the deck's edge.
    runs = np.clip(s.cloud(0.05, 26, 1.2) * 0.5 + s.cloud(0.4, 6) * 0.45, 0, 1.6)
    s.lay(runs * step(-0.2, 1.5, s.over) * 0.4 * (1 - under), DIRT, 0.8)
    # Rust: at scuppers, on the seams, and where the paint has lifted.
    holes = np.zeros_like(s.over)
    for x in s.random.uniform(0, LONG, 9):
        wide = s.random.uniform(0.015, 0.045)
        off = (s.along - x + LONG / 2) % LONG - LONG / 2
        holes += np.exp(-((off / wide) ** 2)) * (np.abs(s.over - 1.3) < 0.03) * s.random.uniform(0.6, 1.0)
    bleeding = np.clip(seam * 0.75 + heads * 0.55, 0, 1) * np.clip(wander * 0.55 - 0.25, 0, 1)
    streak = np.maximum(s.fall(np.clip(holes, 0, 1), 0.3), s.fall(bleeding, 0.03))
    streak *= np.clip(0.75 + 0.35 * s.cloud(0.03, 20, 1.0), 0, 1)
    s.lay(streak * 0.72, RUST * 1.15, 0.85)
    worn = 1.12 - 1.1 * step(0.55, 0.1, np.abs(s.over - 0.1)) - 0.5 * step(0.1, 0.0, near)
    chip = flaked(s, 2.0) * step(worn, worn + 0.35, big * 0.45 + wander * 0.4)
    s.lay(step(0.02, 0.5, s.fall(chip, 0.002)) * 0.25, RUST, 0.8)
    rust = _linear(s.photo("chipped", 2.0)) * (0.8, 0.8, 0.8)
    s.colour += (rust - s.colour) * chip[..., None]
    s.rough += (0.9 - s.rough) * chip
    drowned(s, wander)
    scum(s, wander)
    s.lay(seam * 0.65, DIRT * 0.35, 0.9)
    # Plates sag a little between the frames.
    sag = np.cos(s.along / 0.6 * math.tau) * 0.0016 * (1 + 0.4 * big)
    s.height = heads * 0.006 - seam * 0.005 + sag - chip * 0.0012 + surface * 0.0012
    return s.images("hull-steel")


def deck_steel(folder, tint):
    s = Sheet("deck-steel", folder, 11)
    big, small, wander = s.cloud(2.2), s.cloud(0.3), s.cloud(0.9)
    seam, heads, near, number = plates(s, (-2.0, -0.7, 0.7, 2.0), 3.0, 1.0)
    own = np.sin(number * 12.9898) * 43758.5453 % 1.0
    surface = grey(s.photo("grain", 1.0))
    s.colour[:] = _linear(tint)
    s.colour *= (1 + 0.12 * big + 0.07 * small + 0.3 * surface + 0.14 * (own - 0.5))[..., None]
    s.rough[:] = 0.8 + 0.05 * small
    # Faded by the sun, and scuffed pale where the crew walks.
    s.lay(np.clip(0.03 + 0.07 * wander, 0, 0.2), _linear((0.42, 0.24, 0.2)))
    side = np.abs(s.over)
    path = np.exp(-(((side - 2.15 - 0.1 * wander) / 0.38) ** 2))
    marks = _linear(s.photo("paint", 1.5))
    marks = 1 - step(0.15, 0.5, (marks[..., 0] - marks[..., 1]) / (marks[..., 0] + 1e-4))
    s.lay(path * (0.15 + 0.07 * small), _linear((0.42, 0.27, 0.23)), 0.7)
    bare = marks * np.clip(path * 0.9 + 0.25 * big - 0.05, 0, 1)
    s.lay(bare * 0.75, _linear((0.42, 0.41, 0.39)), 0.5)
    s.metal += bare * 0.5
    # Dried puddles, dirt in the waterways and seams, some rust.
    pool = s.cloud(0.7, 1.0, 2.6)
    s.lay(step(0.9, 1.0, pool) * 0.22 + np.exp(-(((pool - 0.95) / 0.05) ** 2)) * 0.2, DIRT, 0.65)
    s.lay(step(2.45, 3.0, side + 0.08 * wander) * 0.6 + step(0.12, 0, near) * np.clip(0.25 + 0.2 * small, 0, 1), DIRT * 0.8, 0.9)
    chip = flaked(s, 2.0) * step(0.9, 1.25, wander * 0.6 + big * 0.35 + step(2.3, 3.0, side) * 0.7)
    s.lay(chip * 0.9, RUST, 0.9)
    s.lay(seam * 0.7, DIRT * 0.3, 0.95)
    s.height = heads * 0.004 - seam * 0.004 + surface * 0.002 - chip * 0.001
    return s.images("deck-steel")


def planked(s, wide, butt):
    """Planks along the ship: grain, gap and a number for each pixel."""
    row = np.floor((s.over - s.low) / wide)
    shifted = s.along + (row * 0.382 % 1.0) * butt
    number = row * 17 + np.floor(shifted / butt) % round(s.long / butt)
    own = np.sin(number * 12.9898) * 43758.5453 % 1.0
    gap = np.minimum(lines(s.over - s.low, wide), lines(shifted, butt))
    seam = np.exp(-((gap / 0.0035) ** 2))
    pins = np.hypot(np.abs(lines(shifted, butt) - 0.05), lines(s.over - s.low + wide / 2, wide / 2 * 0.98) - wide * 0.2)
    pins = np.minimum(pins, np.hypot(lines(s.along, 0.5), lines(s.over - s.low + wide / 2, wide)))
    return grey(s.photo("timber", 1.5, turned=True, shift=own * 7)), seam, step(0.007, 0.004, pins), own


def hull_planks(folder, tint):
    s = Sheet("hull-planks", folder, 23)
    big, small, wander = s.cloud(2.5), s.cloud(0.3), s.cloud(0.8)
    grain, seam, pins, own = planked(s, 0.15, 4.0)
    s.colour[:] = _linear(tint)
    s.colour *= (1 + 0.12 * big + 0.05 * small + 0.16 * grain + 0.16 * (own - 0.5))[..., None]
    s.rough[:] = 0.66 + 0.06 * small + 0.08 * grain
    under = boot(s, (0.36, 0.13, 0.1), 0.4 * big + 0.3 * grain)
    runs = np.clip(s.cloud(0.05, 26, 1.2) * 0.5 + s.cloud(0.4, 6) * 0.45, 0, 1.6)
    s.lay(runs * 0.15 * (1 - under), _linear((0.46, 0.45, 0.41)), 0.85)
    # Paint gone from the high grain, most by the water and the rail.
    worn = 0.2 * wander + 0.3 * big + 0.5 * step(0.5, 0.1, s.over) + 0.35 * step(0.9, 1.5, s.over)
    bare = step(1.05, 1.45, worn + 0.75 * grain + 0.35 * s.cloud(0.5, 0.12))
    s.lay(bare * 0.85, _linear((0.47, 0.42, 0.35)) * 0.9, 0.9)
    s.lay(s.fall(pins * np.clip(wander * 0.7, 0, 1), 0.001) * 0.6, RUST, 0.85)
    drowned(s, wander, 0.8)
    scum(s, wander)
    s.lay(seam * 0.8, DIRT * 0.25, 0.95)
    s.height = grain * 0.0022 - seam * 0.005 - pins * 0.001 - bare * 0.0006 + (own - 0.5) * 0.001
    return s.images("hull-planks")


def deck_planks(folder, tint):
    s = Sheet("deck-planks", folder, 31)
    big, small, wander = s.cloud(2.0), s.cloud(0.25), s.cloud(0.8)
    grain, seam, pins, own = planked(s, 0.105, 3.0)
    s.colour[:] = _linear(tint)
    s.colour *= (1 + 0.1 * big + 0.06 * small + 0.55 * grain + 0.3 * (own - 0.5))[..., None]
    s.rough[:] = 0.86 + 0.05 * small
    side = np.abs(s.over)
    s.lay(step(1.2, 2.0, side + 0.1 * wander) * 0.45 + np.clip(0.12 * wander, 0, 0.4), DIRT, 0.9)
    s.lay(step(1.0, 1.1, s.cloud(0.5, 1.0, 2.6)) * 0.3, DIRT * 0.6, 0.6)
    s.lay(seam * 0.92, (0.012, 0.011, 0.01), 0.7)
    s.lay(pins * 0.5, DIRT * 0.4)
    s.height = grain * 0.002 - seam * 0.0025 - pins * 0.0008
    return s.images("deck-planks")


MADE = {"hull-steel": hull_steel, "deck-steel": deck_steel, "hull-planks": hull_planks, "deck-planks": deck_planks}
