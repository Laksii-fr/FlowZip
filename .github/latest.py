"""What FlowZip looks at for a new version of itself (crates/flowzip-app/src/updates.rs): each
system's file and its signature. The signatures (*.sig) go into it, and aren't published apart.
    python3 .github/latest.py DIST VERSION NOTES ADDRESS"""
import datetime, json, pathlib, sys

dist, version, notes, address = pathlib.Path(sys.argv[1]), *sys.argv[2:5]
FILES = {
    "macos-universal.app.tar.gz": ["darwin-aarch64", "darwin-x86_64"],
    "windows-x64-setup.exe": ["windows-x86_64-nsis"],
    "windows-x64.msi": ["windows-x86_64-msi"],
    **{f"linux-{ours}.{kind}": [f"linux-{theirs}-{kind.lower()}"]
       for ours, theirs in [("x64", "x86_64"), ("arm64", "aarch64")] for kind in ["AppImage", "deb", "rpm"]},
}
platforms = {}
for end, targets in FILES.items():
    name = f"FlowZip-{version}-{end}"
    if not (dist / name).is_file():
        sys.exit(f"{name} is missing")
    one = {"url": f"{address}/{name}", "signature": (dist / f"{name}.sig").read_text().strip()}
    platforms.update(dict.fromkeys(targets, one))
now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
latest = {"version": version, "notes": pathlib.Path(notes).read_text().strip(), "pub_date": now, "platforms": platforms}
(dist / "latest.json").write_text(json.dumps(latest, indent=1, ensure_ascii=False) + "\n")
for sig in dist.glob("*.sig"):
    sig.unlink()
