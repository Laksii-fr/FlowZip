import Link from "next/link";
import type { ReactNode } from "react";
import { MainWindow, SmallWindow } from "./AppWindow";
import { APPS } from "./apps";
import { DownloadButton, DownloadNote } from "./DownloadButton";
import { FileIcon, Icon } from "./icons";
import { Player } from "./Player";
import { latestRelease, REPO, totalDownloads } from "./release";
import { Said } from "./Said";
import { EXTENSION, Foot, Nav, Teeth } from "./Shell";
import { Data, questions, SITE, software } from "./site";
import { FIRST_OPEN } from "./systems";
import { presenting, testimonials } from "./testimonials";
import { Zipper } from "./Zipper";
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

const QUESTIONS = [
  ["Where do the apps come from?", "From their makers. FlowZip uses the package manager for your system: winget on Windows, Homebrew on a Mac and Flatpak on Linux. They know the official sources and check each download where its maker publishes a checksum. On Linux, some apps are packaged by volunteers on Flathub."],
  ["Will every app install without a question?", "Most of them. Windows may still ask for your permission, once for each app that needs it. Some programs, such as NVIDIA’s and AMD’s drivers, can’t be installed this way, so FlowZip takes you to their official page. On a Mac that includes a few more."],
  ["How do I open ZIP files with FlowZip?", "Windows lets only you choose. In FlowZip, open Settings, then Archives, and press the button there: it opens the right page of Windows’ settings. On a Mac, the same place tells you what to do in Finder."],
  ["Can it make archives too?", "Yes, ZIP and 7z. Press Create archive, or drop files and folders on the window. With a password, the files are encrypted with AES-256; FlowZip, 7-Zip and WinRAR open such a ZIP, but Windows’ own folder view doesn’t. It makes 7z files as well, and cuts either into parts. RAR files only WinRAR can make."],
  ["How can it extract a ZIP that isn’t finished?", "A ZIP keeps its list of files at the very end. FlowZip asks the server for that part first, so it knows where every file starts and ends. Then it downloads those parts and unpacks each one as it arrives. Some servers can’t send parts of a file: it still extracts as it downloads then, but a pause starts it over."],
  ["What about RAR and 7z downloads?", "They are extracted as soon as they are downloaded, and then deleted. Until then, your disk needs room for the archive and its files."],
  ["Can it delete an archive once it is extracted?", "Yes. When you open an archive of your own, tick Remove the archive once extracted. It goes, with all of its parts, only when every file in it is out. A 7z without a password is taken apart as it is read, so its room comes back while it is extracted. Settings, under Archives, can tick it for you."],
  ["Does it work with my browser?", "FlowZip has an extension for Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari. In Safari you right-click a link instead. It isn’t in the browsers’ stores yet: FlowZip’s settings have an Add to Chrome button that shows you the three steps. It also works on sites you are signed in to, and FlowZip waits by its icon so the download comes up at once."],
  ["Is there a command line version?", "Yes, for downloading and extracting ZIPs. It is under All downloads."],
  ["Which videos can it download?", "Those on YouTube and many other sites, when they are yours or you are allowed to save them: the sites’ own terms may say more. Protected ones, such as Netflix’s, can’t be downloaded."],
  ["Can I play videos and music in FlowZip?", "Yes, on Windows, Mac and Linux: press Play on a download, finished or not. It plays MP4, MKV, WebM, AVI, MOV, MP3, FLAC and WAV, goes on where you stopped, and has an equalizer and subtitles you can move, enlarge and add yourself. A right click shows everything it can do. On Linux it needs mpv, which the Debian and Fedora packages normally bring along. With the AppImage, install mpv yourself; without it, files open in your usual player."],
  ["Can I watch a video while it downloads?", "Yes, once its first part is there: from a link, from a torrent, or from a web page. Skip ahead and FlowZip downloads that part first. Some sites send a video in small pieces, one after the other; there, skipping ahead waits for the download. If your connection is slower than the video, it stops now and then to catch up."],
  ["Can I control it from my phone?", "Yes, in your own Wi-Fi. Turn it on in Settings, under App, and point your phone’s camera at the code. The page shows your downloads, takes links, and pauses and resumes them. It can’t delete or open anything."],
  ["What does it cost?", "Nothing. FlowZip is free and open source, under the GNU GPL 3. There are no ads and no account."],
];

const size = (bytes?: number) => bytes && `${(bytes / 2 ** 20).toFixed(bytes < 10 * 2 ** 20 ? 1 : 0)} MB`;

const Logos = ({ of }: { of: string[] }) => (
  <div className="logos">{of.map((name) => <img key={name} src={`/logos/${APPS.find(([n]) => n === name)![1]}`} alt="" width={34} height={34} loading="lazy" />)}</div>
);
const Tick = ({ on }: { on?: boolean }) => <i className={on ? "tick on" : "tick"}>{on && <Icon name="check" />}</i>;

/** What else it does, each with a small piece of the app. */
const DOES: [string, ReactNode, ReactNode][] = [
  ["Torrents, file by file", "Tick what you want, and say which file comes first. See peers and trackers, set limits, or share files of your own. With a SOCKS5 proxy set, all of it goes through there.",
    <ul key="" className="ticks">{["01 forest.flac", "02 forest.flac", "03 forest.flac"].map((f, i) => <li key={f}><Tick on={i < 2} />{f}<small>100 MB</small></li>)}</ul>],
  ["Picks up where it stopped", "After a pause, a restart or lost WiFi. A few servers don’t allow it; from those, a pause starts over.",
    <div key="" className="stopped"><span><b>summer-2026.zip</b><span className="bad">Connection lost</span></span><span className="progress still"><i style={{ width: "46%" }} /></span>Your 4.6 GB is kept.</div>],
  ["A new PC in one go", `Tick from ${APPS.length} well-known apps and press Install. They come from their official sources, and FlowZip shows which have an update.`,
    <Logos key="" of={["Chrome", "Firefox", "VS Code", "Discord", "Spotify", "Steam"]} />],
  ["Opens your archives", "ZIP, RAR, 7z, tar and more, also in several parts. It makes ZIP and 7z files too, with a password if you want, and gets the good files out of a damaged ZIP.",
    <div key="" className="kinds">{(["ZIP", "RAR", "7Z", "TAR", "GZ", "XZ", "ZST"] as const).map((k) => <FileIcon key={k} kind={k} />)}</div>],
  ["Videos from web pages", "One video or a whole playlist: tick the ones you want and choose the quality, or only the sound. For videos you are allowed to save.",
    <div key="" className="picks">{["1080p", "720p", "480p", "Sound only"].map((q) => <span key={q}>{q}</span>)}</div>],
  ["Downloads at the right hour", "A queue starts and stops by itself on the days you choose, with a slower speed while you work. Feeds bring what is new without you.",
    <div key="" className="picks">{["Mon to Fri", "01:00 to 07:00", "RSS and Atom"].map((q) => <span key={q}>{q}</span>)}</div>],
  ["Works from your browser", <>An extension for Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari. <a href={EXTENSION}>How to add it</a></>,
    <Logos key="" of={["Chrome", "Edge", "Brave", "Opera", "Vivaldi", "Firefox"]} />],
];

/** The logo at the size of the page: the cover opens down to the pull. */
const Opening = () => (
  <div className="opening" aria-hidden="true">
    <div className="closed" />
    <div className="opens">
      {([["wide", "0 0 1280 772", "M-30 0C10 400 400 590 640 772", "880 590 1270 400 1310 0"], ["narrow", "0 0 390 604", "M-14 0C-12 330 40 500 195 604", "350 500 402 330 404 0"]] as const).map(([name, box, left, right]) => (
        <svg key={name} className={name} viewBox={box} preserveAspectRatio="none">
          <path className="inside" d={`${left}C${right}Z`} /><path className="teeth" d={left} /><path className="teeth" d={`M${left.split(" ").slice(-2).join(" ")}C${right}`} />
        </svg>
      ))}
      <svg className="pull" viewBox="-27 -22 54 146" fill="#fff"><rect x="-27" y="-22" width="54" height="52" rx="15" /><rect x="-15" y="20" width="30" height="104" rx="15" /><rect className="hole" x="-6" y="92" width="12" height="18" rx="6" /></svg>
    </div>
  </div>
);

/** The first version that plays what is still downloading. */
const EARLY = "0.13.0";

export default async function Page() {
  const [{ version, files }, said, downloads] = await Promise.all([latestRelease(), testimonials(), totalDownloads()]);
  const early = !!version && version.localeCompare(EARLY, "en", { numeric: true }) >= 0;
  return (
    <>
      <div className="hero" id="top">
        <Opening />
        <Nav />
        <div className="hero-copy">
          <h1><span>Everything <br className="narrow" />else waits <br className="wide" />for <br className="narrow" />the second half,</span> <br />FlowZip doesn’t.</h1>
          <p className="promise">Open the ZIP while it’s still downloading.</p>
          <p>Each file is out the moment it arrives. Torrents, RAR and 7z too.</p>
          <DownloadButton />
          <a className="text-link" href="#download">All systems</a>
        </div>
        <div className="hero-foot wrap">
          {downloads ? <p className="count"><strong>{downloads.toLocaleString("en-US")}</strong> downloads</p> : <p>Free and <br />open source</p>}
          <p>{downloads ? <>Free, no ads, <br />no account</> : <>No ads, <br />no account</>}</p>
        </div>
      </div>

      <main>
        <Data of={{ "@graph": [software(version), { "@type": "WebSite", "@id": `${SITE}/#site`, url: SITE, name: "FlowZip", inLanguage: "en" }, questions(QUESTIONS)] }} />

        <section className="dark pull-it" id="try">
          <div className="wrap">
            <div className="head"><h2>Pull it open</h2><p>This is a ZIP on its way to you. Every file the zipper has passed is out and ready to use. Other apps save the whole ZIP first and unpack it after.</p></div>
            <Zipper />
          </div>
        </section>

        <section>
          <div className="wrap measured">
            <div><h2>You stop waiting for the second half</h2><p>Usually you wait for the download, then for the unzipping, while your disk holds the ZIP and its files. FlowZip does both together and never saves the ZIP: 7.2 GB of disk space here, not 12.6.</p></div>
            <div>
              <dl>
                <div><dt>FlowZip</dt><dd>54 s</dd><dd className="bars" aria-hidden="true"><i style={{ width: `${(54 / 79) * 100}%` }} /></dd></div>
                <div><dt>Download, then unzip</dt><dd>79 s</dd><dd className="bars" aria-hidden="true"><i style={{ width: `${(54 / 79) * 100}%` }} /><i style={{ width: `${(25 / 79) * 100}%` }} /></dd></div>
              </dl>
              <p className="small">Measured on a Mac: a 5.4 GB ZIP at 100 MB/s, against curl and unzip. Yours will differ with your computer and what is in the ZIP.</p>
            </div>
          </div>
        </section>

        <section className="app">
          <div className="wrap">
            <div className="head"><h2>Everything in one quiet list</h2><p>What is coming, how fast, and what is done. Paste a link and it joins the list.</p></div>
            <MainWindow /><SmallWindow />
          </div>
        </section>

        <section className="dark cinema" id="player">
          <div className="wrap">
            {!early && <p className="soon"><Link href="/patch-notes#next">Coming in 0.13</Link></p>}
            <div className="head"><h2>Press Play before it’s finished</h2><p>Watch a video while it downloads, from a link, a torrent or a web page. Skip ahead, and FlowZip fetches that part first.</p></div>
            <Player />
            <dl className="plays">
              <div><dt>Your own subtitles</dt><dd>Drop in an SRT, ASS or VTT file, or choose one of the film’s.</dd></div>
              <div><dt>Easy to read</dt><dd>Any size from 50 to 300%, in the font you choose, moved by 0.1 seconds.</dd></div>
              <div><dt>Goes on where you stopped</dt><dd>And plays the next episode by itself, with an equalizer and any speed from 0.5x to 2x.</dd></div>
              <div><dt>Most files</dt><dd>MP4, MKV, WebM, AVI, MOV, MP3, FLAC and WAV.</dd></div>
            </dl>
          </div>
        </section>

        <section className="grey" id="what">
          <div className="wrap">
            <h2>And the rest of your downloads</h2>
            <ul className="does">{DOES.map(([name, text, piece]) => <li key={name}><h3>{name}</h3><p>{text}</p><div className="piece">{piece}</div></li>)}</ul>
          </div>
        </section>

        {said && <><Teeth /><section className="amber" id="people"><div className="wrap"><Said said={said} sample={presenting} /></div></section><Teeth /></>}

        <section id="questions">
          <div className="wrap asked"><h2>Questions</h2><div>{QUESTIONS.map(([q, a]) => <details key={q}><summary>{q}<Icon name="down" /></summary><p>{a}</p></details>)}</div></div>
        </section>

        <section className="dark" id="download">
          <div className="wrap">
            <div className="head"><h2>Get FlowZip</h2><p>The first time you open it, your system asks whether you trust it, because FlowZip isn’t signed with a paid certificate yet. <a href={REPO}>All of its code is public</a>.</p></div>
            <div className="systems">
              {SYSTEMS.map(({ name, note, files: [[first, end], ...others] }) => (
                <article key={name}>
                  <h3>{name}</h3><p>{note}</p>
                  <a className="button" href={`/download/${end}`}>{first}{files[end]?.size && <span>{size(files[end].size)}</span>}</a>
                  <p className="first">{FIRST_OPEN[name]}</p>
                  {others.length > 0 && <ul>{others.map(([text, end]) => <li key={end}><a href={`/download/${end}`}>{text}<span>{size(files[end]?.size)}</span></a></li>)}</ul>}
                </article>
              ))}
            </div>
            <div className="more">
              {MORE.map((s) => <p key={s.name}><b>{s.name}</b>{s.files.map(([text, end]) => <a key={end} href={`/download/${end}`}>{text}</a>)}</p>)}
              <p>{version && <>This is version {version}: <Link href="/patch-notes">see what’s new</Link>. </>}Checksums and earlier versions are <a href={`${REPO}/releases`}>on GitHub</a>.</p>
            </div>
          </div>
        </section>
      </main>

      <Foot />
      <DownloadNote />
    </>
  );
}
