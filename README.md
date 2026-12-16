# FlowZip

One app to download, extract and install: a download manager, an archive opener, a torrent client
and a place to get your other apps.
It extracts ZIPs while they download. The archive itself is never saved, so a
ZIP needs disk space for its files only, and they are ready the moment the download finishes.

- **Extract while downloading:** look inside a ZIP first, and take all of it or only some files.
- **RAR and 7z** are extracted as soon as they are downloaded, then deleted. Some 7z files shrink
  meanwhile; otherwise these need room for the archive and its files until they are done.
- **Torrents:** magnet links and .torrent files, all of one or only some files. Everyone sharing a
  torrent can see your IP address, unless you set a SOCKS5 proxy.
- **Videos:** paste the address of a page with a video, and choose its quality or only the sound.
- **Installs your apps:** choose as many as you like and press Install all. winget (Windows), Homebrew
  (macOS) or Flatpak (Linux) gets them from their official sources and checks them.
- **Opens archives** you have already, by double-click: ZIP, RAR, 7z, tar and more, with passwords for
  ZIP and 7z. A file in one opens without extracting the rest. On Windows,
  it is in the right-click menu too.
- **Makes ZIPs** of your files and folders, with AES-256 where you set a password.
- **From your browser:** [an extension](extension/README.md) for Chrome, Edge, Firefox, Safari and more.
- **Fast:** several connections for each download, also for one large file in a ZIP.
- **Safe:** every file is checked against its CRC-32, and names that would leave the folder are refused.
- **Pause and resume**, also after a restart. Runs on Windows, macOS and Linux.

## Download

**[Get the latest version](https://github.com/Laksii-fr/FlowZip/releases/latest)** for Windows, macOS
(Apple silicon and Intel) and Linux (x64 and ARM). The release says which file is for which system,
and what to choose the first time your system asks about an app it doesn't know.

## Build it

    cargo run --release -p flowzip-app          # the app
    cargo run --release -p flowzip -- --help    # the command line

On Linux, the app needs [Tauri's system packages](https://v2.tauri.app/start/prerequisites/).
Installers: `npx @tauri-apps/cli@2 build` in `crates/flowzip-app`.

| Folder | What it is |
|---|---|
| `crates/flowzip-app` | The app: its window (`ui/`, plain HTML, CSS and JavaScript) and the download list |
| `crates/flowzip` | Extraction as a library, and the command line |
| `crates/engine`, `crates/extract` | MDM's download engine and archive writer, extended here |
| `crates/tools`, `crates/ipc` | MDM's tools for videos: yt-dlp, ffmpeg and Node.js, fetched and checked |
| `crates/torrent` | MDM's torrent engine, on [librqbit](https://github.com/ikatson/rqbit) |
| `extension` | The browser extension, for every browser |
| `web` | The website, in Next.js: `npm install`, then `npm run dev`. On Vercel, its Root Directory is `web` |

To work on how the window looks, `python3 crates/flowzip-app/tests/preview.py` shows it in a browser
with made-up downloads.

## Tests

    cargo test
    cargo test -p mdm-engine --no-default-features
    python3 crates/flowzip/tests/e2e.py target/release/flowzip

## Publish a version

Raise `version` in [`Cargo.toml`](Cargo.toml), describe it in [`CHANGELOG.md`](CHANGELOG.md), commit, then:

    git tag v0.2.0 && git push origin master v0.2.0

GitHub builds every system's installers and publishes the release once all of them are ready.

## Credits

FlowZip is built on [Mister Download Manager](https://github.com/anefzaoui/misterdownloadmanager) by
Ahmed Nefzaoui and contributors (see [ATTRIBUTION.md](ATTRIBUTION.md)), without its interface. It is
free software under the [GNU GPL, version 3 or later](LICENSE), without any warranty. Fonts: Space Grotesk, Inter and
JetBrains Mono (SIL OFL). Icons: [Lucide](https://lucide.dev) (ISC).
