"""How each sound is built from the recordings: weapons, impacts, the world,
rewards and loops."""

from .kit import RATE as R
from .kit import bed, cut, even, mix, seamless

SPEED = [1, 0.94, 1.06, 0.89, 1.02]
SHOTS = [("AK-47 C_28P", t) for t in (0.59, 3.23, 6.0, 9.13)] + [("SKS U_14P", 6.73)]
SHOTGUNS = [("Mossberg N_30P", 1.67), ("Model 12 K_17P", 0.88), ("Nova O_17P", 0.67)]
RIFLES = [("1917 B_24P", 1.28), ("Mosin Nagant M_21P", 1.01), ("Tikka W_29P", 0.55)]
BLASTS = [
    "explosion_large_07",
    "explosion_large_08",
    "Explosion 8",
    "explosion_med_long_tail_01",
    "Bluezone_BC0244_debris_011",
]
BOOMS = ["Boom 036", "Boom 091"]
SOUNDS = {}
# Those that are meant to be soft: far away, tonal, or all low end.
DULL = {
    "far-boom",
    "far-gun",
    "pulse",
    "bump",
    "shield",
    "fan",
    "thunder",
    "horn",
    "countdown",
    "go",
    "checkpoint",
    "finish",
    "praise",
    "insects",
    "birds",
    "frogs",
    "leaves",
}


def sound(name, count, loud, build):
    """`count` takes of a one-shot, `build(i)` each, at a perceived level."""
    SOUNDS[name] = (count, loud, build)


def loop(name, loud, build):
    SOUNDS[name] = (0, loud, build)


# --- weapons
sound(
    "machine-gun",
    5,
    -17,
    lambda i: mix(
        0.75,
        (cut(*SHOTS[i], 0.7, 0.86 * SPEED[i], high=13500, fade=0.45), 0, 1),
        (cut("explosion_large_no_tail_03", 0, 0.25, 1.1, high=260, fade=0.2), 0, 0.5),
        (cut("Metal_Sheets_Sledgehammer_Hit_02", 0, 0.12, 1.5, low=300, high=9000), 0.035, 0.12),
    ),
)
sound(
    "cannon",
    3,
    -12,
    lambda i: mix(
        2.6,
        (cut("explosion_large_no_tail_03", 0, None, 0.82 * SPEED[i]), 0, 1),
        (cut(*RIFLES[i], 2.2, 0.6, high=9000, fade=1.6), 0, 0.75),
        (cut(BOOMS[i % 2], 0, 1.6, 1.1 * SPEED[i], fade=1.2), 0, 0.6),
    ),
)
sound(
    "scattergun",
    3,
    -13,
    lambda i: mix(
        1.6,
        (cut(*SHOTGUNS[i], 1.5, 0.84 * SPEED[i], high=14400, fade=1.1), 0, 1),
        (cut("explosion_large_no_tail_03", 0, 0.5, 1.0, high=400, fade=0.4), 0, 0.55),
    ),
)
sound(
    "mortar",
    3,
    -15,
    lambda i: mix(
        1.5,
        (cut(*SHOTGUNS[i], 1, 0.5, high=1400, fade=0.9), 0, 1),
        (cut("Boom 091", 0, 0.8, 1.25 * SPEED[i], fade=0.6), 0, 0.8),
        (
            cut(
                "Bluezone_BC0251_heavy_metal_impact_steel_barrel_01",
                0,
                0.8,
                0.9 * SPEED[i],
                high=1800,
                fade=0.6,
            ),
            0,
            0.35,
        ),
    ),
)
sound(
    "rail-fire",
    3,
    -13,
    lambda i: mix(
        2.4,
        (cut(*RIFLES[i], 1.8, 0.78, high=16000, fade=1.3), 0, 1),
        (
            cut(
                "High Voltage Electric Arcs 2",
                [0.56, 1.58, 3.17][i],
                0.7,
                0.8,
                low=250,
                high=13500,
                fade=0.6,
            ),
            0,
            0.4,
        ),
        (cut("Boom 036", 0, 1.8, 1.2 * SPEED[i], fade=1.4), 0, 0.8),
        (
            cut(
                "Bluezone_BC0251_heavy_metal_impact_metal_plate_medium",
                0.01,
                1.8,
                0.7 * SPEED[i],
                low=150,
                high=7200,
                fade=1.5,
            ),
            0.01,
            0.3,
        ),
    ),
)
WRENCH = "socket wrench 5"
sound(
    "rack",
    3,
    -24,
    lambda i: mix(
        0.6,
        (cut(WRENCH, [2.33, 2.51, 0.56][i], 0.13, 0.5, high=6300), 0, 0.8),
        (
            cut("Metal_Sheets_Sledgehammer_Hit_02", 0, 0.2, 1.7, low=250, high=10800, fade=0.17),
            0.02,
            0.35,
        ),
        (cut(WRENCH, [2.79, 3.01, 0.70][i], 0.16, 0.45, high=6300), 0.2, 1),
        (
            cut(
                "Metal_Sheets_Sledgehammer_Hit_02",
                0,
                0.2,
                1.45 * SPEED[i],
                low=200,
                high=9000,
                fade=0.17,
            ),
            0.21,
            0.55,
        ),
    ),
)
sound(
    "steam",
    2,
    -24,
    lambda i: cut("RC_Jet", [94.2, 103][i], 1.6, 1.1, low=300, high=11700, fade=1.2, rise=0.02),
)
sound(
    "explosion",
    5,
    -12,
    lambda i: mix(
        4.6,
        (cut(BLASTS[i], 0, 4.4, 0.88 * SPEED[i], fade=2), 0, 1),
        (
            cut("Bluezone_BC0236_metal_debris_055", 0.15, 3, SPEED[i], low=200, high=11700, fade=2),
            0.12,
            0.16,
        ),
        (cut(BOOMS[i % 2], 0, 3, SPEED[i], fade=2), 0, 0.55),
    ),
)
sound(
    "far-boom",
    3,
    -19,
    lambda i: mix(
        5,
        (cut("explosion_far_distant_02", 0, None, SPEED[i]), 0, 0.7),
        (cut(BLASTS[[0, 3, 1][i]], 0, None, 0.6, high=420, rise=0.02), 0, 1),
        (
            cut("thunder_mountainous_distant_03", [3, 5, 6.5][i], 3.6, 0.8, high=600, rise=0.4),
            0.4,
            0.4,
        ),
    ),
)
sound(
    "far-gun",
    3,
    -25,
    lambda i: cut(
        "AK-47 C_31P" if i < 2 else "1917 B_16P",
        [0.33, 4.39, 0.58][i],
        1.2,
        0.85,
        low=90,
        high=1300,
        fade=1,
    ),
)
sound(
    "pulse",
    2,
    -13,
    lambda i: mix(
        2.4,
        (cut("Boom 091", 0, 2.4, 1.15 * SPEED[i], fade=1.6), 0, 1),
        (cut("explosion_large_no_tail_03", 0, None, 0.7 * SPEED[i], high=900), 0, 0.7),
        (cut("RC_Jet", 55, 1.4, 0.7, low=150, high=5400, fade=1.3, rise=0.01), 0, 0.25),
    ),
)
sound(
    "springs",
    2,
    -21,
    lambda i: mix(
        1.0,
        (
            cut(
                "Bluezone_BC0251_heavy_metal_impact_steel_barrel_01",
                0,
                0.5,
                1.4 * SPEED[i],
                high=4500,
            ),
            0,
            1,
        ),
        (cut("Sound Sculpture", 1.2 + i, 1, 0.55, low=120, high=6300, fade=0.8), 0, 0.35),
    ),
)
sound(
    "deploy",
    2,
    -20,
    lambda i: mix(
        0.9,
        (cut(WRENCH, 2.33, 0.7, 0.7 * SPEED[i], high=12600, fade=0.1), 0, 0.45),
        (cut("Metal_Sheets_Sledgehammer_Hit_02", 0, 0.7, 0.9 * SPEED[i], high=9000), 0.42, 1),
    ),
)
sound(
    "power-up",
    2,
    -20,
    lambda i: mix(
        1.6,
        (cut("High Voltage", [1.58, 3.17][i], 0.6, 0.7, low=150, high=9000, fade=0.5), 0, 0.35),
        (cut("Boom 036", 0, 1.4, 1.5 * SPEED[i], fade=1), 0, 1),
        (
            cut(
                "Bluezone_BC0251_heavy_metal_impact_metal_plate_medium",
                0,
                0.8,
                0.8 * SPEED[i],
                high=5400,
            ),
            0,
            0.4,
        ),
    ),
)
# --- impacts
WOOD = [
    ("tree_dead", 0.22),
    ("Wood_Impact", 0.33),
    ("Wood_Impact", 1.12),
    ("Wood_Impact", 1.75),
    ("tree_dead", 0.61),
]
sound(
    "hit-wood",
    5,
    -17,
    lambda i: mix(
        0.9,
        (cut(*WOOD[i], 0.6, 0.85 * SPEED[i], high=12600, fade=0.45), 0, 1),
        (cut("tree_dead", 0.22, 0.25, 0.55, high=350), 0, 0.6),
    ),
)
ROCK = [
    ("boulder", 0, 0.44),
    ("rock impact", 0.09, 0.8),
    ("boulder", 0.44, 0.6),
    ("Rock Hit", 0.06, 0.25),
]
sound(
    "hit-rock",
    4,
    -17,
    lambda i: mix(
        1,
        (cut(*ROCK[i], 0.9 * SPEED[i], high=12600), 0, 1),
        (cut("soil", 0.04, 0.4, 1.1, high=700), 0, 0.45),
    ),
)
METAL = [
    ("Bluezone_BC0251_heavy_metal_impact_metal_plate_medium", 0),
    ("Metal_Hit_Crash_199", 0),
    ("Metal_Sheets", 0),
    ("Bluezone_BC0251_heavy_metal_impact_steel_barrel_01", 0),
    ("Metal_Hit_Crash_090", 0.3),
]
sound(
    "hit-metal",
    5,
    -17,
    lambda i: cut(*METAL[i], 0.9, [1.15, 1.2, 1.1, 1.25, 1.2][i], high=12600, fade=0.7),
)
DIRT = [("soil", 0.04, 0.6), ("mud", 0, 0.6), ("soil", 0.9, 0.6), ("GROUND", 0.05, 0.7)]
sound("hit-dirt", 4, -19, lambda i: cut(*DIRT[i], 1.1 * SPEED[i], high=9000, fade=0.5))
sound(
    "tree-fall",
    3,
    -16,
    lambda i: mix(
        3.2,
        (cut("tree_falling_04", [3.2, 5.6, 8.4][i], 3.2, 0.92, high=14400, fade=1.6), 0, 1),
        (cut("soil", 0.04, 1.5, 0.7 * SPEED[i], high=900), [1.3, 0.4, 0.3][i], 0.7),
    ),
)
sound(
    "foliage",
    4,
    -23,
    lambda i: mix(
        0.9,
        (
            cut(
                "Bluezone_BC0254",
                [0.24, 0.12, 0.39, 0.24][i],
                0.5,
                [0.8, 0.75, 0.9, 0.68][i],
                high=14400,
                fade=0.3,
            ),
            0,
            1,
        ),
        (
            cut(
                "tree_falling_04",
                [4.7, 5.2, 6.6, 7.5][i],
                0.7,
                1.2,
                low=500,
                high=12600,
                fade=0.5,
                rise=0.03,
            ),
            0,
            0.5,
        ),
    ),
)
sound(
    "splash",
    3,
    -15,
    lambda i: mix(
        2.4,
        (cut("Glacial", [8.31, 0.24, 19.04][i], 2.2, 0.85 * SPEED[i], high=14400, fade=1.4), 0, 1),
        (cut("Boom 036", 0, 0.5, 1.6, fade=0.4), 0, 0.3),
    ),
)
CRASHES = [
    ("Metal_Hit_Crash_090", 0.29, 1.9),
    ("Metal_Hit_Crash_199", 0, 1.9),
    ("Metal,Crash".replace(",", "_"), 0.5, 1.4),
    ("Bluezone_BC0236", 0, 2),
]
sound(
    "crash",
    4,
    -14,
    lambda i: mix(
        2.2,
        (cut(*CRASHES[i], 0.88 * SPEED[i], high=13500), 0, 1),
        (
            cut(
                "Bluezone_BC0251_heavy_metal_impact_steel_barrel_01",
                0,
                1,
                0.75 * SPEED[i],
                high=1500,
            ),
            0,
            0.8,
        ),
        (cut("Metal_Crash", 0.02, 1.1, SPEED[i], low=300, high=13500), 0.03, 0.3),
    ),
)
sound(
    "land",
    3,
    -18,
    lambda i: mix(
        0.9,
        (
            cut(
                "Bluezone_BC0251_heavy_metal_impact_steel_barrel_01",
                0,
                0.7,
                0.8 * SPEED[i],
                high=1600,
            ),
            0,
            1,
        ),
        (cut("soil", 0.04, 0.5, SPEED[i], high=1500), 0, 0.6),
        (cut("Sound Sculpture", 1.5 + i, 0.5, 0.5, low=150, high=4500), 0.02, 0.12),
    ),
)
sound(
    "bump",
    4,
    -23,
    lambda i: mix(
        0.45,
        (
            cut(
                "Bluezone_BC0251_heavy_metal_impact_steel_barrel_01",
                0,
                0.35,
                1.1 * SPEED[i],
                high=700,
            ),
            0,
            1,
        ),
        (cut("soil", [0.04, 0.9, 1.12, 0.41][i], 0.25, 1.2, high=1500), 0, 0.5),
    ),
)
sound(
    "shift",
    3,
    -28,
    lambda i: mix(
        0.3,
        (cut(WRENCH, [2.33, 2.79, 3.63][i], 0.12, 0.6, high=8100), 0, 0.6),
        (cut("Metal_Sheets", 0, 0.2, 1.2 * SPEED[i], high=1500), 0.015, 1),
    ),
)
# --- world
THUNDER = [
    ("thunder_mountainous_big_crack_02", 1),
    ("thunder_mountainous_distant_03", 1),
    ("thunder_mountainous_big_crack_02", 0.82),
    ("thunder_mountainous_distant_03", 0.86),
]
sound("thunder", 4, -17, lambda i: cut(THUNDER[i][0], 0, None, THUNDER[i][1], high=9000))
sound(
    "horn",
    2,
    -15,
    lambda i: cut(
        "Freight", [30.4, 34.6][i], [3.6, 4][i], 1, low=130, high=6300, fade=0.7, rise=0.08
    ),
)
# --- interface and rewards
MARIMBA = "marimba"


def notes(*seq, n=1.2, rate=1):
    return mix(
        n,
        *[(cut(MARIMBA, 0, None, 0.5 * rate * 2 ** (k / 12), high=4500), t, g) for k, t, g in seq]
    )


sound(
    "ui-click", 3, -31, lambda i: cut(WRENCH, [0.70, 3.01, 4.12][i], 0.09, 0.5, low=150, high=4700)
)
sound(
    "hit-marker",
    3,
    -27,
    lambda i: mix(
        0.16,
        (cut(WRENCH, [2.51, 3.01, 2.79][i], 0.07, 1.0, low=400, high=14400), 0, 0.7),
        (cut("Metal_Sheets", 0, 0.1, 2.0 * SPEED[i], low=300, high=9000), 0, 0.5),
    ),
)
sound(
    "kill",
    2,
    -20,
    lambda i: mix(
        0.9,
        (cut("Metal_Hit_Crash_199", 0, 0.6, 0.9 * SPEED[i], high=9000), 0, 0.8),
        (cut("Boom 036", 0, 0.7, 1.5, fade=0.5), 0, 0.8),
        (cut(WRENCH, 2.51, 0.08, 0.7), 0, 0.4),
    ),
)
sound("countdown", 1, -20, lambda i: notes((0, 0, 1), (-12, 0, 0.6)))
sound("go", 1, -18, lambda i: notes((12, 0, 1), (7, 0, 0.7), (0, 0, 0.7), (-12, 0, 0.5)))
sound("checkpoint", 1, -21, lambda i: notes((7, 0, 0.8), (12, 0.09, 1)))
sound(
    "finish",
    1,
    -18,
    lambda i: notes(
        (0, 0, 0.8), (4, 0.12, 0.8), (7, 0.24, 0.9), (12, 0.36, 1), (0, 0.36, 0.6), n=2
    ),
)
sound("pickup", 1, -22, lambda i: cut("Coins_Pouch", 0.47, 0.75, 0.7, high=9900, fade=0.4))
sound("praise", 1, -23, lambda i: notes((12, 0, 0.7), (16, 0.07, 0.8), (19, 0.14, 1)))
sound(
    "repair",
    1,
    -21,
    lambda i: mix(
        1.5,
        (cut(WRENCH, 2.33, 1.1, 0.85, high=14400, fade=0.1), 0, 0.7),
        (cut("Metal_Sheets", 0, 0.5, 1.1, high=9000), 1.05, 1),
    ),
)
sound(
    "purchase",
    2,
    -20,
    lambda i: cut("Antique", [3.36, 1.46][i], 1.7 if i == 0 else 1.4, 0.96, high=16000, fade=0.7),
)
# --- loops
GRAVEL = "cadillac"
loop("charge", -24, lambda: bed("High Voltage Electric Arcs 2", 1.5, 6, 150, 5500, 0.75))
loop("rocket", -16, lambda: bed("RC_Jet", 52, 9, 60, 11000, 0.75))
loop("fan", -22, lambda: bed("RC_Jet", 26, 9, 60, 2600, 0.7))
loop("shield", -28, lambda: bed("High Voltage Electric Arcs 2", 3, 6, 60, 1100, 0.4))
loop("roll-asphalt", -25, lambda: bed(GRAVEL, 20, 9, 70, 5000, 1.15))
loop("roll-gravel", -23, lambda: bed(GRAVEL, 8, 9, 260, 12000, 1.0))
loop(
    "roll-grass",
    -26,
    lambda: seamless(
        0.7 * cut(GRAVEL, 30, 8, 1, 120, 4000, fade=0.002)
        + 0.5 * even(cut("Wind_Ext_Breeze", 20, 8, 1, 500, 5000, fade=0.002))
    ),
)
loop(
    "roll-mud",
    -24,
    lambda: seamless(
        even(cut(GRAVEL, 42, 8, 0.7, 90, 3500, fade=0.002))[: R * 8]
        + 0.35 * even(cut("Bluezone_BC0252_lake", 20, 8, 0.8, 200, 2500, fade=0.002))[: R * 8]
    ),
)
loop("squeal", -20, lambda: bed("Skids_Tarmac_t4", 102, 8, 220, 8000, 0.9))


def sliding():
    """Tyres scrubbing, and the stones they throw up."""
    scrub = even(cut("Skids_Tarmac_t4", 20, 7, 0.75, 120, 7000, fade=0.002))
    stones = even(cut(GRAVEL, 30, 9, 1, 500, 12000, fade=0.002))
    return seamless(0.45 * scrub[: R * 8] + stones[: R * 8])


loop("slide", -21, sliding)
loop("wind", -24, lambda: bed("Wind_Ext_Breeze", 60, 14, 60, 4500, 0.8, 0.6, 2))
loop("rain", -24, lambda: bed("RATH", 1, 16, 150, 13000, 1, 0.5, 2))
loop("leaves", -28, lambda: bed("Wind_Ext_Breeze", 90, 16, 500, 7000, 1, 0.5, 2))
loop("birds", -27, lambda: bed("Amb_ Forest", 20, 34, 500, 9000, 1, 0.3, 2))
loop("insects", -29, lambda: bed("045_AMB", 40, 20, 900, 9000, 1, 0.4, 2))
loop("frogs", -28, lambda: bed("Forest frogs", 20, 30, 200, 8000, 1, 0.3, 2))
loop("water", -26, lambda: bed("Bluezone_BC0252_lake", 8, 24, 90, 6000, 1, 0.4, 2))
loop("rails", -20, lambda: bed("Freight", 90, 18, 50, 4500, 1, 0.4, 1.5))
