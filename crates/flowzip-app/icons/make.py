#!/usr/bin/env python3
"""FlowZip's logo, a tile that is being unzipped, as every file that shows it:
python3 crates/flowzip-app/icons/make.py. The setup's pictures of it are made by
windows/installer/make-assets.py, and the small one in the windows is in ui/*.html."""
import pathlib, struct
from draw import Picture, box, ico, path, png

TILE, RIM, INSIDE, PULL, SEAM = (36, 39, 46), (71, 74, 80), (255, 185, 56), (255, 255, 255), (74, 79, 90)
OPENING = "M27 0 C28 24 41 36 48 52 C55 36 68 24 69 0 Z"
here = pathlib.Path(__file__).parent


def logo(n, room=0, ground=None):
    """The logo `n` pixels wide, `room` of its 96 parts left free on every side."""
    p = Picture(n, 96 + 2 * room, -room, -room, ground)
    p.fill(box(0, 0, 96, 96, 22), RIM)
    p.fill(box(2, 2, 92, 92, 20), TILE)
    p.fill(path(OPENING), INSIDE)
    if n <= 24:
        # Little room: a larger pull, and no seam.
        p.fill(box(38, 48, 20, 13, 4), PULL)
        p.fill(box(42, 58, 12, 24, 4), PULL)
    else:
        for y in (84.5, 90) if n >= 64 else ():
            p.fill(box(46.5, y, 3, 3), SEAM)
        p.fill(box(41, 48, 14, 13, 4), PULL)
        p.fill(box(44, 58, 8, 24, 4), PULL)
    return p.pixels()


def svg():
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="-8 -8 112 112">
<rect width="96" height="96" rx="22" fill="#474a50"/><rect x="2" y="2" width="92" height="92" rx="20" fill="#24272e"/>
<path d="{OPENING}" fill="#ffb938"/><path d="M46.5 84.5h3v3h-3zM46.5 90h3v3h-3z" fill="#4a4f5a"/>
<rect x="41" y="48" width="14" height="13" rx="4" fill="#fff"/><rect x="44" y="58" width="8" height="24" rx="4" fill="#fff"/></svg>
"""


if __name__ == "__main__":
    # A Mac's icons leave room around them; elsewhere they fill their place.
    mac = {n: png(logo(n, 8 if n > 32 else 3)) for n in (16, 32, 64, 128, 256, 512, 1024)}
    kinds = [(b"icp4", 16), (b"icp5", 32), (b"ic11", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)]
    icons = b"".join(kind + struct.pack(">I", len(mac[n]) + 8) + mac[n] for kind, n in kinds)
    (here / "icon.icns").write_bytes(b"icns" + struct.pack(">I", len(icons) + 8) + icons)
    for name, n in (("32x32", 32), ("64x64", 64), ("128x128", 128), ("128x128@2x", 256), ("icon", 512)):
        (here / f"{name}.png").write_bytes(mac[n])
    (here / "icon.ico").write_bytes(ico([(n, logo(n)) for n in (16, 20, 24, 32, 40, 48, 64, 128, 256)]))
    (here / "icon.svg").write_text(svg())
    for n in (16, 32, 48, 128):
        (here / f"../../../extension/src/icons/{n}.png").write_bytes(png(logo(n, 0 if n < 128 else 8)))
