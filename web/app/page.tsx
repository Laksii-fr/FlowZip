import Link from "next/link";
import { APPS } from "./apps";
import { Desk } from "./Desk";
import { DownloadButton, DownloadNote } from "./DownloadButton";
import { Icon, Mark } from "./icons";
import { GUIDES } from "./guides";
import { Race } from "./Race";
import { Quotes } from "./Quotes";
import { latestRelease, REPO, totalDownloads } from "./release";
import { Foot } from "./Shell";
import { Data, questions, SITE, software } from "./site";
import { StarDoodle } from "./StarDoodle";
import { Rolling } from "./Rolling";
import { Swarm } from "./Swarm";
import { presenting, testimonials } from "./testimonials";
import { Write } from "./Write";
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

const ALSO = [
  ["archive", "green", "Opens most archives", "ZIP, RAR, 7z, tar, gz, xz, bz2 and zst, also in several parts. Passwords work for ZIP and 7z."],
  ["trash", "rose", "Frees the space as it goes", "Tick Remove the archive and it is gone once its files are out. A 7z gives its room back while it is extracted."],
  ["lock", "purple", "Makes ZIPs too", "Choose or drop files and folders, and lock them with AES-256 if you want."],
  ["eye", "blue", "Opens one file of many", "Look at a file inside an archive without extracting the rest. Programs have to come out before they can run."],
  ["pointer", "tan", "In Windows’ right-click menu", "Extract an archive, or make a ZIP of what you selected. On Windows 11 it is under Show more options."],
  ["globe", "green", "Works from your browser", "An extension for Chrome, Edge, Firefox, Safari and more sends downloads to FlowZip, and lists every file on a page."],
  ["video", "rose", "Gets videos from pages", "Paste a page’s address and choose the quality, or only the sound. For videos you are allowed to save."],
  ["refresh", "blue", "Keeps your apps current", "FlowZip shows which programs have an update, and installs those too. It keeps itself current the same way."],
  ["shield", "purple", "Never goes around your proxy", "Everyone sharing a torrent can see your IP address. With a SOCKS5 proxy set, all of it goes through there."],
] as const;

/** A section's small coloured label. */
const Kicker = ({ colour, children }: { colour: string; children: React.ReactNode }) => (
  <p className="kicker" style={{ "--k": `var(--${colour})` } as React.CSSProperties}>{children}</p>
);

const QUESTIONS = [
  ["Where do the apps come from?", "From their makers. FlowZip uses the package manager for your system: winget on Windows, Homebrew on a Mac and Flatpak on Linux. They know the official sources and check each download where its maker publishes a checksum. On Linux, some apps are packaged by volunteers on Flathub."],
  ["Will every app install without a question?", "Most of them. Windows may still ask for your permission, once for each app that needs it. Some programs, such as NVIDIA’s and AMD’s drivers, can’t be installed this way, so FlowZip takes you to their official page. On a Mac that includes a few more."],
  ["How do I open ZIP files with FlowZip?", "Windows lets only you choose. In FlowZip, open Settings, then Archives, and press the button there: it opens the right page of Windows’ settings. On a Mac, the same place tells you what to do in Finder."],
  ["Can it make ZIP files too?", "Yes. Press Create ZIP, or drop files and folders on the window. With a password, the files are encrypted with AES-256; FlowZip, 7-Zip and WinRAR open such a ZIP, but Windows’ own folder view doesn’t. It makes ZIPs only, not RAR or 7z."],
  ["How can it extract a ZIP that isn’t finished?", "A ZIP keeps its list of files at the very end. FlowZip asks the server for that part first, so it knows where every file starts and ends. Then it downloads those parts and unpacks each one as it arrives. Some servers can’t send parts of a file: it still extracts as it downloads then, but a pause starts it over."],
  ["What about RAR and 7z downloads?", "They are extracted as soon as they are downloaded, and then deleted. Until then, your disk needs room for the archive and its files."],
  ["Can it delete an archive once it is extracted?", "Yes. When you open an archive of your own, tick Remove the archive once extracted. It goes, with all of its parts, only when every file in it is out. A 7z without a password is taken apart as it is read, so its room comes back while it is extracted. Settings, under Archives, can tick it for you."],
  ["Does it work with my browser?", "FlowZip has an extension for Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari. In Safari you right-click a link instead. It isn’t in the browsers’ stores yet: FlowZip’s settings have an Add to Chrome button that shows you the three steps. With “Use my sign-ins” on, it also works on sites you are signed in to."],
  ["Is there a command line version?", "Yes, for downloading and extracting ZIPs. It is under All downloads."],
  ["Which videos can it download?", "Those on YouTube and many other sites, when they are yours or you are allowed to save them: the sites’ own terms may say more. Protected ones, such as Netflix’s, can’t be downloaded."],
  ["What does it cost?", "Nothing. FlowZip is free and open source, under the GNU GPL 3. There are no ads and no account."],
];

const size = (bytes?: number) => bytes && `${(bytes / 2 ** 20).toFixed(bytes < 10 * 2 ** 20 ? 1 : 0)} MB`;

export default async function Page() {
  const [{ version, files }, said, downloads] = await Promise.all([latestRelease(), testimonials(), totalDownloads()]);
  return (
    <>
      <header className="top">
        <div className="wrap">
          <a className="brand" href="#top"><Mark />FlowZip</a>
          <nav aria-label="Page">
            <a href="#try">Try it</a>
            <a href="#zips">ZIPs</a>
            <a href="#torrents">Torrents</a>
            <a href="#apps">Apps</a>
            <a href="#questions">Questions</a>
            <a href={REPO}>GitHub</a>
          </nav>
          <DownloadButton short />
        </div>
      </header>

      <main id="top">
        <Data of={{ "@graph": [software(version), { "@type": "WebSite", "@id": `${SITE}/#site`, url: SITE, name: "FlowZip", inLanguage: "en" }, questions(QUESTIONS)] }} />
        <section className="hero">
          <div className="wrap">
            <div>
              <a className="pill" href={`${REPO}/blob/master/CHANGELOG.md`}><span>New</span>Remove archives as you extract them<Icon name="right" /></a>
              <h1>The first app <em>for a new PC.</em></h1>
            </div>
            <div>
              <p className="lead">It installs your programs, downloads your files, opens and makes archives, and runs your torrents. Try it on this one.</p>
              <div className="actions">
                <DownloadButton />
                <a className="button large" href={REPO}>View on GitHub</a>
              </div>
              <div className="proof">
                {!!downloads && <p><Rolling to={downloads} /> downloads so far</p>}
                <StarDoodle />
              </div>
              <p className="facts">{version ? `Version ${version}. ` : ""}Free and open source, for Windows, Mac and Linux. <a href="#download">All downloads</a></p>
            </div>
          </div>
          <Desk />
        </section>

        <section className="wrap stats" aria-label="FlowZip in numbers" data-reveal>
          <div><b>{APPS.length}</b><span>apps to install with one button</span></div>
          <div><b>12</b><span>kinds of archive it opens</span></div>
          <div><b>0</b><span>files saved twice while a ZIP downloads</span></div>
          <div><b>0</b><span>ads, accounts or trackers</span></div>
        </section>

        <section className="wrap section" id="zips">
          <div className="say" data-reveal>
            <div><Kicker colour="green">Extract while downloading</Kicker><h2>Your ZIP is ready when the download is</h2></div>
            <p>Normally a ZIP is saved first and unpacked after, so for a while your disk holds both. FlowZip extracts it while it downloads. Set your own ZIP and connection:</p>
          </div>
          <Race />
          <p className="small">Worked out from a measurement on a Mac: a 5.4 GB ZIP at 100 MB/s, against curl and unzip. Yours will differ with your computer and what is in the ZIP.</p>
        </section>

        <section className="wrap section" id="torrents">
          <div className="say" data-reveal>
            <div><Kicker colour="purple">Torrents</Kicker><h2>Torrents come from people</h2></div>
            <p>The file arrives in pieces, from everyone who has it. If someone leaves, the others carry on. Open a magnet link or a .torrent file, and pick only the files you want.</p>
          </div>
          <Swarm />
        </section>

        <section className="wrap section pick" id="apps">
          <div data-reveal>
            <Kicker colour="blue">Install apps</Kicker>
            <h2>Get your programs from one place</h2>
            <p>Tick the programs you want and press <b>Install all</b>. They come from their official sources, one after another. If one fails, the rest carry on.</p>
            <p className="count"><b>{APPS.length}</b> programs, from browsers and games to drivers and tools for developers.</p>
          </div>
          <ul className="logos panel" aria-label="Programs on the Apps page" data-reveal>
            {APPS.map(([name, logo]) => (
              // eslint-disable-next-line @next/next/no-img-element
              <li key={name} tabIndex={0}><img src={`/logos/${logo}`} alt="" width={36} height={36} loading="lazy" /><span>{name}</span></li>
            ))}
          </ul>
        </section>

        <section className="wrap section">
          <div className="alone" data-reveal><Kicker colour="tan">And more</Kicker><h2>And it also</h2></div>
          <dl className="abilities">
            {ALSO.map(([sign, colour, name, text]) => (
              <div key={name} data-reveal style={{ "--k": `var(--${colour})` } as React.CSSProperties}>
                <span className="chip"><Icon name={sign} /></span>
                <dt>{name}</dt>
                <dd>{text}</dd>
              </div>
            ))}
          </dl>
        </section>

        <section className="wrap section">
          <div className="say" data-reveal>
            <div><Kicker colour="green">Guides</Kicker><h2>Looking for something?</h2></div>
            <p>Short guides for what people come here with, and honest comparisons with the programs they know.</p>
          </div>
          <ul className="guides" data-reveal>{GUIDES.map((g) => <li key={g.slug}><Link href={`/${g.slug}`}><h3>{g.name}</h3><p>{g.lead}</p></Link></li>)}</ul>
        </section>

        {said && (
          <section className="wrap section" id="people">
            <div className="say">
              <h2>What people say</h2>
              <div>
                <p>{presenting ? "Sample testimonials for a presentation. They were not written by users." : said.length ? "What people told us about FlowZip, in their own words." : "Nobody has written anything yet. If you use FlowZip, yours can be the first."}</p>
                <Write />
              </div>
            </div>
            {said.length > 0 && <Quotes said={said} sample={presenting} />}
          </section>
        )}

        <section className="wrap section questions" id="questions">
          <div><Kicker colour="purple">Questions</Kicker><h2>Asked often</h2></div>
          <div>{QUESTIONS.map(([q, a]) => <details key={q}><summary>{q}</summary><p>{a}</p></details>)}</div>
        </section>

        <section className="wrap section" id="download">
          <div className="say" data-reveal>
            <div><Kicker colour="green">Free for everyone</Kicker><h2>Download FlowZip{version ? ` ${version}` : ""}</h2></div>
            <p>The first time you open it, your system asks whether you trust it, because FlowZip isn’t signed with a paid certificate yet. <a href={REPO}>All of its code is public.</a></p>
          </div>
          <div className="systems panel" data-reveal>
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

      <Foot />
      <DownloadNote />
    </>
  );
}
