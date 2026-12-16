"use client";

import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import { Blocks } from "./Blocks";
import { DownloadButton } from "./DownloadButton";
import { Icon, Mark } from "./icons";
import { Wall } from "./Wall";

// A computer to set up, on the page. What FlowZip does there is shown, not done: the programs are
// those of its Apps page, the files and speeds are made up.
const APPS = [
  ["firefox", "Firefox", "svg", "Browser", 62], ["vscode", "VS Code", "svg", "Code editor", 98], ["git", "Git", "svg", "Version control", 68],
  ["docker", "Docker", "svg", "Runs containers", 540], ["discord", "Discord", "svg", "Voice and chat", 110], ["spotify", "Spotify", "svg", "Music", 84],
  ["vlc", "VLC", "png", "Plays any video", 44], ["obs", "OBS Studio", "png", "Records your screen", 150], ["steam", "Steam", "svg", "Games", 3],
  ["notion", "Notion", "svg", "Notes", 92], ["powertoys", "PowerToys", "png", "Tools for Windows", 290], ["obsidian", "Obsidian", "svg", "Notes as files", 88],
] as const;
const PHOTOS = [["itinerary.pdf", 3], ["tickets.pdf", 6], ["photos/beach.jpg", 9], ["photos/harbour.jpg", 12], ["photos/market.jpg", 15]] as const;
const LINKS = [
  { name: "summer-footage.zip", type: "ZIP", tint: "var(--tan)", size: 2400, speed: 310 },
  { name: "field-recording.flac", type: "FLAC", tint: "var(--green)", size: 390, speed: 96 },
  { name: "keynote-2026.mp4", type: "MP4", tint: "var(--rose)", size: 1120, speed: 180 },
];
const TORRENT = { name: "linux-live.iso", type: "", tint: "var(--purple)", size: 1900, speed: 210 };

type View = "apps" | "list" | "archive" | "folder";
type Load = { id: number; name: string; type: string; tint: string; size: number; speed: number; done: number; paused: boolean; torrent: boolean };
type State = {
  view: View;
  open: boolean;
  ticked: string[];
  /** What is being installed, in order; the first is under way. */
  queue: string[];
  part: number;
  installed: string[];
  loads: Load[];
  photos: string[];
  /** The archive's: null before, then 0 to 1. */
  extracted: number | null;
  folder: string[] | null;
};
type Act =
  | { is: "tick"; ms: number }
  | { is: "show"; view: View } | { is: "open"; on: boolean }
  | { is: "choose"; id: string } | { is: "install" }
  | { is: "add"; torrent: boolean } | { is: "pause"; id: number } | { is: "drop"; id: number }
  | { is: "photo"; name: string } | { is: "extract" } | { is: "again" };

const NEW: State = { view: "apps", open: true, ticked: APPS.map((a) => a[0]), queue: [], part: 0, installed: [], loads: [], photos: PHOTOS.map((p) => p[0]), extracted: null, folder: null };

function next(s: State, a: Act): State {
  switch (a.is) {
    case "tick": {
      const n = { ...s };
      if (s.queue.length) {
        n.part = s.part + a.ms / 620;
        if (n.part >= 1) { n.installed = [...s.installed, s.queue[0]]; n.queue = s.queue.slice(1); n.part = 0; }
      }
      n.loads = s.loads.map((l) => (l.paused || l.done >= l.size ? l : { ...l, done: Math.min(l.size, l.done + (l.speed * a.ms) / 1000) }));
      if (s.extracted != null && s.extracted < 1) {
        n.extracted = Math.min(1, s.extracted + a.ms / 1100);
        if (n.extracted === 1) n.folder = s.photos;
      }
      return n;
    }
    case "show": return { ...s, view: a.view, open: true };
    case "open": return { ...s, open: a.on };
    case "choose": return { ...s, ticked: s.ticked.includes(a.id) ? s.ticked.filter((t) => t !== a.id) : [...s.ticked, a.id] };
    case "install": return { ...s, view: "apps", open: true, queue: [...s.queue, ...APPS.map((x) => x[0]).filter((id) => s.ticked.includes(id) && !s.installed.includes(id) && !s.queue.includes(id))] };
    case "add": {
      const from = a.torrent ? TORRENT : LINKS[s.loads.filter((l) => !l.torrent).length % LINKS.length];
      return { ...s, view: "list", open: true, loads: [{ ...from, id: Math.max(0, ...s.loads.map((l) => l.id)) + 1, done: 0, paused: false, torrent: a.torrent }, ...s.loads].slice(0, 6) };
    }
    case "pause": return { ...s, loads: s.loads.map((l) => (l.id === a.id ? { ...l, paused: !l.paused } : l)) };
    case "drop": return { ...s, loads: s.loads.filter((l) => l.id !== a.id) };
    case "photo": return { ...s, photos: PHOTOS.map((p) => p[0]).filter((n) => (n === a.name ? !s.photos.includes(n) : s.photos.includes(n))) };
    case "extract": return s.photos.length ? { ...s, extracted: 0, folder: null } : s;
    case "again": return NEW;
  }
}

const mb = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(2)} GB` : `${Math.round(n)} MB`);
const logo = (id: string) => { const a = APPS.find((x) => x[0] === id)!; return `/logos/${a[0]}.${a[2]}`; };
/** A torrent's pieces come in any order, a file's over several connections. */
const partsOf = (l: Load): [number, number][] => {
  const p = l.done / l.size;
  const starts = l.torrent ? [0.04, 0.17, 0.29, 0.46, 0.58, 0.71, 0.87, 1.04] : l.type === "ZIP" ? [0, 1] : [0, 0.25, 0.5, 0.75, 1];
  return p >= 1 ? [[0, 1]] : starts.slice(0, -1).map((from, i) => [from, Math.min(1, from + (starts[i + 1] - from) * p)]);
};

export function Desk() {
  const [s, act] = useReducer(next, NEW);
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const [hint, setHint] = useState<string | null>(null);
  const [bursts, setBursts] = useState<{ id: number; x: number; y: number }[]>([]);
  const desk = useRef<HTMLDivElement>(null), win = useRef<HTMLDivElement>(null);

  const busy = s.queue.length > 0 || s.loads.some((l) => !l.paused && l.done < l.size) || (s.extracted != null && s.extracted < 1);
  useEffect(() => {
    if (!busy) return;
    let last = performance.now();
    const t = setInterval(() => { const now = performance.now(); act({ is: "tick", ms: Math.min(200, now - last) }); last = now; }, 60);
    return () => clearInterval(t);
  }, [busy]);

  // What lands on the desktop lights the wall up around it.
  const landed = useCallback((el: HTMLElement | null) => {
    if (!el || !desk.current) return;
    const a = el.getBoundingClientRect(), d = desk.current.getBoundingClientRect();
    setBursts((b) => [...b.slice(-5), { id: (b.at(-1)?.id ?? 0) + 1, x: a.x - d.x + a.width / 2, y: a.y - d.y + a.height / 2 }]);
  }, []);

  /** The window is moved by its upper edge. */
  const grab = (e: React.PointerEvent<HTMLElement>) => {
    if ((e.target as Element).closest("button, input") || !win.current || !desk.current || desk.current.clientWidth < 860) return;
    const w = win.current.getBoundingClientRect(), d = desk.current.getBoundingClientRect(), dx = e.clientX - w.x, dy = e.clientY - w.y, bar = e.currentTarget;
    bar.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => setAt({ x: Math.max(0, Math.min(d.width - w.width, m.clientX - d.x - dx)), y: Math.max(0, Math.min(d.height - w.height - 46, m.clientY - d.y - dy)) });
    const up = () => { bar.removeEventListener("pointermove", move); bar.removeEventListener("pointerup", up); bar.removeEventListener("pointercancel", up); };
    bar.addEventListener("pointermove", move);
    bar.addEventListener("pointerup", up);
    bar.addEventListener("pointercancel", up);
  };

  /** Opened by two clicks, as on a desktop; by one tap, or a key, where there is no mouse. */
  const opens = (name: string, open: () => void) => ({
    onDoubleClick: () => { setHint(null); open(); },
    onClick: (e: React.MouseEvent) => {
      const mouse = (e.nativeEvent as PointerEvent).pointerType === "mouse" && e.detail > 0;
      if (mouse) setHint(name);
      else open();
    },
  });

  const free = APPS.filter((a) => s.ticked.includes(a[0]) && !s.installed.includes(a[0]) && !s.queue.includes(a[0]));
  const steps = [
    { name: "Install the apps", done: s.installed.length > 0 && !s.queue.length, go: () => act({ is: "install" }) },
    { name: "Open the ZIP", done: !!s.folder, go: () => act({ is: "show", view: "archive" }) },
    { name: "Download a file", done: s.loads.some((l) => !l.torrent && l.done >= l.size), go: () => act({ is: "add", torrent: false }) },
    { name: "Add a torrent", done: s.loads.some((l) => l.torrent && l.done >= l.size), go: () => act({ is: "add", torrent: true }) },
  ];
  const all = steps.every((x) => x.done);
  const down = s.loads.reduce((n, l) => n + (l.paused || l.done >= l.size ? 0 : l.speed), 0);

  return (
    <div className="play" id="try">
      <div className="steps">
        <p>{all ? "That PC is ready. Now yours." : "This PC is new. Set it up:"}</p>
        {all
          ? <><DownloadButton /><button className="button" onClick={() => { act({ is: "again" }); setAt(null); }}><Icon name="replay" />Start over</button></>
          : <ol>{steps.map((x) => <li key={x.name}><button className={x.done ? "step done" : "step"} onClick={x.go} disabled={x.done}><i>{x.done && <Icon name="check" />}</i>{x.name}</button></li>)}</ol>}
      </div>

      <div className="desk" ref={desk}>
        <Wall bursts={bursts} />
        <ul className="shortcuts" aria-label="On the desktop">
          <li>
            <button {...opens("zip", () => act({ is: "show", view: "archive" }))} className={hint === "zip" ? "on" : ""}>
              <span className="doc"><b>ZIP</b></span>Holiday Photos.zip
              {hint === "zip" && <em role="status">Double-click to open</em>}
            </button>
          </li>
          {s.folder && (
            <li ref={landed} className="lands">
              <button {...opens("folder", () => act({ is: "show", view: "folder" }))} className={hint === "folder" ? "on" : ""}>
                <span className="doc folder" />Holiday Photos
                {hint === "folder" && <em role="status">Double-click to open</em>}
              </button>
            </li>
          )}
          {s.installed.map((id) => (
            // eslint-disable-next-line @next/next/no-img-element
            <li key={id} ref={landed} className="lands"><span className="app"><img src={logo(id)} alt="" width={40} height={40} />{APPS.find((a) => a[0] === id)![1]}</span></li>
          ))}
        </ul>

        {s.open && (
          <section className="win" ref={win} aria-label="FlowZip, to try" style={at ? { left: at.x, top: at.y, right: "auto" } : undefined}>
            <header onPointerDown={grab}>
              <Mark />
              <nav aria-label="FlowZip’s pages">
                {([["apps", "Apps"], ["list", "Downloads"], ["archive", "Archive"]] as const).map(([v, name]) => (
                  <button key={v} aria-pressed={s.view === v || (v === "archive" && s.view === "folder")} onClick={() => act({ is: "show", view: v })}>{name}{v === "list" && s.loads.length > 0 && <span>{s.loads.length}</span>}</button>
                ))}
              </nav>
              <button className="x" onClick={() => act({ is: "open", on: false })} aria-label="Close the window"><Icon name="close" /></button>
            </header>

            {s.view === "apps" && <>
              <ul className="rows">
                {APPS.map(([id, name, , about, size]) => {
                  const has = s.installed.includes(id), place = s.queue.indexOf(id);
                  return (
                    <li key={id}>
                      <label>
                        <input type="checkbox" checked={s.ticked.includes(id)} disabled={has || place >= 0} onChange={() => act({ is: "choose", id })} />
                        {/* eslint-disable-next-line @next/next/no-img-element */}
                        <img src={logo(id)} alt="" width={26} height={26} />
                        <span className="name"><b>{name}</b>{place === 0 ? <Blocks parts={[[0, s.part]]} tint="var(--blue)" /> : <small>{about}</small>}</span>
                        <span className={has ? "state good" : "state"}>{has ? "Installed" : place === 0 ? "Installing" : place > 0 ? "Waiting" : mb(size)}</span>
                      </label>
                    </li>
                  );
                })}
              </ul>
              <footer>
                <p aria-live="polite">{s.queue.length ? `Installing ${APPS.find((a) => a[0] === s.queue[0])![1]}, ${s.queue.length - 1} more to go` : free.length ? `${free.length} ${free.length === 1 ? "app" : "apps"} chosen` : s.installed.length ? `${s.installed.length} installed` : "Choose some apps"}</p>
                <button className="button blue" disabled={!free.length || s.queue.length > 0} onClick={() => act({ is: "install" })}>{free.length > 1 ? `Install all ${free.length}` : "Install"}</button>
              </footer>
            </>}

            {s.view === "list" && <>
              <div className="paste">
                <button className="button go" onClick={() => act({ is: "add", torrent: false })}><Icon name="plus" />Paste a link</button>
                <button className="button" onClick={() => act({ is: "add", torrent: true })}><Icon name="magnet" />Paste a magnet link</button>
              </div>
              <ul className="rows loads">
                {s.loads.map((l) => {
                  const done = l.done >= l.size;
                  return (
                    <li key={l.id}>
                      <span className="type" style={{ background: l.tint }}>{l.type || <Icon name="magnet" />}</span>
                      <span className="name"><b>{l.name}</b><small>{done ? `${mb(l.size)}${l.type === "ZIP" ? ", extracted" : ""}` : `${l.paused ? "Paused, " : l.type === "ZIP" ? "Extracting, " : ""}${mb(l.done)} of ${mb(l.size)}`}</small>{!done && <Blocks parts={partsOf(l)} tint={l.tint} />}</span>
                      <span className={done ? "state good" : "state"}>{done ? "Finished" : l.paused ? "" : `${l.speed} MB/s`}</span>
                      {!done && <button className="x" onClick={() => act({ is: "pause", id: l.id })} aria-label={`${l.paused ? "Resume" : "Pause"} ${l.name}`}><Icon name={l.paused ? "play" : "pause"} /></button>}
                      <button className="x" onClick={() => act({ is: "drop", id: l.id })} aria-label={`Remove ${l.name}`}><Icon name="close" /></button>
                    </li>
                  );
                })}
                {!s.loads.length && <li className="empty">Nothing here yet. Paste a link above.</li>}
              </ul>
              <footer><p>{down ? `${down} MB/s` : "Nothing is downloading"}</p></footer>
            </>}

            {s.view === "archive" && <>
              <ul className="rows files">
                {PHOTOS.map(([name, size]) => <li key={name}><label><input type="checkbox" checked={s.photos.includes(name)} disabled={s.extracted != null && s.extracted < 1} onChange={() => act({ is: "photo", name })} /><span className="name">{name}</span><span className="state">{size} MB</span></label></li>)}
              </ul>
              {s.extracted != null && s.extracted < 1 && <div className="going"><Blocks parts={[[0, s.extracted]]} tint="var(--tan)" /></div>}
              <footer>
                <p aria-live="polite">{s.folder ? "Extracted to a folder on the desktop" : `${s.photos.length} of ${PHOTOS.length} files, ${PHOTOS.filter((p) => s.photos.includes(p[0])).reduce((n, p) => n + p[1], 0)} MB`}</p>
                {s.folder && <button className="button" onClick={() => act({ is: "show", view: "folder" })}>Open folder</button>}
                <button className="button blue" disabled={!s.photos.length || (s.extracted != null && s.extracted < 1)} onClick={() => act({ is: "extract" })}>{s.folder ? "Extract again" : "Extract"}</button>
              </footer>
            </>}

            {s.view === "folder" && <>
              <ul className="rows files">{(s.folder ?? []).map((name) => <li key={name}><Icon name="file" /><span className="name">{name}</span><span className="state good">{PHOTOS.find((p) => p[0] === name)![1]} MB</span></li>)}</ul>
              <footer><p>Holiday Photos, {s.folder?.length ?? 0} files. The ZIP is still there, unchanged.</p></footer>
            </>}
          </section>
        )}

        <div className="taskbar">
          <button onClick={() => act({ is: "open", on: !s.open })} aria-pressed={s.open} aria-label={s.open ? "Hide FlowZip" : "Show FlowZip"}><Mark /></button>
          {/* eslint-disable-next-line @next/next/no-img-element */}
          {s.installed.slice(0, 9).map((id) => <img key={id} src={logo(id)} alt="" width={22} height={22} />)}
          <p>A demo. Its files and speeds are made up.</p>
        </div>
      </div>
    </div>
  );
}
