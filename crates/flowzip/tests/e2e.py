#!/usr/bin/env python3
"""End-to-end test of `flowzip`: ZIPs written by Python's zipfile, served with and without Range,
extracted by flowzip and compared byte for byte with zipfile's own extraction.

    cargo build --release -p flowzip && python3 crates/flowzip/tests/e2e.py target/release/flowzip
"""
import http.server, io, os, random, re, shutil, signal, subprocess, sys, tempfile, threading, time
import zipfile

FLOWZIP = os.path.abspath(sys.argv[1])


class Handler(http.server.BaseHTTPRequestHandler):
    """/range/NAME sends parts, /plain/NAME only the whole file, /slow/NAME parts at 4 MB/s each."""
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        mode, name = self.path.strip("/").split("/", 1)
        path = os.path.join(self.server.root, name)
        size = os.path.getsize(path)
        start, end, status = 0, size, 200
        asked = re.match(r"bytes=(\d*)-(\d*)$", self.headers.get("Range", ""))
        if asked and mode != "plain":
            a, b = asked.groups()
            start, end = (int(a), int(b or size - 1) + 1) if a else (max(size - int(b), 0), size)
            status = 206
        self.send_response(status)
        self.send_header("Content-Length", str(end - start))
        if status == 206:
            self.send_header("Content-Range", f"bytes {start}-{end - 1}/{size}")
        self.end_headers()
        try:
            with open(path, "rb") as f:
                f.seek(start)
                while start < end:
                    data = f.read(min(1 << 18, end - start))
                    self.wfile.write(data)
                    start += len(data)
                    if mode == "slow":
                        time.sleep(1 / 16)
        except (BrokenPipeError, ConnectionResetError):
            self.close_connection = True

    def log_message(self, *_):
        pass


class Pipe(io.RawIOBase):
    """A file that can't seek: zipfile writes data descriptors into it."""

    def __init__(self, f):
        self.f = f

    def writable(self):
        return True

    def write(self, b):
        return self.f.write(b)


def tree(root):
    """Every file's bytes and every folder below `root`."""
    out = {}
    for d, dirs, files in os.walk(root):
        for x in dirs:
            out[os.path.relpath(os.path.join(d, x), root)] = None
        for x in files:
            with open(os.path.join(d, x), "rb") as f:
                out[os.path.relpath(os.path.join(d, x), root)] = f.read()
    return out


def fill(z, rnd, zip64=False):
    def add(name, data, method):
        info = zipfile.ZipInfo(name, (2021, 6, 5, 4, 3, 2))
        info.compress_type = method
        with z.open(info, "w", force_zip64=zip64) as f:
            f.write(data)

    z.writestr(zipfile.ZipInfo("empty dir/"), b"")
    for i in range(300):
        text = " ".join(str(rnd.random()) for _ in range(rnd.randrange(200))).encode()
        add(f"nested/{i % 5}/deep/{i}.txt", text, zipfile.ZIP_DEFLATED)
    add("ünï/日本語.txt", "héllo".encode(), zipfile.ZIP_DEFLATED)
    add("nothing.txt", b"", zipfile.ZIP_DEFLATED)
    add("big.bin", rnd.randbytes(9 << 20) + bytes(30 << 20), zipfile.ZIP_DEFLATED)


def fixtures(root):
    rnd = random.Random(1)
    at = lambda n: os.path.join(root, n)
    with zipfile.ZipFile(at("mixed.zip"), "w") as z:
        fill(z, rnd)
        z.writestr("stored.bin", rnd.randbytes(10 << 20), zipfile.ZIP_STORED)
    with zipfile.ZipFile(at("zip64.zip"), "w") as z:
        fill(z, rnd, zip64=True)
    with zipfile.ZipFile(at("many.zip"), "w") as z:
        for i in range(70_000):
            z.writestr(f"{i % 100}/{i}", str(i))
    for name, zip64 in [("piped.zip", False), ("piped64.zip", True)]:
        with open(at(name), "wb") as f, zipfile.ZipFile(Pipe(f), "w") as z:
            fill(z, rnd, zip64)
    with zipfile.ZipFile(at("evil.zip"), "w") as z:
        for name in ["../evil.txt", "/evil.txt", "a/../../evil.txt", "..\\evil.txt", "C:\\evil.txt"]:
            z.writestr(name, "evil")
        z.writestr("good.txt", "good")


def main():
    tmp = os.path.realpath(tempfile.mkdtemp(prefix="flowzip-e2e-"))
    root = os.path.join(tmp, "zips")
    os.mkdir(root)
    fixtures(root)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.root, server.daemon_threads = root, True
    server.handle_error = lambda *_: None  # clients that were stopped
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = lambda mode, name: f"http://127.0.0.1:{server.server_port}/{mode}/{name}"

    def run(*args, code=0):
        r = subprocess.run([FLOWZIP, *args], capture_output=True, text=True, timeout=300)
        assert r.returncode == code, (args, r.returncode, r.stdout, r.stderr)
        return r.stdout + r.stderr

    def check(what, got, want):
        assert got.keys() == want.keys(), (what, list(got.keys() ^ want.keys())[:10])
        for name in want:
            assert got[name] == want[name], (what, name)
        print(f"ok  {what} ({len(want)} files and folders)", flush=True)

    expected = {}
    for name in ["mixed", "zip64", "many", "piped", "piped64"]:
        into = os.path.join(tmp, "expected", name)
        with zipfile.ZipFile(os.path.join(root, name + ".zip")) as z:
            z.extractall(into)
        expected[name] = tree(into)
        for mode in ["range", "plain"]:
            out = os.path.join(tmp, mode, name)
            run("get", url(mode, name + ".zip"), "-o", out)
            check(f"{name}.zip, {mode}", tree(out), expected[name])
            # Again: nothing changes, nothing is written twice.
            run("get", url(mode, name + ".zip"), "-o", out)
            check(f"{name}.zip, {mode}, run again", tree(out), expected[name])
    when = os.stat(os.path.join(tmp, "range/mixed/big.bin")).st_mtime
    assert time.localtime(when)[:6] == (2021, 6, 5, 4, 3, 2)

    for mode in ["range", "plain"]:
        box = os.path.join(tmp, "box", mode)
        run("get", url(mode, "evil.zip"), "-o", os.path.join(box, "out"), code=2)
        check(f"evil.zip, {mode}", tree(box), {"out": None, "out/good.txt": b"good"})

    out = os.path.join(tmp, "only")
    run("get", url("range", "mixed.zip"), "-o", out, "--only", "nested/3/*", "--only", "*.bin")
    got = {k: v for k, v in tree(out).items() if v is not None}
    want = {k: v for k, v in expected["mixed"].items()
            if v is not None and (k.startswith("nested/3/") or k.endswith(".bin"))}
    check("--only", got, want)
    run("get", url("range", "mixed.zip"), "-o", out, "--only", "*.nope", code=1)
    assert "日本語.txt" in run("list", url("range", "mixed.zip"))

    # Stopped part-way, by Ctrl+C and by a kill, each time a little later; then to its end.
    for sig in [signal.SIGINT, signal.SIGKILL]:
        out = os.path.join(tmp, "stopped", sig.name)
        stops = 0
        for wait in [0.15, 0.3, 0.45, 0.6, 0.75]:
            p = subprocess.Popen([FLOWZIP, "get", url("slow", "mixed.zip"), "-o", out, "-c", "2"],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            time.sleep(wait)
            p.send_signal(sig)
            stops += p.wait() != 0
            if sig == signal.SIGINT:
                assert not [k for k in tree(out) if ".fzp-extract" in k]
        # Each stop leaves less to do: the last runs may finish before they are stopped.
        assert stops >= 3, f"stopped only {stops} times"
        run("get", url("range", "mixed.zip"), "-o", out)
        check(f"stopped by {sig.name} {stops} times, then finished", tree(out), expected["mixed"])
    shutil.rmtree(tmp)
    print("all passed")


main()
