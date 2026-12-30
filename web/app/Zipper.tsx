"use client";

import { useEffect, useRef, useState } from "react";

const PICTURES = 30, FILES = 10722;
/** How far it is at first, in percent. */
const START = 61;

/** A ZIP on its way as a wall of its own pictures: each one the zipper has passed is out. It opens by itself
 * once, when it comes into view, and then it is the visitor's to pull. */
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
        const t = Math.min(1, Math.max(0, now - began) / 1800);
        setAt(Math.round(START * (1 - (1 - t) ** 3)));
        if (t < 1) frame.current = requestAnimationFrame(step);
      };
      frame.current = requestAnimationFrame(step);
    }, { threshold: 0.35 });
    seen.observe(box.current!);
    return () => { seen.disconnect(); cancelAnimationFrame(frame.current); };
  }, []);

  const ready = Math.round((at / 100) * FILES).toLocaleString("en-US");
  return (
    <>
      <div className="wall" ref={box} aria-hidden="true">
        {Array.from({ length: PICTURES }, (_, i) => {
          const n = (i * 7) % PICTURES, out = ((i + 0.5) / PICTURES) * 100 <= at;
          return <div key={i}><i className={out ? "out" : undefined} style={{ backgroundPosition: `${(n % 6) * 20}% ${Math.floor(n / 6) * 25}%` }} /></div>;
        })}
      </div>
      <div className="wrap">
        <input className="zipper" type="range" min={0} max={100} value={at} aria-label="How much of the ZIP is downloaded" aria-valuetext={`${at}% downloaded, ${ready} photos ready to use`}
          style={{ "--at": `${at}%` } as React.CSSProperties} onChange={(e) => { cancelAnimationFrame(frame.current); setAt(+e.target.value); }} />
        <div className="wall-says"><p>{ready} photos ready to use</p><p>fireworks-2026.zip, {at}% downloaded</p></div>
      </div>
    </>
  );
}
