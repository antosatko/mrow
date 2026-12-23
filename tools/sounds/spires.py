"""How the sounds of the Spires are built: the place, the hints of what lives
below, and what it sounds like when it comes."""

import numpy as np

from .effects import DULL, SPEED, loop, sound
from .kit import RATE as R
from .kit import attack, band, bed, cut, even, mix, seamless, side, space, trimmed, wide

DULL |= {"call", "groan", "swell", "growl", "howl", "seabirds", "drips", "pier", "surf", "hull"}
DULL |= {"ship-horn"}
HUGE = "AMBIENCE Huge Waves"
LARGE = "SFX Large Wave"
MEDIUM = "SFX Medium Wave"
STAGS = "animals stags"
WHALE = "INSTRU STRING Double Bass_ Bowed_ Harmonic"
HULL = "metal_ heavy creaks_ shipwreck_ ship"
DEEP_HULL = "metal_ heavy creaks_ shipwreck_ sub"
SHEET = "heavy sheet metal low groan"
BUBBLES = "Elemental - Water Bubbles"
BLAST = "explosion_underwater_blast"
ICEBERG = "Iceberg_Designed"
QUAKE = "Earthquake 3"


def far(piece, seconds=5.0, high=700, wet=0.8):
    """Heard over a mile of water, from between the rocks."""
    return trimmed(band(space(piece, seconds, wet, high * 1.4, 0.12), 38, high), -48)


def swelling(piece, rise):
    return piece * attack(np.arange(len(piece)) / R, rise) ** 2


# --- the place
def falls():
    """White water, with the thunder of its foot under it."""
    white = even(cut("FLWA 92", 0.5, 23, 1, 90, 14000, fade=0.002, rise=0.002))
    foot = even(cut("FLWA 92", 2, 11.5, 0.5, 45, 700, fade=0.002, rise=0.002))
    n = min(len(white), len(foot))
    return seamless(white[:n] * 0.8 + foot[:n] * 1.1, 2)


def surf():
    """Slow sea among stone: each ear has its own stretch of the waves."""
    shore = even(cut("ambient Norway", 2, 42, 1, 60, 8000, fade=0.002), 3, 0.45)
    swell = even(cut(HUGE, 0.5 + 3.7 * side(), 37, 0.88, 38, 1200, fade=0.002), 3, 0.5)
    n = min(len(shore), len(swell))
    return seamless(shore[:n] + 0.7 * swell[:n], 3)


def howl():
    """Wind that finds a note in the arches, and loses it again."""
    hollow = even(cut("ATMO EERIE", 3, 60, 1.5, 75, 1800, fade=0.002), 2, 0.6)
    wind = cut("Wind_Ext_Breeze", 20 + 50 * side(), 40, 1, 120, 5000, fade=0.002)
    n = min(len(hollow), len(wind))
    out = 0.8 * hollow[:n] / np.std(hollow) + 0.25 * wind[:n] / np.std(wind)
    t = np.arange(n) / R
    # Arches of several sizes sing in turn, as gusts reach them.
    for i, (note, turn) in enumerate([(196, 17), (262, 23), (311, 13), (415, 29)]):
        sung = wind[:n]
        for _ in range(2):
            sung = band(sung, note * 0.94, note * 1.06, 4)
        gust = np.clip(np.sin(2 * np.pi * (t / turn + i * 0.27 + 0.05 * side())), 0, 1) ** 2
        out += (0.75 - 0.1 * i) * gust * sung / np.std(sung)
    return seamless(out, 3)


def seabirds():
    """Colonies high on the rocks, thrown back by the walls."""
    near = cut("animals cormorants", 4 + 47 * side(), 44, 0.94, 500, 5200, fade=0.002)
    out = space(even(near, 1.5, 0.6), 2.6, 0.72, 3600, 0.03, tail=False)
    ravens = [("Ravens 2015 Medlock Raven Close", 3.2, 2.2), ("Ravens 2015 Medlock Ravens 3", 4.6, 1.6)]
    for (name, start, length), when, gain in zip(ravens, (9 + side() * 0.02, 29), (0.22, 0.3)):
        call = space(cut(name, start, length, 0.92, 500, 6000), 3, 0.65, 3000)
        at = int(when * R)
        n = min(len(call), len(out) - at)
        out[at : at + n] += gain * call[:n]
    return seamless(out, 3)


def drips():
    near = cut("cave_drips", 0.2, 29.5, 0.9, 200, 9000, fade=0.002)
    return seamless(space(near, 3.2, 0.5, 4200, tail=False), 2)


def pier():
    """Ropes and planks, with water about the piles, which also covers the
    joins between the takes."""
    planks = cut("DA 03 Dock", 1, 41, 0.95, 80, 6500, fade=0.002)
    water = cut("Bluezone_BC0252_lake", 3 + 5 * side(), 36, 0.85, 90, 6000, fade=0.002)
    n = min(len(planks), len(water))
    return seamless(planks[:n] + 0.3 * even(water[:n]) / np.std(water) * np.std(planks) * 2, 2)


def hull():
    """A ship at rest: water slapping its side, and now and then its frames
    giving a little."""
    water = cut("Bluezone_BC0252_lake", 6, 32, 0.8, 110, 5000, fade=0.002)
    out = 0.7 * even(water) / np.std(water)
    for when, start, speed, gain in ((3, 0.3, 0.8, 0.5), (14.5, 2, 0.66, 0.35), (27, 1, 0.74, 0.42)):
        frames = swelling(cut(HULL, start, 2.6, speed, 70, 1500, fade=1.4), 0.5)
        at = int(when * R)
        n = min(len(frames), len(out) - at)
        out[at : at + n] += gain * frames[:n] / np.std(frames)
    return seamless(out, 2)


loop("falls", -17, falls)
loop("hull", -25, hull)
loop("surf", -25, lambda: wide(surf))
loop("howl", -26, lambda: wide(howl))
loop("seabirds", -31, lambda: wide(seabirds))
loop("drips", -32, lambda: wide(drips))
loop("pier", -26, lambda: wide(pier))
WAVES = [(LARGE, 0.25, 5.5, 0.92), (MEDIUM, 1.25, 5.5, 0.9), (HUGE, 11.2, 5, 1), (HUGE, 18.6, 5, 0.95)]
WAVES += [(HUGE, 25.6, 4.6, 0.92)]
sound("breaker", 5, -19, lambda i: cut(*WAVES[i], 45, 12000, fade=2.8, rise=0.12))

# --- hints
CALLS = [
    lambda: mix(6, (swelling(cut(WHALE, 0, None, 0.34, 40, 900), 0.6), 0, 1)),
    lambda: mix(7, (swelling(cut(STAGS, 0, 3.2, 0.36, 60, 800), 1), 0, 1)),
    lambda: mix(
        8,
        (swelling(cut(WHALE, 0, None, 0.27, 40, 700), 0.8), 0, 1),
        (swelling(cut(STAGS, 21.5, 2.6, 0.42, 60, 700), 1), 2.6, 0.5),
    ),
    lambda: mix(
        7,
        (swelling(cut(STAGS, 12.2, 2.4, 0.3, 60, 700), 1.4), 0, 0.8),
        (swelling(cut(WHALE, 0.1, None, 0.45, 40, 600), 0.5), 1.4, 0.7),
    ),
]
sound("call", 4, -23, lambda i: far(CALLS[i](), 6))
GROANS = [(DEEP_HULL, 0, 4, 0.6), (SHEET, 0.2, 5, 0.72), (HULL, 2, 4.5, 0.66)]
sound(
    "groan",
    3,
    -27,
    lambda i: far(swelling(cut(*GROANS[i], 40, 900, fade=2.5), 0.9), 4.5, 420, 0.65),
)
sound(
    "swell",
    2,
    -22,
    lambda i: mix(
        8,
        (swelling(cut(QUAKE, 8 + 9 * i, 3, 0.6, 30, 160, fade=2.5), 1.8), 0, 0.7),
        (swelling(cut(BUBBLES, 0.3, 3.4, 0.55 - 0.08 * i, 50, 1500, fade=2.5), 1), 1, 0.6),
        (cut([LARGE, MEDIUM][i], [0.1, 1.0][i], 4.5, 0.75, 45, 5000, fade=4, rise=0.5), 2, 0.7),
    ),
)

# --- what comes
ROAR = "Monster_Roar_Growl_009"
REX = "DRY_T-Rex"
BIRD = "DRY_Pterodactyl"
DRAGON = "Creature_Dragon_Roar"
BEAST = "Monster Within - Large Beast"
ALIEN = "Alien Beast Deep"
TROLL = "troll_monster_growl"


def throat(piece, speed=23, depth=0.45, seed=1):
    """The flutter of a throat as wide as a tunnel."""
    t = np.arange(len(piece)) / R
    drift = np.cumsum(np.random.default_rng(seed).standard_normal(len(t) // 2000 + 2))
    drift = np.interp(t, np.arange(len(drift)) * 2000 / R, drift)
    return piece * (1 - depth * (0.5 + 0.5 * np.sin(2 * np.pi * speed * t + drift)))


GROWLS = [
    lambda: (cut(BEAST, 0, 1.9, 0.6, 35, 4000), cut(TROLL, 0.1, 2.2, 0.62, 35, 3000)),
    lambda: (cut(TROLL, 0.1, 2.6, 0.55, 35, 4000), cut(ALIEN, 0.3, 2.4, 0.6, 35, 3000)),
    lambda: (cut(ALIEN, 2, 2.2, 0.55, 35, 4000), cut(REX, 0, None, 0.4, 35, 3000)),
    lambda: (cut("MONSTER Yeti groan", 0.2, 3, 0.6, 35, 4000), cut(BEAST, 0.8, 1.2, 0.45, 35, 3000)),
]


def growl(i):
    first, second = GROWLS[i]()
    dry = mix(
        4.6,
        (first, 0, 1),
        (throat(second, 19 + 2 * i, 0.5, i), 0.12, 0.7),
        (cut(BUBBLES, 0.5 + i, 2, 0.6, 60, 1400), 0.3, 0.16),
    )
    return space(dry, 2.8, 0.22, 2600)


def roar(i):
    """Weight, a body, a tearing edge, and the strait answering."""
    speed = [1, 0.9, 1.08][i]
    dry = mix(
        6,
        (cut(ROAR, 0, 3.2, 0.72 * speed, 35, 9000, fade=1.8, rise=0.05), 0, 1),
        (cut(REX, 0, None, 0.36 * speed, 30, 5000, fade=1), 0.05, 0.85),
        (throat(cut(DRAGON, 0, 1.9, 0.5 * speed, 60, 9000, fade=1.6), 21, 0.4, i), 0.1, 0.8),
        (cut(BIRD, 0, 0.8, 0.42 * speed, 350, 12000, fade=0.8), 0.18, 0.5),
        (cut(STAGS, 0, 2.2, 0.62 * speed, 150, 4000, fade=1.2, rise=0.2), 0.3, 0.45),
        (cut(BEAST, 0, 1.6, 0.55 * speed, 35, 7000, fade=1), [0, 1.4, 0.7][i], 0.6),
        (cut("Impact_Drum Hit", 0, 2, 0.7, 25, 200), 0, 0.5),
    )
    return space(dry, 4.2, 0.3, 3200)


def breach(i):
    """The sea goes up, something longer than a ship goes through it, and the
    sea comes down again."""
    speed = [1, 0.92][i]
    dry = mix(
        8.5,
        (swelling(cut(QUAKE, 12, 1.6, 1, 30, 220, fade=0.3), 1.4), 0, 0.5),
        (cut(BLAST, 0, None, 0.8 * speed, 25, 5000), 1.1, 1),
        (cut("Boom 091", 0, None, 0.7, 25, 260), 1.1, 0.7),
        (cut(ICEBERG, 2.6, 3.4, 0.9 * speed, 40, 9000, fade=2), 1.15, 0.5),
        (cut(LARGE, 0.3, 6, 0.8 * speed, 50, 13000, fade=4), 1.12, 1),
        (cut(HUGE, [11.6, 19][i], 5, 0.85, 60, 14000, fade=3.5, rise=0.05), 1.3, 0.85),
        (cut("Glacial Lake", 0, 4, 0.7, 60, 13000, fade=2), 1.4, 0.4),
        (cut(HUGE, [25.8, 11.6][i], 4.6, 0.75, 45, 13000, fade=3), 3.6, 0.8),
        (cut(BLAST, 0, None, 0.65, 25, 2500), 3.7, 0.7),
    )
    return space(dry, 3.5, 0.2, 3600)


def bite(_):
    """The ship and half the pier, at once."""
    dry = mix(
        10,
        (cut(ICEBERG, 2.75, 3, 1.05, 40, 12000, fade=1.5), 0, 1),
        (cut("Boom 036", 0, None, 0.75, 25, 260), 0, 0.9),
        (cut(BLAST, 0, None, 0.85, 25, 4000), 0.02, 0.8),
        (cut("Metal_Crash_Concrete", 0, None, 0.6, 45, 11000, fade=1), 0.05, 0.75),
        (cut("Bluezone_BC0254_wood", 0, None, 0.7, 60, 11000, fade=0.6), 0.1, 0.8),
        (cut("Metal_Hit_Crash_090", 0, None, 0.5, 40, 8000), 0.55, 0.6),
        (cut("tree_falling_04", 0, 3.5, 0.75, 60, 9000, fade=1.5), 0.6, 0.5),
        (cut(HULL, 3, 4, 0.9, 40, 6000, fade=2.5), 0.5, 0.55),
        (cut("Bluezone_BC0236", 0, None, 0.6, 60, 11000), 1.3, 0.5),
        (cut(BEAST, 0, 1.6, 0.5, 35, 5000), 1.2, 0.6),
        (cut(ICEBERG, 2.7, 2.6, 0.75, 35, 8000, fade=2), 2.1, 0.7),
        (cut(HUGE, 11.4, 5.4, 0.8, 45, 13000, fade=4, rise=0.2), 2.0, 0.95),
        (cut(LARGE, 0.3, 6, 0.7, 45, 11000, fade=4), 3.2, 0.7),
    )
    return space(dry, 4, 0.2, 3400)


def lunge(i):
    dry = mix(
        3.4,
        (cut(MEDIUM, 1.2, 3, [1.05, 0.95, 1.15][i], 50, 13000, fade=1.8, rise=0.03), 0, 1),
        (cut(HUGE, [12, 26, 19.2][i], 2, 1.1, 50, 12000, fade=1.2, rise=0.05), 0.08, 0.7),
        (cut(BEAST, [0, 0.9, 0.4][i], 1, 0.7, 40, 7000, fade=0.4), 0.02, 0.65),
        (cut(BLAST, 0, 1.4, 1.1 * SPEED[i], 28, 1500), 0.05, 0.6),
    )
    return space(dry, 2.4, 0.18, 3200)


sound("growl", 4, -19, growl)
sound("roar", 3, -11, roar)
sound("breach", 2, -11, breach)
sound("bite", 1, -9, bite)
sound("lunge", 3, -14, lunge)
sound(
    "ship-horn",
    1,
    -18,
    lambda i: space(cut("Freight", 34.6, 4, 0.52, 45, 3500, fade=1.2, rise=0.12), 4.5, 0.35, 1800),
)
