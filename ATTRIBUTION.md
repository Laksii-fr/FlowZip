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

The Rust libraries FlowZip is built with are listed in `Cargo.lock`.
