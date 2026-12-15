# Changelog

## 0.3.0

- A [browser extension](https://github.com/Laksii-fr/FlowZip/blob/master/extension/README.md) for
  Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari sends your downloads to FlowZip, also from
  sites you are signed in to. If FlowZip can't get a file, the browser goes on with it.
- FlowZip can ask about each of them first: where to save it, and which files of a ZIP to take.

## 0.2.0

- RAR and 7z files are extracted as soon as they are downloaded, each into a folder of its own, and
  deleted once all of their files are out. Until then they need room for both, though some 7z files
  shrink as they are extracted.
- Settings to only save them, or to keep them after extracting.
- Not yet: archives with a password or in several parts. Some unusual RARs need 7-Zip installed.

## 0.1.0

The first release.

- Extract a ZIP while it downloads: the archive is never saved, so only its files need disk space.
- Look inside a ZIP first, and take only the files you want.
- Several connections for each download, pause and resume, also after a restart.
- Each kind of file in its own folder, with categories of your own.
- Settings for connections, speed limit, proxy, DNS, retries and more.
- `flowzip`, the same from the command line.
