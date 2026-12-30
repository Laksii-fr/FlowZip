"""Draws the shapes of FlowZip's icons at any size, with smooth edges and nothing to install.
`make.py` draws the logo with it, `files/make.py` the archives' icons."""
import math, re, struct, zlib


def path(d):
    """The outlines of an SVG path of M, L, H, V, Q, C and Z, all of them absolute."""
    outlines, at = [], (0, 0)
    for kind, rest in re.findall(r"([MLHVQCZ])([^MLHVQCZ]*)", d):
        n = [float(v) for v in re.findall(r"-?[\d.]+", rest)]
        if kind == "M":
            outlines.append([(n[0], n[1])])
            at, n, kind = (n[0], n[1]), n[2:], "L"
        step = {"L": 2, "H": 1, "V": 1, "Q": 4, "C": 6, "Z": 1}[kind]
        for i in range(0, len(n), step):
            p = n[i:i + step]
            if kind == "H":
                points = [(p[0], at[1])]
            elif kind == "V":
                points = [(at[0], p[0])]
            elif kind == "L":
                points = [(p[0], p[1])]
            else:
                ends = [at, *zip(p[::2], p[1::2])]
                points = [curve(ends, t / 16) for t in range(1, 17)]
            outlines[-1] += points
            at = points[-1]
    return outlines


def curve(points, t):
    while len(points) > 1:
        points = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) for a, b in zip(points, points[1:])]
    return points[0]


def box(x, y, w, h, r=0):
    """A rectangle with round corners."""
    k = r * .4477
    return path(f"M{x + r} {y} H{x + w - r} C{x + w - k} {y} {x + w} {y + k} {x + w} {y + r} V{y + h - r} C{x + w} {y + h - k} {x + w - k} {y + h} {x + w - r} {y + h} "
                f"H{x + r} C{x + k} {y + h} {x} {y + h - k} {x} {y + h - r} V{y + r} C{x} {y + k} {x + k} {y} {x + r} {y} Z")


def stroke(d, width):
    """What a pen `width` wide leaves along a path, its ends cut straight."""
    out, r = [], width / 2
    for line in path(d):
        for i, ((x0, y0), (x1, y1)) in enumerate(zip(line, line[1:])):
            far = math.hypot(x1 - x0, y1 - y0)
            if not far:
                continue
            a, b = (y1 - y0) / far * r, (x0 - x1) / far * r
            out.append([(x0 + a, y0 + b), (x1 + a, y1 + b), (x1 - a, y1 - b), (x0 - a, y0 - b)])
            if i:
                out.append([(x0 + r * math.cos(t * math.pi / 12), y0 - r * math.sin(t * math.pi / 12)) for t in range(24)])
    # All one way round, so that what lies over another part isn't left out.
    area = lambda o: sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(o, o[1:] + o[:1]))
    return [o if area(o) > 0 else o[::-1] for o in out]


def moved(outlines, scale, x, y):
    return [[(px * scale + x, py * scale + y) for px, py in o] for o in outlines]


class Picture:
    """`n` pixels square, showing the square from `x`, `y` that is `side` wide."""

    def __init__(self, n, side, x=0, y=0, ground=None):
        self.n, self.scale, self.x, self.y = n, n / side, x, y
        self.rows = [[(*ground, 1.0) if ground else (0, 0, 0, 0.0)] * n for _ in range(n)]

    def fill(self, outlines, colour, alpha=1.0):
        n, s, lines = self.n, self.scale, 4 if self.n > 300 else 16
        edges = []
        for o in outlines:
            o = [((x - self.x) * s, (y - self.y) * s) for x, y in o]
            for (x0, y0), (x1, y1) in zip(o, o[1:] + o[:1]):
                if y0 != y1:
                    edges.append((y0, y1, x0, (x1 - x0) / (y1 - y0), 1) if y0 < y1 else (y1, y0, x1, (x1 - x0) / (y1 - y0), -1))
        if not edges:
            return
        for row in range(max(0, math.floor(min(e[0] for e in edges))), min(n, math.ceil(max(e[1] for e in edges)))):
            near = [e for e in edges if e[0] < row + 1 and e[1] > row]
            cover = [0.0] * n
            for k in range(lines):
                y, winds, since = row + (k + .5) / lines, 0, 0
                for x, way in sorted((e[2] + (y - e[0]) * e[3], e[4]) for e in near if e[0] <= y < e[1]):
                    if not winds:
                        since = x
                    winds += way
                    if not winds:
                        a, b = max(0, since), min(n, x)
                        for i in range(math.floor(a), math.ceil(b)):
                            cover[i] += min(b, i + 1) - max(a, i)
            pixels = self.rows[row]
            for i, c in enumerate(cover):
                c = min(1, c / lines) * alpha
                if c > 0:
                    r, g, b, a = pixels[i]
                    whole = c + a * (1 - c)
                    pixels[i] = (*((new * c + old * a * (1 - c)) / whole for new, old in zip(colour, (r, g, b))), whole)

    def pixels(self):
        """As rows of (red, green, blue, alpha)."""
        return [[(round(r), round(g), round(b), round(a * 255)) for r, g, b, a in row] for row in self.rows]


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


def ico(pictures):
    """Windows' kind of icon, of `pictures` by their size: large ones as PNG."""
    images = [(n, (png if n >= 128 else bitmap)(rows)) for n, rows in pictures]
    at, table = 6 + 16 * len(images), b""
    for n, data in images:
        table += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    return struct.pack("<HHH", 0, 1, len(images)) + table + b"".join(d for _, d in images)
