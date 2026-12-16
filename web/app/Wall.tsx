"use client";

import { useEffect, useRef } from "react";

const CELL = 22, GAP = 4, TINTS = ["#8fa5cf", "#8ccaa5", "#cba886", "#cc9090", "#b191cf", "#8bc1ca"];

/** The desktop's wallpaper: a wall of blocks that light up around the pointer, and in a ring from
 * where something landed (`bursts`, in order; each is drawn once). */
export function Wall({ bursts }: { bursts: { id: number; x: number; y: number }[] }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const add = useRef<(x: number, y: number) => void>(() => {});
  const drawn = useRef(0);

  useEffect(() => {
    const el = canvas.current!, host = el.parentElement!, c = el.getContext("2d")!;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    let across = 0, down = 0, glow = new Float32Array(), tint = new Uint8Array(), frame = 0, last = 0;
    let rings: { x: number; y: number; at: number }[] = [];
    const draw = () => {
      c.clearRect(0, 0, el.width, el.height);
      for (let i = 0; i < across * down; i++) {
        const x = (i % across) * CELL, y = Math.floor(i / across) * CELL;
        c.globalAlpha = 1;
        c.fillStyle = "#17171b";
        c.fillRect(x, y, CELL - GAP, CELL - GAP);
        if (glow[i] > 0.01) {
          c.globalAlpha = glow[i] * 0.62;
          c.fillStyle = TINTS[tint[i]];
          c.fillRect(x, y, CELL - GAP, CELL - GAP);
        }
      }
    };
    const step = (now: number) => {
      const passed = Math.min(50, now - last);
      last = now;
      let going = false;
      rings = rings.filter((r) => now - r.at < 900);
      for (let i = 0; i < glow.length; i++) {
        glow[i] *= Math.exp(-passed / 420);
        for (const r of rings) {
          const far = Math.hypot((i % across) - r.x, Math.floor(i / across) - r.y), wave = (now - r.at) / 55;
          if (Math.abs(far - wave) < 1.1) glow[i] = Math.max(glow[i], 1 - wave / 17);
        }
        going ||= glow[i] > 0.01;
      }
      draw();
      frame = going || rings.length ? requestAnimationFrame(step) : 0;
    };
    const wake = () => { if (!frame) { last = performance.now(); frame = requestAnimationFrame(step); } };
    const fit = () => {
      const scale = Math.min(2, devicePixelRatio), w = host.clientWidth, h = host.clientHeight;
      el.width = w * scale;
      el.height = h * scale;
      c.scale(scale, scale);
      across = Math.ceil(w / CELL);
      down = Math.ceil(h / CELL);
      glow = new Float32Array(across * down);
      tint = Uint8Array.from(glow, (_, i) => Math.floor(Math.abs(Math.sin(i * 12.9898) * 43758.5453) % 1 * TINTS.length));
      draw();
    };
    const moved = (e: PointerEvent) => {
      const box = el.getBoundingClientRect(), x = (e.clientX - box.x) / CELL, y = (e.clientY - box.y) / CELL;
      for (let dy = -3; dy <= 3; dy++) for (let dx = -3; dx <= 3; dx++) {
        const cx = Math.floor(x) + dx, cy = Math.floor(y) + dy, far = Math.hypot(cx + 0.5 - x, cy + 0.5 - y);
        if (cx >= 0 && cy >= 0 && cx < across && cy < down && far < 3) glow[cy * across + cx] = Math.max(glow[cy * across + cx], 0.8 - far / 4);
      }
      wake();
    };
    add.current = (x, y) => {
      if (still) return;
      rings.push({ x: x / CELL, y: y / CELL, at: performance.now() });
      wake();
    };
    const seen = new ResizeObserver(fit);
    seen.observe(host);
    if (!still) host.addEventListener("pointermove", moved);
    return () => { seen.disconnect(); host.removeEventListener("pointermove", moved); cancelAnimationFrame(frame); };
  }, []);

  useEffect(() => {
    for (const b of bursts) if (b.id > drawn.current) { drawn.current = b.id; add.current(b.x, b.y); }
  }, [bursts]);
  return <canvas ref={canvas} className="wall" aria-hidden="true" />;
}
