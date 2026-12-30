# The browser extension

It hands downloads, torrents and the links of a page to the FlowZip app, and shows how they are
getting on. It needs [FlowZip](https://www.flowzip.site) 0.5 or newer: install it and open it once, so
that your browsers know about it.

| Browser | What works |
|---|---|
| Chrome, Edge, Brave, Opera, Vivaldi, Arc and others built on Chromium | Downloads go to FlowZip by themselves, and the right-click menu |
| Firefox, LibreWolf, Waterfox, Zen (140 or newer) | The same |
| Safari (macOS 12 or newer) | The right-click menu: Safari doesn't tell extensions about downloads |

A download stays the browser's until FlowZip has confirmed that it can get it. If it can't, or isn't
there, the browser simply goes on. Downloads in private windows always stay with the browser.

## What it does

- **Downloads** go to FlowZip by themselves. Rules leave some to the browser: only archives and
  torrents, no small files, or never from certain sites.
- **Its button** takes a pasted link, and shows your downloads to pause and resume.
- **All links on this page** lists them by kind, to download many at once. Also in the right-click menu.
- **Videos** the pages play are noticed as the browser loads them, as files or as streams (HLS,
  DASH): the button's number says how many, and its list gets each one. Videos have a button of
  their own too, which gets the one playing. The package for Chrome's store has neither yet
  ([why](store/STORES.md)).
- **Work on web pages**, on unless you turn it off: magnet links you click go to FlowZip, and the
  button on videos.
- **Use my sign-ins**, on unless you turn it off: your cookies go with a download, for files on sites
  you are signed in to. Only to the app on this computer.

It asks for access to every site when it is installed, as other download managers' extensions do:
it needs it to see the videos pages load and to send your sign-ins along.

Only download videos that are yours or that you are allowed to save.

## Install it

It isn't in the browsers' stores yet. Until it is:

**Chrome, Edge, Brave, Opera and Vivaldi:** in FlowZip, open **Settings → Browsers** and press **Add to
Chrome**, or your browser's. The extension comes with the app, in a folder that FlowZip keeps up to
date; it shows the three steps that only you can do. By hand, for other Chromium browsers: the folder
is in `flowzip-extension-unpacked` from the
[latest release](https://github.com/Laksii-fr/FlowZip/releases/latest). Open the browser's extensions
page, turn on **Developer mode**, choose **Load unpacked** and pick it.

**Firefox** only keeps extensions signed by Mozilla. To try it until you close Firefox, open
`about:debugging#/runtime/this-firefox`, choose **Load Temporary Add-on** and pick
`flowzip-firefox-….zip` from the release.

**Safari:** it comes with FlowZip for Mac. Open FlowZip once, then turn it on in **Safari → Settings →
Extensions**. While FlowZip isn't signed with an Apple Developer certificate, Safari hides it until
you turn on **Settings → Advanced → Show features for web developers** and then **Developer → Allow
unsigned extensions**, each time Safari is started.

## Build and test it

    python3 extension/build.py           # every browser's, into extension/dist
    python3 extension/build.py safari    # Safari's too; needs a Mac

    cargo build -p flowzip-app -p flowzip-labserver
    node extension/test.mjs <path of Edge or Chromium>

`crates/flowzip-app/src/browser.rs` is the app's side. [STORES.md](store/STORES.md) says how to put it
into the stores.
