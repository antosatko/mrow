"""Builds the game's ground and cloud textures in assets/textures/.

Ground: packs nine ambientCG 1K-JPG sets and one Poly Haven set (all CC0)
into two layer strips that the game loads as texture arrays, one 1024 x 1024
layer per ground kind, in texture-layer order (grass, dirt, rock, sand, snow,
asphalt, field soil, then the towns' street asphalt, cobbles, and paving slabs):

- ground_albedo.webp: RGB colour, A height (the set's displacement map,
  stretched to 0..1 per layer, for height-based blending).
- ground_normal.webp: R and G the OpenGL normal's X and Y, B roughness.

The cobbles are laid out anew over a tile twice as wide, at half the texels a
metre, so that they repeat less (`quilt.py`).

Clouds: clouds.png, a tileable 512 x 512 fractal noise generated here.

Usage:
    python tools/pack_textures.py <folder with the unzipped sets>
    python tools/pack_textures.py --append <folder> <set> [<set> ...]

The folder holds one subfolder per set, as the ambientCG zips unpack:
Ground037/, Ground048/, Rock030/, Ground080/, Snow006/, Asphalt031/,
farm_soil/ with Poly Haven's 1K JPGs (diff, disp, nor_gl, rough),
Asphalt028A/, PavingStones070/, and PavingStones126A/.
`--append` adds sets as new last layers to the existing strips, for new
ground kinds, without the other sets at hand.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

from quilt import even, quilt

LAYERS = [
    "Ground037",
    "Ground048",
    "Rock030",
    "Ground080",
    "Snow006",
    "Asphalt031",
    "farm_soil",
    "Asphalt028A",
    "PavingStones070",
    "PavingStones126A",
]
# Sets laid out over a wider tile.
WIDE = {"PavingStones070"}
# Sets whose broad light and dark areas are evened out.
EVEN = {"PavingStones126A"}
# Poly Haven's names for the maps; its sets are named in lower case.
POLY_HAVEN = {"Color": "diff", "Displacement": "disp", "NormalGL": "nor_gl", "Roughness": "rough"}
SIZE = 1024
OUT = Path(__file__).resolve().parent.parent / "assets" / "textures"


def load(folder: Path, name: str, kind: str, mode: str) -> np.ndarray:
    file = f"{name}_{POLY_HAVEN[kind]}_1k" if name.islower() else f"{name}_1K-JPG_{kind}"
    path = folder / name / f"{file}.jpg"
    image = Image.open(path).convert(mode).resize((SIZE, SIZE), Image.LANCZOS)
    return np.asarray(image)


def stretch(channel: np.ndarray) -> np.ndarray:
    low, high = np.percentile(channel, [1, 99])
    scaled = (channel.astype(np.float32) - low) / max(high - low, 1.0)
    return (np.clip(scaled, 0.0, 1.0) * 255).astype(np.uint8)


def halved(wide: np.ndarray) -> np.ndarray:
    side = wide.shape[0] // 2
    means = wide.reshape(side, 2, side, 2, -1).mean((1, 3))
    return means.clip(0, 255).round().astype(np.uint8)


def layer(folder: Path, name: str) -> tuple[np.ndarray, np.ndarray]:
    color = load(folder, name, "Color", "RGB")
    height = stretch(load(folder, name, "Displacement", "L"))
    n = load(folder, name, "NormalGL", "RGB")
    rough = load(folder, name, "Roughness", "L")
    if name in EVEN:
        color = even(color).round().astype(np.uint8)
    if name in WIDE:
        maps = [even(color), n, np.dstack([height, rough])]
        color, n, rest = (halved(wide) for wide in quilt(maps, 255.0 - height))
        height, rough = rest[..., 0], rest[..., 1]
    return (
        np.dstack([color, height]),
        np.dstack([n[..., 0], n[..., 1], rough, np.full_like(rough, 255)]),
    )


def save(albedo: np.ndarray, normal: np.ndarray) -> None:
    Image.fromarray(albedo, "RGBA").save(
        OUT / "ground_albedo.webp", quality=90, alpha_quality=90, method=6
    )
    Image.fromarray(normal, "RGBA").save(
        OUT / "ground_normal.webp", quality=92, alpha_quality=100, method=6
    )


def ground(folder: Path) -> None:
    layers = [layer(folder, name) for name in LAYERS]
    save(np.vstack([a for a, _ in layers]), np.vstack([n for _, n in layers]))


def append(folder: Path, names: list[str]) -> None:
    albedo = [np.asarray(Image.open(OUT / "ground_albedo.webp").convert("RGBA"))]
    normal = [np.asarray(Image.open(OUT / "ground_normal.webp").convert("RGBA"))]
    for name in names:
        new_albedo, new_normal = layer(folder, name)
        albedo.append(new_albedo)
        normal.append(new_normal)
    save(np.vstack(albedo), np.vstack(normal))


def clouds(size: int = 512, seed: int = 7) -> None:
    """Fractal noise that tiles: white noise shaped by a 1/f^2.2 spectrum,
    which is periodic by construction."""
    rng = np.random.default_rng(seed)
    noise = rng.standard_normal((size, size))
    fx = np.fft.fftfreq(size)[:, None]
    fy = np.fft.fftfreq(size)[None, :]
    frequency = np.sqrt(fx * fx + fy * fy)
    frequency[0, 0] = 1.0
    spectrum = np.fft.fft2(noise) / frequency**1.1
    spectrum[0, 0] = 0.0
    field = np.real(np.fft.ifft2(spectrum))
    field = (field - field.min()) / (field.max() - field.min())
    Image.fromarray((field * 255).astype(np.uint8), "L").save(OUT / "clouds.png")


def main() -> None:
    if len(sys.argv) >= 4 and sys.argv[1] == "--append":
        append(Path(sys.argv[2]), sys.argv[3:])
        return
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    OUT.mkdir(parents=True, exist_ok=True)
    ground(Path(sys.argv[1]))
    clouds()


if __name__ == "__main__":
    main()
