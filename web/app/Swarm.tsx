"use client";

import { useEffect, useRef, useState } from "react";
import { Icon } from "./icons";

const ACROSS = 24, DOWN = 10, PIECES = ACROSS * DOWN;
// Where the others are around the file, in percent, and their colours.
const PEERS = [
  { x: 8, y: 16, tint: "#8fa5cf" }, { x: 8, y: 50, tint: "#b191cf" }, { x: 8, y: 84, tint: "#8bc1ca" },
  { x: 92, y: 16, tint: "#cc9090" }, { x: 92, y: 50, tint: "#cba886" }, { x: 92, y: 84, tint: "#c8bd8b" },
];

/** A torrent: its pieces fly in from whoever has them. Each of them can be sent away. */
export function Swarm() {
  const box = useRef<HTMLDivElement>(null), canvas = useRef<HTMLCanvasElement>(null);
  const [here, setHere] = useState(PEERS.map(() => true));
  const [got, setGot] = useState(0);
  const peers = useRef(here), again = useRef(() => {});
  useEffect(() => { peers.current = here; }, [here]);

  useEffect(() => {
    const el = canvas.current!, host = box.current!, c = el.getContext("2d")!;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    let w = 0, h = 0, frame = 0, last = 0, due = 0, shown = false;
    let pieces: (string | null)[] = [], asked = new Set<number>();
    let flying: { piece: number; from: number; at: number }[] = [];
    const begin = () => { pieces = Array(PIECES).fill(null); asked = new Set(); flying = []; due = 0; setGot(0); };
    /** Where the piece `i` belongs, and how large it is. */
    const spot = (i: number) => {
      const narrow = w < 620, width = w * (narrow ? 0.6 : 0.62), step = width / ACROSS;
      return [(w - width) / 2 + (i % ACROSS) * step, (h - step * DOWN) / 2 + Math.floor(i / ACROSS) * step, step - Math.max(2, step * 0.16)];
    };
    const draw = (now: number) => {
      c.clearRect(0, 0, w, h);
      pieces.forEach((tint, i) => { const [x, y, size] = spot(i); c.fillStyle = tint ?? "#26262b"; c.fillRect(x, y, size, size); });
      for (const f of flying) {
        const [x, y, size] = spot(f.piece), p = PEERS[f.from], t = Math.min(1, (now - f.at) / 620), ease = 1 - (1 - t) ** 3;
        const x0 = (p.x / 100) * w, y0 = (p.y / 100) * h;
        c.fillStyle = p.tint;
        c.fillRect(x0 + (x - x0) * ease, y0 + (y - y0) * ease - Math.sin(t * Math.PI) * 26, size, size);
      }
    };
    const step = (now: number) => {
      const passed = Math.min(60, now - last);
      last = now;
      const from = peers.current.flatMap((on, i) => (on ? [i] : []));
      due += (passed / 1000) * from.length * 4.2;
      for (; due >= 1; due--) {
        if (asked.size >= PIECES || !from.length) continue;
        let piece = Math.floor(Math.random() * PIECES);
        while (asked.has(piece)) piece = (piece + 1) % PIECES;
        asked.add(piece);
        flying.push({ piece, from: from[Math.floor(Math.random() * from.length)], at: now });
      }
      const before = flying.length;
      flying = flying.filter((f) => { if (now - f.at < 620) return true; pieces[f.piece] = PEERS[f.from].tint; return false; });
      if (flying.length !== before || asked.size === PIECES) setGot(pieces.filter(Boolean).length);
      draw(now);
      frame = shown && pieces.some((p) => !p) ? requestAnimationFrame(step) : 0;
    };
    const wake = () => { if (!frame && shown && !still) { last = performance.now(); frame = requestAnimationFrame(step); } };
    again.current = () => { begin(); wake(); };
    const fit = new ResizeObserver(() => {
      const scale = Math.min(2, devicePixelRatio);
      [w, h] = [host.clientWidth, host.clientHeight];
      el.width = w * scale;
      el.height = h * scale;
      c.setTransform(scale, 0, 0, scale, 0, 0);
      draw(performance.now());
    });
    begin();
    if (still) { pieces = pieces.map((_, i) => PEERS[(i * 7) % PEERS.length].tint); setGot(PIECES); }
    fit.observe(host);
    const seen = new IntersectionObserver(([e]) => { shown = e.isIntersecting; if (shown) wake(); }, { threshold: 0.25 });
    seen.observe(host);
    return () => { fit.disconnect(); seen.disconnect(); cancelAnimationFrame(frame); };
  }, []);

  const on = here.filter(Boolean).length, done = got >= PIECES;
  return (
    <div className="swarm panel">
      <div className="field" ref={box}>
        <canvas ref={canvas} aria-hidden="true" />
        {PEERS.map((p, i) => (
          <button key={i} className={here[i] ? "peer" : "peer gone"} style={{ left: `${p.x}%`, top: `${p.y}%`, "--tint": p.tint } as React.CSSProperties} aria-pressed={here[i]}
            aria-label={`Person ${i + 1}, ${here[i] ? "sharing" : "gone"}`} onClick={() => setHere((l) => l.map((v, n) => (n === i ? !v : v)))}><Icon name="person" /></button>
        ))}
      </div>
      <footer>
        <p aria-live="polite">{done ? "It’s all here. FlowZip stops sharing now, unless you want to give more back." : on ? `${on} ${on === 1 ? "person is" : "people are"} sharing it with you. Press one to send them away.` : "Nobody is sharing it, so it waits. Bring someone back."}</p>
        <b>{Math.floor((got / PIECES) * 100)}%</b>
        <button className="button" onClick={() => again.current()}><Icon name="replay" />Again</button>
      </footer>
    </div>
  );
}
