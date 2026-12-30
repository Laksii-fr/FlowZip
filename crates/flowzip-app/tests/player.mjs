// The player on Windows, with the real app: that mpv's picture is on the screen, under the page's
// controls. Wants libmpv-2.dll beside the program (player/fetch.py). node crates/flowzip-app/tests/player.mjs [picture.png]
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, openSync, readFileSync, writeFileSync, writeSync, closeSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

if (process.platform !== "win32" || !process.env.CI) throw new Error("only for Windows on CI");
const root = resolve(import.meta.dirname, "../../.."), program = join(root, "target/debug/flowzip-app.exe");
const picture = resolve(process.argv[2] ?? "player.png");
const dir = mkdtempSync(join(tmpdir(), "flowzip-player-")), data = join(dir, "data");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (what, test, ms = 30_000) => { const end = Date.now() + ms; let v; for (;;) { v = await test(); if (v) return v; if (Date.now() > end) throw new Error(`not in time: ${what}`); await wait(200); } };
const is = (what, yes, more) => { if (!yes) throw new Error(`${what}: ${JSON.stringify(more)}`); console.log(`ok  ${what}`); };

// A minute of plain green, not compressed; it is known by what is in it, not by its name.
const film = join(dir, "a film हिन्दी.mkv"), W = 320, H = 180;
const f = openSync(film, "w");
writeSync(f, `YUV4MPEG2 W${W} H${H} F10:1 Ip A1:1 C420jpeg\n`);
const frame = Buffer.concat([Buffer.from("FRAME\n"), Buffer.alloc(W * H, 145), Buffer.alloc((W * H) / 4, 54), Buffer.alloc((W * H) / 4, 34)]);
for (let i = 0; i < 600; i++) writeSync(f, frame);
closeSync(f);
const subs = join(dir, "words.srt");
writeFileSync(subs, "1\n00:00:00,000 --> 00:00:59,000\nHello\n");
writeFileSync(join(dir, "bad.mp4"), "this is no film");
// Half a minute of silence, with a name of its own in it.
const tag = Buffer.from("INFOINAM\x06\0\0\0Waves\0", "latin1"), quiet = Buffer.alloc(8000 * 30, 128), song = join(dir, "song.wav");
const chunk = (id, data) => { const head = Buffer.alloc(8); head.write(id, "latin1"); head.writeUInt32LE(data.length, 4); return Buffer.concat([head, data]); };
const format = Buffer.alloc(16);
[[1, 0], [1, 2], [1, 12], [8, 14]].forEach(([v, at]) => format.writeUInt16LE(v, at));
[[8000, 4], [8000, 8]].forEach(([v, at]) => format.writeUInt32LE(v, at));
writeFileSync(song, chunk("RIFF", Buffer.concat([Buffer.from("WAVE"), chunk("fmt ", format), chunk("LIST", tag), chunk("data", quiet)])));
mkdirSync(data);
const item = (id, path) => ({ id, url: "https://a.test/f", name: path.split("\\").pop(), kind: "file", status: "done", path, size: 1, downloaded: 1, picked: null, files: 0, skipped: [], error: null, added: 1, finished: 2, category: "video" });
writeFileSync(join(data, "downloads.json"), JSON.stringify({ items: [item(1, film), item(2, join(dir, "bad.mp4")), item(3, song)], settings: { folder: dir }, queues: [] }));

// See menu.mjs: only its own settings open the port.
const { app: { windows: [window] } } = JSON.parse(readFileSync(join(root, "crates/flowzip-app/tauri.conf.json"), "utf8"));
window.additionalBrowserArgs = "--remote-debugging-port=9333 --remote-allow-origins=*";
execFileSync("cargo", ["build", "--locked", "-p", "flowzip-app"], { cwd: root, stdio: "inherit", env: { ...process.env, TAURI_CONFIG: JSON.stringify({ app: { windows: [window] } }) } });
const app = spawn(program, { stdio: "inherit", env: { ...process.env, FLOWZIP_DATA: data } });
const page = (name) => until(`the page ${name}`, async () => {
  if (app.exitCode !== null) throw new Error(`the app ended with ${app.exitCode}`);
  const all = await fetch("http://127.0.0.1:9333/json").then((r) => r.json()).catch(() => []);
  return all.find((t) => t.type === "page" && (name === "player" ? t.url.includes("player.html") : !/player|download/.test(t.url)));
}, 90_000);
const look = async (page) => {
  const ws = new WebSocket(page.webSocketDebuggerUrl), waiting = new Map();
  await new Promise((r, no) => { ws.onopen = r; ws.onerror = no; });
  ws.onmessage = (m) => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d.result); };
  let n = 0;
  return (expression) => new Promise((r, no) => { waiting.set(++n, (d) => (d.exceptionDetails ? no(new Error(JSON.stringify(d.exceptionDetails))) : r(d.result.value))); ws.send(JSON.stringify({ id: n, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } })); });
};
/** The colours on the screen at `points`; the whole of it is kept as `picture`. */
const seen = (points) => JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", `$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$s = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($s.Location, [Drawing.Point]::Empty, $s.Size); $b.Save('${picture}')
ConvertTo-Json -Compress @(${points.map(([x, y]) => `$b.GetPixel(${Math.round(x)}, ${Math.round(y)}).ToArgb()`).join(", ")})`], { encoding: "utf8" })).map((c) => [(c >> 16) & 255, (c >> 8) & 255, c & 255]);

try {
  const main = await look(await page("main"));
  await until("Play buttons", () => main("[...document.querySelectorAll('.play')].filter((b) => !b.hidden).length === 3"));
  await main("window.__TAURI__.core.invoke('play', { id: 1 })");
  const player = await look(await page("player")), ask = (what, more = "") => player(`window.__TAURI__.core.invoke('${what}'${more})`);
  const state = () => ask("player_state"), run = (what, value = "") => ask("player_do", `, { what: '${what}', value: '${value}' }`);
  let now = await until("the film to play", async () => { const s = await state(); return s["time-pos"] > 0.5 && s; });
  is("its size and length", now.width === "320" && Math.abs(now.duration - 60) < 1, now);
  await run("pause", "yes");
  await until("the pause", async () => (await state()).pause);
  now = (await state())["time-pos"];
  await run("skip", "10");
  await until("10 seconds on", async () => Math.abs((await state())["time-pos"] - now - 10) < 0.3);
  is("fonts", (await ask("player_fonts")).includes("Segoe UI"));
  await ask("player_subtitles", `, { path: ${JSON.stringify(subs)} }`);
  await until("the subtitles", async () => (await state())["sub-text"] === "Hello");
  console.log("ok  plays, pauses, skips, subtitles");
  // The controls stay while it is paused.
  await player("dispatchEvent(new Event('pointermove'))");
  await wait(1500);
  const at = await player("(() => { const r = document.getElementById('bar').getBoundingClientRect(), d = devicePixelRatio, x = screenX + (outerWidth - innerWidth) / 2, y = screenY + outerHeight - innerHeight - (outerWidth - innerWidth) / 2; return [[x + innerWidth / 2, y + innerHeight / 3], [x + r.x + r.width / 2 - 110, y + r.y + 12]].map((p) => p.map((n) => n * d)); })()");
  const [middle, bar] = seen(at);
  is("mpv's picture is on the screen", middle[1] > 130 && middle[0] < 90 && middle[2] < 90, { at, middle, bar });
  is("the controls are over it", bar[1] < 110, { at, middle, bar });
  // FlowZip's own bar, not the system's: no more above the page than beside it.
  const frame = await player("[outerWidth - innerWidth, outerHeight - innerHeight]");
  is("no title bar of the system's", frame[1] <= frame[0] + 2, frame);
  const press = (name) => player(`document.querySelector('.window-buttons .${name}').click()`), is_ = (what) => player(`window.__TAURI__.core.invoke('plugin:window|is_${what}')`);
  await press("maximize");
  await until("it is maximized", () => is_("maximized"));
  await until("the button to restore it", () => player("document.querySelector('.window-buttons .maximize').title === 'Restore'"));
  await press("maximize");
  await until("it is as before", async () => !(await is_("maximized")));
  await player("document.getElementById('full').click()");
  await until("no buttons in full screen", () => player("getComputedStyle(document.querySelector('.window-buttons')).display === 'none'"));
  await player("document.getElementById('full').click()");
  await until("the buttons again", () => player("getComputedStyle(document.querySelector('.window-buttons')).display !== 'none'"));
  await press("minimize");
  await until("it is minimized", () => is_("minimized"));
  await main("window.__TAURI__.core.invoke('play', { id: 2 })");
  await until("what is wrong with a bad file", async () => /can't be played/.test((await state()).error ?? ""));
  await main("window.__TAURI__.core.invoke('play', { id: 3 })");
  await until("a song's own screen", () => player("!document.getElementById('song').hidden && document.getElementById('song-title').textContent === 'Waves'"));
  await main("window.__TAURI__.core.invoke('play', { id: 1 })");
  await until("the film again", async () => { const s = await state(); return !s.error && s["time-pos"] > 0.3 && !s.pause; });
  await until("the film without the song's screen", () => player("document.getElementById('song').hidden"));
  await press("close");
  await wait(1500);
  is("closed, it plays no more, and FlowZip goes on", app.exitCode === null && !(await main("window.__TAURI__.core.invoke('player_state')")).duration);
  await main("window.__TAURI__.core.invoke('play', { id: 1 })");
  await until("the film in the window opened again", async () => (await main("window.__TAURI__.core.invoke('player_state')"))["time-pos"] > 0.3);
  console.log("all passed");
} finally {
  app.kill();
}
