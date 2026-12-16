# Putting the extension into the stores

Build the packages with `python3 extension/build.py`, or take them from the release.

| Store | Reaches | Account | Package |
|---|---|---|---|
| [Chrome Web Store](https://chrome.google.com/webstore/devconsole) | Chrome, Brave, Vivaldi, Arc, Opera, Edge | $5 once | `flowzip-chromium-….zip` |
| [Microsoft Edge Add-ons](https://partner.microsoft.com/dashboard/microsoftedge) | Edge | free | `flowzip-chromium-….zip` |
| [Opera add-ons](https://addons.opera.com/developer/) | Opera | free | `flowzip-chromium-….zip` |
| [Firefox Add-ons](https://addons.mozilla.org/developers/) | Firefox and its relatives | free | `flowzip-firefox-….zip` |
| Safari | Safari | Apple Developer, $99 a year | part of FlowZip.app: see below |

**Before it is published in Chrome's, Edge's or Opera's store, the app has to know its ID there.** Each
store gives the extension its own once the package is uploaded as a draft. Add it to `CHROMIUM_IDS` in
`crates/flowzip-app/src/browser.rs` and release the app, then publish the extension: an app without it
doesn't answer.

**Safari** needs no store. Once FlowZip.app is signed with a *Developer ID* certificate and notarized,
the extension inside it works for everyone who installs the app. The certificate's name goes into
`bundle.macOS.signingIdentity` and to `extension/build.py safari "<name>"`.

## What goes where

`flowzip-chromium-….zip` has no button on videos and no "Get this page's video". Google's rules are
against extensions that help to download from YouTube, though some in its store do. FlowZip's first
version there leaves it out, so that nothing stands in the way of the rest. The app itself still gets
videos: from a pasted link, and from the extension in Firefox, in Safari or loaded unpacked. To put it
into a later version, build that folder with `video=True` in `build.py`.

### Firefox: can go in now

Its ID is in the package, and every FlowZip since 0.5.0 knows it.

1. Sign in at <https://addons.mozilla.org/developers/> and choose **Submit a New Add-on**, then **On this site**.
2. Upload `flowzip-firefox-….zip`. For Firefox only, not for Android: there is no FlowZip app there.
3. "Do you use a minifier or other tools that change the code?" **No**: it is as it was written.
4. Fill in what is below; "For the reviewer" goes into the notes for the reviewer. License: GPL 3.0 or later.

### Edge and Opera: upload first, publish after the next FlowZip

1. Edge: register at <https://partner.microsoft.com/dashboard/microsoftedge>, then **Create new extension**.
   Opera: sign in at <https://addons.opera.com/developer/>, then add an extension.
2. Upload `flowzip-chromium-….zip`, and fill in what is below. Leave it there: don't submit it yet.
3. Copy the ID the store gives it, 32 letters (Edge shows it as *CRX ID*, not the *Store ID* or the
   *Product ID*), into `CHROMIUM_IDS` in `crates/flowzip-app/src/browser.rs`.
4. Release that version of the app, then submit the extension.

An extension that comes out before that tells its users that FlowZip isn't there. If a store shows no
ID before it is published, it has to be hidden there (Edge: *Visibility*) until step 4 is done.

## What to fill in

**Name:** FlowZip

**Short description:** Sends your downloads, torrents and page links to the free FlowZip app on your computer.

**Description:**

> Click a download in your browser and FlowZip takes it from there, over several connections, and
> carries on after a pause or a restart. ZIPs are extracted while they download.
>
> • Downloads go to FlowZip by themselves, or only archives and torrents if you prefer
> • See your downloads in the extension's button, and pause or resume them there
> • Paste any link, or right-click a link, picture or media file
> • List every file on a page, and download the ones you choose together
> • Torrents: .torrent files, and magnet links you click
> • Choose the folder, and which files of a ZIP or torrent to take, before it starts
> • Your own rules: skip small files, or leave some sites to the browser
> • Files behind a sign-in work too, if you allow it
> • If FlowZip can't get a file, your browser downloads it as usual
>
> This extension needs the free FlowZip app for Windows, macOS or Linux: https://www.flowzip.site
>
> FlowZip is open source. The extension has no ads and no tracking, and sends nothing to anyone but
> the app on your own computer.

For Firefox, add: "• A button on videos, to get the ones you are allowed to save".

**Category:** Tools (Chrome), Download Management (Firefox); Productivity or the nearest there is (Edge, Opera). **Language:** English.

**Website:** `https://www.flowzip.site`. **Privacy policy:** `https://www.flowzip.site/privacy`

**Pictures:** `screenshot-1.png` to `screenshot-3.png` (1280 × 800), `tile-440x280.png`, and as the logo
`logo-300.png` (Edge) or `../src/icons/128.png`.

**Single purpose (Chrome):** Hands downloads from the browser to the FlowZip app on the same computer.

**Why each permission:**

| Permission | Why |
|---|---|
| `downloads` | To notice a download, and to cancel the browser's once FlowZip has taken it over |
| `nativeMessaging` | To hand downloads to the FlowZip app on the same computer, and to show their progress |
| `contextMenus` | "Download with FlowZip" on links and media, and "Choose from all links on this page" |
| `activeTab` | To read the links of the page the user is on, only when they ask for its list of links |
| `scripting` | To read those links; and, where the user turned on "Work on web pages", to add the script that takes the magnet links they click |
| `storage` | To remember the extension's own settings |
| Access to all sites (optional) | Off until the user turns on "Work on web pages" or "Use my sign-ins": a magnet link, or a file behind a sign-in, can be on any site |
| `cookies` (optional) | Only if the user turns on "Use my sign-ins": such a file can't be downloaded without that site's cookies. They are read for the file's own address, when it is downloaded |

**Data use (Chrome):** "Website content" yes (the links of a page, when the user asks for them);
"Authentication information" yes (cookies, when the user turned that on). Both are used only for the
single purpose above, and go only to the app on the same computer: not sold, not transferred to
anyone. "Web history" no. **Remote code:** none.

**For the reviewer:** install FlowZip from the website above and open it once. The extension's button
then says "Connected" or "Ready", and any download is offered to FlowZip. Without the app the button
says where to get it, and downloads stay with the browser.
