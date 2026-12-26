"""Cabins for the car editor (`blender_parts.py`): everything above the
body's shoulder, with a flat roof round the gun mount at (0, -0.2)."""

from blender_bodywork import Glasshouse
from blender_parts_kit import Z, Skin, block, both, hide, new, panel, shell
from blender_parts_open import bunker, cage
from blender_vehicles import mirror, wiper

ROOF = 0.722


def house(part, belt, roof, **options):
    """A glasshouse whose sunken floor gets little texture."""
    Glasshouse(part, "paint", belt, roof, **options)
    hide(part, part.pieces[-1], lambda n, c: n.z < -0.95)
    return Skin(part)


def mounts(part, roof, wing_y, wing_z):
    part.notes["gun"] = roof
    part.notes["wing"] = [wing_y, wing_z]


def wipers(part, y=0.94, z=0.215, spots=(-0.38, 0.2)):
    for x in spots:
        wiper(part, (x - 0.24, y, z), (x + 0.28, y - 0.01, z + 0.01), (x + 0.25, y + 0.09, z - 0.025))


def aerial(part, x, y, z):
    """A whip laid back along the roof, clear of the gun."""
    part.lathe("dark", (x, y, z), (0, -1, 0.1), [(-0.02, 0.016), (0.03, 0.01), (0.42, 0.003)], 8)


def hatch():
    """The stock hatchback's."""
    part = new("cabin-hatch")
    skin = house(part, (0.98, -1.83, 0.785, 0.14, 0.15), (0.3, -1.4, 0.615, 0.69, 0.69), crown=0.032)
    skin.pane([(-0.67, 0.2), (0.67, 0.2), (0.535, 0.655), (-0.535, 0.655)], (0, -1, 0), 0.05)
    skin.pane([(-0.62, 0.24), (0.62, 0.24), (0.51, 0.625), (-0.51, 0.625)], (0, 1, 0), 0.05)

    def flank(side):
        way = (-side, 0, 0)
        skin.pane([(0.71, 0.215), (-0.4, 0.215), (-0.4, 0.63), (0.225, 0.63)], way, 0.04)
        skin.pane([(-0.5, 0.215), (-1.36, 0.215), (-1.17, 0.63), (-0.5, 0.63)], way, 0.05)
        mirror(part, "plastic", side, 0.76, 0.66, 0.2, 0.9)

    both(flank)
    wiper(part, (-0.32, -1.79, 0.29), (0.18, -1.79, 0.3), (0.02, -1.84, 0.2))
    wipers(part)
    aerial(part, 0.0, -0.82, 0.715)
    mounts(part, ROOF, -1.4, 0.7)
    return part


def saloon():
    """Three boxes: a shorter glasshouse and a boot lid of its own."""
    part = new("cabin-saloon")
    skin = house(part, (0.98, -1.3, 0.785, 0.14, 0.15), (0.34, -0.86, 0.6, 0.685, 0.685), crown=0.032)
    skin.pane([(-0.67, 0.2), (0.67, 0.2), (0.525, 0.65), (-0.525, 0.65)], (0, -1, 0), 0.05, frame="chrome", seal=0.014)
    skin.pane([(-0.62, 0.325), (0.62, 0.325), (0.53, 0.635), (-0.53, 0.635)], (0, 1, 0), 0.05, frame="chrome", seal=0.014)
    deck = shell(part, [(0.782, -0.98, 0.14), (0.782, -0.98, 0.24), (0.7, -0.98, 0.3), (0.765, -1.79, 0.14), (0.765, -1.8, 0.22), (0.69, -1.8, 0.285), (0.735, -1.845, 0.15), (0.735, -1.842, 0.215), (0.66, -1.83, 0.272), (0, -0.98, 0.315), (0, -1.8, 0.297)], bevel=0.028)
    deck.ribbon("dark", [(-0.63, -1.36), (0.63, -1.36), (0.64, -1.81), (-0.64, -1.81)], closed=True, lift=0.0025)
    deck.line("dark", [(-0.64, 0, 0.255), (-0.62, 0, 0.17), (0.62, 0, 0.17), (0.64, 0, 0.255)], (0, 1, 0))
    part.box("chrome", (0, -1.848, 0.222), (0.42, 0.012, 0.02), 0.004)
    part.lathe("chrome", (0, -1.845, 0.195), (0, -1, 0), [(0, 0.014), (0.008, 0.013), (0.009, 0.005)], 12)
    part.box("chrome", (0.44, -1.845, 0.235), (0.16, 0.008, 0.02), 0.003)

    def flank(side):
        way = (-side, 0, 0)
        glass = {"frame": "chrome", "seal": 0.013}
        skin.pane([(0.7, 0.215), (0.0, 0.215), (0.0, 0.625), (0.245, 0.625)], way, 0.035, **glass)
        skin.pane([(-0.055, 0.215), (-0.72, 0.215), (-0.66, 0.625), (-0.055, 0.625)], way, 0.035, **glass)
        skin.pane([(-0.765, 0.3), (-1.07, 0.3), (-0.8, 0.6), (-0.71, 0.6)], way, 0.03, **glass)
        mirror(part, "chrome", side, 0.76, 0.66, 0.2, 0.85)
        deck.line("chrome", [(0, -1.02, 0.205), (0, -1.79, 0.2)], way, width=0.012, thick=0.006)

    both(flank)
    wipers(part)
    aerial(part, 0.46, 0.2, 0.694)
    mounts(part, 0.717, -1.78, 0.292)
    return part


def fastback():
    """One line from the windscreen's top to the tail, under louvres."""
    part = new("cabin-fastback")
    skin = shell(part, [
        (0.785, 0.98, 0.14), (0, 1.03, 0.14), (0.785, -1.7, 0.14), (0.74, -1.84, 0.15), (0, -1.86, 0.15),
        (0.595, 0.25, 0.665), (0, 0.28, 0.668), (0.36, 0.17, 0.702), (0.36, -0.59, 0.702), (0.58, -0.62, 0.665),
        (0.68, -1.79, 0.3), (0, -1.815, 0.315), (0.735, -1.8, 0.24), (0.785, 0.4, 0.2), (0.785, -1.6, 0.2),
    ], bevel=0.03)
    skin.pane([(-0.67, 0.2), (0.67, 0.2), (0.52, 0.63), (-0.52, 0.63)], (0, -1, 0), 0.05)
    skin.pane([(-0.5, -0.72), (0.5, -0.72), (0.54, -1.62), (-0.54, -1.62)], (0, 0, -1), 0.06)
    # Slats over the rear window, on two runners.
    for i in range(7):
        y = -0.8 - i * 0.125
        part.box("plastic", (0, y, skin.top(0, y) + 0.018), (0.98 + i * 0.008, 0.1, 0.008), 0.003, (0.12, 0, 0))
    for x in (-0.36, 0.36):
        skin.ribbon("plastic", [(x, -0.74), (x, -1.6)], width=0.02, thick=0.014)
    # An upturned lip on the tail.
    block(part, "paint", [(0.67, -1.7, 0.315), (0.69, -1.82, 0.3), (0.67, -1.85, 0.345), (0.67, -1.845, 0.352), (0.65, -1.74, 0.334), (0.7, -1.8, 0.25)], 0.008)

    def flank(side):
        way = (-side, 0, 0)
        skin.pane([(0.72, 0.215), (-0.36, 0.215), (-0.36, 0.615), (0.2, 0.615)], way, 0.035)
        skin.pane([(-0.44, 0.24), (-1.14, 0.3), (-0.7, 0.605), (-0.44, 0.615)], way, 0.04)
        for i in range(3):
            y = -1.27 - i * 0.055
            skin.line("dark", [(0, y, 0.33 - i * 0.012), (0, y - 0.025, 0.225)], way, width=0.02, lift=0.002)
        mirror(part, "paint", side, 0.76, 0.64, 0.2, 0.8)
        skin.line("dark", [(0, -1.32, 0.18), (0, -1.79, 0.18)], way)

    both(flank)
    part.lathe("chrome", (0.52, -0.7, skin.top(0.52, -0.7)), Z, [(-0.004, 0.03), (0.004, 0.03), (0.006, 0.02)], 20)
    wipers(part)
    mounts(part, 0.702, -1.73, 0.335)
    return part


def estate():
    """The roof runs level to an upright tailgate, with rails on it."""
    part = new("cabin-estate")
    skin = house(part, (0.98, -1.835, 0.785, 0.14, 0.15), (0.3, -1.7, 0.625, 0.69, 0.69), crown=0.03)
    skin.pane([(-0.67, 0.2), (0.67, 0.2), (0.54, 0.655), (-0.54, 0.655)], (0, -1, 0), 0.05)
    skin.pane([(-0.64, 0.25), (0.64, 0.25), (0.55, 0.625), (-0.55, 0.625)], (0, 1, 0), 0.05)
    skin.line("dark", [(-0.7, 0, 0.17), (-0.6, 0, 0.665), (0.6, 0, 0.665), (0.7, 0, 0.17)], (0, 1, 0))

    def flank(side):
        way = (-side, 0, 0)
        skin.pane([(0.71, 0.215), (0.02, 0.215), (0.02, 0.63), (0.225, 0.63)], way, 0.035)
        skin.pane([(-0.04, 0.215), (-0.74, 0.215), (-0.74, 0.63), (-0.04, 0.63)], way, 0.035)
        skin.pane([(-0.82, 0.215), (-1.67, 0.215), (-1.6, 0.63), (-0.82, 0.63)], way, 0.05)
        skin.line("dark", [(0, -0.78, 0.19), (0, -0.78, 0.655)], way)
        mirror(part, "plastic", side, 0.76, 0.66, 0.2, 0.9)
        # Roof rails with four feet each, low enough for the gun.
        part.cable("bare", [(side * 0.545, 0.1, 0.705), (side * 0.545, 0.03, 0.745), (side * 0.545, -0.75, 0.748), (side * 0.545, -1.52, 0.745), (side * 0.545, -1.6, 0.7)], 0.012, 8, 4)
        for y in (-0.38, -0.78, -1.18):
            part.box("plastic", (side * 0.545, y, 0.72), (0.022, 0.05, 0.04), 0.006)
        part.box("plastic", (side * 0.61, -1.773, 0.42), (0.012, 0.02, 0.3), 0.004)

    both(flank)
    for y in (-0.72, -1.25):
        part.box("bare", (0, y, 0.742), (1.08, 0.045, 0.012), 0.005)
    wiper(part, (-0.34, -1.815, 0.29), (0.16, -1.815, 0.3), (0.0, -1.845, 0.2))
    part.box("chrome", (0, -1.84, 0.205), (0.24, 0.014, 0.022), 0.005)
    wipers(part)
    mounts(part, 0.72, -1.71, 0.7)
    return part


def van():
    """Tall and square, blind behind the doors, with twin rear doors."""
    part = new("cabin-van")
    skin = shell(part, [
        (0.785, 0.98, 0.14), (0, 1.03, 0.14), (0.785, -1.835, 0.14), (0.79, 0.3, 0.3), (0.79, -1.83, 0.3), (0.76, 0.86, 0.24),
        (0.68, 0.42, 0.83), (0, 0.45, 0.832), (0.7, 0.2, 0.84), (0.7, -1.77, 0.84), (0.45, 0.3, 0.866), (0.45, -1.7, 0.866),
    ], bevel=0.035)
    skin.pane([(-0.69, 0.22), (0.69, 0.22), (0.6, 0.78), (-0.6, 0.78)], (0, -1, 0), 0.06)

    def flank(side):
        way = (-side, 0, 0)
        skin.pane([(0.74, 0.23), (0.02, 0.23), (0.02, 0.74), (0.42, 0.74)], way, 0.04)
        # The blind side: a sliding door on its rail, and pressed panels.
        skin.line("dark", [(0, -0.08, 0.16), (0, -0.08, 0.79)], way)
        skin.line("dark", [(0, -0.86, 0.16), (0, -0.86, 0.79)], way)
        for y0, y1 in ((-0.15, -0.8), (-0.94, -1.74)):
            for z in (0.27, 0.41, 0.55, 0.69):
                skin.line("paint", [(0, y0, z), (0, y1, z)], way, width=0.045, thick=0.012)
        skin.line("plastic", [(0, -0.9, 0.62), (0, -1.76, 0.62)], way, width=0.028, thick=0.014)
        skin.line("dark", [(0, -0.1, 0.8), (0, -1.78, 0.8)], way, width=0.012)
        mirror(part, "plastic", side, 0.77, 0.7, 0.24, 1.0)
        # Rear doors.
        skin.pane([(side * 0.1, 0.46), (side * 0.6, 0.46), (side * 0.57, 0.75), (side * 0.1, 0.75)], (0, 1, 0), 0.04)
        for z in (0.3, 0.7):
            part.rod("plastic", (side * 0.73, -1.815, z - 0.04), (side * 0.73, -1.815, z + 0.04), 0.016, sides=10)
            part.box("plastic", (side * 0.68, -1.822, z), (0.1, 0.02, 0.035), 0.004)
        skin.line("paint", [(side * 0.12, 0, 0.3), (side * 0.62, 0, 0.3)], (0, 1, 0), width=0.05, thick=0.01)
        part.box("plastic", (side * 0.68, -1.0, 0.846), (0.03, 1.4, 0.014), 0.004)

    both(flank)
    skin.line("dark", [(0, 0, 0.16), (0, 0, 0.82)], (0, 1, 0), width=0.01)
    skin.line("dark", [(-0.72, 0, 0.16), (-0.65, 0, 0.8), (0.65, 0, 0.8), (0.72, 0, 0.16)], (0, 1, 0))
    part.box("plastic", (0.05, -1.835, 0.39), (0.05, 0.02, 0.15), 0.006)
    part.rod("chrome", (0.05, -1.852, 0.34), (0.05, -1.852, 0.44), 0.01, sides=8)
    # A spinning roof vent, and ribs along the roof.
    part.lathe("bare", (0, -1.15, 0.86), Z, [(0, 0.12), (0.018, 0.12), (0.022, 0.1), (0.04, 0.09), (0.046, 0.05), (0.046, 0)], 24)
    for x in (-0.42, 0.42):
        skin.ribbon("paint", [(x, 0.1), (x, -1.68)], width=0.05, thick=0.008)
    wipers(part, 0.95, 0.225)
    mounts(part, 0.866, -1.76, 0.845)
    return part


def pickup():
    """A short cab, and a bed with raised sides and a tailgate."""
    part = new("cabin-pickup")
    skin = shell(part, [
        (0.785, 0.98, 0.14), (0, 1.03, 0.14), (0.785, -0.72, 0.14), (0.77, -0.72, 0.24), (0.785, 0.5, 0.2),
        (0.615, 0.32, 0.68), (0, 0.35, 0.682), (0.4, 0.2, 0.712), (0.4, -0.58, 0.712), (0.615, -0.64, 0.68), (0, -0.66, 0.682),
    ], bevel=0.032)
    skin.pane([(-0.67, 0.2), (0.67, 0.2), (0.535, 0.645), (-0.535, 0.645)], (0, -1, 0), 0.05)
    skin.pane([(-0.56, 0.36), (0.56, 0.36), (0.52, 0.63), (-0.52, 0.63)], (0, 1, 0), 0.05)

    def flank(side):
        way = (-side, 0, 0)
        skin.pane([(0.71, 0.215), (-0.38, 0.215), (-0.38, 0.625), (0.235, 0.625)], way, 0.04)
        for i in range(4):
            skin.line("dark", [(0, -0.47 - i * 0.038, 0.27), (0, -0.47 - i * 0.034, 0.56)], way, width=0.016)
        mirror(part, "black", side, 0.76, 0.66, 0.2, 1.0)
        # The bed's side: a double wall with a rail on it and posts outside.
        wall = [(-0.745, 0.14), (-0.745, 0.4), (-1.835, 0.4), (-1.835, 0.14)]
        panel(part, "paint", wall, 0, *sorted((side * 0.735, side * 0.782)), 0.008)
        part.box("plastic", (side * 0.757, -1.29, 0.407), (0.07, 1.1, 0.026), 0.008)
        for y in (-0.8, -1.06, -1.32, -1.58, -1.79):
            part.box("paint", (side * 0.784, y, 0.275), (0.012, 0.045, 0.2), 0.004)
        part.box("paint", (side * 0.784, -1.295, 0.235), (0.01, 1.05, 0.03), 0.004)
        for y in (-0.93, -1.64):
            part.cable("steel", [(side * 0.732, y - 0.03, 0.33), (side * 0.705, y - 0.03, 0.31), (side * 0.705, y + 0.03, 0.31), (side * 0.732, y + 0.03, 0.33)], 0.006, 6, 3)
        # Tailgate latches and chains.
        part.box("steel", (side * 0.7, -1.838, 0.36), (0.05, 0.02, 0.04), 0.005)

    both(flank)
    part.box("dark", (0, -1.29, 0.185), (1.5, 1.12, 0.07), 0.0)
    for i in range(11):
        part.box("black", (-0.65 + i * 0.13, -1.29, 0.224), (0.055, 1.08, 0.014), 0.004, segments=1)
    part.box("paint", (0, -0.75, 0.27), (1.48, 0.035, 0.26), 0.008)
    # Tailgate, pressed, with a wide cap that carries a wing.
    part.box("paint", (0, -1.81, 0.27), (1.47, 0.05, 0.26), 0.01)
    part.box("paint", (0, -1.838, 0.25), (1.0, 0.012, 0.12), 0.008)
    part.box("plastic", (0, -1.775, 0.405), (1.45, 0.14, 0.03), 0.008)
    part.box("dark", (0, -1.842, 0.35), (0.22, 0.012, 0.045), 0.005)
    part.box("chrome", (0, -1.848, 0.352), (0.15, 0.01, 0.018), 0.004)
    # A strapped-down jerrycan and a toolbox by the cab.
    part.box("steel", (-0.2, -0.88, 0.3), (0.85, 0.2, 0.15), 0.012)
    part.box("black", (-0.2, -0.982, 0.32), (0.1, 0.012, 0.05), 0.004)
    part.box("iron", (0.46, -0.9, 0.34), (0.13, 0.22, 0.24), 0.03, segments=3)
    part.box("web", (0.46, -0.9, 0.34), (0.136, 0.03, 0.246), 0.02)
    wipers(part)
    aerial(part, 0.45, 0.2, 0.695)
    mounts(part, 0.712, -1.79, 0.42)
    return part


CABINS = {"hatch": hatch, "saloon": saloon, "fastback": fastback, "estate": estate, "van": van, "pickup": pickup, "cage": cage, "bunker": bunker}
