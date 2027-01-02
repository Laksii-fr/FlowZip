#!/usr/bin/env python3
"""The real app, tried by a script in its own window (src/trial.rs), with a list and folders of its own:
python3 crates/flowzip-app/tests/trial.py player [...]. Builds what is there first. Needs a screen, and
ffmpeg for the films. DIR in a script is a folder with what `made` puts there, SITE the address of a server
with one.bin, two.bin and three.bin."""
import functools, http.server, json, os, pathlib, shutil, subprocess, sys, tempfile, threading

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def ffmpeg(*args):
    subprocess.run(["ffmpeg", "-v", "error", "-y", *map(str, args)], check=True)


def made(dir):
    films = dir / "Show"
    films.mkdir(parents=True)
    for n in (1, 2, 10):
        ffmpeg("-f", "lavfi", "-i", "testsrc2=size=640x360:rate=10", "-f", "lavfi", "-i", f"sine={200 * n}", "-t", 400 if n == 1 else 12,
               "-c:v", "libx264", "-preset", "ultrafast", "-g", 20, "-c:a", "aac", films / f"Show {n}.mkv")


def site(dir):
    """A server on this computer for what is downloaded."""
    dir.mkdir()
    for n, name in enumerate(("one", "two", "three"), 1):
        (dir / f"{name}.bin").write_bytes(bytes([n]) * 300_000 * n)

    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=dir))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def item(id, path, **more):
    return {"id": id, "url": "https://a.test/f", "name": path.name, "kind": "file", "status": "done", "path": str(path), "size": 1, "downloaded": 1, "picked": None,
            "files": 0, "skipped": [], "error": None, "added": 1, "finished": 2, "category": "video", **more}


def run(name):
    dir = pathlib.Path(tempfile.mkdtemp(prefix="flowzip-trial-"))
    server = site(dir / "site")
    try:
        made(dir)
        (dir / "data").mkdir()
        items = [item(1, dir / "Show/Show 1.mkv")]
        (dir / "data/downloads.json").write_text(json.dumps({"items": items, "settings": {"folder": str(dir / "saved")}, "queues": []}))
        script = dir / "script.js"
        script.write_text(f"const DIR = {json.dumps(str(dir))}, SITE = 'http://127.0.0.1:{server.server_port}';\n" + (HERE / "trial" / f"{name}.js").read_text())
        env = {**os.environ, "FLOWZIP_DATA": str(dir / "data"), "FLOWZIP_TRY": str(script), "HOME": os.environ["HOME"]}
        # A Mac stops pages nobody can see after some seconds: this wants its screen on and not locked.
        awake = ["caffeinate", "-du"] if sys.platform == "darwin" else []
        try:
            done = subprocess.run([*awake, ROOT / "target/debug/flowzip-app"], env=env, timeout=150, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        except subprocess.TimeoutExpired as late:
            print(f"--- {name}\n{(late.stdout or b'').decode()}FAILED: not done in time. Is the screen locked?")
            return False
        print(f"--- {name}\n{done.stdout}", end="")
        for line in done.stdout.splitlines():
            if line.startswith("SHOT "):  # among the user's pictures
                shot = pathlib.Path(line[5:])
                shot.unlink(missing_ok=True)
                if not any(shot.parent.iterdir()):
                    shot.parent.rmdir()
        return done.returncode == 0 and "FAILED" not in done.stdout
    finally:
        server.shutdown()
        shutil.rmtree(dir, ignore_errors=True)


subprocess.run(["cargo", "build", "-q", "-p", "flowzip-app"], cwd=ROOT, check=True)
bad = [name for name in sys.argv[1:] or sorted(p.stem for p in (HERE / "trial").glob("*.js")) if not run(name)]
sys.exit(f"failed: {', '.join(bad)}" if bad else 0)
