"use client";

import { useEffect, useRef, useState } from "react";
import { Icon, Mark } from "./icons";

// The hero's picture of the idea: a ZIP downloading at the top of a FlowZip window, its files landing
// in the folder below before it is all here, and other apps still waiting. Made up, like the demo
// further down. Each file is a stretch of the ZIP.
const FILES = [
  ["itinerary.pdf", 0.05, "PDF", "1.2 MB"], ["tickets.pdf", 0.07, "PDF", "0.8 MB"], ["beach.jpg", 0.16, "JPG", "380 MB"], ["harbour.jpg", 0.14, "JPG", "334 MB"],
  ["market.jpg", 0.15, "JPG", "360 MB"], ["sunset.mov", 0.3, "MOV", "720 MB"], ["notes.txt", 0.03, "TXT", "0.1 MB"], ["map.png", 0.1, "PNG", "240 MB"],
] as const;
const SIZE = 2400, SPEED = 310, CELLS = 36;
const LOADS = 7000, HOLDS = 3200;
// Where motion isn't wanted it stands still a little past halfway, where the point is plainest.
const STILL = 0.62;

const ranges = FILES.reduce<[number, number][]>((r, [, part]) => [...r, [r.at(-1)?.[1] ?? 0, (r.at(-1)?.[1] ?? 0) + part]], []);
// The parts add up to 1 only nearly, in floating point; the last file ends with the ZIP.
ranges[ranges.length - 1][1] = 1;
const part = (p: number, [from, to]: [number, number]) => (p >= to ? 1 : Math.max(0, (p - from) / (to - from)));
const mb = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(2)} GB` : `${Math.round(n)} MB`);

export function Flow() {
  const box = useRef<HTMLDivElement>(null);
  const [p, setP] = useState(STILL);

  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let frame = 0, began = performance.now(), shown = false, at = 0;
    const step = (now: number) => {
      at = ((now - began) % (LOADS + HOLDS)) / LOADS;
      setP(Math.min(1, at));
      frame = shown ? requestAnimationFrame(step) : 0;
    };
    const seen = new IntersectionObserver(([e]) => {
      shown = e.isIntersecting;
      if (shown && !frame) { began = performance.now() - at * LOADS; frame = requestAnimationFrame(step); }
    });
    seen.observe(box.current!);
    return () => { seen.disconnect(); cancelAnimationFrame(frame); };
  }, []);

  const done = p >= 1, ready = ranges.filter((r) => part(p, r) >= 1).length, filled = Math.round(p * CELLS);
  return (
    <div className={done ? "flow done" : "flow"} ref={box} role="img" aria-label="A picture: a ZIP downloads at the top of a FlowZip window while its files land in the folder below, one by one, before the download ends. Other apps have none of them yet.">
      <div className="flow-bar" aria-hidden="true">
        <Mark />
        <span>FlowZip</span>
        <i /><i /><i />
      </div>

      <div className="flow-in" aria-hidden="true">
        <span className="zip-icon">ZIP</span>
        <div className="zip">
          <b>Holiday Photos.zip</b>
          <small>{done ? `${mb(SIZE)} · downloaded` : `${mb(p * SIZE)} of ${mb(SIZE)} · ${SPEED} MB/s`}</small>
        </div>
        <strong className="pct">{Math.floor(p * 100)}<small>%</small></strong>
        <div className="cells">{Array.from({ length: CELLS }, (_, i) => <i key={i} className={i < filled ? (i === filled - 1 && !done ? "on head" : "on") : undefined} />)}</div>
      </div>

      <div className="flow-out" aria-hidden="true">
        <p className="flow-tag"><Icon name="download" />Unpacked into your folder as it arrives</p>
        <ul>
          {FILES.map(([name, , kind, size], i) => {
            const q = part(p, ranges[i]);
            return (
              <li key={name} className={q >= 1 ? "ready" : q > 0 ? "going" : "later"}>
                <span className="kind">{kind}</span>
                <span className="fname">{name}</span>
                {q >= 1 ? <><small>{size}</small><Icon name="check" /></> : q > 0 ? <i className="mini"><i style={{ width: `${q * 100}%` }} /></i> : <small>Waiting</small>}
              </li>
            );
          })}
        </ul>
      </div>

      <div className="flow-vs" aria-hidden="true">
        <p className="us"><span>FlowZip</span><b>{ready}</b> of {FILES.length} files ready</p>
        <p className="them"><span>Other apps</span>{done ? "Download done. Now unzipping…" : "0 files. Still downloading…"}</p>
      </div>
    </div>
  );
}
