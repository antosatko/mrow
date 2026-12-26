"""Makes the whole trailer from the game's assets: ground textures, shots,
titles, score, mix and edit. What is already made is kept, so it can be
stopped and started again; delete a folder in ~/.cache/mrow-trailer/frames/
to redo it. All of it takes about five hours on an integrated GPU.

    python3 tools/trailer/make.py [shots|sound|titles|cut ...]

Needs the Blender flatpak, the Fira Sans fonts, the packed game sounds and
one bass drum of the recordings that `tools/fight_music.py` names; the rest of
the band is fetched by `samples.py`. The game's sounds may not be published as
files, so the mix is not committed.
"""

import subprocess
import sys
from pathlib import Path

import samples
from cut import CACHE, EDIT, LENGTH, ffmpeg, main as cut

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / "assets" / "textures"
LAYERS = ("grass", "dirt", "rock", "sand", "snow", "asphalt", "soil")


def blender(script, *args):
    # Vulkan leaves tiles of noise in volumes on Intel graphics.
    tool = ["nice", "-n", "5", "flatpak", "run", "org.blender.Blender", "-b", "--gpu-backend", "opengl", "--factory-startup"]
    return subprocess.run([*tool, "-P", HERE / script, "--", *args]).returncode


def textures():
    """Cuts the layers of the packed ground textures apart."""
    out = CACHE / "tex"
    out.mkdir(parents=True, exist_ok=True)
    for i, name in enumerate(LAYERS):
        for sheet, end in (("ground_albedo", ""), ("ground_normal", "_n")):
            if not (out / f"{name}{end}.png").exists():
                ffmpeg("-i", ASSETS / f"{sheet}.webp", "-vf", f"format=rgb24,crop=1024:1024:0:{i * 1024}", "-frames:v", 1, out / f"{name}{end}.png")


def shots():
    textures()
    for shot in dict.fromkeys(name for name, *_ in EDIT if name):
        count = max(first + n - 1 for name, first, n in EDIT if name == shot)
        folder = CACHE / "frames" / shot
        for _ in range(3):
            if all((folder / f"{i:04}.png").exists() for i in range(1, count + 1)):
                break
            blender("shoot.py", shot)
        else:
            sys.exit(f"{shot} does not finish")


def titles():
    if not all((CACHE / "frames/titles" / f"{i:05}.png").exists() for i in range(1, LENGTH + 1)):
        blender("titles.py")


def sound():
    if not (CACHE / "score.wav").exists():
        samples.main()
        blender("score.py", CACHE / "score.wav")
    blender("mix.py")


STEPS = {"shots": shots, "titles": titles, "sound": sound, "cut": lambda: cut([])}
for step in sys.argv[1:] or STEPS:
    STEPS[step]()
