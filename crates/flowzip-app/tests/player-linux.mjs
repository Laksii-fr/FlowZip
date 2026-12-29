// The player on Linux, with the real app: that mpv's picture is on the screen, under the page's
// controls. The app is built with pages that try it themselves and tell this what they see. Wants a
// screen of its own, libmpv and ImageMagick:
//   xvfb-run -a -s "-screen 0 1280x800x24" node crates/flowzip-app/tests/player-linux.mjs [picture.png]
import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, closeSync, cpSync, mkdirSync, mkdtempSync, openSync, readFileSync, writeFileSync, writeSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

if (process.platform !== "linux") throw new Error("only for Linux");
const root = resolve(import.meta.dirname, "../../.."), app = join(root, "crates/flowzip-app"), picture = resolve(process.argv[2] ?? "player.png");
const dir = mkdtempSync(join(tmpdir(), "flowzip-player-")), data = join(dir, "data"), ui = join(dir, "ui");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

// A minute of plain green, not compressed; it is known by what is in it, not by its name.
const film = join(dir, "a film हिन्दी.mkv"), W = 320, H = 180;
const f = openSync(film, "w");
writeSync(f, `YUV4MPEG2 W${W} H${H} F10:1 Ip A1:1 C420jpeg\n`);
const frame = Buffer.concat([Buffer.from("FRAME\n"), Buffer.alloc(W * H, 145), Buffer.alloc((W * H) / 4, 54), Buffer.alloc((W * H) / 4, 34)]);
for (let i = 0; i < 600; i++) writeSync(f, frame);
closeSync(f);
const subs = join(dir, "words.srt"), bad = join(dir, "bad.mp4");
writeFileSync(subs, "1\n00:00:00,000 --> 00:00:59,000\nHello\n");
writeFileSync(bad, "this is no film");
mkdirSync(data);
const item = (id, path) => ({ id, url: "https://a.test/f", name: path.split("/").pop(), kind: "file", status: "done", path, size: 1, downloaded: 1, picked: null, files: 0, skipped: [], error: null, added: 1, finished: 2, category: "video" });
writeFileSync(join(data, "downloads.json"), JSON.stringify({ items: [item(1, film), item(2, bad)], settings: { folder: dir }, queues: [] }));

const said = [];
let closes = 0;
const server = createServer((req, res) => {
  const answer = (text = "") => res.writeHead(200, { "access-control-allow-origin": "*" }).end(text);
  // The player's window asks whether to close, once.
  if (req.url === "/close") return answer(said.includes("CLOSE") && !closes++ ? "close" : "");
  let body = "";
  req.on("data", (d) => (body += d)).on("end", () => { console.log(body); said.push(body); answer(); });
}).listen(8199, "127.0.0.1");

/** Runs in FlowZip's main window. */
async function tries(subs) {
  const tell = (text) => fetch("http://127.0.0.1:8199", { method: "POST", body: text });
  const { invoke } = window.__TAURI__.core, wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const state = () => invoke("player_state"), run = (what, value = "") => invoke("player_do", { what, value: String(value) });
  const until = async (what, test, ms = 20_000) => { const end = Date.now() + ms; for (;;) { if (await test()) return tell(`ok  ${what}`); if (Date.now() > end) throw new Error(`not in time: ${what}: ${JSON.stringify(await state())}`); await wait(150); } };
  try {
    await until("Play buttons", () => [...document.querySelectorAll(".play")].filter((b) => !b.hidden).length === 2);
    await invoke("play", { id: 1 });
    await until("the film plays", async () => (await state())["time-pos"] > 0.5);
    let now = await state();
    if (now.width !== "320" || Math.abs(now.duration - 60) > 1) throw new Error(`its size and length: ${JSON.stringify(now)}`);
    await run("pause", "yes");
    await until("the pause", async () => (await state()).pause);
    now = (await state())["time-pos"];
    await run("skip", 10);
    await until("10 seconds on", async () => Math.abs((await state())["time-pos"] - now - 10) < 0.3);
    if (!(await invoke("player_fonts")).length) throw new Error("no fonts");
    await invoke("player_subtitles", { path: subs });
    await until("the subtitles", async () => (await state())["sub-text"] === "Hello");
    await wait(1500);
    await tell("LOOK");
    await wait(4000);
    await invoke("play", { id: 2 });
    await until("what is wrong with a bad file", async () => /can't be played/.test((await state()).error ?? ""));
    await invoke("play", { id: 1 });
    await until("the film again", async () => { const s = await state(); return !s.error && s["time-pos"] > 0.3 && !s.pause; });
    await tell("CLOSE");
    await until("closed, it plays no more", async () => !(await state()).duration);
    await invoke("play", { id: 1 });
    await until("the film in the window opened again", async () => (await state())["time-pos"] > 0.3);
    await tell("END");
  } catch (e) { await tell(`WRONG ${e}`); }
}

cpSync(join(app, "ui"), ui, { recursive: true });
appendFileSync(join(ui, "app.js"), `\n(${tries})(${JSON.stringify(subs)});\n`);
appendFileSync(join(ui, "player.js"), `\nsetInterval(async () => { if ((await fetch("http://127.0.0.1:8199/close").then((r) => r.text()).catch(() => "")) === "close") core.invoke("plugin:window|close"); }, 300);\n`);
const { app: { security: { csp } } } = JSON.parse(readFileSync(join(app, "tauri.conf.json"), "utf8"));
const config = { build: { frontendDist: ui }, app: { security: { csp: csp.replace("connect-src", "connect-src http://127.0.0.1:8199") } } };
execFileSync("cargo", ["build", "--locked", "-p", "flowzip-app"], { cwd: root, stdio: "inherit", env: { ...process.env, TAURI_CONFIG: JSON.stringify(config) } });
const program = spawn(join(root, "target/debug/flowzip-app"), { stdio: "inherit", env: { ...process.env, FLOWZIP_DATA: data } });

/** Where the film is on the screen, and that the controls are over it. */
function look() {
  execFileSync("import", ["-window", "root", picture]);
  const [w, h] = execFileSync("identify", ["-format", "%w %h", picture], { encoding: "utf8" }).split(" ").map(Number);
  const rgb = execFileSync("convert", [picture, "-depth", "8", "rgb:-"], { maxBuffer: 1 << 28 });
  const green = (x, y) => { const i = (y * w + x) * 3; return rgb[i + 1] > 130 && rgb[i] < 90 && rgb[i + 2] < 90; };
  let [left, top, right, bottom, all] = [w, h, 0, 0, 0];
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (green(x, y)) { all++; left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y); bottom = Math.max(bottom, y); }
  const wide = right - left, high = bottom - top, about = JSON.stringify({ w, h, left, top, right, bottom, all });
  if (wide < 600 || high < 300 || all < wide * high * 0.6) throw new Error(`mpv's picture isn't on the screen: ${about}`);
  console.log(`ok  mpv's picture is on the screen: ${about}`);
  let bar = 0;
  const middle = Math.round((left + right) / 2);
  for (let y = bottom - 140; y < bottom; y++) if (!green(middle - 200, y)) bar++;
  if (bar < 60) throw new Error(`the controls aren't over it: ${bar}`);
  console.log("ok  the controls are over it");
}

try {
  const end = Date.now() + 150_000;
  for (let looked = false; ; await wait(200)) {
    if (!looked && said.includes("LOOK")) { looked = true; look(); }
    const wrong = said.find((s) => s.startsWith("WRONG"));
    if (wrong) throw new Error(wrong);
    if (said.includes("END")) break;
    if (program.exitCode !== null || program.signalCode) throw new Error(`the app ended with ${program.exitCode ?? program.signalCode}`);
    if (Date.now() > end) throw new Error("not in time");
  }
  console.log("all passed");
} catch (e) {
  try { execFileSync("import", ["-window", "root", picture]); } catch { /* as it was */ }
  console.log(`::error::${String(e).slice(0, 2000)}`);
  throw e;
} finally {
  program.kill();
  server.close();
}
