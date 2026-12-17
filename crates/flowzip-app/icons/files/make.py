#!/usr/bin/env python3
"""The icons archives have in Windows' File Explorer, one for each type: a zipped page in the type's
colour, with its name. Drawn anew for each size, so that every edge is on a pixel:
python3 crates/flowzip-app/icons/files/make.py. `build.rs` puts them into the program."""
import pathlib, struct, zlib

INK = (23, 23, 26)
TYPES = {  # name: (what is written on it, the colour)
    "archive": ("", (200, 189, 139)), "zip": ("ZIP", (226, 178, 124)), "rar": ("RAR", (196, 142, 224)), "7z": ("7Z", (116, 200, 212)),
    "tar": ("TAR", (224, 142, 142)), "gz": ("GZ", (138, 166, 226)), "xz": ("XZ", (138, 166, 226)), "bz2": ("BZ2", (138, 166, 226)), "zst": ("ZST", (128, 208, 160)),
}
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
FONT = {  # three by five
    "Z": "777/001/010/100/111", "I": "111/010/010/010/111", "P": "111/101/111/100/100", "R": "110/101/110/101/101", "A": "111/101/111/101/101",
    "7": "111/001/010/010/010", "T": "111/010/010/010/010", "G": "111/100/101/101/111", "X": "101/101/010/101/101", "B": "110/101/110/101/111",
    "2": "111/001/111/100/111", "S": "111/100/111/001/111",
}


def mix(a, b, part):
    return tuple(round(x + (y - x) * part) for x, y in zip(a, b))


def draw(n, text, colour):
    """The icon `n` pixels wide, as rows of (red, green, blue, alpha)."""
    rows = [[(0, 0, 0, 0)] * n for _ in range(n)]
    at = lambda k: round(k * n / 16)  # of a grid of 16

    def fill(x0, y0, x1, y1, c):
        for y in range(max(0, y0), min(n, y1)):
            for x in range(max(0, x0), min(n, x1)):
                rows[y][x] = (*c, 255)

    dark = mix(colour, INK, .45)
    # The page, its corner folded in steps.
    for k in range(16):
        fill(at(1), at(k), at(15 - max(0, 3 - k)), at(k + 1), colour)
    for k in range(3):
        fill(at(12), at(k), at(13 + k), at(k + 1), dark)
    # The zip: to the bottom, or to the type's name.
    for k in range(7 if text else 11):
        left = k % 2 == 0
        fill(at(6 if left else 8), at(k), at(8 if left else 10), at(k + 1), INK)
    if not text:
        fill(at(6), at(11), at(10), at(14), INK)
        fill(at(7), at(12), at(9), at(13), colour)
    else:
        cell = max(1, (at(15) - at(1) - (at(1) if n >= 64 else 2)) // 11)
        high, wide = 5 * cell, cell * (4 * len(text) - 1)
        top = n - max(1, round(n / 11)) - high
        x0 = (n - wide) // 2
        for i, letter in enumerate(text):
            for y, line in enumerate(FONT[letter].replace("7", "1").split("/")):
                for x, on in enumerate(line):
                    if on == "1":
                        fill(x0 + (4 * i + x) * cell, top + y * cell, x0 + (4 * i + x + 1) * cell, top + (y + 1) * cell, INK)
    return rows


def png(rows):
    n = len(rows)
    part = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    raw = b"".join(b"\0" + b"".join(bytes(p) for p in row) for row in rows)
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)) + part(b"IDAT", zlib.compress(raw, 9)) + part(b"IEND", b"")


def bitmap(rows):
    n = len(rows)
    head = struct.pack("<IiiHHIIiiII", 40, n, n * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    colours = b"".join(bytes((b, g, r, a)) for row in reversed(rows) for r, g, b, a in row)
    return head + colours + bytes((n + 31) // 32 * 4 * n)


def icon(text, colour):
    images = [(n, (png if n >= 128 else bitmap)(draw(n, text, colour))) for n in SIZES]
    at, table = 6 + 16 * len(images), b""
    for n, data in images:
        table += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    return struct.pack("<HHH", 0, 1, len(images)) + table + b"".join(d for _, d in images)


if __name__ == "__main__":
    for name, (text, colour) in TYPES.items():
        (pathlib.Path(__file__).parent / f"{name}.ico").write_bytes(icon(text, colour))
