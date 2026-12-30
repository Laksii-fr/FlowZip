#!/usr/bin/env python3
"""The icons archives, torrents, videos and songs have in Windows' File Explorer, one for each type: a
page in the type's colour, with a zip and its name, or a sign. Drawn anew for each size, and without the name where it
couldn't be read: python3 crates/flowzip-app/icons/files/make.py. `build.rs` puts them into the program.
The small ones are in FlowZip's own windows too, with one for each kind of file: `ui/files.svg`."""
import pathlib, re, sys

here = pathlib.Path(__file__).parent
sys.path.insert(0, str(here.parent))
from draw import Picture, box, ico, moved, path, png, stroke

WHITE = (255, 255, 255)
TYPES = {  # name: (what is written on it, the colour)
    "archive": ("", (86, 92, 107)), "zip": ("ZIP", (168, 95, 0)), "rar": ("RAR", (122, 63, 176)), "7z": ("7Z", (63, 67, 77)), "tar": ("TAR", (133, 85, 47)),
    "gz": ("GZ", (191, 58, 46)), "xz": ("XZ", (12, 117, 112)), "bz2": ("BZ2", (42, 95, 199)), "zst": ("ZST", (44, 122, 58)), "torrent": ("", (59, 111, 208)),
}
KINDS = {  # name: (its sign in `ui/icons.svg`, the colour)
    "video": ("video", (176, 58, 104)), "music": ("music", (122, 63, 176)), "image": ("image", (12, 117, 112)), "document": ("document", (42, 95, 199)),
    "program": ("program", (86, 92, 107)), "other": ("", (118, 124, 138)),
}
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
PAGE = "M16 3 H39 L54 18 V55 C54 58.3 51.3 61 48 61 H16 C12.7 61 10 58.3 10 55 V9 C10 5.7 12.7 3 16 3 Z"
FOLD = "M39 3 V13 C39 15.8 41.2 18 44 18 H54 Z"
LETTERS = {  # Inter's (ui/fonts, SIL Open Font License), a thousand to its size: (how wide, its outline)
    "Z": (658, "M57 0V-85L357 -513Q384 -550 415 -588Q447 -625 479 -662L490 -617Q441 -612 393 -612Q344 -611 296 -611H56V-728H601V-642L306 -221Q278 -182 246 -143Q213 -104 180 -66L169 -111Q219 -115 269 -116Q319 -117 369 -117H603V0Z"),
    "I": (279, "M209 -728V0H69V-728Z"),
    "P": (646, "M69 0V-728H347Q431 -728 488 -696Q546 -665 576 -610Q606 -555 606 -484Q606 -413 575 -359Q545 -304 487 -273Q429 -242 345 -242H163V-356H324Q372 -356 402 -372Q433 -389 447 -418Q462 -447 462 -484Q462 -522 447 -551Q433 -579 402 -595Q371 -611 324 -611H209V0Z"),
    "R": (655, "M69 0V-728H347Q431 -728 488 -698Q546 -669 576 -616Q606 -563 606 -493Q606 -422 575 -370Q545 -319 487 -291Q429 -263 345 -263H152V-378H324Q372 -378 402 -391Q433 -404 447 -430Q462 -455 462 -493Q462 -531 447 -557Q433 -584 402 -598Q371 -611 324 -611H209V0ZM476 0 300 -330H452L632 0Z"),
    "A": (737, "M24 0 275 -728H456L713 0H559L436 -364Q416 -428 395 -505Q374 -583 349 -677H379Q355 -582 335 -504Q315 -426 296 -364L178 0ZM176 -175V-285H561V-175Z"),
    "7": (579, "M88 0 395 -607V-611H39V-728H540V-609L234 0Z"),
    "T": (664, "M39 -611V-728H625V-611H402V0H262V-611Z"),
    "G": (750, "M388 10Q287 10 210 -36Q134 -81 91 -164Q48 -248 48 -363Q48 -481 92 -564Q137 -648 213 -693Q289 -737 384 -737Q445 -737 497 -720Q550 -702 591 -669Q632 -637 658 -592Q684 -548 692 -494H550Q542 -522 527 -544Q512 -566 491 -581Q471 -597 444 -605Q418 -613 386 -613Q329 -613 284 -584Q240 -555 214 -500Q189 -444 189 -364Q189 -284 214 -229Q239 -173 284 -144Q329 -115 389 -115Q443 -115 482 -135Q521 -155 542 -193Q563 -230 563 -281L594 -276H400V-384H699V-295Q699 -200 659 -132Q619 -64 549 -27Q478 10 388 10Z"),
    "X": (729, "M25 0 323 -424V-318L47 -728H210L293 -600Q316 -566 330 -539Q345 -512 357 -487Q369 -462 384 -433H348Q363 -461 375 -486Q387 -511 402 -538Q417 -566 440 -600L525 -728H683L412 -326V-427L704 0H539L433 -158Q413 -188 400 -210Q387 -231 377 -251Q367 -271 353 -296H376Q363 -272 352 -252Q342 -232 329 -210Q316 -189 295 -158L187 0Z"),
    "B": (661, "M69 0V-728H353Q432 -728 485 -703Q538 -679 564 -636Q590 -594 590 -540Q590 -496 573 -464Q556 -432 527 -413Q498 -393 462 -384V-377Q502 -375 537 -353Q573 -332 596 -293Q619 -254 619 -199Q619 -142 591 -97Q563 -52 508 -26Q453 0 370 0ZM209 -116H345Q414 -116 445 -142Q476 -169 476 -211Q476 -243 461 -268Q445 -293 417 -307Q388 -322 349 -322H209ZM209 -420H334Q367 -420 393 -432Q420 -444 435 -466Q450 -489 450 -519Q450 -560 421 -586Q392 -613 337 -613H209Z"),
    "2": (626, "M63 0V-101L318 -346Q352 -380 376 -407Q399 -434 412 -460Q424 -486 424 -517Q424 -550 409 -574Q393 -598 367 -611Q341 -624 307 -624Q272 -624 246 -610Q220 -596 205 -570Q191 -544 191 -507H58Q58 -577 90 -629Q122 -680 178 -709Q235 -737 308 -737Q383 -737 440 -710Q496 -682 527 -634Q559 -586 559 -525Q559 -484 543 -445Q528 -406 488 -357Q448 -308 375 -240L257 -121V-116H569V0Z"),
    "S": (653, "M331 11Q245 11 181 -16Q118 -42 82 -94Q47 -145 44 -220H181Q184 -182 204 -157Q223 -132 256 -120Q289 -108 329 -108Q371 -108 402 -120Q433 -132 451 -155Q468 -177 468 -207Q468 -233 453 -251Q437 -269 409 -281Q380 -294 340 -303L259 -324Q167 -347 115 -395Q64 -442 64 -521Q64 -586 99 -634Q134 -683 195 -710Q256 -737 333 -737Q413 -737 472 -710Q531 -683 564 -635Q598 -587 599 -524H464Q459 -569 424 -594Q389 -619 332 -619Q292 -619 264 -608Q236 -596 221 -576Q206 -555 206 -529Q206 -501 223 -482Q241 -463 269 -452Q296 -441 326 -433L393 -417Q436 -407 475 -390Q514 -373 544 -347Q574 -322 591 -287Q609 -252 609 -206Q609 -141 576 -92Q543 -43 481 -16Q418 11 331 11Z"),
}


def draw(n, name, text, colour):
    small = n < 40
    # Small ones fill all of their place.
    p = Picture(n, 60, 2, 2) if small else Picture(n, 64)
    p.fill(path(PAGE), colour)
    p.fill(path(FOLD), WHITE, .38)
    if name == "torrent":
        p.fill(stroke("M22 26 V38 C22 52 42 52 42 38 V26", 7.5 if small else 6.5), WHITE)
        for x in (16, 36):
            p.fill(box(x, 31, 12, 2.6), colour)
    elif name == "video":
        p.fill(path("M24 25 L45 38 L24 51 Z"), WHITE)
    elif name == "music":
        p.fill(stroke("M27 47 V28 L42 25 V44", 4.6 if small else 4), WHITE)
        for x, y in ((18, 42), (33, 39)):
            p.fill(box(x, y, 11, 11, 5.5), WHITE)
    elif small or not text:
        for x, y in ((20, 20), (30, 29), (20, 38), (30, 47)):
            p.fill(box(x, y, 10, 6, 1), WHITE)
    else:
        for x, y in ((20, 9), (25, 14), (20, 19), (25, 24)):
            p.fill(box(x, y, 6, 3.4, 1), WHITE, .9)
        size = 15 / 1000
        x = 32 - sum(LETTERS[c][0] for c in text) * size / 2
        for c in text:
            wide, outline = LETTERS[c]
            p.fill(moved(path(outline), size, x, 53.5), WHITE)
            x += wide * size
    return p.pixels()


def sheet():
    """The small ones for FlowZip's own windows."""
    ui = here.parent.parent / "ui"
    signs = dict(re.findall(r'<symbol id="([^"]+)"[^>]*>(.*?)</symbol>', (ui / "icons.svg").read_text(), re.S))
    out = []
    for name, (sign, colour) in ({n: (n, c) for n, (_, c) in TYPES.items()} | KINDS).items():
        # Darker than that it can't be told from a dark window.
        colour = "#%02x%02x%02x" % ((86, 92, 107) if name == "7z" else colour)
        if name == "torrent":
            on = f'<path d="M22 26v12c0 14 20 14 20 0V26" fill="none" stroke="#fff" stroke-width="7.5"/><path d="M16 31h12v2.6H16zM36 31h12v2.6H36z" fill="{colour}"/>'
        elif name in TYPES:
            on = '<path d="M20 20h10v6H20zM30 29h10v6H30zM20 38h10v6H20zM30 47h10v6H30z" fill="#fff"/>'
        elif sign:
            on = f'<g transform="translate(17 23) scale(1.25)" fill="none" stroke="#fff" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">{signs[sign].strip()}</g>'
        else:
            on = ""
        out.append(f'<symbol id="{name}" viewBox="8 1 48 62"><path d="{PAGE}" fill="{colour}"/><path d="{FOLD}" fill="#fff" fill-opacity=".38"/>{on}</symbol>')
    (ui / "files.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg">\n' + "\n".join(out) + "\n</svg>\n")


if __name__ == "__main__":
    sheet()
    for name, (text, colour) in TYPES.items():
        (here / f"{name}.ico").write_bytes(ico([(n, draw(n, name, text, colour)) for n in SIZES]))
    for name in ("video", "music"):
        (here / f"{name}.ico").write_bytes(ico([(n, draw(n, name, "", KINDS[name][1])) for n in SIZES]))
    # What goes with the pointer while a download is dragged out of the window (`src/main.rs`).
    page = Picture(64, 64)
    page.fill(path(PAGE), (86, 92, 107))
    page.fill(path(FOLD), WHITE, .38)
    (here / "dragged.png").write_bytes(png(page.pixels()))
