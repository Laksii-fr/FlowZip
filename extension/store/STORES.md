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

## What to fill in

**Name:** FlowZip

**Short description:** Sends your downloads to the FlowZip app, which extracts ZIPs while they download.

**Description:**

> Click a download in your browser and FlowZip takes it from there. ZIPs are extracted while they
> download, so the archive never takes up space on your disk. RAR and 7z files are extracted as soon
> as they are there.
>
> • Downloads go to FlowZip by themselves, or only ZIP, RAR and 7z files if you prefer
> • Right-click any link, picture or video to send it to FlowZip
> • Choose the folder, and which files of a ZIP to take, before anything is downloaded
> • Files behind a sign-in work too, if you allow it
> • If FlowZip can't get a file, your browser downloads it as usual
>
> This extension needs the free FlowZip app for Windows, macOS or Linux:
> https://github.com/Laksii-fr/FlowZip/releases/latest
>
> FlowZip is open source. The extension has no ads and no tracking, and sends nothing to anyone but
> the app on your own computer.

**Category:** Productivity (Chrome), Download Management (Firefox). **Language:** English.

**Pictures:** `screenshot-1.png` to `screenshot-3.png` (1280 × 800), `tile-440x280.png`, and
`../src/icons/128.png`.

**Privacy policy:** `https://<the website>/privacy`

**Single purpose (Chrome):** Hands the browser's downloads to the FlowZip app on the same computer.

**Why each permission:**

| Permission | Why |
|---|---|
| `downloads` | To notice a download, and to cancel the browser's once FlowZip has taken it over |
| `nativeMessaging` | To hand the download to the FlowZip app on the same computer |
| `contextMenus` | "Download with FlowZip" when right-clicking a link, picture or video |
| `storage` | To remember the extension's own settings |
| `cookies` and access to all sites (optional) | Only if the user turns on "Use my sign-ins": a file behind a sign-in can be anywhere, and can't be downloaded without that site's cookies. They are read for the file's own address, when it is downloaded |

**Data use (Chrome):** "Web history" no; "Authentication information" yes, used only for the single
purpose above, not sold, not transferred to anyone. **Remote code:** none.

**For the reviewer:** install FlowZip from the link above and open it once. The button then says
"Connected", and any download is offered to FlowZip.
