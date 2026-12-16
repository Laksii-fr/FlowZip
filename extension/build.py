#!/usr/bin/env python3
"""Builds the browser extension for every browser, into extension/dist:

    python3 extension/build.py

    flowzip-chromium-VERSION.zip    for the stores of Chrome, Edge and Opera: without the button on
                                    videos, which Chrome's rules may not allow (store/STORES.md)
    flowzip-firefox-VERSION.zip     for Firefox's (addons.mozilla.org)
    chromium/, firefox/, safari/    the same, to be loaded as they are; Chromium's has a key, so
                                    that its ID is always the one the app knows

    python3 extension/build.py safari [codesign identity]

also builds Safari's, which is part of FlowZip.app: Tauri puts it in (tauri.macos.conf.json). It
needs Apple's command line tools, not Xcode.
"""
import json, pathlib, plistlib, re, shutil, subprocess, sys, zipfile

HERE = pathlib.Path(__file__).resolve().parent
DIST = HERE / "dist"
VERSION = re.search(r'^version = "(.+)"', (HERE.parent / "Cargo.toml").read_text(), re.M)[1]
BASE = {**json.loads((HERE / "manifest.json").read_text()), "version": VERSION}
SCRIPTS = {"scripts": ["shared.js", "background.js"]}


def chromium():
    return {**BASE, "minimum_chrome_version": "116"}


def firefox():
    gecko = {
        "id": "flowzip@laksii-fr.github.io",
        "strict_min_version": "140.0",
        # What goes to the app on the same computer. Nothing goes anywhere else.
        "data_collection_permissions": {"required": ["websiteActivity", "websiteContent"], "optional": ["authenticationInfo"]},
    }
    return {**BASE, "background": SCRIPTS, "browser_specific_settings": {"gecko": gecko}}


def safari():
    without = [p for p in BASE["permissions"] if p != "downloads"]
    return {**BASE, "permissions": without, "background": {**SCRIPTS, "persistent": False}}


def folder(name, manifest, video=True):
    out = DIST / name
    shutil.rmtree(out, ignore_errors=True)
    shutil.copytree(HERE / "src", out)
    if not video:
        for file, cut, put in [("shared.js", r"const VIDEO = true;", "const VIDEO = false;"),
                               ("pages.js", r"(?s)\n  // video>.*// <video", ""),
                               ("pages.js", r",\n// and a video has a button to get it", "")]:
            text, times = re.subn(cut, put, (out / file).read_text())
            assert times == 1, (file, cut)
            (out / file).write_text(text)
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    return out


def pack(name):
    """The folder as a ZIP that is the same each time."""
    with zipfile.ZipFile(DIST / f"flowzip-{name}-{VERSION}.zip", "w", zipfile.ZIP_DEFLATED) as z:
        for f in sorted((DIST / name).rglob("*")):
            if f.is_file():
                info = zipfile.ZipInfo(str(f.relative_to(DIST / name).as_posix()), (2026, 1, 1, 0, 0, 0))
                info.compress_type, info.external_attr = zipfile.ZIP_DEFLATED, 0o644 << 16
                z.writestr(info, f.read_bytes())


def build():
    DIST.mkdir(exist_ok=True)
    for old in DIST.glob("*.zip"):
        old.unlink()
    for name, manifest in [("chromium", chromium()), ("firefox", firefox()), ("safari", safari())]:
        folder(name, manifest, video=name != "chromium")
        if name != "safari":
            pack(name)
    key = (HERE / "unpacked-key.txt").read_text().strip()
    folder("chromium", {**chromium(), "key": key})


def appex(identity="-"):
    """The Safari extension for both kinds of Mac, which Tauri puts into FlowZip.app."""
    build()
    out = DIST / "FlowZip Extension.appex"
    shutil.rmtree(out, ignore_errors=True)
    contents = out / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    shutil.copytree(DIST / "safari", contents / "Resources")
    program = contents / "MacOS/FlowZipExtension"
    parts = [f"{program}-{arch}" for arch in ("arm64", "x86_64")]
    for part in parts:
        # An app extension starts in the system's extension host, not in a main of its own.
        subprocess.run(["xcrun", "swiftc", "-O", "-parse-as-library", "-application-extension",
                        "-module-name", "FlowZipExtension", "-target", f"{part.rsplit('-', 1)[1]}-apple-macos12.0",
                        "-framework", "SafariServices", "-Xlinker", "-e", "-Xlinker", "_NSExtensionMain",
                        "-o", part, HERE / "safari/Handler.swift"], check=True)
    subprocess.run(["lipo", "-create", "-output", program, *parts], check=True)
    for part in parts:
        pathlib.Path(part).unlink()
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleDevelopmentRegion": "en",
        "CFBundleDisplayName": "FlowZip",
        "CFBundleExecutable": "FlowZipExtension",
        "CFBundleIdentifier": "io.github.laksii-fr.flowzip.extension",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleName": "FlowZip Extension",
        "CFBundlePackageType": "XPC!",
        "CFBundleShortVersionString": VERSION,
        "CFBundleSupportedPlatforms": ["MacOSX"],
        "CFBundleVersion": VERSION,
        "LSMinimumSystemVersion": "12.0",
        "NSExtension": {
            "NSExtensionPointIdentifier": "com.apple.Safari.web-extension",
            "NSExtensionPrincipalClass": "FlowZipExtension.Handler",
        },
    }))
    # With a real identity, as notarization asks.
    hardened = [] if identity == "-" else ["--options", "runtime", "--timestamp"]
    subprocess.run(["codesign", "--force", "--sign", identity, *hardened,
                    "--entitlements", HERE / "safari/extension.entitlements", out], check=True)


if sys.argv[1:2] == ["safari"]:
    appex(*sys.argv[2:])
else:
    build()
    print("\n".join(sorted(p.name for p in DIST.iterdir())))
