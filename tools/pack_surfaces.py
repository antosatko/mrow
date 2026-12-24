"""Builds the textures of bridges, tunnels, railways and water in assets/textures/.

Usage: python tools/pack_surfaces.py [bridges] [tunnels] [railways] [water]

- bridges/, tunnels/ and railways/<name>_{color,normal,surface}.webp: CC0 sets downloaded
  from Poly Haven ("ph") and ambientCG ("ac"). `surface` holds roughness in green, as glTF does.
- bridges/{stones,cobbles}_depth.webp: how far below the top each point lies (white is
  deepest), softened so that the relief drawn from it does not shimmer.
- Bridges' textures are laid out anew over a tile twice as wide, so that they repeat less:
  stones and cobbles by `quilt.py`, planks board by board.
- water.png: a tile of wind waves made here from an ocean wave spectrum, so
  it repeats without a seam. Red and green are the surface's slope along X
  and Z (0.5 is level), blue its height, alpha a net of foam.
"""

import io
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

from fetch_textures import ambient_cg, get, poly_haven
from quilt import even, quilt

OUT = Path(__file__).resolve().parent.parent / "assets" / "textures"
BRIDGES = {
    "planks": "ph/brown_planks_03",
    "stones": "ph/castle_wall_slates",
    "cobbles": "ph/cobblestone_floor_04",
}
TUNNELS = {
    "concrete": "ph/concrete_layers_02",
    "asphalt": "ac/Asphalt031",
}
RAILWAYS = {
    "ballast": "ph/gravel_floor_02",
    "rust": "ph/rusty_metal_02",
}
RELIEFS = ["stones", "cobbles"]
# Where the boards of the planks meet, in texels across.
JOINTS = [5, 125, 248, 358, 469, 574, 678, 794, 904, 1029]
SIZE = 512


def surfaces(kind, sources):
    folder = OUT / kind
    folder.mkdir(parents=True, exist_ok=True)
    for name, source in sources.items():
        site, asset = source.split("/")
        found = (poly_haven if site == "ph" else ambient_cg)(asset)
        maps = {kind: Image.open(io.BytesIO(data)) for kind, data in found.items()}
        if name == "concrete":
            level = even(np.asarray(maps["color"].convert("RGB")), radius=60)
            maps["color"] = Image.fromarray(level.round().astype(np.uint8))
        rough = maps["rough"].convert("L")
        surface = Image.merge("RGB", (Image.new("L", rough.size, 255), rough, Image.new("L", rough.size, 0)))
        for kind, image in (("color", maps["color"]), ("normal", maps["normal"]), ("surface", surface)):
            image.convert("RGB").save(folder / f"{name}_{kind}.webp", quality=88, method=6)


def relief(name):
    asset = BRIDGES[name].split("/")[1]
    files = json.loads(get(f"https://api.polyhaven.com/files/{asset}"))
    image = Image.open(io.BytesIO(get(files["Displacement"]["1k"]["png"]["url"])))
    height = np.asarray(image, dtype=np.float32)
    height = height[..., 0] if height.ndim == 3 else height
    low, high = np.percentile(height, (1, 99))
    depth = 255 * (1 - np.clip((height - low) / (high - low), 0, 1))
    # Blurred with a border of its own repeats, which keeps it seamless.
    pad = 32
    wide = Image.fromarray(np.pad(depth, pad, mode="wrap").round().astype(np.uint8))
    wide = wide.filter(ImageFilter.GaussianBlur(4))
    soft = wide.crop((pad, pad, pad + depth.shape[1], pad + depth.shape[0]))
    soft = soft.resize((SIZE, SIZE), Image.Resampling.BOX)
    soft.convert("RGB").save(OUT / "bridges" / f"{name}_depth.webp", quality=92, method=6)


def bridges():
    surfaces("bridges", BRIDGES)
    for name in RELIEFS:
        relief(name)
        widen(name)
    planks()


def planks():
    """Every board twice, in another order, each moved along by its own way."""
    rng = np.random.default_rng(3)
    count = len(JOINTS) - 1
    order = np.concatenate([rng.permutation(count), rng.permutation(count)])
    moves = rng.integers(0, 1024, len(order))
    edges = np.linspace(0, 2048, len(order) + 1).round().astype(int)
    for kind, side in (("color", 2048), ("normal", 2048), ("surface", 1024)):
        path = OUT / "bridges" / f"planks_{kind}.webp"
        source = np.asarray(Image.open(path).convert("RGB"))
        source = np.hstack([source, source[:, :16]])
        boards = []
        for i, (board, move) in enumerate(zip(order, moves)):
            cut = Image.fromarray(np.roll(source[:, JOINTS[board] : JOINTS[board + 1]], move, axis=0))
            boards.append(np.asarray(cut.resize((edges[i + 1] - edges[i], 1024), Image.Resampling.LANCZOS)))
        wide = Image.fromarray(np.tile(np.hstack(boards), (2, 1, 1)))
        wide.resize((side, side), Image.Resampling.BOX).save(path, quality=88, method=6)


def widen(name):
    paths = [OUT / "bridges" / f"{name}_{kind}.webp" for kind in ("color", "normal", "surface", "depth")]
    size = Image.open(paths[0]).size
    maps = [np.asarray(Image.open(path).convert("RGB").resize(size), np.float32) for path in paths]
    maps[0] = even(maps[0])
    if name == "stones":
        # A few bright ones would be known again wherever they are laid.
        maps[0] = even(maps[0], radius=22, share=0.7)
    for path, wide, side in zip(paths, quilt(maps, maps[3][..., 0]), (2048, 2048, 1024, 1024)):
        image = Image.fromarray(wide.clip(0, 255).round().astype(np.uint8))
        image.resize((side, side), Image.Resampling.BOX).save(path, quality=88, method=6)


def waves(rng):
    """Height and slopes of a tile of waves, mostly running along +X."""
    k = np.fft.fftfreq(SIZE, 1.0 / SIZE)
    kx, kz = np.meshgrid(k, k)
    length = np.hypot(kx, kz)
    length[0, 0] = 1.0
    along = kx / length
    # Few waves longer than a quarter of the tile, whose repeats would show.
    power = np.exp(-((7.0 / length) ** 2)) / length**4.2 * (0.06 + along**4)
    power *= np.exp(-((length / 60.0) ** 2))
    power[0, 0] = 0.0
    noise = np.fft.fft2(rng.standard_normal((SIZE, SIZE)))
    spectrum = noise * np.sqrt(power)
    height = np.real(np.fft.ifft2(spectrum))
    slope_x = np.real(np.fft.ifft2(1j * kx * spectrum))
    slope_z = np.real(np.fft.ifft2(1j * kz * spectrum))
    return height, slope_x, slope_z


def foam(rng, cells=170):
    """The lace foam makes: bright between bubbles of clear water."""
    points = rng.random((cells, 2)) * SIZE
    y, x = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    ripple = 2 * np.pi / SIZE
    bent_x = x + 7 * np.sin(ripple * 5 * y + 1.0) + 4 * np.sin(ripple * 11 * x)
    bent_y = y + 7 * np.sin(ripple * 4 * x) + 4 * np.sin(ripple * 13 * y + 2.0)
    first = np.full((SIZE, SIZE), 1e9, np.float32)
    second = first.copy()
    for px, py in points:
        dx = np.abs(bent_x - px) % SIZE
        dy = np.abs(bent_y - py) % SIZE
        away = np.hypot(np.minimum(dx, SIZE - dx), np.minimum(dy, SIZE - dy))
        second = np.where(away < first, first, np.minimum(second, away))
        first = np.minimum(first, away)
    return np.clip(1.0 - (second - first) / 13.0, 0.0, 1.0) ** 1.5


def water():
    rng = np.random.default_rng(11)
    height, slope_x, slope_z = waves(rng)
    steep = 3.2 * np.sqrt((slope_x**2 + slope_z**2).mean() / 2)
    channels = [slope_x / steep, slope_z / steep, height / (3.0 * height.std())]
    channels = [np.clip(c * 0.5 + 0.5, 0.0, 1.0) for c in channels]
    channels.append(foam(rng))
    packed = (np.dstack(channels) * 255).round().astype(np.uint8)
    Image.fromarray(packed, "RGBA").save(OUT / "water.png", optimize=True)


def main():
    makers = {
        "bridges": bridges,
        "tunnels": lambda: surfaces("tunnels", TUNNELS),
        "railways": lambda: surfaces("railways", RAILWAYS),
        "water": water,
    }
    wanted = sys.argv[1:] or list(makers)
    if any(name not in makers for name in wanted):
        sys.exit(__doc__)
    for name in wanted:
        makers[name]()


if __name__ == "__main__":
    main()
