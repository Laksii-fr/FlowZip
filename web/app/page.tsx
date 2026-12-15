import Image from "next/image";
import appShot from "../public/app.png";
import panelShot from "../public/panel.png";
import { DownloadButton } from "./DownloadButton";
import { Icon, Mark } from "./icons";
import { Race } from "./Race";
import { latestRelease, REPO } from "./release";

const SYSTEMS = [
  {
    name: "Windows", note: "Windows 10 and 11", colour: "blue",
    files: [["Installer", "windows-x64-setup.exe"], ["MSI", "windows-x64.msi"]],
    first: <>Windows warns about apps it doesn’t know yet. Choose <b>More info</b>, then <b>Run anyway</b>.</>,
  },
  {
    name: "Mac", note: "Apple silicon and Intel", colour: "purple",
    files: [["Disk image", "macos-universal.dmg"]],
    first: <>Open it once, then go to <b>System Settings → Privacy &amp; Security</b> and choose <b>Open Anyway</b>.</>,
  },
  {
    name: "Linux", note: "x64, and ARM on GitHub", colour: "tan",
    files: [["AppImage", "linux-x64.AppImage"], ["Debian, Ubuntu", "linux-x64.deb"], ["Fedora, openSUSE", "linux-x64.rpm"]],
    first: <>Make the AppImage executable first: <code>chmod +x FlowZip-*.AppImage</code></>,
  },
];

const ABILITIES = [
  ["Several connections at once", "Large files are fetched in pieces side by side, even one huge file inside a ZIP. You choose how many, for each site if you like."],
  ["Pause, quit, carry on", "Downloads continue where they stopped, also after a restart. Files that are already out of the ZIP aren’t downloaded again."],
  ["Everything in its place", "Videos go to Video, songs to Music. Change the folders, or make categories for certain file types and sites."],
  ["Every file checked", "Each file’s checksum is compared as it is written. Names that try to leave your folder are refused."],
  ["Not only ZIPs", "RAR and 7z files are extracted as soon as they are downloaded. Any other file with a link downloads here too."],
];

const QUESTIONS = [
  ["How can it open a ZIP that isn’t finished?", "A ZIP keeps its list of files at the very end. FlowZip asks the server for that part first, so it knows where every file starts and ends. Then it downloads those parts and unpacks each one as it arrives."],
  ["Does it work with every server?", "Most of them. Some servers can’t send parts of a file. FlowZip then reads the ZIP from front to back and still extracts it as it downloads, but you can’t see the list of files first, and a pause starts it over."],
  ["What about RAR and 7z?", "FlowZip downloads them and then extracts them for you. They can’t be extracted while they download, the way a ZIP can. So your disk needs room for the archive and its files until it is done, and then the archive is deleted. Some 7z files shrink as they are extracted, depending on how they were made."],
  ["And archives with a password, or in several parts?", "Not yet. They are downloaded as they are, for you to open with another app."],
  ["Can it download from sites I’m signed in to?", "Not yet. Downloads that need your browser’s sign-in have to wait for the browser extension, which is planned."],
  ["What does it cost?", "Nothing. FlowZip is free and open source, under the GNU GPL 3. There are no ads and no account."],
];

const size = (bytes: number) => `${(bytes / 2 ** 20).toFixed(bytes < 10 * 2 ** 20 ? 1 : 0)} MB`;

export default async function Page() {
  const { version, files } = await latestRelease();
  return (
    <>
      <header className="top">
        <div className="wrap">
          <a className="brand" href="#top"><Mark />FlowZip</a>
          <nav aria-label="Page">
            <a href="#how">How it works</a>
            <a href="#questions">Questions</a>
            <a href={REPO}>GitHub</a>
          </nav>
          <a className="button go" href="#download">Download</a>
        </div>
      </header>

      <main id="top">
        <section className="hero wrap">
          <div>
            <h1>Skip the <em>zip.</em></h1>
            <p className="lead">FlowZip extracts ZIPs while they download. The archive never takes up space on your disk, and your files are ready the moment the download ends.</p>
            <div className="actions">
              <DownloadButton files={files} />
              <a className="button large" href={REPO}>See the code</a>
            </div>
            <p className="facts">{version ? `Version ${version}. ` : ""}Free and open source, for Windows, Mac and Linux.</p>
          </div>
          <Image className="shot" src={appShot} alt="FlowZip’s window: downloads as cards, each with a wall of blocks that fills in as its bytes arrive" priority sizes="(max-width: 1100px) 100vw, 1180px" />
        </section>

        <section className="wrap section">
          <div className="say">
            <h2>You need room for the files. Not for the ZIP too.</h2>
            <p>Normally a ZIP is saved first and unpacked after, so for a while your disk holds both. FlowZip only ever writes the files.</p>
          </div>
          <Race />
          <p className="small">Measured on a Mac with a 5.4 GB ZIP that extracts to 7.2 GB, at 100 MB/s, against curl and unzip. How much time you save depends on your connection and the ZIP.</p>
        </section>

        <section className="wrap section pick">
          <div className="say">
            <h2>Take the folder you want. Leave the rest.</h2>
            <p>Paste a link and FlowZip shows what is inside before anything is downloaded. Tick the files you need, and only those parts of the ZIP are fetched.</p>
            <p>The same works from a terminal:</p>
            <pre tabIndex={0}><code>{`flowzip list https://example.com/photos.zip
flowzip get https://example.com/photos.zip \\
  -o ~/Pictures --only "*.png"`}</code></pre>
          </div>
          <Image className="shot" src={panelShot} alt="The Add a link panel: a ZIP’s files listed with checkboxes, some of them unticked" sizes="(max-width: 900px) 100vw, 520px" />
        </section>

        <section className="wrap section" id="how">
          <div className="say"><h2>It reads the last page first.</h2></div>
          <ol className="how">
            <li>
              <div className="bytes" aria-hidden="true"><i /><i /><i /><i /><i /><i /><i /><b>list</b></div>
              <h3>Find the list</h3>
              <p>A ZIP’s list of files is at its end. FlowZip fetches that small part first.</p>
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

        <section className="wrap section abilities">
          <h2>A full download manager around it.</h2>
          <dl>{ABILITIES.map(([name, text]) => <div key={name}><dt>{name}</dt><dd>{text}</dd></div>)}</dl>
        </section>

        <section className="wrap section" id="download">
          <div className="say">
            <h2>Download FlowZip{version ? ` ${version}` : ""}</h2>
            <p>The first time you open it, your system asks whether you trust it, because FlowZip isn’t signed with a paid certificate yet. <a href={REPO}>All of its code is public.</a></p>
          </div>
          <div className="systems">
            {SYSTEMS.map((s) => (
              <article className="card" key={s.name} style={{ "--c": `var(--${s.colour})` } as React.CSSProperties}>
                <div className="strip"><i /><i /><i /><span>{s.note}</span></div>
                <div className="about">
                  <h3>{s.name}</h3>
                  <ul>
                    {s.files.map(([name, end]) => (
                      <li key={end}><a href={files[end]?.url ?? `${REPO}/releases/latest`}><Icon name="download" />{name}<span>{files[end] ? size(files[end].size) : ""}</span></a></li>
                    ))}
                  </ul>
                  <p>{s.first}</p>
                </div>
              </article>
            ))}
          </div>
          <p className="small"><a href={`${REPO}/releases/latest`}>All files on GitHub</a>, with the command line, ARM versions and checksums.</p>
        </section>

        <section className="wrap section questions" id="questions">
          <h2>Questions</h2>
          <div>{QUESTIONS.map(([q, a]) => <details key={q}><summary>{q}</summary><p>{a}</p></details>)}</div>
        </section>
      </main>

      <footer>
        <div className="wrap">
          <a className="brand" href="#top"><Mark />FlowZip</a>
          <p>Free software under the GNU GPL 3, without any warranty.</p>
          <nav aria-label="More">
            <a href={`${REPO}/releases`}>Releases</a>
            <a href={`${REPO}/issues`}>Report a problem</a>
            <a href={`${REPO}/blob/master/ATTRIBUTION.md`}>Credits</a>
          </nav>
        </div>
      </footer>
    </>
  );
}
