# Attribution

## Mister Download Manager

FlowZip is a modified version of [Mister Download Manager](https://github.com/anefzaoui/misterdownloadmanager)
(MDM), copyright Ahmed Nefzaoui and contributors, licensed under the GNU General Public License,
version 3 or later. It was taken from MDM's commit
[`f8f341e`](https://github.com/anefzaoui/misterdownloadmanager/commit/f8f341e45b93af20a95890f63752522cb464bbc3)
(version 0.6.0) and changed from December 2026 on:

- `crates/engine`: MDM's download engine. Files are taken out of a ZIP on its server over several
  connections at once, also from servers without range support (`src/remotezip.rs`,
  `src/remotezip/`); the part of a file that is being played is fetched first (`src/planner.rs`);
  temporary files have another suffix.
- `crates/extract`: MDM's archive writer, with functions to put folders and to clean up added.
- `crates/torrent`: MDM's torrent engine. It introduces itself to others as FlowZip, and what it downloads
  can be read, and so played, before it is finished.
- `crates/tools`, `crates/ipc`: MDM's video tools and the types they share. A video can be played while its
  parts are fetched (`src/streams.rs`, `src/partserve.rs`). The ffmpeg
  they fetch is MDM's own build, named in a list that MDM signs and publishes.
- `crates/labserver`: MDM's test server, as it was.
- These six crates were called `mdm-engine`, `mdm-extract` and so on until December 2026, and are now
  `flowzip-engine`, `flowzip-extract` and so on. The new names change nothing about
  whose code it is: MDM's authors keep the copyright of theirs.
- MDM's interface and everything else not listed here was removed. `crates/flowzip` and
  `crates/flowzip-app` are new.

FlowZip is not made or endorsed by MDM's authors: please report its problems
[here](https://github.com/Laksii-fr/FlowZip/issues), not to them.

## In the app

| What | By | Licence |
|---|---|---|
| [Inter](https://github.com/rsms/inter) | The Inter Project Authors | SIL OFL 1.1, `crates/flowzip-app/ui/fonts/LICENSE-inter.txt` |
| Most logos on the Apps page (`crates/flowzip-app/ui/logos`), from [Dashboard Icons](https://github.com/homarr-labs/dashboard-icons) | Homarr Labs and contributors | Apache-2.0 |
| Those of Intel, Notepad++, Inkscape, Krita, KeePassXC, Proton VPN, Malwarebytes, GOG Galaxy, Ubisoft Connect and Battle.net, from [Simple Icons](https://simpleicons.org) | Simple Icons contributors | CC0 1.0 |
| [Lucide](https://lucide.dev) icons | Lucide Icons and Contributors | ISC |
| [Tauri](https://tauri.app) | The Tauri Programme within the Commons Conservancy | MIT or Apache-2.0 |

| [librqbit](https://github.com/ikatson/rqbit), for torrents, with MDM's changes | Igor Katson and contributors | Apache-2.0 |
| [HatchZip](https://github.com/xevrion/hatchzip)'s engine, for 7z, ZIPs and tars | its authors | MIT or Apache-2.0 |
| [rar-reader](https://github.com/centrevilletech/rar-reader), for RAR: a port of [libarchive](https://libarchive.org)'s readers | Josh Lambert; Tim Kientzle, Andres Mejia, Grzegorz Antoniak and libarchive's contributors | BSD 2-Clause, below |

`crates/flowzip/tests/fixtures/*.rar` are libarchive's own test files, under the same licence.

### rar-reader and libarchive

> rar-reader is a port of libarchive's RAR readers to Rust. It is distributed
> under the 2-clause BSD license below, the license of the libarchive files it
> was ported from. The copyright notices of those files are kept here and in
> each ported source file. See NOTICE for which file came from where.
>
> Copyright (c) 2003-2007 Tim Kientzle
> Copyright (c) 2011 Andres Mejia
> Copyright (c) 2018 Grzegorz Antoniak (http://antoniak.org)
> Copyright (c) 2026 Josh Lambert
> All rights reserved.
>
> Redistribution and use in source and binary forms, with or without
> modification, are permitted provided that the following conditions
> are met:
> 1. Redistributions of source code must retain the above copyright
>    notice, this list of conditions and the following disclaimer.
> 2. Redistributions in binary form must reproduce the above copyright
>    notice, this list of conditions and the following disclaimer in the
>    documentation and/or other materials provided with the distribution.
>
> THIS SOFTWARE IS PROVIDED BY THE AUTHOR(S) ``AS IS'' AND ANY EXPRESS OR
> IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES
> OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
> IN NO EVENT SHALL THE AUTHOR(S) BE LIABLE FOR ANY DIRECT, INDIRECT,
> INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT
> NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
> DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
> THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
> (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
> THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## On the website

| What | By | Licence |
|---|---|---|
| [Caveat](https://github.com/googlefonts/caveat) | The Caveat Project Authors | SIL OFL 1.1, `web/app/fonts/LICENSE-caveat.txt` |
| [Lenis](https://lenis.dev), for scrolling | darkroom.engineering | MIT |
| [React Bits](https://reactbits.dev) components in `web/app/bits/`: LightRays, BlurText, GradientText, ShinyText, LogoLoop, SpotlightCard, CountUp | David Haz | MIT + Commons Clause |
| [Motion](https://motion.dev), for React Bits' animations | Motion Division | MIT |

## Torrents (flowzip-torrent)

Torrents run on [librqbit](https://github.com/ikatson/rqbit) by Igor Katson and its
contributors (Apache-2.0), built from MDM's copy of it,
[anefzaoui/rqbit](https://github.com/anefzaoui/rqbit), which adds MDM's own changes and these
fixes taken from upstream ahead of its next release, each under Apache-2.0 by its author:

| Author | Change (ikatson/rqbit pull request) |
|---|---|
| Damián Búho | the peers-seen metric's name (#717) |
| uzinag (qnfm) | torrent ids handed out one at a time, so torrents added together are all added (#711); UTF-8 name fields, `name.utf-8` and `path.utf-8` (#765) |
| zerx-lab | the fake-peer test harness; a HAVE for every finished piece (#719); one tracker's failure kept to that tracker (#723); a dropped session not kept alive by a silent peer (#752); a pause late in the first check kept (#721); a start during that check keeps its peers (#746) |
| Lucas Clemente Vella | local peer discovery with a torrent registered twice (#713) |
| Poonnawit | HTTP trackers asked at their `interval` (#731) |
| MemoDo-En | the UDP tracker socket falls back to IPv4 without IPv6 (#707) |
| Jake Huneau | the piece map saved on pause (#754) |
| Martin Bruse | a file's progress counted with its piece, past an empty file (#656) |
| Adam Greenwell | a read-only file handle on a Windows sharing violation (#645) |

## Fetched when a video is wanted

These aren't part of FlowZip. It downloads them from their makers, checks their signatures, and runs
them as programs of their own.

| What | By | Licence |
|---|---|---|
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | its contributors | Unlicense; its builds contain parts under others |
| [ffmpeg](https://ffmpeg.org), [MDM's build](https://github.com/anefzaoui/mdm-ffmpeg) | the FFmpeg developers; Ahmed Nefzaoui | LGPL-2.1-or-later |
| [Node.js](https://nodejs.org), unless the computer has a JavaScript runtime | the OpenJS Foundation and contributors | MIT, and its parts' |

On a Mac and on Windows the player's mpv comes with FlowZip, in its installers; on Linux it is the system's own (`crates/flowzip-app/player/fetch.py`):

| What | By | Licence |
|---|---|---|
| [mpv](https://mpv.io) as a library, with FFmpeg, libass and what they need; built by [media-kit](https://github.com/media-kit/libmpv-darwin-build) for the Mac and by [shinchiro](https://github.com/shinchiro/mpv-winbuild-cmake) for Windows | the mpv, FFmpeg and libass developers, and others | GPL-2.0-or-later and LGPL-2.1-or-later, and its parts' |

## Product names and logos

The names and logos on the Apps page belong to their owners, and are there only to say which program
is meant. None of these companies and projects makes, sponsors or endorses FlowZip. The logos of
VLC, OBS Studio, Cursor, LM Studio, ShareX, Everything, PowerToys and EA come from their makers' own
sites, projects or Flathub pages. GitHub's, Inkscape's and Ubisoft's are drawn in light grey instead of
black, to be seen on a dark page. An owner who wants one removed can say so
[here](https://github.com/Laksii-fr/FlowZip/issues).

## Libraries

The Rust libraries FlowZip is built with are listed in `Cargo.lock`.
