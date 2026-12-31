import Link from "next/link";
import { APPS } from "./apps";
import { Icon, type IconName } from "./icons";
import { Race } from "./Race";

/** What the page says before anything else: what FlowZip is, what it is used instead of, and how much faster it is.
 * What is said of other programs is what the guides say of them (guides.ts). */

const LABELS = [["Any link goes here", "Files, torrents, pages with a video"], ["A film, playing at 74%", "No VLC needed"], ["A ZIP, already open at 39%", "No WinRAR needed"], ["A torrent, in the same list", "No uTorrent needed"]];

/** The app's window, and what its rows save one from. */
export const Shown = () => (
  <div className="wrap shown">
    <div><img src="/pictures/app.webp" alt="FlowZip’s window: a film, a ZIP and a torrent on their way, in one list." width={2240} height={1480} fetchPriority="high" /></div>
    <ul>{LABELS.map(([what, so]) => <li key={what}><b>{what}</b>{so}</li>)}</ul>
  </div>
);

const SWAPS: [sign: IconName, job: string, old: string, why: string, now: string, more: string][] = [
  ["download", "Download big files", "Internet Download Manager", "Paid, after a 30-day trial", "Paste a link, or click a download in your browser", "Pauses, resumes, and uses several connections at once."],
  ["archive", "Open RAR, ZIP and 7z", "WinRAR or 7-Zip", "WinRAR is paid. Neither has a window on the Mac.", "Open the archive, take all of it or a few files", "It makes ZIP and 7z files too."],
  ["magnet", "Download torrents", "qBittorrent or uTorrent", "One more list to look after", "Paste the magnet link and choose the files", "They sit in the same list as your other downloads."],
  ["play", "Watch what you downloaded", "VLC", "Another program to open the file with", "Press Play, even before the download is done", "Subtitles, equalizer, and it goes on where you stopped."],
  ["globe", "Save a video from a website", "A downloader website", "Often full of ads", "Paste the page’s address and choose the quality", "Or only the sound. For videos you are allowed to save."],
  ["apps", "Set up a new computer", "Ninite, or one installer after another", "Ninite is for Windows only", `Tick what you want from ${APPS.length} apps and press Install`, "They come from their official sources."],
];

export const Replaces = () => (
  <section className="wrap replaces" id="replaces">
    <h2>One app instead of six</h2>
    <p className="under">You probably have a program for each of these. FlowZip does them all, and they share one list.</p>
    {/* On a phone its rows are cards; the roles keep it a table for screen readers. */}
    <table className="swap" role="table" aria-label="What FlowZip replaces">
      <thead role="rowgroup"><tr role="row"><th role="columnheader" scope="col">You want to</th><th role="columnheader" scope="col">Instead of</th><th role="columnheader" scope="col">Use FlowZip</th></tr></thead>
      <tbody role="rowgroup">
        {SWAPS.map(([sign, job, old, why, now, more]) => (
          <tr role="row" key={job}>
            <th role="rowheader" scope="row"><Icon name={sign} />{job}</th>
            <td role="cell"><b>{old}</b><small>{why}</small></td>
            <td role="cell"><Icon name="check" /><b>{now}</b><small>{more}</small></td>
          </tr>
        ))}
      </tbody>
    </table>
  </section>
);

type Side = [value: number, says: string];
const Bars = ({ ours, usual }: { ours: Side; usual: Side }) => (
  <div>{([["FlowZip", ours, "ours"], ["Usual way", usual, "same"]] as const).map(([name, [n, says], kind]) => (
    <p className="bar" key={name}><span>{name}</span><i className={kind} style={{ "--part": n / Math.max(ours[0], usual[0]) } as React.CSSProperties} /><b>{says}</b></p>
  ))}</div>
);

/** All of it measured: marketing isn't. How, is said below them. */
const NUMBERS: [what: string, how: string, number: string, ours: Side, usual: Side][] = [
  ["Your first file", "Open it while the other 999 are on their way.", "0.3 s", [0.3, "0.3 s"], [27.9, "28 s"]],
  ["Three files out of 1,000", "FlowZip takes only those. The usual way takes the whole ZIP.", "10 MB", [10, "10 MB"], [2781, "2,781 MB"]],
  ["From a slow site", "Where a site holds each connection back, FlowZip uses eight.", "7× faster", [7.7, "8 s"], [57.2, "57 s"]],
  ["Room on your disk", "The ZIP is never saved, so you need room for your files and nothing else.", "2.8 GB less", [3.4, "3.4 GB"], [6.2, "6.2 GB"]],
];

export const Faster = () => (
  <section className="grey" id="faster">
    <div className="wrap">
      <h2>Faster, and by how much</h2>
      <p className="under">The same ZIP with 1,000 files, on the same line. One with FlowZip, one the usual way: download it, then unzip it.</p>
      <Race />
      <div className="numbers">
        {NUMBERS.map(([what, how, number, ours, usual]) => <article key={what}><h3>{what}</h3><p>{how}</p><strong>{number}</strong><Bars ours={ours} usual={usual} /></article>)}
      </div>
      <p className="how">Measured on a Mac on 31 December 2026: a 2.8 GB ZIP on a line held to 100 MB/s, against curl, which uses one connection, and then unzip. The slow site gave each connection 5 MB/s. Yours will differ. When your own line is the limit, no program can make it faster.</p>
    </div>
  </section>
);

const OTHERS = ["FlowZip", "IDM", "WinRAR", "qBittorrent"];
/** `true` is a yes, `false` a no. */
const ROWS: [what: string, ...each: (string | boolean)[]][] = [
  ["Price", "Free", "Paid, after a trial", "Paid, with a trial", "Free"],
  ["Windows, Mac and Linux", true, "Windows", "Windows, with a window", true],
  ["Takes over your browser’s downloads", true, true, false, false],
  ["Downloads torrents", true, false, false, true],
  ["Opens RAR, ZIP and 7z", true, false, true, false],
  ["Opens a ZIP while it downloads", true, false, false, false],
  ["Plays a film while it downloads", true, "Not in the app", false, "In another program"],
  ["Installs your apps on a new PC", true, false, false, false],
];

export const Compare = () => (
  <section className="wrap compare" id="compare">
    <h2>Side by side</h2>
    <div className="sideways" tabIndex={0} role="region" aria-label="FlowZip compared with other programs">
      <table>
        <thead><tr><td />{OTHERS.map((name) => <th scope="col" key={name}>{name}</th>)}</tr></thead>
        <tbody>{ROWS.map(([what, ...each]) => <tr key={what}><th scope="row">{what}</th>{each.map((it, i) => <td key={OTHERS[i]}>{it === true ? <span className="yes"><Icon name="check" />Yes</span> : it || "No"}</td>)}</tr>)}</tbody>
      </table>
    </div>
    <p className="honest"><b>Keep the others if you need them.</b> FlowZip can’t make RAR files, and opens a RAR with a password only with 7-Zip installed. qBittorrent has more settings for torrents. <Link href="/winrar-alternative">FlowZip or WinRAR?</Link> <Link href="/7-zip-alternative">FlowZip or 7-Zip?</Link></p>
  </section>
);

/** A row of the app's list, made up. `done`: how much of it is there, as a ring. */
const Row = ({ kind, name, says, act, done }: { kind: string; name: string; says: string; act: string; done?: number }) => (
  <div className="mini">
    <svg className="kind" aria-hidden="true"><use href={`/files.svg#${kind}`} /></svg>
    <span><b>{name}</b>{says}</span><i>{act}</i>
    {done && <svg className={kind === "zip" ? "ring zip" : "ring"} viewBox="0 0 40 40" aria-hidden="true"><circle cx="20" cy="20" r="17" /><circle cx="20" cy="20" r="17" pathLength="100" strokeDasharray={`${done} 100`} transform="rotate(-90 20 20)" /><path d="M15.5 14v12M24.5 14v12" /></svg>}
  </div>
);

export const HowItWorks = () => (
  <section className="wrap works" id="how">
    <h2>How it works</h2>
    <ol>
      <li><h3>Paste a link</h3><p>A file, a magnet link or a page with a video. With the extension, a click in your browser is enough.</p><div aria-hidden="true"><div className="mini field"><span>https://films.example.org/bay.mkv</span><em>Download</em></div></div></li>
      <li><h3>Use it at once</h3><p>Play the film or open the ZIP’s files while the rest is still on its way.</p><div aria-hidden="true"><Row kind="video" name="bay.mkv" says="74%, 17 s left" act="Play" done={74} /><Row kind="zip" name="holiday.zip" says="4,182 files ready" act="Open" done={39} /></div></li>
      <li><h3>Find it in its place</h3><p>Everything lands in the right folder, already unpacked. No ZIP is left to delete.</p><div aria-hidden="true"><Row kind="video" name="bay.mkv" says="In Downloads, Video" act="Play" /><Row kind="image" name="holiday" says="10,722 photos" act="Open" /></div></li>
    </ol>
  </section>
);
