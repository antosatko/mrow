"""The edit: which frame of which shot is on screen when, and the film made of
it. `mix.py` and `titles.py` read their timing from here.

    python3 tools/trailer/cut.py [out.mp4]

Needs the rendered shots, `frames/titles/` and `mix.wav`. ffmpeg comes from
the Blender flatpak when it is not installed.
"""

import shutil
import subprocess
import sys
from pathlib import Path

CACHE = Path.home() / ".cache" / "mrow-trailer"
FPS, BAR = 30, 72
WIDTH, HEIGHT, FILM = 1920, 1080, 804

# Shot, first frame in it, frames; None is black.
EDIT = [
    (None, 1, BAR),
    ("dawn", 1, 216), ("rushing", 1, 144), ("coast", 1, 144), ("crest", 1, 144),
    (None, 1, BAR),
    ("tank", 1, 144), ("heli", 1, 144), ("train", 1, 144), ("guns", 1, 144),
    ("chase", 1, 144), ("boom", 1, 72), ("jump", 1, 144), ("woods", 1, 144), ("leap", 1, 216), ("wreck", 1, 144), ("race", 1, 72),
    (None, 1, BAR),
    ("swamp", 1, 288), ("ghost", 1, 72),
    # Eight blows, each on something that fires, lands or bursts.
    ("tank", 125, 18), ("boom", 18, 18), ("train", 107, 18), ("leap", 143, 18), ("wreck", 18, 18), ("race", 36, 18), ("woods", 122, 18), ("chase", 112, 18),
    ("title", 1, 288), ("cat", 1, 90),
]  # fmt: skip

LENGTH = sum(count for *_, count in EDIT)
START = {}
_at = 0
for _shot, _, _count in EDIT:
    START.setdefault(_shot, _at)
    _at += _count


def film():
    """Every frame of the film as (shot, frame)."""
    return [(shot, first + i) for shot, first, count in EDIT for i in range(count)]


def ffmpeg(*args):
    tool = ["ffmpeg"] if shutil.which("ffmpeg") else ["flatpak", "run", "--command=ffmpeg", "org.blender.Blender"]
    subprocess.run([*tool, "-hide_banner", "-loglevel", "warning", "-stats", "-y", *map(str, args)], check=True)


def reel():
    """Links the frames in the order of the film."""
    out = CACHE / "reel"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir()
    black = CACHE / "black.png"
    ffmpeg("-f", "lavfi", "-i", f"color=black:s={WIDTH}x{FILM}", "-frames:v", 1, "-pix_fmt", "rgb24", black)
    missing = []
    for i, (shot, frame) in enumerate(film(), 1):
        source = black if shot is None else CACHE / "frames" / shot / f"{frame:04}.png"
        if not source.exists():
            missing.append(f"{shot} {frame}")
            source = black
        (out / f"{i:05}.png").symlink_to(source)
    return missing


# Glow round what is bright, deeper shadows with a little blue in them and
# warm lights, darker corners, letters, grain, and bars above and below.
GRADE = f"""
[0:v]format=gbrp12le,split[a][b];
[b]curves=interp=pchip:all='0/0 0.62/0 0.85/0.45 1/1',scale=480:-2:flags=bilinear,gblur=sigma=9:steps=2,scale={WIDTH}:{FILM}:flags=bicubic[glow];
[a][glow]blend=all_mode=screen:all_opacity=0.30,
curves=interp=pchip:all='0/0 0.12/0.075 0.5/0.505 0.8/0.86 1/1':red='0/0 0.25/0.24 0.75/0.755 1/1':green='0/0 0.75/0.738 1/0.992':blue='0/0.01 0.25/0.262 0.75/0.755 1/1',
vibrance=intensity=0.06,
unsharp=5:5:0.45:5:5:0,
format=yuv444p,vignette=angle=0.38,
pad={WIDTH}:{HEIGHT}:0:{(HEIGHT - FILM) // 2}:black,format=gbrp[film];
[1:v]format=gbrap[words];
[film][words]overlay=format=gbrp:shortest=1,noise=alls=5:allf=t,
drawbox=0:0:{WIDTH}:{(HEIGHT - FILM) // 2}:black:fill,drawbox=0:{HEIGHT - (HEIGHT - FILM) // 2}:{WIDTH}:{(HEIGHT - FILM) // 2}:black:fill,
scale=out_color_matrix=bt709:out_range=tv,format=yuv420p[v]
""".replace("\n", "")

# Rendered loudness lands near -14 LUFS with peaks under -1 dB.
SOUND = "[2:a]loudnorm=I=-14:TP=-1.5:LRA=16,aresample=48000[a]"


def main(args):
    out = Path(args[0]).resolve() if args else Path(__file__).resolve().parents[2] / "trailer" / "mrow-trailer.mp4"
    out.parent.mkdir(parents=True, exist_ok=True)
    missing = reel()
    if missing:
        print("MISSING", len(missing), "frames, shown black:", ", ".join(missing[:8]))
    ffmpeg(
        "-framerate", FPS, "-i", CACHE / "reel/%05d.png",
        "-framerate", FPS, "-start_number", 1, "-i", CACHE / "frames/titles/%05d.png",
        "-i", CACHE / "mix.wav",
        "-filter_complex", GRADE + ";" + SOUND, "-map", "[v]", "-map", "[a]", "-t", LENGTH / FPS,
        "-c:v", "libx264", "-preset", "slow", "-crf", 15, "-maxrate", "45M", "-bufsize", "60M", "-profile:v", "high", "-threads", 6, "-g", FPS, "-bf", 2,
        "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
        "-c:a", "aac", "-b:a", "320k", "-ar", 48000, "-movflags", "+faststart", "-metadata", "title=Mrow", out,
    )  # fmt: skip
    print("DONE", out)


if __name__ == "__main__":
    main(sys.argv[1:])
