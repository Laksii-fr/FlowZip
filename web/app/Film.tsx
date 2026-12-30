"use client";

import { createContext, type KeyboardEvent, type ReactNode, useContext, useEffect, useRef, useState } from "react";
import { Fireworks, LENGTH, LINES, reel } from "./Fireworks";
import "./film.css";

type Range = [from: number, to: number];
type Film = { t: number; there: Range[]; waits: boolean; skipped: boolean };

/** Standing still, it shows a film somebody skipped ahead in: the middle isn't there yet. */
const STILL: Film = { t: 8.5, there: [[0, 4.2], [7.4, 11]], waits: false, skipped: true };
/** What is there at the start, in seconds of the film, how much comes in a second, and how much of a
 * part has to be there before it plays. */
const START: Film = { t: 0, there: [[0, 2.5]], waits: false, skipped: false }, RATE = 1.35, ENOUGH = 1.2;
const FINALE = 7.6;

const clock = (s: number) => `0:${String(Math.floor(s)).padStart(2, "0")}`;
const share = (s: number) => `${((s / LENGTH) * 100).toFixed(2)}%`;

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

/** The film `by` seconds later. */
function later({ t, there, waits, skipped }: Film, by: number): Film {
  const now = grow(there, t, by * RATE), ahead = now.find(([a, b]) => a <= t && t < b)?.[1] ?? t;
  const wait = waits ? ahead < Math.min(LENGTH, t + ENOUGH) : ahead <= t, to = wait ? t : Math.min(ahead, t + by);
  // Seen to its end, it is downloaded anew.
  return to >= LENGTH - 0.02 ? START : { t: to, there: now, waits: wait, skipped };
}

type Shared = { film: Film; playing: boolean; toggle: () => void; seek: (to: number, play?: boolean) => void; watch: (part: Element, on: boolean) => void };
const Context = createContext<Shared>(null!);

/** The film the player and the strip of pictures below share. It plays only while one of them is in view, and
 * stands still for those who asked for less motion, until they press play. */
export function Showing({ children }: { children: ReactNode }) {
  const [film, setFilm] = useState(STILL);
  const [playing, setPlaying] = useState(false);
  const [inView, setInView] = useState(false);
  const seen = useRef(new Set<Element>());
  const watch = useRef((part: Element, on: boolean) => { seen.current[on ? "add" : "delete"](part); setInView(seen.current.size > 0); }).current;

  useEffect(() => {
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) { setFilm(START); setPlaying(true); }
  }, []);
  useEffect(() => {
    if (!playing || !inView) return;
    let last = performance.now(), frame = requestAnimationFrame(function step(now) {
      // A long gap is a tab put away.
      const by = Math.min(0.1, Math.max(0, now - last) / 1000);
      last = now;
      setFilm((f) => later(f, by));
      frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  }, [playing, inView]);

  const seek = (to: number, play = playing) => {
    setFilm((f) => {
      const t = Math.max(0, Math.min(LENGTH - 0.1, to)), here = f.there.some(([a, b]) => a <= t && t + 0.1 < b);
      return { ...f, t, waits: !here, skipped: f.skipped || !here };
    });
    setPlaying(play);
  };
  return <Context value={{ film, playing, toggle: () => setPlaying((p) => !p), seek, watch }}>{children}</Context>;
}

/** Whether a part of the page is in view, told to the film as well. */
function useSeen() {
  const { watch } = useContext(Context), part = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const el = part.current!;
    const eye = new IntersectionObserver(([e]) => { setSeen(e.isIntersecting); watch(el, e.isIntersecting); }, { threshold: 0.2 });
    eye.observe(el);
    return () => { eye.disconnect(); watch(el, false); };
  }, [watch]);
  return [part, seen] as const;
}

/** The app's own signs (crates/flowzip-app/ui, the player). */
const Ten = ({ back }: { back?: boolean }) => (
  <svg viewBox="0 0 28 28" aria-hidden="true">
    {back ? <><path d="M14 5.5A9.5 9.5 0 1 1 5.77 10.25" /><path d="M14.6 1.9v7.2L9 5.5z" fill="currentColor" strokeWidth="1" /></> : <><path d="M14 5.5A9.5 9.5 0 1 0 22.23 10.25" /><path d="M13.4 1.9v7.2L19 5.5z" fill="currentColor" strokeWidth="1" /></>}
    <text x="14" y="18.1" textAnchor="middle" fontSize="8.6" fontWeight="700" fill="currentColor" stroke="none">10</text>
  </svg>
);

/** FlowZip's player, small and without sound, with a film that is still downloading. */
export function Player() {
  const { film: { t, there, waits }, playing, toggle, seek } = useContext(Context);
  const [stage, seen] = useSeen();
  // The bar goes away when nobody has moved for a while, and `woken` counts the moves.
  const [idle, setIdle] = useState(false);
  const [woken, setWoken] = useState(0);
  const wake = () => { setIdle(false); setWoken((n) => n + 1); };
  useEffect(() => {
    if (!playing || !seen) return;
    const timer = setTimeout(() => { if (!stage.current?.querySelector(":focus-visible")) setIdle(true); }, 2600);
    return () => clearTimeout(timer);
  }, [playing, seen, woken, stage]);
  // Out of view, its picture isn't painted.
  const shown = useRef(t);
  useEffect(() => { if (seen) shown.current = t; });

  const hidden = idle && playing, line = LINES.find(([from, to]) => t >= from && t < to)?.[2];
  const parts = there.map(([a, b]) => `transparent ${share(a)}, #ffffff66 ${share(a)} ${share(b)}, transparent ${share(b)}`).join(", ");
  // With a finger, the first tap brings the bar back and only the next one stops the film.
  const awake = useRef(true);
  // Only reached while something in here has the focus: the page keeps its keys otherwise.
  const key = (e: KeyboardEvent) => {
    const on = e.target as HTMLElement;
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === " " && !(on instanceof HTMLButtonElement)) toggle();
    else if (e.key.startsWith("Arrow") && /Left|Right/.test(e.key) && !(on instanceof HTMLInputElement)) seek(t + (e.key === "ArrowLeft" ? -10 : 10));
    else return;
    e.preventDefault();
    wake();
  };
  return (
    <div className={hidden ? "player idle" : "player"} ref={stage} role="group" aria-label="FlowZip’s player, to try" onKeyDown={key} onFocus={wake}
      onPointerMove={(e) => { if (e.pointerType === "mouse") wake(); }} onPointerDown={(e) => { awake.current = !hidden || e.pointerType === "mouse"; wake(); }}>
      <Fireworks t={seen ? t : shown.current} />
      <div className="film" onClick={() => { if (awake.current) toggle(); }} />
      {waits && <p className="film-waits">Fetching this part first</p>}
      {line && <p className="subtitle"><span>{line}</span></p>}
      <div className="film-bar">
        <div>
          <button type="button" className="ten" aria-label="Back 10 seconds" onClick={() => seek(t - 10)}><Ten back /></button>
          <button type="button" className="big" aria-label={playing ? "Pause" : "Play"} onClick={toggle}>
            <svg viewBox="0 0 24 24" aria-hidden="true" fill="currentColor" stroke="none">{playing ? <><rect x="6" y="4.5" width="4.4" height="15" rx="1.4" /><rect x="13.6" y="4.5" width="4.4" height="15" rx="1.4" /></> : <path d="M8 5.2v13.6a1 1 0 0 0 1.5.86l11-6.8a1 1 0 0 0 0-1.72l-11-6.8A1 1 0 0 0 8 5.2z" />}</svg>
          </button>
          <button type="button" className="ten" aria-label="Forward 10 seconds" onClick={() => seek(t + 10)}><Ten /></button>
        </div>
        <div className="film-time">
          <span>{clock(t)}</span>
          <input type="range" min={0} max={LENGTH} step={0.1} value={Math.round(t * 10) / 10} aria-label="Position" aria-valuetext={`${Math.floor(t)} of ${LENGTH} seconds`}
            style={{ "--at": share(t), "--there": `linear-gradient(90deg, ${parts})` } as React.CSSProperties} onChange={(e) => seek(+e.target.value)} />
          <span>-{clock(Math.ceil(LENGTH - t))}</span>
        </div>
      </div>
    </div>
  );
}

/** The film as a strip, one picture a second. Those that aren't there yet are empty, and each can be jumped to. */
export function Strip() {
  const { film: { t, there, waits, skipped }, seek } = useContext(Context);
  const [strip, seen] = useSeen();
  const pictures = useRef<(HTMLCanvasElement | null)[]>([]), painted = useRef(false);
  useEffect(() => {
    if (!seen || painted.current) return;
    painted.current = true;
    reel(pictures.current);
  }, [seen]);
  return (
    <>
      <div className="strip" ref={strip}>
        {Array.from({ length: LENGTH }, (_, i) => {
          const part = there.find(([a, b]) => b > i && a < i + 1), from = part ? Math.max(0, part[0] - i) : 0, to = part ? Math.min(1, part[1] - i) : 0;
          return (
            <button key={i} type="button" className={Math.floor(t) === i ? "now" : undefined} aria-label={`Jump to second ${i}`} onClick={() => seek(i + 0.02, true)}>
              <canvas ref={(el) => { pictures.current[i] = el; }} width={180} height={420} aria-hidden="true" style={{ clipPath: `inset(0 ${((1 - to) * 100).toFixed(1)}% 0 ${(from * 100).toFixed(1)}%)` }} />
            </button>
          );
        })}
      </div>
      <div className="strip-says">
        <p role="status">{waits ? "Fetching this part first." : skipped ? "You skipped ahead, and that part came first." : "It plays while it downloads. Skip ahead."}</p>
        <button type="button" className="button" onClick={() => seek(FINALE, true)}>Skip to the finale</button>
      </div>
    </>
  );
}
