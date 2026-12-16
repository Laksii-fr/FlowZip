import Image from "next/image";
import Link from "next/link";
import appsShot from "../public/apps.png";
import archiveShot from "../public/archive.png";
import downloadsShot from "../public/downloads.png";
import { APPS } from "./apps";
import { DownloadButton, DownloadNote } from "./DownloadButton";
import { Icon, Mark } from "./icons";
import { Race } from "./Race";
import { latestRelease, REPO } from "./release";
import { FIRST_OPEN } from "./systems";

// The first file of each is the one for most people.
const SYSTEMS = [
  { name: "Windows", note: "Windows 10 and 11", files: [["Installer", "windows-x64-setup.exe"], ["MSI", "windows-x64.msi"]] },
  { name: "Mac", note: "Apple silicon and Intel", files: [["Disk image", "macos-universal.dmg"]] },
  { name: "Linux", note: "x64", files: [["AppImage", "linux-x64.AppImage"], ["Debian, Ubuntu", "linux-x64.deb"], ["Fedora, openSUSE", "linux-x64.rpm"]] },
] as const;

const MORE = [
  { name: "Linux on ARM", files: [["AppImage", "linux-arm64.AppImage"], ["Debian, Ubuntu", "linux-arm64.deb"], ["Fedora, openSUSE", "linux-arm64.rpm"]] },
  { name: "Command line only", files: [["Windows", "cli-windows-x64.zip"], ["Mac", "cli-macos-universal.tar.gz"], ["Linux x64", "cli-linux-x64.tar.gz"], ["Linux ARM", "cli-linux-arm64.tar.gz"]] },
];

const TOOLS = [
  { href: "#apps", icon: "apps", tint: "blue", name: "App installer", text: "Tick what you need from a list of well-known programs, and install it all with one button. Update or remove it later." },
  { href: "#downloads", icon: "download", tint: "green", name: "Download manager", text: "Faster downloads over several connections. Pause them, quit, and carry on where they stopped." },
  { href: "#archives", icon: "archive", tint: "tan", name: "Archive opener", text: "Double-click a ZIP, RAR or 7z to see what is inside, and extract all of it or only some files." },
  { href: "#torrents", icon: "magnet", tint: "rose", name: "Torrent client", text: "Open magnet links and .torrent files, in the same list as your other downloads." },
] as const;

const ABILITIES = [
  ["Several connections at once", "Large files are fetched in pieces side by side. You choose how many, for each site if you like."],
  ["Pause, quit, carry on", "Downloads continue where they stopped, also after a restart."],
  ["Everything in its place", "Videos go to Video, songs to Music. Change the folders, or make categories for certain file types and sites."],
  ["From your browser", "An extension for Chrome, Edge, Firefox, Safari and more sends your downloads to FlowZip."],
  ["Set it your way", "Limit the speed, use a proxy, choose a DNS server, or decide how often a failed download is tried again."],
  ["Downloads you can trust", "Files from a ZIP are checked as they are written, and names that try to leave your folder are refused."],
];

const ARCHIVES = [
  ["Most kinds", "ZIP, RAR, 7z, tar, gz, xz, bz2 and zst, also when they are split into several parts."],
  ["Passwords", "For ZIP and 7z. A RAR with a password still needs 7-Zip installed, which is on the Apps page for Windows."],
  ["Your archive stays as it is", "FlowZip only reads it. The files go into a new folder beside it."],
];

const TORRENTS = [
  ["Take only what you want", "See the files in a torrent first, and tick the ones to download."],
  ["You decide how much to share", "FlowZip stops sharing when the download is done, unless you choose to give more back."],
  ["Never around your proxy", "Everyone sharing a torrent can see your IP address. Set a SOCKS5 proxy and FlowZip sends all of it through there."],
];

const QUESTIONS = [
  ["Where do the apps come from?", "From their makers. FlowZip uses the package manager for your system: winget on Windows, Homebrew on a Mac and Flatpak on Linux. They know the official sources and check each download where its maker publishes a checksum. On Linux, some apps are packaged by volunteers on Flathub."],
  ["Will every app install without a question?", "Most of them. Windows may still ask for your permission, once for each app that needs it. Some programs, such as NVIDIA’s and AMD’s drivers, can’t be installed this way, so FlowZip takes you to their official page. On a Mac that includes a few more."],
  ["How do I open ZIP files with FlowZip?", "Windows lets only you choose. In FlowZip, open Settings, then Archives, and press the button there: it opens the right page of Windows’ settings. On a Mac, the same place tells you what to do in Finder."],
  ["Can it make ZIP files too?", "Not yet. FlowZip opens and extracts archives. To make one, use what your system has, or install 7-Zip from the Apps page on Windows."],
  ["How can it extract a ZIP that isn’t finished?", "A ZIP keeps its list of files at the very end. FlowZip asks the server for that part first, so it knows where every file starts and ends. Then it downloads those parts and unpacks each one as it arrives. Some servers can’t send parts of a file: it still extracts as it downloads then, but a pause starts it over."],
  ["What about RAR and 7z downloads?", "They are extracted as soon as they are downloaded, and then deleted. Until then, your disk needs room for the archive and its files."],
  ["Does it work with my browser?", "FlowZip has an extension for Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari. In Safari you right-click a link instead. It isn’t in the browsers’ stores yet, so for now you install it by hand. With “Use my sign-ins” on, it also works on sites you are signed in to."],
  ["Is there a command line version?", "Yes, for downloading and extracting ZIPs. It is under All downloads."],
  ["What does it cost?", "Nothing. FlowZip is free and open source, under the GNU GPL 3. There are no ads and no account."],
];

const size = (bytes?: number) => bytes && `${(bytes / 2 ** 20).toFixed(bytes < 10 * 2 ** 20 ? 1 : 0)} MB`;

export default async function Page() {
  const { version, files } = await latestRelease();
  return (
    <>
      <header className="top">
        <div className="wrap">
          <a className="brand" href="#top"><Mark />FlowZip</a>
          <nav aria-label="Page">
            <a href="#apps">Apps</a>
            <a href="#downloads">Downloads</a>
            <a href="#archives">Archives</a>
            <a href="#torrents">Torrents</a>
            <a href="#questions">Questions</a>
            <a href={REPO}>GitHub</a>
          </nav>
          <DownloadButton short />
        </div>
      </header>

      <main id="top">
        <section className="hero">
          <div className="wrap">
            <h1>The first app for a new PC.</h1>
            <div>
              <p className="lead">Install your programs, download anything, open your archives and run your torrents. FlowZip does all four, so you don’t go looking for four apps.</p>
              <div className="actions">
                <DownloadButton />
                <a className="button large" href={REPO}>View on GitHub</a>
              </div>
              <p className="facts">{version ? `Version ${version}. ` : ""}Free and open source, for Windows, Mac and Linux. <a href="#download">All downloads</a></p>
            </div>
            <Image className="shot" src={appsShot} alt="FlowZip’s Apps page: programs by category with their logos, fifteen of them ticked, and a button that says Install all 15" priority sizes="(max-width: 640px) 180vw, (max-width: 1230px) 100vw, 1180px" />
          </div>
        </section>

        <section className="wrap section">
          <div className="say">
            <h2>One download instead of four</h2>
            <p>A new computer usually starts with a search for a download manager, an archive opener and a torrent client, then a website for every other program. Start with FlowZip and skip that.</p>
          </div>
          <ul className="tools panel">
            {TOOLS.map((t) => (
              <li key={t.href} className={t.tint}>
                <a href={t.href}><Icon name={t.icon} /><h3>{t.name}</h3></a>
                <p>{t.text}</p>
              </li>
            ))}
          </ul>
        </section>

        <section className="wrap section pick" id="apps">
          <div>
            <h2>Set everything up in one go</h2>
            <p>Tick the programs you want and press <b>Install all</b>. FlowZip installs them one after another while you do something else. If one fails, the rest carry on.</p>
            <p>Each one comes from its official source. Later, FlowZip shows which have an update and installs those too.</p>
          </div>
          <ul className="logos panel" aria-label="Programs on the Apps page">
            {APPS.map(([name, logo]) => (
              // eslint-disable-next-line @next/next/no-img-element
              <li key={name} title={name}><img src={`/logos/${logo}`} alt={name} width={36} height={36} loading="lazy" /></li>
            ))}
          </ul>
        </section>

        <section className="wrap section" id="downloads">
          <div className="say">
            <h2>Every download in one list</h2>
            <p>Paste a link to add one. Files, ZIPs and torrents sit side by side, and the unfinished ones are always at the top.</p>
          </div>
          <Image className="shot whole" src={downloadsShot} alt="FlowZip’s list of downloads: small rows with a line of blocks that fills in as each one arrives" sizes="(max-width: 640px) 180vw, (max-width: 1230px) 100vw, 1180px" />
          <dl className="abilities under">{ABILITIES.map(([name, text]) => <div key={name}><dt>{name}</dt><dd>{text}</dd></div>)}</dl>
        </section>

        <section className="wrap section">
          <div className="say">
            <h2>ZIPs are ready when the download is</h2>
            <p>Normally a ZIP is saved first and unpacked after, so for a while your disk holds both. FlowZip extracts it while it downloads, and only ever writes the files.</p>
          </div>
          <Race />
          <p className="small">Measured on a Mac with a 5.4 GB ZIP that extracts to 7.2 GB, at 100 MB/s, against curl and unzip. How much time you save depends on your connection and the ZIP.</p>
        </section>

        <section className="wrap section pick" id="archives">
          <div className="stage">
            <Image src={archiveShot} alt="The Extract archive window: the files in a ZIP with checkboxes, the folder they go to, and a button that says Extract" sizes="(max-width: 800px) 90vw, 500px" />
          </div>
          <div>
            <h2>Double-click any archive</h2>
            <p>Make FlowZip the app that opens your archives, and they open like any other file.</p>
            <dl className="points">{ARCHIVES.map(([name, text]) => <div key={name}><dt>{name}</dt><dd>{text}</dd></div>)}</dl>
          </div>
        </section>

        <section className="wrap section" id="torrents">
          <div className="say">
            <h2>Torrents, without another app</h2>
            <p>Click a magnet link, paste one, or drop a .torrent file on the window.</p>
          </div>
          <dl className="abilities">{TORRENTS.map(([name, text]) => <div key={name}><dt>{name}</dt><dd>{text}</dd></div>)}</dl>
        </section>

        <section className="wrap section questions" id="questions">
          <h2>Questions</h2>
          <div>{QUESTIONS.map(([q, a]) => <details key={q}><summary>{q}</summary><p>{a}</p></details>)}</div>
        </section>

        <section className="wrap section" id="download">
          <div className="say">
            <h2>Download FlowZip{version ? ` ${version}` : ""}</h2>
            <p>The first time you open it, your system asks whether you trust it, because FlowZip isn’t signed with a paid certificate yet. <a href={REPO}>All of its code is public.</a></p>
          </div>
          <div className="systems panel">
            {SYSTEMS.map((s) => (
              <article key={s.name}>
                <div><h3>{s.name}</h3><p>{s.note}</p></div>
                <ul>
                  {s.files.map(([name, end], i) => (
                    <li key={end}><a className={i ? "button" : "button go"} href={`/download/${end}`}><Icon name="download" />{name}<span>{size(files[end]?.size)}</span></a></li>
                  ))}
                </ul>
                <p>{FIRST_OPEN[s.name]}</p>
              </article>
            ))}
            {MORE.map((s) => (
              <div className="more" key={s.name}>
                <h3>{s.name}</h3>
                <ul>{s.files.map(([name, end]) => <li key={end}><a href={`/download/${end}`}>{name}</a></li>)}</ul>
              </div>
            ))}
          </div>
          <p className="small">Checksums and earlier versions are <a href={`${REPO}/releases`}>on GitHub</a>.</p>
        </section>
      </main>

      <footer>
        <div className="wrap">
          <a className="brand" href="#top"><Mark />FlowZip</a>
          <p>Free software under the GNU GPL 3, without any warranty. Product names and logos belong to their owners, who don’t make or endorse FlowZip.</p>
          <nav aria-label="More">
            <a href={`${REPO}/releases`}>Releases</a>
            <a href={`${REPO}/issues`}>Report a problem</a>
            <a href={`${REPO}/blob/master/extension/README.md`}>Browser extension</a>
            <Link href="/privacy">Privacy</Link>
            <a href={`${REPO}/blob/master/ATTRIBUTION.md`}>Credits</a>
          </nav>
        </div>
      </footer>
      <DownloadNote />
    </>
  );
}
