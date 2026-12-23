"""The hull side and deck textures of the President Masaryk, which cover the whole ship once, so that wear lies where it belongs: under portholes and scuppers, round the houses, behind the funnels.

`d` is metres aft of the stem and heights are over the water, as in
`blender_masaryk.py`, which gives the places.
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blender_weather as weather  # noqa: E402
from blender_surfaces import _linear  # noqa: E402
from blender_weather import DIRT, RUST, Sheet, flaked, grey, plates, step  # noqa: E402

SIDE, DECK = "masaryk-side", "masaryk-deck"
# What a texture covers along the ship, in one go, and its width in pixels.
LONG, WIDE = 48.0, 8192
# Height the red paint reaches.
BOOT = 0.12
RED = (0.42, 0.075, 0.06)
SCUPPERS = (9.7, 17.9, 23.6, 30.4, 36.6, 43.2)


def sheet(kind, folder, seed, length):
    """A sheet, and each pixel's place along the ship."""
    s = Sheet(kind, folder, seed, WIDE, LONG)
    # The texture runs along Y, which is 0 amidships and grows to the bow.
    return s, (length / 2 - s.along) % LONG


def spot(value, at, size):
    return np.exp(-(((value - at) / size) ** 2))


def side(folder, tint, length, ports, port_height):
    s, d = sheet(SIDE, folder, 41, length)
    z = s.over
    big, small, wander = s.cloud(3.0), s.cloud(0.3), s.cloud(0.8)
    seam, heads, near, number = plates(s, (-0.6, 0.34, 1.05), 3.0, 0.6)
    own = np.sin(number * 12.9898) * 43758.5453 % 1.0
    surface = grey(s.photo("concrete", 1.1, shift=own * 3))
    paint = _linear(tint)
    s.colour[:] = paint
    s.colour *= (1 + 0.05 * big + 0.025 * small + 0.22 * surface + 0.1 * (own - 0.5))[..., None]
    s.rough[:] = 0.5 + 0.05 * small + 0.08 * surface
    above = step(BOOT - 0.004, BOOT + 0.004, z)
    s.lay(1 - above, _linear(RED) * (1 + 0.12 * big + 0.1 * small)[..., None], 0.72)

    # Rain washes dirt down from the deck's edge, in fine runs.
    runs = np.clip(s.cloud(0.05, 30, 1.2) * 0.4 + s.cloud(0.5, 6) * 0.35, 0, 1.2)
    s.lay(runs * step(0.1, 1.4, z) * 0.22 * above, DIRT, 0.75)
    # Scuppers, and the lower rims of the portholes, weep.
    source, rusty = np.zeros_like(z), np.zeros_like(z)
    for at in SCUPPERS:
        wide = s.random.uniform(0.04, 0.08)
        source += spot(d, at, wide) * (np.abs(z - 1.06) < 0.02)
        rusty += spot(d, at + 0.03, wide * 0.4) * (np.abs(z - 1.04) < 0.02) * s.random.uniform(0.4, 0.9)
    for at in ports:
        for off in (-0.09, 0.09):
            source += spot(d, at + off, 0.02) * (np.abs(z - port_height + 0.1) < 0.02) * 0.8
        rusty += spot(d, at + s.random.uniform(-0.08, 0.08), 0.014) * (np.abs(z - port_height + 0.12) < 0.02) * s.random.uniform(0.2, 0.9)
    fine = np.clip(0.8 + 0.3 * s.cloud(0.03, 20, 1.0), 0, 1)
    s.lay(s.fall(np.clip(source, 0, 1), 0.12) * fine * 0.5 * above, DIRT, 0.7)
    # The anchor swings against the bow and rubs it bare.
    bow = spot(d, 0.15, 0.5) * step(0.45, 0.8, z) * step(1.5, 1.2, z)
    chafed = flaked(s, 1.4) * step(0.25, 0.7, bow + 0.12 * small)
    rusty += chafed * 0.35 + np.clip(seam * 0.5 + heads * 0.4, 0, 1) * np.clip(wander * 0.4 - 0.45, 0, 1)
    s.lay(s.fall(np.clip(rusty, 0, 1), 0.06) * fine * 0.6 * above, RUST * 1.15, 0.85)
    s.lay(chafed * 0.8, RUST * 0.8, 0.9)
    # Quays and boats scrape the strake and the plates below it.
    scrape = np.clip(s.cloud(0.6, 0.03, 1.4) - 1.3, 0, 1) * step(0.75, 0.55, z) * step(0.05, 0.2, z)
    s.lay(scrape * 0.6, paint * 1.35, 0.6)
    s.lay(np.clip(scrape * 1.6 - 0.75, 0, 1), RUST, 0.85)
    # Small chips just over the water, unevenly along the ship.
    chip = flaked(s, 1.2) * step(1.35, 1.6, wander * 0.8 + big * 0.35 + spot(z, 0.12, 0.14) * 0.85 - step(0.35, 0.6, z) * 0.45)
    s.lay(chip * 0.85, RUST * 0.9, 0.9)
    # What the river leaves: a pale film, then weed at the water.
    s.lay(step(0.5, 0.1, z + 0.05 * wander) * above * 0.16, _linear((0.42, 0.39, 0.31)), 0.8)
    s.lay(step(0.07, 0.0, z + 0.03 * wander) * 0.7, _linear((0.13, 0.15, 0.09)), 0.5)
    s.lay(spot(z, 0.1 + 0.012 * wander, 0.01) * 0.35, _linear((0.56, 0.53, 0.43)), 0.9)
    s.lay(seam * 0.6, DIRT * 0.4, 0.9)
    sag = np.cos(s.along / 0.6 * np.pi * 2) * 0.0016 * (1 + 0.4 * big)
    s.height = heads * 0.006 - seam * 0.005 + sag - chip * 0.001 + surface * 0.0006
    return s.images(SIDE)


def deck(folder, tint, length, half, houses, rings, funnels):
    """`half` gives half the deck's breadth at each `d`; `houses` are what
    stands on it, as (d, d, half breadth), and `rings` turrets, as (d, radius)."""
    s, d = sheet(DECK, folder, 43, length)
    x = np.abs(s.over)
    big, small, wander = s.cloud(2.6), s.cloud(0.25), s.cloud(0.9)
    seam, heads, near, number = plates(s, (-2.1, -0.7, 0.7, 2.1), 3.0, 1.0)
    own = np.sin(number * 12.9898) * 43758.5453 % 1.0
    surface = grey(s.photo("grain", 0.8))
    paint = _linear(tint)
    s.colour[:] = paint
    s.colour *= (1 + 0.07 * big + 0.05 * small + 0.3 * surface + 0.12 * (own - 0.5))[..., None]
    s.rough[:] = 0.82 + 0.04 * small
    # How far each pixel is from the nearest thing on the deck, and the edge.
    off = np.full_like(x, 9.0)
    for a, b, w in houses:
        off = np.minimum(off, np.hypot(np.maximum(np.maximum(a - d, d - b), 0), np.maximum(x - w, 0)))
    for at, radius in rings:
        off = np.minimum(off, np.maximum(np.hypot(d - at, x) - radius, 0))
    edge = np.interp(d, *zip(*half)).astype(np.float32) - x
    # The crew walks between the houses and the rail, and wears it paler.
    path = spot(off, 0.55, 0.42) * step(0.15, 0.5, edge) * step(6.5, 8.5, d) * step(45.5, 43.5, d)
    s.lay(np.clip(path * (0.3 + 0.1 * wander + 0.05 * small), 0, 1), paint * 1.6, 0.7)
    marks = _linear(s.photo("paint", 1.2))
    marks = 1 - step(0.15, 0.5, (marks[..., 0] - marks[..., 1]) / (marks[..., 0] + 1e-4))
    bare = marks * np.clip(path * 0.8 + 0.2 * big - 0.25, 0, 1)
    s.lay(bare * 0.55, _linear((0.44, 0.44, 0.43)), 0.5)
    s.metal += bare * 0.4
    # Dirt gathers against the houses, in the waterways and in the seams.
    s.lay(np.exp(-off / 0.09) * 0.6, DIRT * 0.5, 0.9)
    s.lay(step(0.4, 0.04, edge + 0.06 * wander) * 0.5, DIRT * 0.6, 0.9)
    # Soot drifts aft from the funnels.
    for at in funnels:
        s.lay(step(at, at + 2.0, d) * np.exp(-np.maximum(d - at, 0) / 5) * np.clip(0.35 + 0.18 * wander, 0, 1), _linear((0.09, 0.09, 0.09)), 0.9)
    # The anchor cable drags rust over the bow, and rust sits by the edges.
    trail = spot(x, 0.02, 0.13 + 0.03 * wander) * step(5.6, 4.8, d)
    s.lay(np.clip(trail * (0.6 + 0.25 * small), 0, 1), RUST, 0.9)
    chip = flaked(s, 1.3) * step(1.45, 1.75, wander * 0.7 + big * 0.3 + step(0.35, 0.05, edge) * 0.8 + np.exp(-off / 0.12) * 0.7)
    s.lay(chip * 0.8, RUST * 0.9, 0.9)
    pool = s.cloud(0.8, 1.0, 2.6)
    s.lay(spot(pool, 1.1, 0.05) * 0.14 + step(1.1, 1.2, pool) * 0.1, DIRT, 0.6)
    s.lay(seam * 0.65, DIRT * 0.35, 0.95)
    s.height = heads * 0.004 - seam * 0.004 + surface * 0.0018 - chip * 0.0008
    return s.images(DECK)


def register(side_args, deck_args):
    """Lets the ship models use the two as surfaces."""
    weather.SPAN[SIDE], weather.SPAN[DECK] = weather.SPAN["hull-steel"], weather.SPAN["deck-steel"]
    weather.LENGTHS[SIDE] = weather.LENGTHS[DECK] = LONG
    weather.MADE[SIDE] = lambda folder, tint: side(folder, tint, *side_args)
    weather.MADE[DECK] = lambda folder, tint: deck(folder, tint, *deck_args)
