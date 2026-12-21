# Makes what the setup's own look needs, next to this file: the logo as bitmaps, one for each
# size of screen, and the app's two fonts as fonts Windows can load without them being installed.
#   python -m pip install fonttools brotli
#   python make-assets.py
# The files it makes are in the repository, so only a change to the logo or the fonts needs it.
import os
import struct
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset

here = os.path.dirname(os.path.abspath(__file__))
fonts = os.path.join(here, "..", "..", "ui", "fonts")

# icons/icon.svg, a 16 by 16 drawing, as squares: (x, y, width, height, colour).
GROUND = (0x0F, 0x0F, 0x11)
PANEL = (0x17, 0x17, 0x1A)
EDGE = (0x4A, 0x4A, 0x52)
GREEN = (0x8C, 0xCA, 0xA5)
BLUE = (0x8F, 0xA5, 0xCF)
SQUARES = [
    (7, 3, 2, 1, GREEN), (7, 5, 2, 3, GREEN), (5, 8, 6, 1, GREEN), (6, 9, 4, 1, GREEN), (7, 10, 2, 1, GREEN),
    (3, 9, 1, 4, BLUE), (12, 9, 1, 4, BLUE), (3, 12, 10, 1, BLUE),
]


def logo(scale):
    size = 16 * scale
    edge = max(1, scale // 4)
    rows = []
    for y in range(size):
        row = []
        for x in range(size):
            colour = GROUND
            if scale <= x < 15 * scale and scale <= y < 15 * scale:
                inside = scale + edge <= x < 15 * scale - edge and scale + edge <= y < 15 * scale - edge
                colour = PANEL if inside else EDGE
            for sx, sy, w, h, c in SQUARES:
                if sx * scale <= x < (sx + w) * scale and sy * scale <= y < (sy + h) * scale:
                    colour = c
            row.append(colour)
        rows.append(row)
    return rows


def bmp(path, rows):
    height, width = len(rows), len(rows[0])
    stride = (width * 3 + 3) & ~3
    pixels = b"".join(
        bytes(v for r, g, b in row for v in (b, g, r)).ljust(stride, b"\0") for row in reversed(rows)
    )
    header = struct.pack("<2sIHHI", b"BM", 54 + len(pixels), 0, 0, 54)
    info = struct.pack("<IiiHHIIiiII", 40, width, height, 1, 24, 0, len(pixels), 2835, 2835, 0, 0)
    with open(path, "wb") as f:
        f.write(header + info + pixels)


# 4 pixels a square at 100 %, 5 at 125 % and so on: the logo stays sharp at every size.
for scale in range(4, 9):
    bmp(os.path.join(here, f"logo-{scale}.bmp"), logo(scale))


def font(source, weight, family, out):
    f = TTFont(os.path.join(fonts, source))
    f.flavor = None
    f = instantiateVariableFont(f, {"wght": weight, **({"opsz": 14} if "opsz" in [a.axisTag for a in f["fvar"].axes] else {})})
    options = subset.Options()
    options.layout_features = ["kern", "liga", "calt", "tnum"]
    options.name_IDs = ["*"]
    sub = subset.Subsetter(options)
    sub.populate(unicodes=list(range(0x20, 0x7F)) + list(range(0xA0, 0x180)) + [0x2018, 0x2019, 0x201C, 0x201D, 0x2013, 0x2014, 0x2026, 0x2022, 0x2192])
    sub.subset(f)
    # Its own name, so that a copy of the font installed on the machine is never the one picked.
    name = f["name"]
    name.names = [n for n in name.names if n.nameID not in (1, 2, 3, 4, 6, 16, 17, 21, 22, 25)]
    for nid, value in ((1, family), (2, "Regular"), (3, family), (4, family), (6, family.replace(" ", ""))):
        name.setName(value, nid, 3, 1, 0x409)
    f["OS/2"].usWeightClass = 400
    f["OS/2"].fsSelection = (f["OS/2"].fsSelection & ~0b1100001) | 0b1000000
    f["head"].macStyle = 0
    f.save(os.path.join(here, out))


font("space-grotesk-latin-wght-normal.woff2", 700, "FlowZip Head", "head.ttf")
font("inter-latin-wght-normal.woff2", 400, "FlowZip Text", "text.ttf")
font("inter-latin-wght-normal.woff2", 600, "FlowZip Text Strong", "text-strong.ttf")
