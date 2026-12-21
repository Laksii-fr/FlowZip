import Link from "next/link";
import { APPS } from "./apps";
import BlurText from "./bits/BlurText/BlurText";
import CountUp from "./bits/CountUp/CountUp";
import GradientText from "./bits/GradientText";
import LightRays from "./bits/LightRays";
import LogoLoop from "./bits/LogoLoop";
import ShinyText from "./bits/ShinyText";
import SpotlightCard from "./bits/SpotlightCard";
import { Desk } from "./Desk";
import { DownloadButton, DownloadNote } from "./DownloadButton";
import { Flow } from "./Flow";
import { GUIDES } from "./guides";
import { Icon, Mark } from "./icons";
import { Quotes } from "./Quotes";
import { Race } from "./Race";
import { latestRelease, REPO, totalDownloads } from "./release";
import { Foot } from "./Shell";
import { Data, questions, SITE, software } from "./site";
import { Swarm } from "./Swarm";
import { FIRST_OPEN } from "./systems";
import { presenting, testimonials } from "./testimonials";
import { Write } from "./Write";
import "./home.css";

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
  ["globe", "green", "Works from your browser", "An extension for Chrome, Edge, Firefox, Safari and more sends downloads to FlowZip, and its window pops up at once. It lists every file on a page too."],
  ["video", "rose", "Gets videos from pages", "The extension finds the videos a page plays, streams too. Or paste a page’s address, and choose the quality or only the sound. For videos you are allowed to save."],
  ["refresh", "blue", "Keeps your apps current", "FlowZip shows which programs have an update, and installs those too. It keeps itself current the same way."],
  ["shield", "purple", "Never goes around your proxy", "Everyone sharing a torrent can see your IP address. With a SOCKS5 proxy set, all of it goes through there."],
] as const;

const QUESTIONS = [
  ["Where do the apps come from?", "From their makers. FlowZip uses the package manager for your system: winget on Windows, Homebrew on a Mac and Flatpak on Linux. They know the official sources and check each download where its maker publishes a checksum. On Linux, some apps are packaged by volunteers on Flathub."],
  ["Will every app install without a question?", "Most of them. Windows may still ask for your permission, once for each app that needs it. Some programs, such as NVIDIA’s and AMD’s drivers, can’t be installed this way, so FlowZip takes you to their official page. On a Mac that includes a few more."],
  ["How do I open ZIP files with FlowZip?", "Windows lets only you choose. In FlowZip, open Settings, then Archives, and press the button there: it opens the right page of Windows’ settings. On a Mac, the same place tells you what to do in Finder."],
  ["Can it make ZIP files too?", "Yes. Press Create ZIP, or drop files and folders on the window. With a password, the files are encrypted with AES-256; FlowZip, 7-Zip and WinRAR open such a ZIP, but Windows’ own folder view doesn’t. It makes ZIPs only, not RAR or 7z."],
  ["How can it extract a ZIP that isn’t finished?", "A ZIP keeps its list of files at the very end. FlowZip asks the server for that part first, so it knows where every file starts and ends. Then it downloads those parts and unpacks each one as it arrives. Some servers can’t send parts of a file: it still extracts as it downloads then, but a pause starts it over."],
  ["What about RAR and 7z downloads?", "They are extracted as soon as they are downloaded, and then deleted. Until then, your disk needs room for the archive and its files."],
  ["Can it delete an archive once it is extracted?", "Yes. When you open an archive of your own, tick Remove the archive once extracted. It goes, with all of its parts, only when every file in it is out. A 7z without a password is taken apart as it is read, so its room comes back while it is extracted. Settings, under Archives, can tick it for you."],
  ["Does it work with my browser?", "FlowZip has an extension for Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari. In Safari you right-click a link instead. It isn’t in the browsers’ stores yet: FlowZip’s settings have an Add to Chrome button that shows you the three steps. It also works on sites you are signed in to, and FlowZip waits by its icon so the download comes up at once."],
  ["Is there a command line version?", "Yes, for downloading and extracting ZIPs. It is under All downloads."],
  ["Which videos can it download?", "Those on YouTube and many other sites, when they are yours or you are allowed to save them: the sites’ own terms may say more. Protected ones, such as Netflix’s, can’t be downloaded."],
  ["What does it cost?", "Nothing. FlowZip is free and open source, under the GNU GPL 3. There are no ads and no account."],
];

const size = (bytes?: number) => bytes && `${(bytes / 2 ** 20).toFixed(bytes < 10 * 2 ** 20 ? 1 : 0)} MB`;

const EXTRA = ["clock", "green", "Pauses and carries on", "Downloads go over several connections at once, and pick up where they stopped."] as const;

const logos = (from: number, to: number) => APPS.slice(from, to).map(([name, logo]) => ({ src: `/logos/${logo}`, alt: name, title: name, width: 40, height: 40 }));

const STEPS = [
  ["It reads the end first", "A ZIP lists its files at the very end. FlowZip asks the server for that part first, so it knows where every file starts and stops."],
  ["It fetches the pieces", "Then it downloads those stretches over several connections. Pause it, and it carries on where it was."],
  ["Each file lands as it comes", "Every file is unpacked straight into your folder as soon as its bytes are in. Nothing is saved twice."],
];

/** A small piece of FlowZip's own interface for each feature card, in place of an icon. */
function Snip({ of }: { of: string }) {
  const body = {
    lock: <div className="row"><span className="doc-ic">ZIP</span><span className="grow">holiday-photos.zip</span><span className="tag">AES-256</span></div>,
    eye: <div className="stack"><div className="row dim"><span className="doc-ic">ZIP</span><span className="grow">project.zip</span></div><div className="row sub on"><span className="grow">report.pdf</span><span className="btn">Open</span></div></div>,
    pointer: <div className="menu"><span className="on">Extract here</span><span>Make a ZIP</span></div>,
    globe: <div className="pills">{["Chrome", "Edge", "Firefox", "Safari", "Brave"].map((b) => <span key={b}>{b}</span>)}</div>,
    video: <div className="pills seg">{["1080p", "720p", "480p", "Sound only"].map((q, i) => <span key={q} className={i ? "" : "on"}>{q}</span>)}</div>,
    refresh: <div className="row"><span className="grow">VS Code</span><span className="hint">Update ready</span><span className="btn">Update</span></div>,
    shield: <div className="field"><span>SOCKS5 proxy</span><b>127.0.0.1:1080</b></div>,
    clock: <div className="row"><span className="grow">linux-live.iso</span><span className="hint">Paused at 64%</span><span className="btn">Resume</span></div>,
  }[of];
  return <div className="snip" aria-hidden="true">{body}</div>;
}

export default async function Page() {
  const [{ version, files }, said, downloads] = await Promise.all([latestRelease(), testimonials(), totalDownloads()]);
  const half = Math.ceil(APPS.length / 2);
  const big = ALSO.filter((a) => a[0] === "archive" || a[0] === "trash");
  const rest = [...ALSO.filter((a) => a[0] !== "archive" && a[0] !== "trash"), EXTRA];
  return (
    <div className="home">
      <header className="nav">
        <a className="brand" href="#top"><Mark />FlowZip</a>
        <nav aria-label="Page">
          <a href="#how">How it works</a>
          <a href="#features">Features</a>
          <a href="#try">Try it</a>
          <a href="#questions">Questions</a>
          <a href={REPO}>GitHub</a>
        </nav>
        <DownloadButton short />
      </header>

      <main id="top">
        <Data of={{ "@graph": [software(version), { "@type": "WebSite", "@id": `${SITE}/#site`, url: SITE, name: "FlowZip", inLanguage: "en" }, questions(QUESTIONS)] }} />

        <section className="hero">
          <div className="rays" aria-hidden="true">
            <LightRays raysOrigin="top-left" raysColor="#8ccaa5" raysSpeed={0.6} lightSpread={1.1} rayLength={1.8} fadeDistance={1.2} followMouse mouseInfluence={0.05} noiseAmount={0.04} />
          </div>
          <div className="hero-copy">
            <a className="news" href={`${REPO}/blob/master/CHANGELOG.md`}>
              <span>New in {version ?? "FlowZip"}</span><ShinyText text="Remove archives as you extract them" color="#b4b4bc" shineColor="#ffffff" speed={3} /><Icon name="right" />
            </a>
            <h1>
              <BlurText text="Extract" animateBy="letters" delay={60} trigger="load" className="h1-a" />
              <span className="h1-b"><GradientText colors={["#8ccaa5", "#c4f5d8", "#7fc8c4", "#8ccaa5"]} animationSpeed={5} glow={0.35}>while</GradientText> <GradientText colors={["#8ccaa5", "#c4f5d8", "#7fc8c4", "#8ccaa5"]} animationSpeed={5} glow={0.35}>downloading.</GradientText></span>
            </h1>
            <p className="lead">Other apps save the whole ZIP, then make you wait again while it unpacks. FlowZip unpacks every file <b>the moment it arrives</b>. Your files are ready when the download ends, and the ZIP never takes up your disk.</p>
            <div className="actions">
              <DownloadButton />
              <a className="button large ghost" href="#try">Try it in your browser</a>
            </div>
            <ul className="trust">
              {!!downloads && <li><CountUp to={downloads} duration={1.6} separator="," className="trust-n" /> downloads</li>}
              <li>Free and open source</li>
              <li>Windows, Mac, Linux</li>
              <li>No ads, no account</li>
            </ul>
          </div>
          <div className="hero-show"><Flow /></div>
        </section>

        <section className="loop" aria-label="Programs it installs">
          <p>New PC? It installs <b>{APPS.length} programs</b> with one button.</p>
          <LogoLoop logos={logos(0, half)} speed={36} logoHeight={34} gap={64} fadeOut fadeOutColor="#0f0f11" pauseOnHover scaleOnHover ariaLabel="Programs on the Apps page" />
          <LogoLoop logos={logos(half, APPS.length)} speed={36} direction="right" logoHeight={34} gap={64} fadeOut fadeOutColor="#0f0f11" pauseOnHover scaleOnHover ariaLabel="More programs on the Apps page" />
        </section>

        <section className="how" id="how">
          <div className="how-side">
            <h2>Wait once,<br /><span>not twice.</span></h2>
            <p>Normally a ZIP is saved first and unpacked after, so you wait for both, and for a while your disk holds two copies. Drag the sliders and see what that costs.</p>
            <ol>
              {STEPS.map(([t, d], i) => <li key={t}><b>{i + 1}</b><div><h3>{t}</h3><p>{d}</p></div></li>)}
            </ol>
          </div>
          <div className="how-race">
            <Race />
            <p className="small">Worked out from a measurement on a Mac: a 5.4 GB ZIP at 100 MB/s, against curl and unzip. Yours will differ with your computer and what is in the ZIP.</p>
          </div>
        </section>

        <section className="numbers" aria-label="FlowZip in numbers">
          <div><CountUp to={APPS.length} className="n" /><span>apps it installs with one button</span></div>
          <div><CountUp to={12} className="n" /><span>kinds of archive it opens</span></div>
          <div><span className="n">0</span><span>files saved twice while a ZIP downloads</span></div>
          <div><span className="n">0</span><span>ads, accounts or trackers</span></div>
        </section>

        <section className="features" id="features">
          <h2>One app instead of five.</h2>
          <p className="features-lead">Download manager, archive tool, torrent client, video saver and app installer, in one small window.</p>
          <div className="bento">
            <SpotlightCard className="card torrent" spotlightColor="rgba(177, 145, 207, 0.25)">
              <div className="card-text">
                <h3>Torrents come from people</h3>
                <p>The file arrives in pieces, from everyone who has it. If someone leaves, the others carry on. Press a person to send them away.</p>
              </div>
              <Swarm />
            </SpotlightCard>
            {big.map(([sign, , name, text]) => (
              <SpotlightCard key={name} className="card tall" spotlightColor="rgba(140, 202, 165, 0.22)">
                <h3>{name}</h3>
                <p>{text}</p>
                {sign === "archive"
                  ? <ul className="formats" aria-hidden="true">{["ZIP", "RAR", "7z", "tar", "gz", "xz", "bz2", "zst", ".part2.rar", ".7z.002"].map((f) => <li key={f}>{f}</li>)}</ul>
                  : <div className="space" aria-hidden="true"><div className="a"><p>The archive</p><i><b /></i></div><div className="f"><p>Your files</p><i><b /></i></div></div>}
              </SpotlightCard>
            ))}
            {rest.map(([sign, , name, text]) => (
              <SpotlightCard key={name} className="card" spotlightColor="rgba(143, 165, 207, 0.18)">
                <Snip of={sign} />
                <h3>{name}</h3>
                <p>{text}</p>
              </SpotlightCard>
            ))}
          </div>
        </section>

        <section className="try" id="try-it">
          <div className="try-head">
            <h2>Try it on this PC.</h2>
            <p>It’s new. Install its apps, open the ZIP, download a file and add a torrent, right here in the page.</p>
          </div>
          <Desk />
        </section>

        <section className="duo">
          <div id="guides">
            <h2>Looking for something?</h2>
            <p>Short guides for what people come here with, and honest comparisons with the programs they know.</p>
            <ul className="guide-list">{GUIDES.map((g) => <li key={g.slug}><Link href={`/${g.slug}`}><h3>{g.name}</h3><p>{g.lead}</p><Icon name="right" /></Link></li>)}</ul>
          </div>
          <div className="faq" id="questions">
            <h2>Asked often</h2>
            <div>{QUESTIONS.map(([q, a]) => <details key={q}><summary>{q}</summary><p>{a}</p></details>)}</div>
          </div>
        </section>

        {said && (
          <section className="people" id="people">
            <div className="people-head">
              <h2>What people say</h2>
              <div>
                <p>{presenting ? "Sample testimonials for a presentation. They were not written by users." : said.length ? "What people told us about FlowZip, in their own words." : "Nobody has written anything yet. If you use FlowZip, yours can be the first."}</p>
                <Write />
              </div>
            </div>
            {said.length > 0 && <Quotes said={said} sample={presenting} />}
          </section>
        )}

        <section className="get" id="download">
          <div className="get-head">
            <h2>Stop waiting<br />for unzip.</h2>
            <div>
              <p>Download FlowZip{version ? ` ${version}` : ""}, free. The first time you open it, your system asks whether you trust it, because FlowZip isn’t signed with a paid certificate yet. <a href={REPO}>All of its code is public.</a></p>
              <p className="small">Checksums and earlier versions are <a href={`${REPO}/releases`}>on GitHub</a>.</p>
            </div>
          </div>
          <div className="oses">
            {SYSTEMS.map((s) => (
              <article key={s.name}>
                <h3>{s.name}</h3>
                <p className="os-note">{s.note}</p>
                <ul>
                  {s.files.map(([name, end], i) => (
                    <li key={end}><a className={i ? "button" : "button go"} href={`/download/${end}`}><Icon name="download" />{name}<span>{size(files[end]?.size)}</span></a></li>
                  ))}
                </ul>
                <p className="first">{FIRST_OPEN[s.name]}</p>
              </article>
            ))}
            <article className="more-dl">
              {MORE.map((s) => (
                <div key={s.name}><h3>{s.name}</h3><ul>{s.files.map(([name, end]) => <li key={end}><a href={`/download/${end}`}>{name}</a></li>)}</ul></div>
              ))}
            </article>
          </div>
        </section>
      </main>

      <Foot />
      <DownloadNote />
    </div>
  );
}
