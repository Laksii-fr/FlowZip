/** The download as a line of blocks, lit where its bytes are, in the colour `hue`. */
export function drawMap(canvas, item, hue) {
  const w = canvas.clientWidth;
  if (!w) return;
  const size = 5, step = 7, cells = Math.floor((w + 2) / step);
  const key = JSON.stringify([w, devicePixelRatio, item.status, hue, item.parts.map((p) => p.map((x) => Math.round(x * cells * 4)))]);
  if (key === canvas.drawn) return;
  canvas.drawn = key;
  canvas.width = w * devicePixelRatio;
  canvas.height = size * devicePixelRatio;
  const c = canvas.getContext("2d");
  c.scale(devicePixelRatio, devicePixelRatio);
  const style = getComputedStyle(canvas);
  const colour = style.getPropertyValue("--" + hue), off = style.getPropertyValue("--line-soft");
  const dim = { active: 1, failed: 0.35 }[item.status] ?? 0.5;
  for (let i = 0; i < cells; i++) {
    const [a, b] = [i / cells, (i + 1) / cells];
    let lit = 0;
    for (const [s, e] of item.parts) lit += Math.max(0, Math.min(b, e) - Math.max(a, s)) * cells;
    c.globalAlpha = 1;
    c.fillStyle = off;
    c.fillRect(i * step, 0, size, size);
    if (lit > 0.01) {
      c.globalAlpha = dim * (0.3 + 0.7 * Math.min(1, lit));
      c.fillStyle = colour;
      c.fillRect(i * step, 0, size, size);
    }
  }
}
