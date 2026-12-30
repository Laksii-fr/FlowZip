"use client";

import { useEffect, useRef, useState } from "react";
import { FileIcon, type FileKind } from "./icons";

const FILES: [FileKind, string][] = [["image", "market.jpg"], ["image", "harbour.jpg"], ["music", "street.flac"], ["document", "notes.pdf"], ["video", "sunset.mov"], ["image", "bridge.jpg"], ["document", "map.pdf"], ["video", "night.mov"]];
/** How far it is open at first, in percent. */
const START = 64;
/** Where file i lies, as a share of the width. */
const placeOf = (i: number) => 0.035 + i * 0.112;

/** The zipper w by h, open as far as `at` says, and how many files are out. */
function drawing(w: number, h: number, at: number) {
  const k = w < 700 ? 0.55 : 1, mid = h / 2, open = mid - 14, x = 34 * k + (at / 100) * (w - 190 * k), t = Math.min(x, w * 0.32);
  const n = (v: number) => v.toFixed(1);
  const edge = (side: 1 | -1) => `M0 ${n(mid + side * open)}L${n(x - t)} ${n(mid + side * open)}C${n(x - t * 0.45)} ${n(mid + side * open)} ${n(x - t * 0.35)} ${n(mid)} ${n(x)} ${n(mid)}`;
  return {
    k, x, mid, edges: [edge(-1), edge(1)], shut: `M${n(x)} ${n(mid)}H${w}`,
    inside: `${edge(-1)}C${n(x - t * 0.35)} ${n(mid)} ${n(x - t * 0.45)} ${n(mid + open)} ${n(x - t)} ${n(mid + open)}L0 ${n(mid + open)}Z`,
    out: at >= 100 ? FILES.length : FILES.filter((_, i) => x - t / 2 > w * (placeOf(i) + 0.02)).length,
  };
}

/** A download as a zipper: each file it has passed is out and ready. It opens by itself once, when it comes
 * into view, and then it is the visitor's to pull. */
export function Zipper({ children }: { children: React.ReactNode }) {
  const box = useRef<HTMLDivElement>(null), frame = useRef(0);
  const [at, setAt] = useState(START);
  const [[w, h], setSize] = useState([1440, 389]);
  useEffect(() => {
    const el = box.current!, measure = () => setSize([el.clientWidth, el.clientHeight]);
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, []);
  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches || box.current!.getBoundingClientRect().top < innerHeight) return;
    setAt(0);
    const seen = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      seen.disconnect();
      const began = performance.now();
      const step = (now: number) => {
        const t = Math.min(1, Math.max(0, now - began) / 1800);
        setAt(Math.round(START * (1 - (1 - t) ** 3)));
        if (t < 1) frame.current = requestAnimationFrame(step);
      };
      frame.current = requestAnimationFrame(step);
    }, { threshold: 0.6 });
    seen.observe(box.current!);
    return () => { seen.disconnect(); cancelAnimationFrame(frame.current); };
  }, []);

  const { k, x, mid, edges, shut, inside, out } = drawing(w, h, at), say = `${out} of ${FILES.length} files ready to use`;
  return (
    <>
      <div className="wrap unpacked"><h2>Unpacked on the way down</h2><strong aria-hidden="true">{at}%</strong></div>
      <div className="track" ref={box}>
        <svg aria-hidden="true"><path className="inside" d={inside} />{edges.map((d) => <path key={d} className="teeth" d={d} />)}<path className="teeth shut" d={shut} /></svg>
        {FILES.map(([kind, name], i) => <div key={name} className={i < out ? "out" : undefined} style={{ left: `${placeOf(i) * 100}%` }} aria-hidden="true"><FileIcon kind={kind} /><span>{name}</span></div>)}
        <svg aria-hidden="true"><g transform={`translate(${x.toFixed(1)} ${mid}) scale(${k})`} fill="#fff"><rect x="-30" y="-36" width="70" height="72" rx="20" /><rect x="26" y="-20" width="126" height="40" rx="20" /><rect className="hole" x="112" y="-8" width="24" height="16" rx="8" /></g></svg>
        <input type="range" min={0} max={100} value={at} aria-label="How much of the ZIP is downloaded" aria-valuetext={`${at}% downloaded, ${say}`}
          onChange={(e) => { cancelAnimationFrame(frame.current); setAt(+e.target.value); }} />
      </div>
      <div className="wrap unpacked-says"><p>{say}</p>{children}</div>
    </>
  );
}
