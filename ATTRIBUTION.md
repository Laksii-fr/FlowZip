# Attribution

## Mister Download Manager

FlowZip is a modified version of [Mister Download Manager](https://github.com/anefzaoui/misterdownloadmanager)
(MDM), copyright Ahmed Nefzaoui and contributors, licensed under the GNU General Public License,
version 3 or later. It was taken from MDM's commit
[`f8f341e`](https://github.com/anefzaoui/misterdownloadmanager/commit/f8f341e45b93af20a95890f63752522cb464bbc3)
(version 0.6.0) and changed from December 2026 on:

- `crates/engine`: MDM's download engine. Files are taken out of a ZIP on its server over several
  connections at once, also from servers without range support (`src/remotezip.rs`,
  `src/remotezip/`); temporary files have another suffix.
- `crates/extract`: MDM's archive writer, with functions to put folders and to clean up added.
- `crates/labserver`: MDM's test server, as it was.
- MDM's interface and everything else not listed here was removed. `crates/flowzip` and
  `crates/flowzip-app` are new.

FlowZip is not made or endorsed by MDM's authors: please report its problems
[here](https://github.com/Laksii-fr/FlowZip/issues), not to them.

## In the app

| What | By | Licence |
|---|---|---|
| [Space Grotesk](https://github.com/floriankarsten/space-grotesk) | The Space Grotesk Project Authors | SIL OFL 1.1, `crates/flowzip-app/ui/fonts/LICENSE-space-grotesk.txt` |
| [Inter](https://github.com/rsms/inter) | The Inter Project Authors | SIL OFL 1.1, `crates/flowzip-app/ui/fonts/LICENSE-inter.txt` |
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) | The JetBrains Mono Project Authors | SIL OFL 1.1, `crates/flowzip-app/ui/fonts/LICENSE-jetbrains-mono.txt` |
| [Lucide](https://lucide.dev) icons | Lucide Icons and Contributors | ISC |
| [Tauri](https://tauri.app) | The Tauri Programme within the Commons Conservancy | MIT or Apache-2.0 |

| [HatchZip](https://github.com/xevrion/hatchzip)'s engine, for 7z | its authors | MIT or Apache-2.0 |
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

## Libraries

The Rust libraries FlowZip is built with are listed in `Cargo.lock`.
