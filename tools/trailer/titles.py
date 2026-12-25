"""Renders everything laid over the film, one transparent PNG per frame of the
film to ~/.cache/mrow-trailer/frames/titles/: words, flashes and fades.

    blender -b --factory-startup -P tools/trailer/titles.py -- [still=F,F,...] [from=F] [to=F]
"""

import shutil
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cut import BAR, CACHE, FILM, HEIGHT, LENGTH, START, WIDTH  # noqa: E402

FONTS = Path("/run/host/usr/share/fonts/opentype/fira")
if not FONTS.exists():
    FONTS = Path("/usr/share/fonts/opentype/fira")
HEAVY, BOLD, LIGHT = ("FiraSansCompressed-Heavy.otf", "FiraSansCompressed-SemiBold.otf", "FiraSansCondensed-Medium.otf")
OPTIONS = dict(a.split("=", 1) for a in sys.argv[sys.argv.index("--") + 1 :]) if "--" in sys.argv else {}
at = lambda shot, frame=1: START[shot] + frame
bar = lambda b, q=0.0: int(b * BAR + q * 18) + 1

# Words, first frame, last frame, size, height on screen, tracking, font.
# The unit is the height of the whole picture.
LINES = [
    ("THE LAND DOESN’T END.", bar(1, 4), bar(3, 3), 0.072, -0.27, 1.30, BOLD),
    ("GO AND SEE WHAT’S OVER THE HILL.", bar(6, 1), bar(7, 3), 0.072, -0.27, 1.30, BOLD),
    ("YOU’LL HEAR THEM FIRST.", bar(10, 0.5), bar(10, 3.8), 0.082, 0, 1.34, BOLD),
    ("BUILD A GUN NOBODY ASKED FOR.", bar(17, 0.5), bar(18, 3.6), 0.072, -0.27, 1.30, BOLD),
    ("DON’T STOP FOR THE FIREFLIES.", bar(33, 3), bar(35, 0), 0.072, -0.27, 1.30, BOLD),
    ("THE LAND DOESN’T END. DRIVE.", bar(41, 1), bar(44) - 8, 0.056, -0.165, 1.5, BOLD),
    ("Cinematic trailer made with the game’s own models. Not gameplay footage.", bar(42, 0), bar(44) - 8, 0.024, -0.335, 1.12, LIGHT),
]

# White over the film for an instant: frame, strength, colour.
WARM, COLD = (1, 0.9, 0.76), (0.8, 0.93, 1)
FLASHES = [
    (at("tank", 126), 0.75, WARM), (at("train", 108), 0.6, WARM), (at("chase", 1), 0.5, WARM), (at("chase", 113), 0.3, WARM),
    (at("boom", 19), 0.45, WARM), (at("woods", 123), 0.5, COLD), (at("leap", 144), 0.4, WARM), (at("wreck", 19), 0.3, WARM), (at("wreck", 91), 0.35, COLD),
    (at("race", 1), 0.4, COLD), (at("swamp", 246), 0.25, COLD), (at("ghost", 72), 0.9, COLD), (at("title", 1), 1.0, WARM),
] + [(bar(38) + 18 * i, 0.4, WARM) for i in range(8)]  # fmt: skip

# Black over the film, by frame.
DARK = [
    (0, 1), (at("dawn", 1), 1), (at("dawn", 34), 0), (at("crest", 118), 0), (at("crest", 144), 1), (at("tank", 1), 1), (at("tank", 12), 0),
    (at("race", 72), 0), (at("race", 73), 1), (at("swamp", 1), 1), (at("swamp", 40), 0), (at("title", 1), 0), (at("title", 30), 0.34), (at("title", 280), 0.34), (at("title", 288), 0), (at("cat", 72), 0), (at("cat", 89), 1), (LENGTH + 1, 1),
]  # fmt: skip


def glow(name, blend=True):
    """A plain colour whose strength is the picture's opacity."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    t.nodes.clear()
    out, mix, clear, shine = (t.nodes.new(f"ShaderNode{k}") for k in ("OutputMaterial", "MixShader", "BsdfTransparent", "Emission"))
    t.links.new(clear.outputs[0], mix.inputs[1])
    t.links.new(shine.outputs[0], mix.inputs[2])
    t.links.new(mix.outputs[0], out.inputs[0])
    m.surface_render_method = "BLENDED"

    def show(alpha, colour=(1, 1, 1)):
        mix.inputs[0].default_value = float(np.clip(alpha, 0, 1))
        shine.inputs[0].default_value = (*colour, 1)

    return m, show


def words(text, size, font, name="line"):
    c = bpy.data.curves.new(name, "FONT")
    c.body, c.size = text, size
    c.align_x, c.align_y = "CENTER", "CENTER"
    c.font = bpy.data.fonts.load(str(FONTS / font), check_existing=True)
    o = bpy.data.objects.new(name, c)
    bpy.context.scene.collection.objects.link(o)
    return o


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "BLENDER_EEVEE"
    s.eevee.taa_render_samples = 12
    s.render.resolution_x, s.render.resolution_y = WIDTH, HEIGHT
    s.render.film_transparent = True
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    s.render.image_settings.compression = 15
    s.view_settings.view_transform = "Standard"
    s.render.threads_mode, s.render.threads = "FIXED", 4
    cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    s.collection.objects.link(cam)
    s.camera = cam
    cam.data.type, cam.data.ortho_scale = "ORTHO", WIDTH / HEIGHT
    cam.location.z = 10

    def sheet(name, z):
        mesh = bpy.data.meshes.new(name)
        x, y = WIDTH / HEIGHT / 2, FILM / HEIGHT / 2
        mesh.from_pydata([(-x, -y, z), (x, -y, z), (x, y, z), (-x, y, z)], [], [(0, 1, 2, 3)])
        o = bpy.data.objects.new(name, mesh)
        s.collection.objects.link(o)
        m, show = glow(name)
        mesh.materials.append(m)
        return o, show

    white, show_white = sheet("white", 4)
    dark, show_dark = sheet("dark", 1)
    lines = []
    for text, first, last, size, y, track, font in LINES:
        o = words(text, size, font)
        # A soft shadow keeps the words readable over a bright sky.
        under = []
        for k in range(10):
            q = words(text, size, font, "shade")
            a = k / 10 * (2 * np.pi)
            q.location = (np.cos(a) * size * 0.035, y + np.sin(a) * size * 0.035 - size * 0.02, 1.8)
            m, show = glow("shade")
            q.data.materials.append(m)
            under.append((q, show))
        m, show = glow("ink")
        o.data.materials.append(m)
        o.location = (0, y, 2)
        lines.append((o, show, under, first, last, track))
    # The name: four letters that land together and drift apart.
    letters = []
    for i, x in enumerate((-0.382, -0.152, 0.088, 0.363)):
        o = words("MROW"[i], 0.50, HEAVY, "letter")
        m, show = glow("letter")
        o.data.materials.append(m)
        letters.append((o, show, x))

    out = CACHE / ("look" if "still" in OPTIONS else "frames/titles")
    out.mkdir(parents=True, exist_ok=True)
    empty = CACHE / "empty.png"
    frames = [int(f) for f in OPTIONS["still"].split(",")] if "still" in OPTIONS else range(int(OPTIONS.get("from", 1)), int(OPTIONS.get("to", LENGTH)) + 1)
    slam, end = at("title", 1), at("cat", 1)
    for f in frames:
        target = out / (f"titles-{f:05}.png" if "still" in OPTIONS else f"{f:05}.png")
        busy = False
        a = sum(p * np.exp(-(f - q) / 2.6) for q, p, _ in FLASHES if 0 <= f - q < 14)
        colour = next((c for q, _, c in FLASHES if 0 <= f - q < 14), WARM)
        show_white(a, colour)
        white.hide_render = bool(a < 0.004)
        d = float(np.interp(f, *zip(*DARK)))
        show_dark(d, (0, 0, 0))
        dark.hide_render = bool(d < 0.002)
        busy = not white.hide_render or not dark.hide_render
        for o, show, under, first, last, track in lines:
            on = first <= f <= last
            t = (f - first) / max(last - first, 1)
            alpha = min((f - first + 1) / 13, (last - f + 1) / 11, 1) if on else 0
            alpha = alpha * alpha * (3 - 2 * alpha)
            o.hide_render = not on
            show(alpha * 0.97)
            o.data.space_character = track + 0.10 * t
            for q, dim in under:
                q.hide_render = not on
                q.data.space_character = o.data.space_character
                dim(alpha * 0.10, (0, 0, 0))
            busy |= on
        for o, show, x in letters:
            on = slam <= f < end
            o.hide_render = not on
            if on:
                t = f - slam
                size = 1 + 0.35 * np.exp(-t / 2.2) + 0.00016 * t
                o.scale = (size, size, 1)
                o.location = (x * size * (1 + 0.0002 * t), 0.045, 3)
                show(min(1, (end - f) / 9))
            busy |= on
        if not busy and "still" not in OPTIONS:
            if not empty.exists():
                s.render.filepath = str(empty)
                bpy.ops.render.render(write_still=True)
            target.unlink(missing_ok=True)
            shutil.copy(empty, target)
            continue
        s.render.filepath = str(target)
        bpy.ops.render.render(write_still=True)
    print("DONE titles")


main()
