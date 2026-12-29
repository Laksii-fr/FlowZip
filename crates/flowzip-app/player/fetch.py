#!/usr/bin/env python3
"""Fetch the mpv that FlowZip's player (src/player.rs) is shipped with.

    python3 fetch.py macos|windows|linux

Puts its libraries into lib/, and what `tauri build --config` has to be told into bundle.json. Each
is one exact file, checked before anything of it is used. On Linux there is no player yet.
"""
import hashlib
import json
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIB = HERE / "lib"
FROM = {
    # For Intel's and Apple's processors.
    "macos": (
        "https://github.com/media-kit/libmpv-darwin-build/releases/download/v0.7.3/"
        "libmpv-libs_v0.7.3_macos-universal-video-full.tar.gz",
        "f570695d8ba8534835dd4cba0b6e275579c1c22c01a9da0442748ca37e2daac1",
    ),
    # The builds mpv.io links to. x86_64 without a v: for every 64-bit processor.
    "windows": (
        "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/"
        "mpv-dev-x86_64-20261210-git-afd386480c.7z",
        "9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5",
    ),
}


def fetch(system):
    url, sha256 = FROM[system]
    archive = HERE / url.rsplit("/", 1)[1]
    with urllib.request.urlopen(url, timeout=120) as r, open(archive, "wb") as f:
        shutil.copyfileobj(r, f)
    got = hashlib.sha256(archive.read_bytes()).hexdigest()
    if got != sha256:
        archive.unlink()
        sys.exit(f"{url} is another file now: {got}")
    shutil.rmtree(LIB, ignore_errors=True)
    LIB.mkdir()
    if system == "windows":
        subprocess.run(["7z", "e", "-y", f"-o{LIB}", archive, "libmpv-2.dll"], check=True)
    else:
        with tarfile.open(archive) as tar:
            for member in tar:
                name = Path(member.name).name
                if member.isfile() and name.endswith(".dylib"):
                    (LIB / name).write_bytes(tar.extractfile(member).read())
    archive.unlink()


system = sys.argv[1]
bundle = {}
if system in FROM:
    fetch(system)
    files = sorted(f.name for f in LIB.iterdir())
    if not any(f.startswith("libmpv") for f in files):
        sys.exit("There is no libmpv in it.")
    if system == "macos":
        bundle = {"bundle": {"macOS": {"frameworks": [f"player/lib/{f}" for f in files]}}}
    else:
        bundle = {"bundle": {"resources": {f"player/lib/{f}": f for f in files}}}
    print("\n".join(files))
(HERE / "bundle.json").write_text(json.dumps(bundle, indent=2) + "\n")
