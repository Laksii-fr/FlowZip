"use client";

import { useEffect, useRef, useState } from "react";
import { FileIcon, type FileKind } from "./icons";

const FILES: [FileKind, string][] = [["image", "market.jpg"], ["image", "harbour.jpg"], ["music", "street.flac"], ["document", "notes.pdf"], ["video", "sunset.mov"], ["image", "bridge.jpg"], ["document", "map.pdf"], ["video", "night.mov"]];
/** How far it is open at first, in percent. */
const START = 58;
/** File i is out once this much has arrived. */
const outAt = (i: number) => (i + 1) * 12;

/** The two drawings: a wide one, and one for phones, whose teeth would be too small otherwise.
 * `pull` is how long the pull is, and the stylesheet gives the slider's thumb the same share of the width. */
const WIDE = { name: "wide", w: 1200, h: 210, open: 74, taper: 420, scale: 1, pull: 138 };
const SMALL = { name: "narrow", w: 350, h: 120, open: 38, taper: 150, scale: 0.52, pull: 72 };

function Drawing({ of: { name, w, h, open, taper, scale, pull }, at }: { of: typeof WIDE; at: number }) {
  const mid = h / 2, x = (at / 100) * (w - pull) + 22 * scale, t = Math.min(x, taper);
  const n = (v: number) => v.toFixed(1);
  const edge = (side: 1 | -1) => `M0 ${mid + side * open}L${n(x - t)} ${mid + side * open}C${n(x - t * 0.45)} ${mid + side * open} ${n(x - t * 0.3)} ${mid} ${n(x)} ${mid}`;
  return (
    <svg className={name} viewBox={`0 0 ${w} ${h}`} aria-hidden="true">
      <path className="inside" d={`${edge(-1)}C${n(x - t * 0.3)} ${mid} ${n(x - t * 0.45)} ${mid + open} ${n(x - t)} ${mid + open}L0 ${mid + open}Z`} />
      <path className="teeth" d={edge(-1)} /><path className="teeth" d={edge(1)} />
      <path className="teeth shut" d={`M${n(x)} ${mid}H${w}`} />
      <g transform={`translate(${n(x)} ${mid}) scale(${scale})`} fill="#fff">
        <rect x="-22" y="-27" width="52" height="54" rx="15" /><rect x="20" y="-15" width="96" height="30" rx="15" /><rect className="hole" x="86" y="-6" width="18" height="12" rx="6" />
      </g>
    </svg>
  );
}

/** A download as a zipper: each file it has passed is out and ready. It opens by itself once, when it comes
 * into view, and then it is the visitor's to pull. */
export function Zipper() {
  const box = useRef<HTMLDivElement>(null), frame = useRef(0);
  const [at, setAt] = useState(START);
  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches || box.current!.getBoundingClientRect().top < innerHeight) return;
    setAt(0);
    const seen = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      seen.disconnect();
      const began = performance.now();
      const step = (now: number) => {
        const t = Math.min(1, Math.max(0, now - began) / 1600);
        setAt(Math.round(START * (1 - (1 - t) ** 3)));
        if (t < 1) frame.current = requestAnimationFrame(step);
      };
      frame.current = requestAnimationFrame(step);
    }, { threshold: 0.6 });
    seen.observe(box.current!);
    return () => { seen.disconnect(); cancelAnimationFrame(frame.current); };
  }, []);

  const ready = FILES.filter((_, i) => at >= outAt(i)).length;
  const say = `${at}% downloaded, ${ready} of ${FILES.length} files ready to use`;
  return (
    <div className="zipper">
      <div className="zipper-track" ref={box}>
        <Drawing of={WIDE} at={at} /><Drawing of={SMALL} at={at} />
        <input type="range" min={0} max={100} value={at} aria-label="How much of the ZIP is downloaded" aria-valuetext={say}
          onChange={(e) => { cancelAnimationFrame(frame.current); setAt(+e.target.value); }} />
      </div>
      <ul className="zipper-files" aria-hidden="true">
        {FILES.map(([kind, name], i) => <li key={name} className={at >= outAt(i) ? "out" : undefined}><FileIcon kind={kind} />{name}</li>)}
      </ul>
      <p className="zipper-say">{say}</p>
    </div>
  );
}
