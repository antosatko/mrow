"""Draws packaging/icon.ico: a car with cat ears on green hills. Needs Pillow."""

from pathlib import Path

from PIL import Image, ImageDraw

SIDE = 1024
OUT = Path(__file__).parent.parent / "packaging" / "icon.ico"

INK = (24, 26, 32)
image = Image.new("RGBA", (SIDE, SIDE), (0, 0, 0, 0))
scene = Image.new("RGBA", (SIDE, SIDE), (96, 168, 226, 255))
draw = ImageDraw.Draw(scene)
draw.ellipse((640, 90, 860, 310), fill=(255, 222, 120))
draw.ellipse((-420, 520, 700, 1500), fill=(112, 168, 70))
draw.ellipse((300, 590, 1500, 1600), fill=(84, 142, 56))
draw.polygon([(330, 1024), (460, 640), (564, 640), (694, 1024)], fill=(92, 94, 102))

EDGE = 22


def outlined(shape, points, fill, **kind):
    getattr(draw, shape)(points, fill=fill, outline=INK, width=EDGE, **kind)


for x in (236, 668):  # tyres
    outlined("rounded_rectangle", (x, 700, x + 120, 890), (44, 46, 54), radius=36)
for ear, inner in (  # ears
    (((300, 420), (322, 196), (474, 350)), ((330, 370), (344, 268), (414, 338))),
    (((724, 420), (702, 196), (550, 350)), ((694, 370), (680, 268), (610, 338))),
):
    draw.polygon(ear, fill=(255, 136, 26), outline=INK, width=EDGE)
    draw.polygon(inner, fill=(255, 196, 168))
outlined("rounded_rectangle", (286, 318, 738, 640), (255, 136, 26), radius=96)  # cabin
outlined("rounded_rectangle", (338, 380, 686, 590), (46, 62, 84), radius=52)  # window
outlined("rounded_rectangle", (200, 560, 824, 804), (255, 136, 26), radius=84)  # body
for x in (256, 646):  # lamps
    outlined("ellipse", (x, 608, x + 122, 730), (255, 244, 196))
draw.polygon([(478, 640), (546, 640), (512, 684)], fill=INK)  # nose
for x in (446, 512):  # mouth
    draw.arc((x, 654, x + 66, 734), 10, 170, fill=INK, width=16)

mask = Image.new("L", (SIDE, SIDE), 0)
ImageDraw.Draw(mask).rounded_rectangle((0, 0, SIDE - 1, SIDE - 1), radius=200, fill=255)
image.paste(scene, (0, 0), mask)
sizes = [16, 24, 32, 48, 64, 128, 256]
image.resize((256, 256), Image.LANCZOS).save(OUT, sizes=[(s, s) for s in sizes])
