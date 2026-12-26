"""Downloads the CC0 textures that `blender_kit.py` puts on the models built
from scratch, as <folder>/<name>/{color,rough,normal}.jpg at 1K.

Usage: python tools/fetch_textures.py <folder>

Sources are Poly Haven ("ph") and ambientCG ("ac"); both release everything
under CC0. Textures already in the folder are skipped.
"""

import io
import json
import sys
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

TEXTURES = {
    "steel": "ac/Metal032",
    "scratched": "ac/Metal009",
    "paint": "ac/PaintedMetal004",
    "chipped": "ac/PaintedMetal006",
    "rubber": "ac/Rubber004",
    "canvas": "ac/Fabric030",
    "straw": "ac/ThatchedRoof001A",
    "rust": "ph/rusty_metal_02",
    "walnut": "ph/dark_wood",
    "timber": "ph/rough_wood",
    "bark": "ph/pine_bark",
    "stones": "ph/stacked_stone_wall",
    "concrete": "ph/concrete_floor_worn_001",
    "leather": "ph/brown_leather",
    "grain": "ph/gravelly_sand",
    "whitewash": "ph/painted_plaster_wall",
    "granite": "ph/castle_wall_slates",
    "slates": "ph/roof_slates_02",
    "armour": "ph/green_metal_rust",
    "corroded": "ph/rusty_metal_04",
    "scaly": "ac/Rust005",
}


def get(url):
    request = urllib.request.Request(url, headers={"User-Agent": "asset-fetch/1.0"})
    with urllib.request.urlopen(request, timeout=120) as reply:
        return reply.read()


def poly_haven(name):
    files = json.loads(get(f"https://api.polyhaven.com/files/{name}"))
    return {
        ours: get(files[theirs]["1k"]["jpg"]["url"])
        for ours, theirs in (("color", "Diffuse"), ("rough", "Rough"), ("normal", "nor_gl"))
    }


def ambient_cg(name):
    pack = zipfile.ZipFile(io.BytesIO(get(f"https://ambientcg.com/get?file={name}_1K-JPG.zip")))
    maps = {}
    for ours, theirs in (("color", "Color"), ("rough", "Roughness"), ("normal", "NormalGL")):
        member = f"{name}_1K-JPG_{theirs}.jpg"
        if member in pack.namelist():
            maps[ours] = pack.read(member)
    return maps


def fetch(folder, name, source):
    target = folder / name
    if (target / "color.jpg").exists():
        return f"{name}: already there"
    site, asset = source.split("/")
    maps = (poly_haven if site == "ph" else ambient_cg)(asset)
    target.mkdir(parents=True, exist_ok=True)
    # The colour last, since its presence marks the set as complete.
    for kind in ("normal", "rough", "color"):
        if kind in maps:
            (target / f"{kind}.jpg").write_bytes(maps[kind])
    return f"{name}: {source}, {', '.join(sorted(maps))}"


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    failed = False
    with ThreadPoolExecutor(6) as pool:
        jobs = {name: pool.submit(fetch, folder, name, source) for name, source in TEXTURES.items()}
        for name, job in jobs.items():
            try:
                print(job.result())
            except Exception as error:
                failed = True
                print(f"{name}: {error!r}")
    sys.exit(failed)


if __name__ == "__main__":
    main()
