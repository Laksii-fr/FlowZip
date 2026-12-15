# The browser extension

It hands your browser's downloads to the FlowZip app, which extracts ZIPs while they download. It
needs [FlowZip](https://github.com/Laksii-fr/FlowZip/releases/latest) 0.3 or newer: install it and
open it once, so that your browsers know about it.

| Browser | What works |
|---|---|
| Chrome, Edge, Brave, Opera, Vivaldi, Arc and others built on Chromium | Downloads go to FlowZip by themselves, and the right-click menu |
| Firefox, LibreWolf, Waterfox, Zen (140 or newer) | The same |
| Safari (macOS 12 or newer) | The right-click menu: Safari doesn't tell extensions about downloads |

A download stays the browser's until FlowZip has confirmed that it can get it. If it can't, or isn't
there, the browser simply goes on. Downloads in private windows always stay with the browser.

## Install it

It isn't in the browsers' stores yet. Until it is:

**Chrome, Edge, Brave and others:** download `flowzip-extension-unpacked` from the
[latest release](https://github.com/Laksii-fr/FlowZip/releases/latest) and unzip it. Open
`chrome://extensions` (`edge://extensions` in Edge), turn on **Developer mode**, choose **Load
unpacked** and pick the folder. Keep the folder where it is.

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

    cargo build -p flowzip-app -p mdm-labserver
    node extension/test.mjs <path of Edge or Chromium>

`crates/flowzip-app/src/browser.rs` is the app's side. [STORES.md](store/STORES.md) says how to put it
into the stores.
