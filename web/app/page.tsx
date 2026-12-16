import Image from "next/image";
import Link from "next/link";
import appShot from "../public/app.png";
import panelShot from "../public/panel.png";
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

const ABILITIES = [
  ["Several connections at once", "Large files are fetched in pieces side by side, even one huge file inside a ZIP. You choose how many, for each site if you like."],
  ["Pause, quit, carry on", "Downloads continue where they stopped, also after a restart. Files that are already out of the ZIP aren’t downloaded again."],
  ["Everything in its place", "Videos go to Video, songs to Music. Change the folders, or make categories for certain file types and sites."],
  ["Every file checked", "Each file’s checksum is compared as it is written. Names that try to leave your folder are refused."],
  ["Not only ZIPs", "RAR and 7z files are extracted as soon as they are downloaded. Torrents work too, from a magnet link or a .torrent file. Any other file with a link downloads here too."],
  ["Set it your way", "Limit the speed, use a proxy, choose a DNS server, or decide how often a failed download is tried again."],
];

const QUESTIONS = [
  ["How can it open a ZIP that isn’t finished?", "A ZIP keeps its list of files at the very end. FlowZip asks the server for that part first, so it knows where every file starts and ends. Then it downloads those parts and unpacks each one as it arrives."],
  ["Does it work with every server?", "Most of them. Some servers can’t send parts of a file. FlowZip then reads the ZIP from front to back and still extracts it as it downloads, but you can’t see the list of files first, and a pause starts it over."],
  ["What about RAR and 7z?", "FlowZip downloads them and then extracts them for you. They can’t be extracted while they download, the way a ZIP can. So your disk needs room for the archive and its files until it is done, and then the archive is deleted. Some 7z files shrink as they are extracted, depending on how they were made."],
  ["And archives with a password, or in several parts?", "Not yet. They are downloaded as they are, for you to open with another app."],
  ["Does it work with my browser?", "FlowZip has an extension for Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari. It sends your downloads to FlowZip; in Safari you right-click a link instead. It isn’t in the browsers’ stores yet, so for now you install it by hand."],
  ["Can it download from sites I’m signed in to?", "Yes, with the browser extension, once you turn on “Use my sign-ins” in it."],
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
            <a href="#how">How it works</a>
            <a href="#features">Features</a>
            <a href="#questions">Questions</a>
            <a href={REPO}>GitHub</a>
          </nav>
          <DownloadButton short />
        </div>
      </header>

      <main id="top">
        <section className="hero">
          <div className="wrap">
            <h1>Skip the zip.</h1>
            <div>
              <p className="lead">FlowZip extracts ZIPs while they download. The archive never takes up space on your disk, and your files are ready the moment the download ends.</p>
              <div className="actions">
                <DownloadButton />
                <a className="button large" href={REPO}>View on GitHub</a>
              </div>
              <p className="facts">{version ? `Version ${version}. ` : ""}Free and open source. <a href="#download">All downloads</a></p>
            </div>
            <Image className="shot" src={appShot} alt="FlowZip’s window: downloads as cards, each with a wall of blocks that fills in as its bytes arrive" priority sizes="(max-width: 640px) 180vw, (max-width: 1230px) 100vw, 1180px" />
          </div>
        </section>

        <section className="wrap section">
          <div className="say">
            <h2>Room for the files, not for the ZIP too</h2>
            <p>Normally a ZIP is saved first and unpacked after, so for a while your disk holds both. FlowZip only ever writes the files.</p>
          </div>
          <Race />
          <p className="small">Measured on a Mac with a 5.4 GB ZIP that extracts to 7.2 GB, at 100 MB/s, against curl and unzip. How much time you save depends on your connection and the ZIP.</p>
        </section>

        <section className="wrap section" id="how">
          <div className="say">
            <h2>How it works</h2>
            <p>A ZIP keeps its table of contents at the very end. FlowZip reads that first, so it knows where every file is before it downloads any of them.</p>
          </div>
          <ol className="how panel">
            <li>
              <div className="bytes" aria-hidden="true"><i /><i /><i /><i /><i /><i /><i /><b>list</b></div>
              <h3>Find the list</h3>
              <p>A small request fetches the list of files from the end of the ZIP.</p>
            </li>
            <li>
              <div className="bytes" aria-hidden="true"><i className="a" /><i /><i className="b" /><i className="b" /><i /><i className="c" /><i className="c" /><b>list</b></div>
              <h3>Fetch the files</h3>
              <p>It asks for the files’ own bytes, over several connections at once.</p>
            </li>
            <li>
              <div className="bytes out" aria-hidden="true"><i className="a" /><i className="b" /><i className="b" /><i className="c" /><i className="c" /></div>
              <h3>Write them out</h3>
              <p>Each one is unpacked and checked as it arrives, then saved under its name.</p>
            </li>
          </ol>
        </section>

        <section className="wrap section pick">
          <div>
            <h2>Take only what you need</h2>
            <p>Paste a link and FlowZip shows what is inside before anything is downloaded. Tick the files you want, and only those parts of the ZIP are fetched.</p>
            <h3>Or from a terminal</h3>
            <pre tabIndex={0}><code>{`flowzip list https://example.com/photos.zip
flowzip get https://example.com/photos.zip \\
  -o ~/Pictures --only "*.png"`}</code></pre>
          </div>
          <div className="stage">
            <Image src={panelShot} alt="The Add a link panel: a ZIP’s files listed with checkboxes, some of them unticked" sizes="420px" />
          </div>
        </section>

        <section className="wrap section" id="features">
          <div className="say">
            <h2>A full download manager</h2>
            <p>Use it for everything you download, not only for ZIPs.</p>
          </div>
          <dl className="abilities">{ABILITIES.map(([name, text]) => <div key={name}><dt>{name}</dt><dd>{text}</dd></div>)}</dl>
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
          <p>Free software under the GNU GPL 3, without any warranty.</p>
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
