"use client";

import { type KeyboardEvent, type PointerEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { Fireworks, LENGTH, LINES } from "./Fireworks";
import "./player.css";

type Range = [from: number, to: number];

/** The film's subtitles come this much too late, in seconds. */
const LATE = 0.8;
/** The moment shown while it stands still: all of them burn, and the subtitles are still at three. */
const STILL = 8.5;
/** The film is still downloading: what is there at the start, in seconds of it, and how much comes in a second. */
const THERE: Range[] = [[0, 2.5]], RATE = 1.5;
const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2];
const FONTS = [["As the subtitles have it", "inherit"], ["Georgia", "Georgia, serif"], ["Trebuchet MS", "'Trebuchet MS', sans-serif"], ["Courier New", "'Courier New', monospace"]];

const tenths = (n: number) => Math.round(n * 10) / 10;
const clock = (s: number) => `0:${String(Math.floor(s)).padStart(2, "0")}`;

/** What is there once `more` seconds of the film came: from where it is watched on, then what was left out before. */
function grow(there: Range[], t: number, more: number): Range[] {
  const gap = (from: number) => there.reduce((at, [a, b]) => (a <= at && at < b ? b : at), from);
  const after = gap(t), from = after < LENGTH ? after : gap(0);
  if (from >= LENGTH) return there;
  const all = [...there, [from, Math.min(LENGTH, from + more)] as Range].sort((a, b) => a[0] - b[0]);
  return all.reduce<Range[]>((out, [a, b]) => {
    const last = out.at(-1);
    return last && a <= last[1] ? [...out.slice(0, -1), [last[0], Math.max(last[1], b)]] : [...out, [a, b]];
  }, []);
}

/** The app's own signs (crates/flowzip-app/ui, the player). */
const SIGNS: Record<string, ReactNode> = {
  play: <path d="M8 5.2v13.6a1 1 0 0 0 1.5.86l11-6.8a1 1 0 0 0 0-1.72l-11-6.8A1 1 0 0 0 8 5.2z" fill="currentColor" stroke="none" />,
  pause: <><rect x="6" y="4.5" width="4.4" height="15" rx="1.4" fill="currentColor" stroke="none" /><rect x="13.6" y="4.5" width="4.4" height="15" rx="1.4" fill="currentColor" stroke="none" /></>,
  back: <><path d="M14 5.5A9.5 9.5 0 1 1 5.77 10.25" /><path d="M14.6 1.9v7.2L9 5.5z" fill="currentColor" strokeWidth="1" /></>,
  forward: <><path d="M14 5.5A9.5 9.5 0 1 0 22.23 10.25" /><path d="M13.4 1.9v7.2L19 5.5z" fill="currentColor" strokeWidth="1" /></>,
  tracks: <><rect x="3" y="5" width="18" height="14" rx="3" /><path d="M7 14.5h5M15 14.5h2M7 11h2M12 11h5" /></>,
  speed: <path d="M4.5 17a9 9 0 1 1 15 0M12 14l4-5" />,
};
const Sign = ({ name }: { name: string }) => {
  const ten = name === "back" || name === "forward";
  return <svg viewBox={ten ? "0 0 28 28" : "0 0 24 24"} aria-hidden="true">{SIGNS[name]}{ten && <text x="14" y="18.1" textAnchor="middle" fontSize="8.6" fontWeight="700" fill="currentColor" stroke="none">10</text>}</svg>;
};

/** A button that goes on while it is held, as in the app. */
function Held({ run, children, ...rest }: { run: () => void; children: ReactNode; className?: string; "aria-label"?: string }) {
  const again = useRef<ReturnType<typeof setTimeout>>(undefined), latest = useRef(run), ran = useRef(false);
  useEffect(() => { latest.current = run; });
  useEffect(() => () => clearTimeout(again.current), []);
  const stop = () => clearTimeout(again.current);
  const go = (wait: number) => { again.current = setTimeout(() => { ran.current = true; latest.current(); go(110); }, wait); };
  return (
    <button type="button" {...rest} onPointerDown={() => { stop(); ran.current = false; go(450); }} onPointerUp={stop} onPointerLeave={stop} onPointerCancel={stop} onContextMenu={(e) => e.preventDefault()} onClick={() => { if (!ran.current) run(); ran.current = false; }}>{children}</button>
  );
}

/** FlowZip's player, small and without sound: a film that is still downloading, and comes first where it is
 * watched, whose subtitles come too late, for the visitor to put right.
 * It plays only while it is in view, and stands still for those who asked for less motion, until they press play. */
export function Player() {
  const root = useRef<HTMLDivElement>(null), stage = useRef<HTMLDivElement>(null);
  const [{ t, there }, setFilm] = useState<{ t: number; there: Range[] }>({ t: STILL, there: [[0, STILL + 4]] });
  const setT = (to: (t: number) => number) => setFilm((f) => ({ ...f, t: to(f.t) }));
  const [playing, setPlaying] = useState(false);
  const [inView, setInView] = useState(false);
  const [speed, setSpeed] = useState(1);
  const [shift, setShift] = useState(0);
  const [subs, setSubs] = useState(true);
  const [scale, setScale] = useState(1);
  const [font, setFont] = useState(FONTS[0][1]);
  const [menu, setMenu] = useState<"tracks" | "speed" | null>(null);
  // The bar goes away when nobody has moved for a while, and `woken` counts the moves.
  const [idle, setIdle] = useState(false);
  const [woken, setWoken] = useState(0);
  const wake = () => { setIdle(false); setWoken((n) => n + 1); };

  useEffect(() => {
    const seen = new IntersectionObserver(([e]) => setInView(e.isIntersecting), { threshold: 0.35 });
    seen.observe(stage.current!);
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) { setFilm({ t: 0, there: THERE }); setPlaying(true); }
    return () => seen.disconnect();
  }, []);

  const running = playing && inView;
  useEffect(() => {
    if (!running) return;
    let last = performance.now(), frame = requestAnimationFrame(function step(now) {
      // A long gap is a tab put away.
      const by = Math.min(0.1, Math.max(0, now - last) / 1000);
      last = now;
      setFilm(({ t, there }) => {
        const now = grow(there, t, by * RATE), to = t + by * speed;
        // Seen to its end, it is downloaded anew.
        if (to >= LENGTH) return { t: 0, there: THERE };
        // It waits for what isn't there yet.
        return { t: now.some(([a, b]) => a <= t && to <= b) ? to : t, there: now };
      });
      frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  }, [running, speed]);

  useEffect(() => {
    if (!running || menu) return;
    const timer = setTimeout(() => { if (!stage.current!.querySelector(":focus-visible")) setIdle(true); }, 2600);
    return () => clearTimeout(timer);
  }, [running, menu, woken]);

  const off = tenths(LATE + shift), fits = off === 0;
  const move = (by: number) => setShift((s) => Math.max(-2, Math.min(2, tenths(s + by))));
  const size = (by: number) => setScale((s) => Math.max(0.5, Math.min(3, tenths(s + by))));
  const skip = (by: number) => setT((t) => Math.max(0, Math.min(LENGTH - 0.1, t + by)));
  const toggle = () => { setPlaying((p) => !p); setMenu(null); };
  const line = subs ? LINES.find(([from, to]) => t - off >= from && t - off < to)?.[2] : undefined;
  const got = Math.floor((there.reduce((sum, [a, b]) => sum + b - a, 0) / LENGTH) * 100);
  const waits = running && !there.some(([a, b]) => a <= t && t + 0.1 < b) && t < LENGTH - 0.2;
  const parts = there.map(([a, b]) => [a, b].map((s) => `${(s / LENGTH) * 100}%`)).map(([a, b]) => `transparent ${a}, #ffffff66 ${a} ${b}, transparent ${b}`).join(", ");
  const hidden = idle && running && !menu;

  // Only reached while something in here has the focus: the page keeps its keys otherwise.
  const key = (e: KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey || e.target instanceof HTMLSelectElement) return;
    const on = e.target as HTMLElement, range = on instanceof HTMLInputElement;
    const run = { g: () => move(-0.1), h: () => move(0.1), " ": on instanceof HTMLButtonElement ? null : toggle, ArrowLeft: range ? null : () => skip(-10), ArrowRight: range ? null : () => skip(10), Escape: menu && (() => setMenu(null)) }[e.key.length === 1 ? e.key.toLowerCase() : e.key];
    if (!run) return;
    e.preventDefault();
    run();
    wake();
  };
  // With a finger, the first tap brings the bar back and only the next one stops the film.
  const awake = useRef(true);
  const press = (e: PointerEvent) => { awake.current = !hidden || e.pointerType === "mouse"; wake(); };
  const tap = () => { if (menu) setMenu(null); else if (awake.current) toggle(); };
  const open = (what: "tracks" | "speed") => { setMenu(menu === what ? null : what); wake(); };

  return (
    <div className="player" ref={root} tabIndex={-1} onKeyDown={key} role="group" aria-label="FlowZip’s player, to try">
      <div className="on-its-way" aria-hidden="true">
        <b>over-the-bay.mp4</b><span className="meter"><i style={{ width: `${got}%` }} /></span><span>{got < 100 ? `${got}%` : "Finished"}</span>
      </div>
      <Fireworks t={t} />
      <div className={`stage${hidden ? " idle" : ""}${menu === "tracks" ? " choosing" : ""}`} ref={stage} onPointerMove={(e) => e.pointerType === "mouse" && wake()} onPointerDown={press} onFocus={wake}>
        <div className="film" onClick={tap} />
        <p className="film-name" aria-hidden="true">Over the bay</p>
        {waits && <p className="film-waits">Waiting for the download</p>}
        {line && <p className="subtitle" style={{ fontSize: `${scale}em`, fontFamily: font }}><span>{line}</span></p>}
        <div className="film-bar glass">
          <div>
            <button type="button" className="ten" aria-label="Back 10 seconds" onClick={() => skip(-10)}><Sign name="back" /></button>
            <button type="button" className="big" aria-label={playing ? "Pause" : "Play"} onClick={toggle}><Sign name={playing ? "pause" : "play"} /></button>
            <button type="button" className="ten" aria-label="Forward 10 seconds" onClick={() => skip(10)}><Sign name="forward" /></button>
            <button type="button" className="to-end" aria-label="Subtitles" aria-expanded={menu === "tracks"} onClick={() => open("tracks")}><Sign name="tracks" /></button>
            <button type="button" aria-label="Speed" aria-expanded={menu === "speed"} onClick={() => open("speed")}><Sign name="speed" /></button>
          </div>
          <div className="film-time"><span>{clock(t)}</span><input type="range" min={0} max={LENGTH} step={0.1} value={tenths(t)} aria-label="Position" aria-valuetext={`${Math.floor(t)} of ${LENGTH} seconds`} style={{ "--at": `${(t / LENGTH) * 100}%`, "--there": `linear-gradient(90deg, ${parts})` } as React.CSSProperties} onChange={(e) => { const to = +e.target.value; setT(() => Math.min(LENGTH - 0.1, to)); }} /><span>-{clock(Math.ceil(LENGTH - t))}</span></div>
        </div>
        {menu === "tracks" && (
          <div className="film-menu glass">
            <div className="choice" role="group" aria-label="Subtitles">{([["Off", false], ["English", true]] as const).map(([name, on]) => <button key={name} type="button" aria-pressed={subs === on} onClick={() => setSubs(on)}>{name}</button>)}</div>
            <div className="step"><span>Subtitle size</span><Held run={() => size(-0.1)}>Smaller</Held><output>{Math.round(scale * 100)}%</output><Held run={() => size(0.1)}>Larger</Held></div>
            <label className="step"><span>Subtitle font</span><select value={font} onChange={(e) => setFont(e.target.value)}>{FONTS.map(([name, value]) => <option key={name} value={value}>{name}</option>)}</select></label>
          </div>
        )}
        {menu === "speed" && <div className="film-menu thin glass" role="group" aria-label="Speed">{SPEEDS.map((s) => <button key={s} type="button" aria-pressed={s === speed} onClick={() => { setSpeed(s); setMenu(null); }}>{s}x</button>)}</div>}
      </div>

      <div className={fits ? "timing fits" : "timing"}>
        <p role="status">{fits ? "On time. That is all it takes in FlowZip, too." : off > 0 ? "The subtitles come too late. Bring them back in time." : "Now they come too early."}</p>
        <div>
          <Held run={() => { move(-0.1); wake(); }}><kbd>G</kbd>Earlier</Held>
          <output>{shift ? `${shift > 0 ? "+" : "−"}${Math.abs(shift).toFixed(1)} s` : "0.0 s"}</output>
          <Held run={() => { move(0.1); wake(); }}>Later<kbd>H</kbd></Held>
        </div>
      </div>
    </div>
  );
}
