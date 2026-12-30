"use client";

import { useEffect, useRef, useState } from "react";

/** The film the player on the page shows, drawn for it as it plays: two people count fireworks over a bay. */
export const LENGTH = 14;
/** What is said, from when to when: each number as its firework opens. */
export const LINES: [from: number, to: number, text: string][] = [
  [0.3, 1.6, "Count them with me."],
  [2, 3.6, "One."],
  [4, 5.6, "Two."],
  [6, 7.75, "Three."],
  [8, 10.4, "And all of them!"],
  [11.2, 13.2, "Again?"],
];

type Rgb = readonly [number, number, number];
const AMBER: Rgb = [255, 158, 40], WHITE: Rgb = [255, 236, 206], BLUE: Rgb = [88, 144, 255], ROSE: Rgb = [255, 82, 88];
/** When, where (across from the middle and up from the horizon, in heights of the picture), how large. */
const BURSTS: { at: number; x: number; y: number; r: number; tint: Rgb; core: Rgb }[] = [
  { at: 2, x: -0.2, y: 0.4, r: 0.23, tint: AMBER, core: WHITE },
  { at: 4, x: 0.24, y: 0.46, r: 0.24, tint: BLUE, core: WHITE },
  { at: 6, x: 0.02, y: 0.42, r: 0.27, tint: ROSE, core: AMBER },
  { at: 8, x: -0.02, y: 0.42, r: 0.31, tint: AMBER, core: WHITE },
  { at: 8.05, x: -0.38, y: 0.34, r: 0.22, tint: BLUE, core: WHITE },
  { at: 8.1, x: 0.36, y: 0.36, r: 0.23, tint: ROSE, core: AMBER },
  { at: 8.7, x: -0.62, y: 0.44, r: 0.22, tint: AMBER, core: WHITE },
  { at: 8.85, x: 0.62, y: 0.45, r: 0.22, tint: AMBER, core: WHITE },
  { at: 9.2, x: 0.16, y: 0.5, r: 0.28, tint: WHITE, core: AMBER },
  { at: 9.5, x: -0.22, y: 0.48, r: 0.26, tint: AMBER, core: ROSE },
];
const RISES = 1, BURNS = 3.2;

/** Always the same numbers, so the film can be wound back. */
function dice(seed: number) {
  let n = seed;
  return () => { n = (n * 1664525 + 1013904223) % 4294967296; return n / 4294967296; };
}
const SPARKS = BURSTS.map((b, i) => {
  const roll = dice(i * 7919 + 17);
  return Array.from({ length: i > 2 ? 150 : 210 }, () => {
    // Evenly over a ball, seen from the side; some fly less far.
    const z = roll() * 2 - 1, a = roll() * Math.PI * 2, flat = Math.sqrt(1 - z * z), far = b.r * (roll() < 0.22 ? 0.35 + roll() * 0.3 : 0.86 + roll() * 0.18);
    return { x: Math.cos(a) * flat * far, y: Math.sin(a) * flat * far, near: far < b.r * 0.7, life: 0.62 + roll() * 0.38, wink: roll() * 6.3 };
  });
});
const scatter = dice(5);
const STARS = Array.from({ length: 130 }, () => [scatter(), scatter() ** 1.4, 0.25 + scatter() * 0.75]);
const TOWN = Array.from({ length: 74 }, () => [scatter(), scatter(), scatter()]);

const rgba = ([r, g, b]: Rgb, a: number) => `rgba(${r},${g},${b},${a})`;
const clamp = (n: number) => Math.min(1, Math.max(0, n));

type Canvases = { sky: HTMLCanvasElement; fire: HTMLCanvasElement; small: HTMLCanvasElement; tiny: HTMLCanvasElement; grain: HTMLCanvasElement };
function canvases(): Canvases {
  const make = (w = 1, h = 1) => Object.assign(document.createElement("canvas"), { width: w, height: h });
  const grain = make(160, 160), g = grain.getContext("2d")!, noise = g.createImageData(160, 160), roll = dice(99);
  for (let i = 0; i < noise.data.length; i += 4) { noise.data[i] = noise.data[i + 1] = noise.data[i + 2] = roll() * 255; noise.data[i + 3] = 20; }
  g.putImageData(noise, 0, 0);
  return { sky: make(), fire: make(), small: make(), tiny: make(), grain };
}

/** The sky down to the horizon, with all that burns in it. */
function paintSky({ sky, fire, small, tiny }: Canvases, w: number, h: number, H: number, t: number) {
  if (sky.width !== w || sky.height !== h) { sky.width = fire.width = w; sky.height = fire.height = h; small.width = w >> 3; small.height = h >> 3; tiny.width = w >> 5; tiny.height = h >> 5; }
  const night = sky.getContext("2d")!, c = fire.getContext("2d")!, mid = w / 2;
  const air = night.createLinearGradient(0, 0, 0, h);
  air.addColorStop(0, "#020309"); air.addColorStop(0.55, "#070b18"); air.addColorStop(0.8, "#141a30"); air.addColorStop(0.93, "#2a2438"); air.addColorStop(1, "#4a3036");
  night.fillStyle = air; night.fillRect(0, 0, w, h);
  for (const [x, y, a] of STARS) { night.fillStyle = `rgba(214,224,255,${a * 0.7 * (1 - y)})`; const s = H * (0.0012 + a * 0.0012); night.fillRect(x * w, y * h * 0.8, s, s); }

  // The fire by itself, on black: only what burns may glow.
  c.globalCompositeOperation = "source-over"; c.globalAlpha = 1; c.fillStyle = "#000"; c.fillRect(0, 0, w, h);
  c.globalCompositeOperation = "lighter";
  c.lineCap = "round";
  BURSTS.forEach((b, i) => {
    const x = mid + b.x * Math.min(H, w * 0.72), y = h - b.y * H, s = t - b.at;
    if (s < 0 && s > -RISES) {
      // On its way up: slower and slower, a thread of sparks behind it.
      const p = 1 + s / RISES, up = 1 - (1 - p) ** 2.2, head = h - (h - y) * up, tail = Math.min(h, head + H * 0.13 * (1 - up * 0.7));
      const thread = c.createLinearGradient(0, head, 0, tail);
      thread.addColorStop(0, rgba(WHITE, 0.85 * (1 - p * 0.55))); thread.addColorStop(1, rgba(AMBER, 0));
      c.strokeStyle = thread; c.lineWidth = H * 0.0032; c.beginPath(); c.moveTo(x + Math.sin(p * 9) * H * 0.0016, head); c.lineTo(x, tail); c.stroke();
    }
    if (s < 0 || s > BURNS + 1.6) return;
    // Its light in the air, and on its own smoke later.
    const flash = Math.exp(-s * 7), glow = Math.exp(-s * 1.15);
    const light = (r: number, tint: Rgb, a: number, dy = 0) => { const g = c.createRadialGradient(x, y + dy, 0, x, y + dy, r); g.addColorStop(0, rgba(tint, a)); g.addColorStop(0.45, rgba(tint, a * 0.28)); g.addColorStop(1, rgba(tint, 0)); c.fillStyle = g; c.fillRect(x - r, y + dy - r, r * 2, r * 2); };
    light(H * 0.9, b.tint, 0.05 * glow + 0.1 * flash);
    light(H * b.r * 1.35, b.tint, 0.1 * glow, H * 0.02 * s);
    light(H * 0.13, WHITE, 0.9 * flash);
    for (const k of SPARKS[i]) {
      const old = s / (BURNS * k.life);
      if (old >= 1) continue;
      // The air stops them, then they sink.
      const at = (when: number) => { const out = 1 - Math.exp(-when * 3.1), sink = 0.036 * when * when; return [x + k.x * out * H, y + (k.y * out + sink) * H] as const; };
      const [x1, y1] = at(s), [x0, y0] = at(Math.max(0, s - 0.09 - 0.3 * Math.min(1, s)));
      const fade = (1 - old) ** 0.8 * (old > 0.45 ? 0.55 + 0.45 * Math.sin(t * 27 + k.wink) : 1), tint = k.near ? b.core : b.tint;
      const hot = Math.exp(-s * 2.4);
      const mix: Rgb = [tint[0] + (255 - tint[0]) * hot, tint[1] + (246 - tint[1]) * hot, tint[2] + (226 - tint[2]) * hot].map(Math.round) as unknown as Rgb;
      c.strokeStyle = rgba(tint, 0.3 * fade); c.lineWidth = H * 0.0016; c.beginPath(); c.moveTo(x0, y0); c.lineTo(x1, y1); c.stroke();
      c.strokeStyle = rgba(mix, 0.75 * fade); c.lineWidth = H * 0.0022; c.beginPath(); c.moveTo((x0 + x1 * 2) / 3, (y0 + y1 * 2) / 3); c.lineTo(x1, y1); c.stroke();
      c.fillStyle = rgba(mix, fade); c.beginPath(); c.arc(x1, y1, H * (0.0018 + 0.0014 * hot), 0, 7); c.fill();
    }
  });

  night.globalCompositeOperation = "lighter";
  night.drawImage(fire, 0, 0);
  // What is bright spreads, as in a lens.
  for (const [to, a] of [[small, 0.85], [tiny, 0.5]] as const) {
    const s = to.getContext("2d")!;
    s.globalCompositeOperation = "copy"; s.imageSmoothingQuality = "high"; s.drawImage(fire, 0, 0, to.width, to.height);
    night.globalAlpha = a; night.imageSmoothingQuality = "high"; night.drawImage(to, 0, 0, w, h);
  }
  night.globalAlpha = 1;
  night.globalCompositeOperation = "source-over";

  // The far shore, and the lights of its town.
  night.fillStyle = "#02040a"; night.beginPath(); night.moveTo(0, h);
  for (let x = 0; x <= w; x += 6) { const u = (x - mid) / H; night.lineTo(x, h - H * (0.026 + 0.02 * Math.sin(u * 3.1 + 1) + 0.012 * Math.sin(u * 7.7) + 0.05 * clamp(Math.abs(u) * 1.1 - 0.35))); }
  night.lineTo(w, h); night.fill();
  night.globalCompositeOperation = "lighter";
  for (const [x, y, a] of TOWN) { const s = H * (0.0016 + a * 0.0016); night.fillStyle = rgba(a > 0.8 ? WHITE : AMBER, 0.4 + a * 0.5); night.beginPath(); night.arc(x * w, h - H * (0.003 + y * 0.018), s, 0, 7); night.fill(); }
  night.globalCompositeOperation = "source-over";
}

/** Two people at the end of a jetty, dark against the water, lit at the edge by what burns. */
function paintPeople(c: CanvasRenderingContext2D, W: number, H: number, light: string) {
  const u = H * 0.01, x = W / 2 - Math.min(H * 0.5, W * 0.4), y = H * 0.822;
  c.fillStyle = "#010206";
  c.fillRect(-u, y, x + u * 10, u * 1.5);
  for (let p = x + u * 7.4; p > 0; p -= u * 13) c.fillRect(p, y, u * 1.1, H);
  const person = (px: number, k: number, lean: number) => {
    const s = u * k, at = (dx: number, dy: number) => [px + dx * s + lean * dy * s * -0.1, y - dy * s] as const;
    c.beginPath();
    c.moveTo(...at(-3.4, -0.2)); c.bezierCurveTo(...at(-3.9, 3), ...at(-3.5, 6.6), ...at(-1.2, 7.3));
    c.lineTo(...at(1.2, 7.3)); c.bezierCurveTo(...at(3.5, 6.6), ...at(3.9, 3), ...at(3.4, -0.2)); c.closePath();
    const [hx, hy] = at(0, 9.5);
    c.moveTo(hx + 1.75 * s, hy); c.ellipse(hx, hy, 1.75 * s, 2.1 * s, 0, 0, 7);
    c.rect(hx - 0.8 * s, hy, 1.6 * s, 2.6 * s);
    c.fill();
    c.save(); c.clip(); c.strokeStyle = light; c.lineWidth = s * 0.55; c.beginPath(); c.ellipse(hx, hy, 1.75 * s, 2.1 * s, 0, 3.5, 5.9); c.stroke();
    c.beginPath(); c.moveTo(...at(-3.3, 5)); c.bezierCurveTo(...at(-3.1, 6.6), ...at(-2.2, 7.2), ...at(-1.2, 7.3)); c.moveTo(...at(1.2, 7.3)); c.bezierCurveTo(...at(2.2, 7.2), ...at(3.1, 6.6), ...at(3.3, 5)); c.stroke(); c.restore();
  };
  person(x, 1, 0.2); person(x + u * 6.6, 0.74, -0.5);
}

function paint(canvas: HTMLCanvasElement, all: Canvases, t: number) {
  const W = canvas.width, H = canvas.height, c = canvas.getContext("2d")!, shore = Math.round(H * 0.68);
  paintSky(all, W, shore, H, t);
  c.globalAlpha = 1;
  c.drawImage(all.sky, 0, 0);
  // The water gives the sky back in strips, each a little out of place.
  const strips = 84;
  for (let i = 0; i < strips; i++) {
    const a = (i / strips) ** 1.25, b = ((i + 1) / strips) ** 1.25, y = shore + a * (H - shore), tall = (b - a) * (H - shore);
    const from = shore - (a * 0.98 + 0.006) * shore, slide = (Math.sin(i * 1.9 + t * 1.7) + 0.6 * Math.sin(i * 0.73 - t * 1.1)) * H * (0.0008 + 0.0075 * a);
    c.drawImage(all.sky, 0, Math.max(0, from - tall * 1.4), W, Math.max(1, tall * 1.4), slide - H * 0.012, y, W + H * 0.024, tall + 1);
  }
  const deep = c.createLinearGradient(0, shore, 0, H);
  deep.addColorStop(0, "rgba(3,5,12,.08)"); deep.addColorStop(0.5, "rgba(3,5,12,.3)"); deep.addColorStop(1, "rgba(2,3,8,.8)");
  c.fillStyle = deep; c.fillRect(0, shore, W, H - shore);
  const lit = BURSTS.reduce((most, b) => { const s = t - b.at, now = s < 0 ? 0 : Math.exp(-s * 1.1); return now > most[1] ? ([b.tint, now] as const) : most; }, [AMBER, 0.05] as readonly [Rgb, number]);
  paintPeople(c, W, H, rgba(lit[0], 0.75 * lit[1]));
  const edge = c.createRadialGradient(W / 2, H * 0.46, H * 0.45, W / 2, H * 0.5, Math.hypot(W, H) * 0.56);
  edge.addColorStop(0, "rgba(0,0,0,0)"); edge.addColorStop(1, "rgba(0,0,0,.5)");
  c.fillStyle = edge; c.fillRect(0, 0, W, H);
  c.globalCompositeOperation = "overlay";
  c.fillStyle = c.createPattern(all.grain, "repeat")!;
  const step = Math.floor(t * 18);
  c.setTransform(1, 0, 0, 1, (step * 53) % 160, (step * 97) % 160); c.fillRect(-160, -160, W + 320, H + 320); c.setTransform(1, 0, 0, 1, 0, 0);
  c.globalCompositeOperation = "source-over";
}

/** The film at the second `t`. */
export function Fireworks({ t }: { t: number }) {
  const film = useRef<HTMLCanvasElement>(null), all = useRef<Canvases>(null);
  const [size, setSize] = useState([0, 0]);
  useEffect(() => {
    const el = film.current!, measure = () => {
      const { clientWidth: width, clientHeight: height } = el, by = Math.min(devicePixelRatio || 1, 1500 / width, 2);
      const now = [Math.round(width * by), Math.round(height * by)];
      setSize((was) => (was[0] === now[0] && was[1] === now[1] ? was : now));
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, []);
  useEffect(() => {
    const canvas = film.current!, [w, h] = size;
    if (!w || !h) return;
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    paint(canvas, (all.current ??= canvases()), t);
  }, [t, size]);
  return <canvas className="film-picture" ref={film} aria-hidden="true" />;
}

/** One upright picture for each second of the film, painted into `into` one after the other so the page stays quick. */
export function reel(into: (HTMLCanvasElement | null)[]) {
  const big = Object.assign(document.createElement("canvas"), { width: 800, height: 450 }), all = canvases();
  let i = 0, frame = requestAnimationFrame(function next() {
    const canvas = into[i];
    if (canvas) {
      paint(big, all, Math.min(LENGTH - 0.1, i + 0.75));
      canvas.getContext("2d")!.drawImage(big, 304 - (i % 3 - 1) * 60, 0, 193, 450, 0, 0, canvas.width, canvas.height);
    }
    if (++i < into.length) frame = requestAnimationFrame(next);
  });
  return () => cancelAnimationFrame(frame);
}
