import Link from "next/link";
import { MainWindow, SmallWindow } from "./AppWindow";
import { APPS } from "./apps";
import { DownloadButton, DownloadNote } from "./DownloadButton";
import { Player, Showing, Strip } from "./Film";
import { FileIcon, Icon } from "./icons";
import { Picker } from "./Picker";
import { latestRelease, REPO, totalDownloads } from "./release";
import { Said } from "./Said";
import { EXTENSION, Foot, Nav, Teeth } from "./Shell";
import { Data, questions, SITE, software } from "./site";
import { presenting, testimonials } from "./testimonials";
import { ZipCard } from "./ZipCard";
import { Zipper } from "./Zipper";
import "./home.css";

/** Those most people ask first, then the others. */
const QUESTIONS = [
  ["Can I watch a video while it downloads?", "Yes, once its first part is there: from a link, from a torrent, or from a web page. Skip ahead and FlowZip downloads that part first. Some sites send a video in small pieces, one after the other; there, skipping ahead waits for the download. If your connection is slower than the video, it stops now and then to catch up."],
  ["How can it extract a ZIP that isn’t finished?", "A ZIP keeps its list of files at the very end. FlowZip asks the server for that part first, so it knows where every file starts and ends. Then it downloads those parts and unpacks each one as it arrives. Some servers can’t send parts of a file: it still extracts as it downloads then, but a pause starts it over."],
  ["Which videos can it download?", "Those on YouTube and many other sites, when they are yours or you are allowed to save them: the sites’ own terms may say more. Protected ones, such as Netflix’s, can’t be downloaded."],
  ["Does it work with my browser?", "FlowZip has an extension for Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari. In Safari you right-click a link instead. It isn’t in the browsers’ stores yet: FlowZip’s settings have an Add to Chrome button that shows you the three steps. It also works on sites you are signed in to, and FlowZip waits by its icon so the download comes up at once."],
  ["How do I open ZIP files with FlowZip?", "Windows lets only you choose. In FlowZip, open Settings, then Archives, and press the button there: it opens the right page of Windows’ settings. On a Mac, the same place tells you what to do in Finder."],
  ["Can I control it from my phone?", "Yes, in your own Wi-Fi. Turn it on in Settings, under App, and point your phone’s camera at the code. The page shows your downloads, takes links, and pauses and resumes them. It can’t delete or open anything."],
  ["What does it cost?", "Nothing. FlowZip is free and open source, under the GNU GPL 3. There are no ads and no account."],
];
const MORE = [
  ["Where do the apps come from?", "From their makers. FlowZip uses the package manager for your system: winget on Windows, Homebrew on a Mac and Flatpak on Linux. They know the official sources and check each download where its maker publishes a checksum. On Linux, some apps are packaged by volunteers on Flathub."],
  ["Will every app install without a question?", "Most of them. Windows may still ask for your permission, once for each app that needs it. Some programs, such as NVIDIA’s and AMD’s drivers, can’t be installed this way, so FlowZip takes you to their official page. On a Mac that includes a few more."],
  ["Can it make archives too?", "Yes, ZIP and 7z. Press Create archive, or drop files and folders on the window. With a password, the files are encrypted with AES-256; FlowZip, 7-Zip and WinRAR open such a ZIP, but Windows’ own folder view doesn’t. It makes 7z files as well, and cuts either into parts. RAR files only WinRAR can make."],
  ["What about RAR and 7z downloads?", "They are extracted as soon as they are downloaded, and then deleted. Until then, your disk needs room for the archive and its files."],
  ["Can it delete an archive once it is extracted?", "Yes. When you open an archive of your own, tick Remove the archive once extracted. It goes, with all of its parts, only when every file in it is out. A 7z without a password is taken apart as it is read, so its room comes back while it is extracted. Settings, under Archives, can tick it for you."],
  ["Is there a command line version?", "Yes, for downloading and extracting ZIPs. It is under All downloads."],
  ["Can I play videos and music in FlowZip?", "Yes, on Windows, Mac and Linux: press Play on a download, finished or not. It plays MP4, MKV, WebM, AVI, MOV, MP3, FLAC and WAV, goes on where you stopped, and has an equalizer and subtitles you can move, enlarge and add yourself. A right click shows everything it can do. On Linux it needs mpv, which the Debian and Fedora packages normally bring along. With the AppImage, install mpv yourself; without it, files open in your usual player."],
];
const Asked = ({ of }: { of: string[][] }) => of.map(([q, a]) => <details key={q}><summary>{q}<Icon name="down" /></summary><p>{a}</p></details>);

const Logos = ({ of }: { of: string[] }) => (
  <div className="logos">{of.map((name) => <img key={name} src={`/logos/${APPS.find(([n]) => n === name)![1]}`} alt={name} width={56} height={56} loading="lazy" />)}</div>
);

/** The pieces of a torrent, more of them there on the left: always the same ones. */
const PIECES = Array.from({ length: 140 }, (_, i) => {
  const column = i % 35, here = Math.abs(Math.sin(i * 12.9898) * 43758.5) % 1 < 0.62 - column * 0.008;
  return [here, `M${column * 20} ${Math.floor(i / 35) * 31}h17v27h-17z`] as const;
});
const pieces = (of: boolean) => PIECES.filter(([here]) => here === of).map(([, d]) => d).join("");

/** The cover, open from the side: a wide one, and one for phones, whose zipper opens downwards. */
const Opening = () => (
  <svg className="opening wide" viewBox="0 0 1440 900" preserveAspectRatio="none" aria-hidden="true">
    <path className="inside" d="M735 0C690 330 640 660 400 806C700 742 1090 846 1440 838V0Z" />
    <path className="teeth" d="M735 0C690 330 640 660 400 806" /><path className="teeth" d="M400 806C700 742 1090 846 1440 838" /><path className="teeth" d="M400 806C290 868 150 874 0 862" />
  </svg>
);
const SmallOpening = () => (
  <svg className="opening narrow" viewBox="0 0 390 560" preserveAspectRatio="none" aria-hidden="true">
    <path className="inside" d="M195 40C170 150 0 130 -14 290V560H404V290C390 130 220 150 195 40Z" />
    <path className="teeth" d="M195 40C170 150 0 130 -14 290" /><path className="teeth" d="M195 40C220 150 390 130 404 290" />
  </svg>
);
const Pull = () => <svg className="pull" viewBox="-27 -22 54 146" fill="#fff" aria-hidden="true"><rect x="-27" y="-22" width="54" height="52" rx="15" /><rect x="-15" y="20" width="30" height="104" rx="15" /><rect className="hole" x="-6" y="92" width="12" height="18" rx="6" /></svg>;

/** A number whose digits roll to their place when the page opens. */
const Rolling = ({ n }: { n: string }) => (
  <strong>
    <span className="unseen">{n}</span>
    <span className="rolling" aria-hidden="true">{[...n].map((c, i) => /\d/.test(c) ? <span key={i}><i style={{ "--to": c, "--i": i } as React.CSSProperties}>{"0123456789".split("").map((d) => <b key={d}>{d}</b>)}</i></span> : c)}</span>
  </strong>
);

/** Two lengths, FlowZip's and the usual way's, true to each other. */
const Bars = ({ ours, theirs, unit }: { ours: number; theirs: number; unit: string }) => (
  <ul className="bars">
    <li><i style={{ width: `calc((100% - 130px) * ${ours / theirs})` }} />FlowZip, {ours} {unit}</li>
    <li><i style={{ width: "calc(100% - 130px)" }} />Usual, {theirs} {unit}</li>
  </ul>
);

export default async function Page() {
  const [{ version, files }, said, downloads] = await Promise.all([latestRelease(), testimonials(), totalDownloads()]);
  const sizes = Object.fromEntries(Object.entries(files).map(([end, f]) => [end, f.size]));
  return (
    <div className="home">
      <Showing>
        <div className="cover" id="top">
          <Opening /><Pull />
          <Nav />
          <div className="wrap cover-copy">
            <h1>Press Play. <br />It’s still <br /><span>downloading.</span></h1>
            <p>FlowZip plays your videos and opens your ZIPs while the rest is still on its way. Free and open source.</p>
            <div><DownloadButton /><a href="#download">All systems</a></div>
            {downloads ? <p className="count"><Rolling n={downloads.toLocaleString("en-US")} /> downloads and counting</p> : <p className="small">No ads, no account.</p>}
          </div>
          <div className="inside-it" id="player"><SmallOpening /><Pull /><Player /><ZipCard /></div>
        </div>

        <main>
          <Data of={{ "@graph": [software(version), { "@type": "WebSite", "@id": `${SITE}/#site`, url: SITE, name: "FlowZip", inLanguage: "en" }, questions([...QUESTIONS, ...MORE])] }} />

          <section className="wrap skipping">
            <h2>Skip to the finale. It comes first.</h2>
            <p>Jump anywhere in a film and FlowZip fetches that part before the rest. From a link, a torrent or a web page.</p>
            <Strip />
          </section>

          <section className="dark" id="try">
            <Zipper><p>Pull the zipper. Every file it has passed is out and ready. The ZIP itself is never saved.</p></Zipper>
          </section>

          <section className="amber" aria-label="Time and space saved">
            <div className="wrap saved">
              <div><p className="huge">25 s</p><h2>of your life back, on one ZIP</h2><Bars ours={54} theirs={79} unit="s" /></div>
              <div><p className="huge">5.4<small> GB</small></p><h2>less disk space needed for it</h2><Bars ours={7.2} theirs={12.6} unit="GB" /></div>
              <p>Measured on a Mac: a 5.4 GB ZIP at 100 MB/s, against curl and then unzip. Yours will differ with your computer and what is in the ZIP.</p>
            </div>
          </section>

          <section className="grey" id="what">
            <div className="wrap">
              <h2>One app for the rest of it</h2>
              <div className="tiles">
                <article className="list dark"><h3>Everything in one quiet list</h3><p>What is coming, how fast, and what is done. Paste a link and it joins the list.</p><MainWindow /><SmallWindow /></article>
                <article className="subtitles dark"><h3>Subtitles, put right</h3><p>Add your own, move them by a tenth of a second, choose the size and font. It remembers where you stopped.</p><img src="/pictures/player.webp" alt="FlowZip’s player, with its panel for subtitles and sound." width={1800} height={1013} loading="lazy" /></article>
                <article className="pick"><h3>Take three files, not a thousand</h3><p>Look inside a ZIP or a torrent before you download it.</p><img src="/pictures/pick-files.webp" alt="A ZIP’s files, some of them ticked to be downloaded." width={1000} height={732} loading="lazy" /></article>
                <article className="night"><h3>Downloads while you sleep</h3><p>Queues start at the hour you choose, then shut the computer down.</p>
                  <svg viewBox="12 12 276 276" aria-hidden="true"><circle cx="150" cy="150" r="138" fill="#24272e" /><path d="M150 150L205 54.7A110 110 0 0 1 95 245.3Z" fill="#ffb938" /><path d="M150 26v14M150 260v14M26 150h14M260 150h14" stroke="#c6c9d1" strokeWidth="7" strokeLinecap="round" /><path d="M150 150L205 54.7" stroke="#fff" strokeWidth="9" strokeLinecap="round" /><circle cx="150" cy="150" r="12" fill="#fff" /></svg></article>
                <article><h3>A new PC in one go</h3><p>Tick what you need from {APPS.length} well-known apps and press Install. They come from their official sources.</p><Logos of={["Chrome", "VS Code", "Discord", "Spotify", "Steam", "Firefox", "Brave", "Opera"]} /></article>
                <article><h3>Opens almost any archive</h3><p>Makes ZIP and 7z too, and gets the good files out of a damaged ZIP.</p><div className="kinds" aria-hidden="true">{(["ZIP", "RAR", "7Z", "TAR", "GZ"] as const).map((k) => <FileIcon key={k} kind={k} />)}</div></article>
                <article className="torrents"><h3>Torrents, piece by piece</h3><p>Say which file comes first, set limits, see peers and trackers, or share files of your own.</p><svg viewBox="0 0 697 120" preserveAspectRatio="none" aria-hidden="true"><path d={pieces(false)} fill="#e0e2e8" /><path d={pieces(true)} fill="#2f66c4" /></svg></article>
                <article className="browsers dark"><h3>Straight from your browser</h3><p>An extension for Chrome, Edge, Brave, Opera, Vivaldi, Firefox and Safari. <a href={EXTENSION}>How to add it</a></p><Logos of={["Chrome", "Edge", "Brave", "Opera", "Vivaldi", "Firefox"]} /></article>
              </div>
            </div>
          </section>

          {said && <section className="wrap people" id="people"><Said said={said} sample={presenting} /></section>}

          <section className="wrap asked" id="questions">
            <div className="know dark" id="know">
              <h2>Good to know before you install</h2>
              <h3>Your system will ask if you trust it</h3><p>FlowZip isn’t signed with a paid certificate yet. <a href={REPO}>All of its code is public</a>.</p>
              <h3>The extension goes in by hand</h3><p>It isn’t in the browsers’ stores yet. A button in the settings shows you the three steps.</p>
              <h3>Linux needs mpv to play</h3><p>The .deb and .rpm normally bring it along. With the AppImage, install it yourself.</p>
              <h3>Some things still wait</h3><p>RAR and 7z come out once they are fully downloaded. A few sites send videos in small pieces, and those can’t skip ahead.</p>
            </div>
            <div>
              <h2>Questions</h2>
              <Asked of={QUESTIONS} />
              <details className="more-asked"><summary>{MORE.length} more questions<Icon name="down" /></summary><Asked of={MORE} /></details>
            </div>
          </section>

          <section className="dark get" id="download">
            <div className="wrap">
              <h2>Don’t wait for it</h2>
              <Picker sizes={sizes} />
              <p className="version">{version && <>This is version {version}: <Link href="/patch-notes">see what’s new</Link>. </>}Checksums and earlier versions are <a href={`${REPO}/releases`}>on GitHub</a>.</p>
            </div>
          </section>
        </main>
      </Showing>
      <Foot />
      <DownloadNote />
    </div>
  );
}
