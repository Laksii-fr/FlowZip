# Changelog

## 0.15.0

- A small window in the corner says when a download is finished, with buttons to open it, play it or show
  its folder, and the file to drag out. One window does for all of them, and it takes nothing away from what
  you are typing. Turn it off in Settings, under App.
- Turn a video with **R**, or **Shift+R** to the left. FlowZip remembers how you turned each one.
- **Report a problem** is in Settings, under App, and in the menu of a failed download. You see all that is
  sent before it goes, and you send it yourself, on GitHub.
- Windows: the uninstaller asks why you are leaving, if you want to say.
- Light and dark apply at once. Before, a window kept the look FlowZip had started with, and on Windows,
  opening the player turned the other windows dark.
- Windows: **Convert**, **A smaller video** works. It failed with the ffmpeg that FlowZip fetches there.
  On every system, 720p of an upright video from a phone is now 720 wide, not 405.
- Videos begin on black. For a moment before the first picture, the player's window could be seen through,
  and flashed in the colours of what was behind it.

## 0.14.0

- A new look for all of FlowZip: calmer, larger and easier to read, in light and in dark. The list has three
  parts: what is going, what waits for you, and what is finished. A ring around each button shows how far a
  download is, and a ZIP that is extracted while it downloads fills up like a zipper.
- One field at the top does both: paste a link to download it, or type to search your downloads.
- **In progress** shows each download with room of its own, **Failed** says what went wrong and what is safe,
  and **Finished** is a shelf with pictures of your videos and photos. On Windows and Linux the pictures come
  once FlowZip has its tools for videos.
- The settings are in the sidebar, each kind with its sign, and what belongs together is in one box.
- A download's **Details** show which parts of it are here. **Free up space** shows how much there is of each
  kind.
- The small windows say how far it is in large, and what came of it once it is done. The minute before the
  computer shuts down is a clock.
- The player's controls are wider and easier to hit, and its timeline is FlowZip's amber.
- The browser extension and the page for your phone look the same way.

## 0.13.2

- FlowZip goes by its own name everywhere: a few messages about a download, and what it tells some websites it
  is, still had the name of the project its engine is based on. That project is credited in
  [ATTRIBUTION.md](https://github.com/Laksii-fr/FlowZip/blob/master/ATTRIBUTION.md).
- Downloads work as before, and unfinished ones go on after the update.

## 0.13.1

- Windows: the player has FlowZip's own top bar instead of the system's. Its buttons lie over the film and go
  away with the controls.

## 0.13.0

- Watch while it downloads: videos and songs play from links, from torrents and from web pages such as
  YouTube before they are finished. Press Play in the list or the small window. Skip ahead and FlowZip
  fetches that part first; the timeline shows what is there. Videos that sites send in pieces (HLS) come in
  order, so skipping ahead in them waits.
- The player goes on where you left a film, and **Continue watching** in the sidebar lists the unfinished
  ones. It plays the next file in the folder by itself, repeats a part, saves a picture, and stays as a small
  window over the others. It has an equalizer with presets, and brightness, contrast, colour, shadows, shape
  and turning. A right click shows everything it can do, each with its key.
- A page for each download: right-click, **Details**. It has its connections, what happened, and a speed
  limit of its own. A torrent's shows its files, peers and trackers.
- Torrents: choose which files come first or not at all, also while it runs. Add trackers and peers, ban
  peers, check the files, limit what one gives. Settings have encryption, the port and a blocklist. Make a
  torrent of your own files and share it.
- Feeds: FlowZip downloads what is new in an RSS or Atom feed by itself, if you like only titles with certain
  words. In Settings, under Feeds.
- Whole playlists and channels: paste the address, tick the videos and choose a quality. A page without a
  video shows the files it links to instead.
- A queue starts and stops by itself at the hours and days you choose, and there can be another speed limit
  at certain hours.
- Links to files on FTP servers can be downloaded.
- FlowZip can offer to download links you copy. Off until you turn it on in Settings, under Downloads.
- Create 7z archives, which hide even the names with a password, and cut a ZIP or a 7z into parts.
- Open an archive of your own to test it, or to add files to a ZIP and delete some from it. From a damaged
  ZIP, FlowZip rescues the files that are still whole.
- Convert a finished video: its sound as an MP3, a smaller one to send, or a part of it.
- Free up space: a click on the free space below the list finds old installers, archives whose files are out
  and files you have twice. You choose what goes to the trash.
- New archives in a folder you choose are extracted by themselves.
- Control it from your phone: a page in your own network, off until you turn it on in Settings, under App,
  shows your downloads, takes links, and pauses and resumes them.
- FlowZip notices a new version within about 10 minutes, and when you come back to its window; it used to
  look only twice a day, and on a Mac the time asleep didn't count. A notification says so when its window
  is closed or behind others, once for each version.
- After an update, a button in the sidebar opens the patch notes: what is new, with those of every version
  before, on [flowzip.site](https://flowzip.site/patch-notes). They are in Settings too, under App.

## 0.12.2

- Songs have a screen of their own in the player, which was blank before: the cover, or a note where there is
  none, with the title, the artist and the album. The controls stay there while a song plays.
- On a computer without speakers or headphones, songs play on in silence. They were said to be damaged.

## 0.12.1

- FlowZip's player opens videos and music from outside FlowZip too: it is under "Open with" for MP4, MKV,
  WebM, AVI, MP3, FLAC and the others, on Windows, Mac and Linux, and can be made the default. On Windows
  that is also under Settings, Archives. What opens them now stays until you choose FlowZip.
- Videos and songs that open with FlowZip have icons of their own in Windows' File Explorer.

## 0.12.0

- A player for videos and music, in a window of its own: press Play on a finished download. It plays MP4,
  MKV, WebM, AVI, MP3, FLAC and more. Choose the subtitles, the sound track and the speed, open subtitle
  files of your own, show them earlier or later, and change their size and font. On Linux it uses the
  system's mpv library, which comes along when you install the .deb or .rpm. With the AppImage, install
  mpv yourself; without it, files open in the player you have.
- A new, plainer look, in light and dark: as the computer has it, or as you choose under Settings, App.
  The sidebar shows downloads by how far they are, each is one line of a table with its own speed, and
  what can be done with it comes up when you point at it, or in a menu with the right mouse button.
  File types are in a list beside the search.
- Settings can be searched, and have an accent colour to choose.
- The small window shows how much is done and how long it still takes; the rest is under Details.
- Once a download is finished, drag it out of the small window into a folder or another program.
- The small window is as high as what is in it on a Mac: its title bar used to hide a part of it.
- The small window lists a torrent's files, and downloads only those you leave ticked.
- Each kind of file has an icon of its own colour, in the list, the small window and
  when you make a ZIP; archives have one for each type.
- The Windows setup and uninstaller are in the new look: its colours, its blue button, round corners.
- A new logo, a tile being unzipped, and new icons for archives in Windows' File Explorer in place of the
  pixelled ones. Torrents have one too, and uninstalling FlowZip takes their type with it.

## 0.11.1

- The Windows setup has FlowZip's own look: dark, in its colours and fonts, with its logo and its flat
  buttons, in place of the standard grey wizard. It says what is installed already and offers to update
  or reinstall it; the uninstaller asks the same way, with "Delete my settings, queues and download
  history too" left unticked. Updates from inside FlowZip show only its progress page, as before.

## 0.11.0

- A download from the browser comes up at once. FlowZip waits in the background, by its icon, once the
  browser has handed it something, and the browser no longer waits to find out whether it runs. It used
  to start FlowZip anew for each download, after a second and a half.
- "Open FlowZip when I log in" starts it without its window, ready for the browser. On for new installs;
  if you had it off, turn it on in Settings.
- The extension sees the videos pages play, as files or as streams (HLS, DASH): its button counts them,
  and its list gets each one. The button on a video gets the one playing, also when the player puts it
  together from pieces.
- The extension works on web pages and sends your sign-ins along from the start, as other download
  managers' do, so downloads from sites you are signed in to go to FlowZip too. Both can be turned off.

## 0.10.0

- Extracting an archive of your own can remove it afterwards, to get its room back: tick "Remove the
  archive once extracted" in its small window or in FlowZip's, and the button says "Extract and remove".
  ZIP, RAR, 7z, tar and the others, with every part of an archive in several (`.part2.rar`, `.r00`,
  `.z01`, `.7z.002`). It goes only once every file in it is out. If something couldn't be extracted, or
  you chose only some files, it stays.
- A 7z without a password is taken apart as it is read, so its room comes back while it is extracted, and
  your disk barely needs room for both. Stopped halfway, it goes on where it was.
- Settings, under Archives: "Remove archives I extract myself" ticks the box for you, and makes Extract
  in the right-click menu remove them too. Off unless you turn it on.
- Install apps: 25 more, 60 in all. Browsers: Opera, Vivaldi. Chat and mail: Thunderbird, Signal, Microsoft
  Teams. For developers: Python, Node.js, GitHub Desktop, Notepad++, JetBrains Toolbox. Creating: GIMP,
  Inkscape, Krita, Blender, Audacity, HandBrake. Safety: Bitwarden, KeePassXC, Proton VPN, Malwarebytes.
  Files: Dropbox, Google Drive. Games: GOG Galaxy, Ubisoft Connect, Battle.net.
- The website has more colour and motion: a glow behind the top, labels for each part, FlowZip in numbers,
  and cards for what else it does.

## 0.9.0

- An archive you open from its folder has a small window of its own, not all of FlowZip: see what is in it,
  open one file without the rest, type its password, and extract it into a new folder or without one.
  Choose files, in its corner, goes on in FlowZip's window.
- Extracting from the right-click menu shows how it goes in such a window too, one for all the archives you
  selected. It closes by itself once all is well.
- Windows: archives that open with FlowZip have icons that say what they are, ZIP, RAR, 7z and the others,
  each in its colour, instead of FlowZip's own.

## 0.8.0

- FlowZip has a title bar of its own on Windows, with its two places in it: Downloads, and Install apps.
- Install apps, which was the Apps button, says what it is for. Tick apps anywhere on their card, and the
  one button at the bottom installs them all. While it works, a number beside its name says how many are
  left, also when you are back at your downloads.
- With nothing in the list yet, FlowZip shows what it can do: open an archive, create a ZIP, install apps,
  connect your browser.

## 0.7.0

- A download from the browser opens in a small window of its own, not in all of FlowZip: choose its name,
  folder, queue and what happens when it is done, then watch it there. When the browser has to start
  FlowZip for it, the main window stays closed, and FlowZip closes again once there is nothing to do.
- Queues: downloads that wait until you start them, one by one or all at once, beside the others. Make
  one in the small window or at the side of the main one.
- When done: open the file or its folder, close FlowZip, or have the computer sleep, restart or shut down
  after a download or a queue. The computer waits for all downloads, and for a minute in which you can
  say no.
- While a ZIP is extracted as it downloads, "ready" under its name lists the files that are whole, to
  open them already: also while it is paused, after a lost connection, and after a restart.
- A ZIP that can't go on without a connection no longer looks as if nothing of it had come.

## 0.6.0

- Opens a file inside an archive without extracting the rest: the button beside it, or a double click.
  It is there to be read; extract it to change it. An archive in an archive opens in FlowZip, and
  programs have to be extracted before they can run.
- Windows: FlowZip is in File Explorer's right-click menu, to extract archives, beside them or into a
  folder, and to create a ZIP of files and folders. On Windows 11 it is under "Show more options".
  Files already there are never replaced. Settings, under Archives, turns it off.
- Updates: FlowZip looks for a new version twice a day, says what is new in it, and installs it and
  restarts when you press the button. It installs only what is signed with its own key. Settings,
  under App, has a way to look at once, and to stop it from looking.

## 0.5.0

- Videos from web pages: paste a page's address, such as YouTube's, and choose the quality, or only the
  sound. FlowZip fetches yt-dlp, ffmpeg and Node.js for it once, checks them, and keeps them up to date.
- The browser extension is new: your downloads in its button, every link of a page to choose from,
  magnet links and .torrent files, a button on videos, and rules for what stays with the browser. It
  needs this version of the app.
- Settings, under Browsers, has "Add to Chrome" and the same for Edge, Brave, Opera and Vivaldi: the
  extension comes with the app, which shows the three steps left to you and says when it works.
- Create ZIP: choose files and folders, or drop them on the window, and FlowZip makes a ZIP of them.
  Your files stay as they are.
- A password encrypts the files with AES-256. FlowZip keeps it nowhere, and never makes the ZIP
  without it. Windows' own folder view can't open such a ZIP; FlowZip, 7-Zip and WinRAR can.
- Photos, videos and other files that are compressed already are only bundled, which is faster.

## 0.4.0

- A new, compact window: a small row for each download with the unfinished ones first, a box to paste
  links into that is always there, and a smaller form to add one. The types of downloads are in a sidebar that folds.
- Apps: 35 well-known programs to install, update and remove, one or many at once. winget does it on
  Windows, Homebrew on macOS and Flatpak on Linux, from each maker's own installer where there is one.
- Opens archives on your computer, as WinRAR and 7-Zip do: ZIP, RAR, 7z, tar, gz, xz, bz2 and zst,
  also in several parts. Double-click one, or drop it on the window; see what is inside, and
  extract all of it or some files. The archive itself is never changed.
- Passwords for ZIP and 7z. A RAR with a password still needs 7-Zip installed.
- FlowZip can be the app your system opens archives with: Settings, under Archives, says how.
- Torrents: paste a magnet link, or open or drop a .torrent file. Look inside first and take only
  the files you want, pause, and go on after a restart.
- FlowZip stops sharing a torrent once it is finished, unless you choose to share on in Settings.
- Through a SOCKS5 proxy, everything about a torrent goes through it. With any other proxy torrents
  don't start, rather than go around it.
- macOS and Linux can open magnet links and .torrent files with FlowZip. On Windows, choose it for
  them in Settings, under Archives.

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
