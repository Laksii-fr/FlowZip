import { Icon, type IconName } from "./icons";

/** The app's icon for a kind of file, as in its list: public/files.svg is a copy of crates/flowzip-app/ui/files.svg. */
const Kind = ({ of }: { of: Row["kind"] }) => <svg className="kind" aria-hidden="true"><use href={`/files.svg#${of}`} /></svg>;

const SIDE: [IconName, string, number?][] = [["download", "All downloads", 8], ["play", "In progress", 5], ["check", "Finished", 2], ["close", "Failed", 1]];

type Row = { kind: "torrent" | "zip" | "program" | "image" | "music" | "video"; name: string; size: string; act: IconName; done?: number; left?: string; speed?: string; says?: string; bad?: boolean };
const ROWS: Row[] = [
  { kind: "torrent", name: "Open Film Archive", done: 33, left: "33%, 7 min left", speed: "6 MB/s", size: "3.6 GB", act: "pause" },
  { kind: "zip", name: "street-scenes-2026.zip", done: 39, left: "39%, 2 min left", speed: "84 MB/s", size: "18.4 GB", act: "pause" },
  { kind: "program", name: "setup-x64.exe", done: 52, left: "52%, 15 s left", speed: "21 MB/s", size: "640 MB", act: "pause" },
  { kind: "image", name: "aerial.png", says: "Waiting", size: "24 MB", act: "pause" },
  { kind: "music", name: "forest.flac", done: 36, left: "36%, paused", size: "390 MB", act: "play" },
  { kind: "zip", name: "summer-2026.zip", says: "Connection lost", bad: true, size: "10 GB", act: "retry" },
  { kind: "video", name: "opening-keynote-2026.mp4", says: "Finished yesterday", size: "812 MB", act: "folder" },
  { kind: "zip", name: "grotesk-family.zip", says: "Finished Monday", size: "48 MB", act: "folder" },
];

/** A picture of FlowZip's main window (crates/flowzip-app/ui), with made-up downloads. */
export const MainWindow = () => (
  <div className="window main-window" role="img" aria-label="FlowZip’s window: a list of downloads, each with its progress, speed and size.">
    <div className="side">
      <span className="lights"><i /><i /><i /></span>
      {SIDE.map(([icon, name, n], i) => <span key={name} className={i ? undefined : "on"}><Icon name={icon} />{name}<small>{n}</small></span>)}
      <em>Queues</em>
      <span><Icon name="list" />Tonight<small>2</small></span><span><Icon name="list" />Music</span>
      <span className="low"><Icon name="apps" />Install apps</span><span><Icon name="settings" />Settings</span>
    </div>
    <div className="list">
      <div className="bar"><span className="field">Paste a link to download</span><span className="btn go">Download</span><span className="btn">Create ZIP</span></div>
      <div className="bar"><b>All downloads</b><span className="btn thin">All types<Icon name="down" /></span><span className="field thin"><Icon name="search" />Search</span></div>
      <ul>
        {ROWS.map((r) => (
          <li key={r.name}>
            <span className="name"><Kind of={r.kind} />{r.name}</span>
            {r.done ? <span className="going"><span className={r.speed ? "progress" : "progress still"}><i style={{ width: `${r.done}%` }} /></span><small>{r.left}<span>{r.speed}</span></small></span> : <span className={r.bad ? "bad" : undefined}>{r.says}</span>}
            <span className="size">{r.size}</span><Icon name={r.act} />
          </li>
        ))}
      </ul>
      <div className="status"><span>111 MB/s</span><span>214 GB free</span></div>
    </div>
  </div>
);

/** And of the small one each download has. */
export const SmallWindow = () => (
  <div className="window small-window" role="img" aria-label="FlowZip’s small window: a ZIP at 39 percent, with 4,182 of its files ready to use.">
    <div className="in">
      <span className="what"><Kind of="zip" /><span><b>street-scenes-2026.zip</b>Extracting while it downloads</span></span>
      <span className="ends"><strong>39%</strong><span className="ink">2 minutes left</span></span>
      <span className="progress"><i style={{ width: "39%" }} /></span>
      <span className="ends"><span>7.1 of 18.4 GB</span><span>84 MB/s</span></span>
      <span className="ends ink"><span>4,182 files ready to use</span><span className="link">Open folder</span></span>
    </div>
    <div className="low"><span>Cancel</span><span className="btn">Hide</span><span className="btn">Pause</span></div>
  </div>
);
