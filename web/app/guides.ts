/** Pages that answer what people look for. Each says where another program is the better choice. */
export type Part = { h: string; p?: string[]; steps?: string[]; list?: [string, string][]; table?: { head: string[]; rows: string[][] } };
export type Guide = {
  slug: string;
  /** As the other pages name it. */
  name: string;
  title: string;
  description: string;
  h1: string;
  lead: string;
  parts: Part[];
  asked: [string, string][];
};

export const GUIDES: Guide[] = [
  {
    slug: "winrar-alternative",
    name: "FlowZip or WinRAR?",
    title: "Free WinRAR alternative for Windows, Mac and Linux",
    description: "FlowZip opens RAR, ZIP and 7z files for free, with no trial and no reminder to pay. See what it does that WinRAR doesn’t, and when WinRAR is still the better choice.",
    h1: "A free alternative to WinRAR",
    lead: "Most people have WinRAR to open a RAR file now and then. FlowZip does that for free, on Windows, Mac and Linux, and also manages your downloads.",
    parts: [
      { h: "FlowZip and WinRAR side by side", table: { head: ["", "FlowZip", "WinRAR"], rows: [
        ["Price", "Free, open source", "Paid, with a trial that keeps working"],
        ["Opens RAR, ZIP, 7z, tar", "Yes", "Yes"],
        ["Opens RAR with a password", "Only with 7-Zip installed", "Yes"],
        ["Makes ZIP files", "Yes, with AES-256 passwords", "Yes, with AES-256 passwords"],
        ["Makes 7z files", "Yes", "No"],
        ["Cuts archives into parts", "Yes, ZIP and 7z", "Yes"],
        ["Makes RAR files", "No", "Yes, and only WinRAR can"],
        ["Repairs damaged archives", "Rescues the whole files from a ZIP", "Yes, if they have recovery data"],
        ["App with windows on Mac and Linux", "Yes", "No, only a command line"],
        ["Downloads files and torrents", "Yes", "No"],
        ["Extracts a ZIP while it downloads", "Yes", "No"],
      ] } },
      { h: "When FlowZip is enough", p: ["You get RAR, ZIP or 7z files from others and want to open them. Double-click one, see what is inside, take all of it or only some files. The archive stays as it is, unless you change it yourself.", "If you download a lot of archives, FlowZip also saves a step: RAR and 7z files are extracted as soon as they arrive, and ZIPs while they are still downloading."] },
      { h: "When to stay with WinRAR", p: ["You need to make RAR files, or add recovery data so that a damaged archive can be repaired. The RAR format belongs to WinRAR’s makers, and no other program can create it."] },
      { h: "How to switch", steps: ["Download FlowZip and open it once.", "On Windows, open Settings, then Archives, and press the button there. Windows shows its own page: choose FlowZip for .rar, .zip and .7z.", "On a Mac, select an archive in Finder, press ⌘I, choose FlowZip under Open with, and press Change All.", "Double-click an archive. Uninstall WinRAR when you no longer need it."] },
    ],
    asked: [
      ["Is FlowZip really free?", "Yes. There is no trial, no paid version, no ads and no account. Its code is public, under the GNU GPL 3."],
      ["Can FlowZip open every RAR file?", "Nearly all of them, also in several parts. RAR files with a password, and a few unusual ones, need 7-Zip installed as well. FlowZip tells you when that is so."],
      ["Can I make RAR files without WinRAR?", "No. Only WinRAR’s makers offer a program that creates them. A ZIP or 7z does the same job, and opens on more computers."],
    ],
  },
  {
    slug: "7-zip-alternative",
    name: "FlowZip or 7-Zip?",
    title: "7-Zip alternative with a modern look, also for Mac",
    description: "FlowZip opens 7z, ZIP and RAR files on Windows, Mac and Linux, in a modern window. An honest comparison with 7-Zip: both are free and open source.",
    h1: "A modern alternative to 7-Zip",
    lead: "7-Zip is free, small and very good at what it does. FlowZip opens the same files in a friendlier window, works on a Mac too, and takes care of your downloads.",
    parts: [
      { h: "FlowZip and 7-Zip side by side", table: { head: ["", "FlowZip", "7-Zip"], rows: [
        ["Price", "Free, open source", "Free, open source"],
        ["Opens 7z, ZIP, RAR, tar, gz, xz", "Yes", "Yes, and many more kinds"],
        ["Opens 7z and ZIP with a password", "Yes", "Yes"],
        ["Opens RAR with a password", "Only with 7-Zip installed", "Yes"],
        ["Makes ZIP files", "Yes", "Yes"],
        ["Makes 7z files", "Yes", "Yes, with more settings"],
        ["App with windows on Mac and Linux", "Yes", "No, only a command line"],
        ["Downloads files, videos and torrents", "Yes", "No"],
        ["Right-click menu in Windows", "Yes", "Yes"],
      ] } },
      { h: "Choose FlowZip if", list: [
        ["You use a Mac or Linux", "7-Zip’s own window is for Windows. FlowZip looks and works the same on all three."],
        ["Your archives come from the internet", "FlowZip downloads them and extracts them by itself. A ZIP is even extracted while it downloads, so it never takes up space of its own."],
        ["You want one app for the basics", "Downloads, torrents, archives and installing other programs are in one window."],
      ] },
      { h: "Choose 7-Zip if", p: ["You want the smallest possible archives, with every setting in your hands, or open rarer kinds of them. You can also have both: 7-Zip is on FlowZip’s own Apps page for Windows, and FlowZip uses it for RAR files with a password."] },
    ],
    asked: [
      ["How do I open a 7z file on a Mac?", "Install FlowZip, then drop the file on its window or double-click it. You see what is inside, and extract all of it or only some files."],
      ["Can FlowZip create 7z files?", "Yes. Press Create archive and choose .7z. With a password, not even the names of the files can be seen. For people who may have no such app, choose .zip: it opens on every computer, unless you set a password."],
      ["Is FlowZip built on 7-Zip?", "No. It reads 7z files with its own open source parts. It only asks 7-Zip for help, where you have it, with RAR files that have a password and a few unusual archives."],
    ],
  },
  {
    slug: "open-rar-files",
    name: "How to open a RAR file",
    title: "How to open RAR files on Windows, Mac and Linux, free",
    description: "Open a RAR file in three steps on Windows, Mac or Linux. What works without extra software, what to do with a password or several parts, and what to check first.",
    h1: "How to open a RAR file",
    lead: "A RAR file holds other files, packed together to save space. To use them you have to extract them first. Here is how, for free.",
    parts: [
      { h: "The short way, on any computer", steps: ["Download FlowZip and open it.", "Drop the RAR file on its window. On Windows you can also right-click it and choose Extract here with FlowZip.", "Look at what is inside, untick what you don’t need, and press Extract. The files go into a new folder beside the RAR."] },
      { h: "Without installing anything", list: [
        ["Windows 11", "Recent versions open many RAR files in Explorer: double-click it, then choose Extract all. It doesn’t work for all of them, nor for those with a password."],
        ["Windows 10", "It can’t open RAR files by itself. You need an app."],
        ["Mac", "Finder opens ZIP files, but not RAR. You need an app."],
        ["Linux", "It depends on yours. Many archive managers can, once the package for RAR is installed."],
      ] },
      { h: "When it comes in several parts", p: ["Files named .part1.rar, .part2.rar and so on belong together. Download all of them into the same folder, then open the first one. If one is missing or still downloading, none of it can be extracted properly."] },
      { h: "When it has a password", p: ["Only whoever made the file knows it: look where you got it from. FlowZip needs 7-Zip installed for RAR files with a password. Be careful with sites that ask for money or a survey to show you one."] },
      { h: "Before you open it", p: ["An archive can hold a harmful program like any other download. See what is inside first. If you expected photos and find a file that ends in .exe, .scr or .js, don’t run it."] },
    ],
    asked: [
      ["Can I turn a RAR into a ZIP?", "Yes. Extract the RAR, then drop the new folder on FlowZip’s window and press Create ZIP."],
      ["Why does it say the archive is damaged?", "Most often the download stopped early, or a part is missing. Download it again before you look for a repair tool. If it is a ZIP and can’t be had again, FlowZip can rescue the files in it that are still whole."],
      ["Do I need to pay to open RAR files?", "No. FlowZip and 7-Zip are both free, and WinRAR keeps working after its trial."],
    ],
  },
  {
    slug: "create-zip-file",
    name: "How to make a ZIP file",
    title: "How to make a ZIP file, with or without a password",
    description: "Turn files and folders into one ZIP on Windows, Mac or Linux, and protect it with a password. Which way to choose, and who can open it afterwards.",
    h1: "How to make a ZIP file",
    lead: "A ZIP turns many files into one that is easier to send, and often smaller. Every computer can open it.",
    parts: [
      { h: "With FlowZip", steps: ["Drop the files and folders on FlowZip’s window, or press Create ZIP and choose them. On Windows you can also right-click them and choose Create ZIP with FlowZip.", "Give it a name, and a password if you want one.", "Press Create ZIP. Your own files stay as they are."] },
      { h: "Without installing anything", list: [
        ["Windows 11", "Select the files, right-click, and choose Compress to, then ZIP file."],
        ["Windows 10", "Select the files, right-click, and choose Send to, then Compressed (zipped) folder."],
        ["Mac", "Select the files in Finder, right-click, and choose Compress."],
      ], p: ["That is all you need for a plain ZIP. None of these menus can add a password."] },
      { h: "A ZIP with a password", p: ["FlowZip encrypts the files with AES-256, a strong and widely used method. Two things are good to know. The names of the files stay readable, as in every ZIP. And whoever gets it needs FlowZip, 7-Zip or WinRAR: Windows’ own folder view can’t open ZIPs protected this way.", "Send the password another way than the file, by phone for example. If you lose it, nobody can get the files back."] },
      { h: "Why it sometimes isn’t smaller", p: ["Photos, videos, music and most documents are compressed already. A ZIP of them is handy, but about as large as they are. FlowZip only bundles those, which is faster."] },
    ],
    asked: [
      ["Can I make a ZIP from a whole folder?", "Yes. Drop the folder on FlowZip’s window. Everything in it goes in, with its folders."],
      ["How large can a ZIP be?", "Larger than you will need. FlowZip also makes ZIPs over 4 GB, which all current systems can open."],
      ["Should I use ZIP, RAR or 7z?", "ZIP, if others should open it without extra software. A 7z is often smaller, but not everyone can open it."],
    ],
  },
  {
    slug: "extract-zip-while-downloading",
    name: "Extract a ZIP while it downloads",
    title: "Extract a ZIP while it is still downloading",
    description: "Large ZIP, little disk space? FlowZip extracts it as it downloads and never saves the archive, so you need room for the files only. How it works and where its limits are.",
    h1: "Extract a ZIP while it downloads",
    lead: "Normally a 50 GB ZIP needs its own 50 GB first, and then room for its files as well. FlowZip writes only the files.",
    parts: [
      { h: "How to do it", steps: ["Copy the link of the ZIP.", "Paste it into FlowZip. It shows what is inside before anything is downloaded.", "Untick what you don’t need, and press Download and extract."] },
      { h: "Why that is possible", p: ["A ZIP keeps its list of files at the very end. FlowZip asks the server for that part first, so it knows where each file starts and ends. Then it fetches those parts, over several connections, and unpacks each one as it arrives. Every file is checked as it is written."] },
      { h: "What you gain", list: [
        ["Disk space", "Room for the files is enough. The ZIP itself is never on your disk."],
        ["Time", "When the download ends, the files are ready. There is no second step."],
        ["Less to download", "Take three files out of a thousand, and only those three are fetched."],
      ] },
      { h: "Where it doesn’t work", p: ["Some servers can’t send parts of a file. FlowZip then reads the ZIP from front to back: it is still extracted as it arrives, but you can’t choose files first, and a pause starts it over.", "RAR and 7z files can’t be extracted this way. FlowZip extracts them as soon as they are complete, and then deletes the archive if you like."] },
    ],
    asked: [
      ["Can I pause it?", "Yes, and quit too. It goes on where it stopped, and files that are out already aren’t downloaded again."],
      ["Does it work from the command line?", "Yes. FlowZip has a command line version for it: flowzip get, followed by the address."],
      ["Can it keep the ZIP as well?", "Yes. Choose Save the ZIP instead, and it is downloaded as it is."],
    ],
  },
  {
    slug: "download-manager",
    name: "A free download manager",
    title: "Free download manager for Windows, Mac and Linux",
    description: "FlowZip is a free, open source download manager: several connections, pause and resume, browser extension. Compared honestly with Internet Download Manager (IDM).",
    h1: "A free download manager",
    lead: "Your browser is fine for small files. For large ones, or many, a download manager saves you from starting over.",
    parts: [
      { h: "What it does for you", list: [
        ["Carries on", "Pause a download, lose the connection or restart the computer: it goes on where it stopped."],
        ["Several connections", "Large files are fetched in pieces side by side. That helps where a server limits each connection. It can’t make your internet faster than it is."],
        ["Takes over from the browser", "With the extension, downloads in Chrome, Edge, Brave, Opera, Vivaldi and Firefox go to FlowZip by themselves."],
        ["Lists a whole page", "See every file a page links to, and download the ones you choose together."],
        ["Tidies up", "Videos, music and documents each go into a folder of their own."],
      ] },
      { h: "FlowZip and Internet Download Manager", table: { head: ["", "FlowZip", "IDM"], rows: [
        ["Price", "Free, open source", "Paid, after a 30-day trial"],
        ["Windows", "Yes", "Yes"],
        ["Mac and Linux", "Yes", "No"],
        ["Pause and resume", "Yes", "Yes"],
        ["Browser extension", "Yes, not in Chrome’s store yet", "Yes"],
        ["Torrents", "Yes", "No"],
        ["Opens and extracts archives", "Yes", "No"],
        ["Scheduler", "Yes", "Yes"],
        ["Whole video playlists", "Yes", "No"],
      ] } },
      { h: "Get started", steps: ["Download FlowZip and open it.", "Paste a link, or add the extension: Settings, Browsers, then Add to your browser.", "Choose the folder, and press Download."] },
    ],
    asked: [
      ["Does a download manager make downloads faster?", "Sometimes. It helps when the server gives each connection only so much. When your own connection is the limit, nothing can."],
      ["Can it download videos?", "Yes, from YouTube and many other sites: paste the page’s address and choose the quality, or let the extension find what the page plays, streams too. Only download videos that are yours or that you are allowed to save."],
      ["Is there a download manager for Mac?", "Yes: FlowZip runs on Macs with Apple silicon and with Intel, from macOS 11 on."],
    ],
  },
  {
    slug: "torrent-client",
    name: "A simple torrent client",
    title: "Free torrent client without ads, for Windows, Mac and Linux",
    description: "FlowZip opens magnet links and .torrent files without ads, beside your other downloads. How it compares with qBittorrent, and what to know before you use torrents.",
    h1: "A torrent client without ads",
    lead: "FlowZip opens magnet links and .torrent files in the same list as your other downloads. No ads, nothing extra to install.",
    parts: [
      { h: "How to use it", steps: ["Paste a magnet link into FlowZip, or drop a .torrent file on its window.", "See which files are in it, and untick what you don’t want.", "Press Download."] },
      { h: "FlowZip and qBittorrent", table: { head: ["", "FlowZip", "qBittorrent"], rows: [
        ["Price", "Free, open source, no ads", "Free, open source, no ads"],
        ["Magnet links and .torrent files", "Yes", "Yes"],
        ["Choose files in a torrent", "Yes", "Yes"],
        ["Share ratio and upload limit", "Yes", "Yes, in more detail"],
        ["Priorities, peers, trackers, limits", "Yes", "Yes, in more detail"],
        ["RSS feeds", "Yes", "Yes, with finer rules"],
        ["Control from another device", "Add, pause and resume", "All of it"],
        ["Search in the app", "No", "Yes"],
        ["Ordinary downloads, with a browser extension", "Yes", "No"],
        ["Plays a film while it downloads", "Yes, in its own player", "Only in another program"],
        ["Opens archives", "Yes", "No"],
      ] }, p: ["If you run many torrents at once and want every setting, qBittorrent does more. For everything else, FlowZip saves you another program."] },
      { h: "What to know about torrents", p: ["Everyone sharing the same torrent can see your IP address. FlowZip can send all of it through a SOCKS5 proxy, and never goes around the one you set.", "While you download, you also share with others. FlowZip stops once the download is done, unless you choose to give more back.", "Torrents are a way to share files, and much is meant to be shared: Linux systems, free films, public data. Copyright still applies, so only download what you are allowed to."] },
    ],
    asked: [
      ["Are torrents legal?", "The technique is. Whether a download is depends on what it is and on the law where you live."],
      ["Why does my torrent not start?", "Somebody has to be sharing it. Old torrents may have no one left. Leave it for a while, or look for a newer one."],
      ["Does it open magnet links from my browser?", "Yes. Choose FlowZip for magnet links in your system, or click them with the browser extension added: it takes them from the start."],
    ],
  },
  {
    slug: "install-apps-new-pc",
    name: "Set up a new PC",
    title: "Set up a new PC: install all your apps at once",
    description: "Tick the programs you want, from Chrome to VLC and Steam, and install them all with one button. How it works on Windows, Mac and Linux, and how it compares with Ninite.",
    h1: "Install all your apps at once",
    lead: "A new computer means a website, a download and an installer for every program. FlowZip does it with one list and one button.",
    parts: [
      { h: "How it works", steps: ["Download FlowZip and open Apps.", "Tick what you want: browsers, chat, music, games, tools for work and more.", "Press Install all, and do something else. If one fails, the others carry on."] },
      { h: "Where the programs come from", p: ["FlowZip uses the package manager for your system: winget on Windows, Homebrew on a Mac, Flatpak on Linux. They know each maker’s official installer, and check it where its maker publishes a checksum. FlowZip has no copies of its own.", "Windows may still ask for your permission for some programs. A few, such as NVIDIA’s and AMD’s drivers, can’t be installed this way: FlowZip takes you to their official page."] },
      { h: "FlowZip and Ninite", table: { head: ["", "FlowZip", "Ninite"], rows: [
        ["Price", "Free, open source", "Free for use at home"],
        ["Windows", "Yes", "Yes"],
        ["Mac and Linux", "Yes", "No"],
        ["Programs to choose from", "60", "More"],
        ["Shows what is installed and what is new", "Yes", "Updates when you run it again"],
        ["Removes programs", "Yes", "No"],
        ["Also opens archives and downloads files", "Yes", "No"],
      ] } },
      { h: "A good first hour with a new PC", steps: ["Install the system’s own updates first.", "Install FlowZip, then your programs from its Apps page.", "Make FlowZip the app for ZIP, RAR and 7z files, in Settings under Archives.", "Add its extension to your browser.", "Copy your files back, and set up a backup."] },
    ],
    asked: [
      ["Which apps can it install?", "Chrome, Firefox, Brave, Edge, VS Code, Git, Docker, Discord, Slack, Telegram, Zoom, VLC, OBS Studio, Spotify, Steam, GOG Galaxy, Notion, Obsidian, LibreOffice, 7-Zip, PowerToys, Python, Node.js, GIMP, Blender, Bitwarden, Signal and others, 60 in all. A few are only for Windows."],
      ["Does it install toolbars or other extras?", "No. It runs each program’s own installer, silently, and adds nothing."],
      ["Can it update my apps later?", "Yes. The Updates tab shows what has a newer version, and updates all of it at once."],
    ],
  },
];
