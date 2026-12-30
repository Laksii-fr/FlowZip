// The extension in a real Chromium, with the real app:
//   cargo build -p flowzip-app -p flowzip-labserver && python3 extension/build.py && node extension/test.mjs <browser>
import { execFileSync, spawn } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const exe = process.platform === "win32" ? ".exe" : "";
const tmp = mkdtempSync(join(tmpdir(), "flowzip-ext-"));
const [profile, data, saved, browserDownloads] = ["profile", "data", "saved", "browser"].map((d) => { const p = join(tmp, d); mkdirSync(p); return p; });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (what, test, ms = 60000) => { const end = Date.now() + ms; for (;;) { const v = await test(); if (v) return v; if (Date.now() > end) throw new Error(`not in time: ${what}`); await wait(100); } };
const ok = (what) => console.log(`ok  ${what}`);
const is = (what, a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${what}: ${JSON.stringify(a)}, not ${JSON.stringify(b)}`); ok(what); };

// A site: a ZIP for everyone (the lab server's), a file for those signed in.
const server = createServer(async (req, res) => {
  const { pathname } = new URL(req.url, "http://x");
  if (pathname === "/") return res.setHeader("content-type", "text/html").setHeader("set-cookie", "session=abc; Path=/").end("<title>site</title>");
  if (pathname === "/private.pdf.bin" || pathname === "/once.bin") {
    const signedIn = (req.headers.cookie ?? "").includes("session=abc"), theirs = (req.headers.accept ?? "").includes("text/html");
    // /once.bin: the browser's alone, whatever is sent along.
    if (!signedIn || (pathname === "/once.bin" && !theirs)) return res.writeHead(403).end("no");
    const body = Buffer.alloc(50_000, "x");
    res.setHeader("content-type", "application/octet-stream").setHeader("content-disposition", "attachment").setHeader("content-length", body.length);
    return res.end(body);
  }
  if (pathname === "/page") return res.setHeader("content-type", "text/html").end(`<title>A page</title><body style="margin:0">
    <a id="magnet" href="magnet:?xt=urn:btih:${"a".repeat(40)}&dn=x" style="position:absolute;left:10px;top:10px">magnet</a>
    <a href="${zips}/gen/20K/one.mp3">One</a> <a href="${zips}/gen/21K/two.mp3">Two</a> <a href="${zips}/zip/files.zip#x">ZIP</a> <a href="/about">About</a> <a href="javascript:1">No</a>
    <video style="position:absolute;left:100px;top:100px;width:400px;height:240px;background:#333"></video>`);
  if (pathname === "/clip.m3u8") return res.setHeader("content-type", "application/vnd.apple.mpegurl").end("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nlow.m3u8\n");
  res.writeHead(404).end();
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const site = `http://127.0.0.1:${server.address().port}`;
const lab = spawn(join(root, `target/debug/labserver${exe}`), ["--bind", "127.0.0.1:8798"], { stdio: "ignore" });
const zips = "http://127.0.0.1:8798";

// The app, its data here, starting what it is handed at once.
const env = { ...process.env, FLOWZIP_DATA: data };
const program = join(root, `target/debug/flowzip-app${exe}`);
const ask = (on) => writeFileSync(join(data, "downloads.json"), JSON.stringify({ items: [], settings: { folder: saved, by_category: false, ask_browser: on, notify: false } }));
const items = () => { try { return JSON.parse(readFileSync(join(data, "downloads.json"))).items; } catch { return []; } };
ask(false);
let app = spawn(program, { env, stdio: ["ignore", "ignore", "inherit"] });
// It answers once it is up: until then, a download would start a second one.
mkdirSync(join(data, "inbox"), { recursive: true });
writeFileSync(join(data, "inbox/up.ask"), JSON.stringify("list"));

// The browser, told of the app as the app itself would.
const hosts = join(profile, "NativeMessagingHosts");
mkdirSync(hosts);
const id = /CHROMIUM_IDS: &\[&str\] = &\["(\w+)"/.exec(readFileSync(join(root, "crates/flowzip-app/src/browser.rs"), "utf8"))[1];
const manifest = { name: "io.github.laksii_fr.flowzip", description: "FlowZip", path: program, type: "stdio", allowed_origins: [`chrome-extension://${id}/`] };
const key = `HKCU\\Software\\Microsoft\\Edge\\NativeMessagingHosts\\${manifest.name}`;
const tell = (path = program) => {
  const file = join(hosts, `${manifest.name}.json`);
  writeFileSync(file, JSON.stringify({ ...manifest, path }));
  // On Windows a browser looks for it in the registry, whatever its profile.
  if (process.platform === "win32") execFileSync("reg", ["add", key, "/ve", "/t", "REG_SZ", "/d", file, "/f"]);
};
tell();
// Where its own downloads go: set as a person would, as DevTools' way keeps extensions out of it.
mkdirSync(join(profile, "Default"));
writeFileSync(join(profile, "Default/Preferences"), JSON.stringify({ download: { default_directory: browserDownloads, prompt_for_download: false } }));
// The extension as it is installed: its access to sites and cookies comes with it.
const loaded = join(tmp, "extension");
cpSync(join(root, "extension/dist/chromium"), loaded, { recursive: true });
let browser;
const startBrowser = () => spawn(process.argv[2], [`--user-data-dir=${profile}`, "--headless=new", "--no-first-run", "--no-default-browser-check", "--remote-debugging-port=0",
  `--load-extension=${loaded}`, "--disable-features=DisableLoadExtensionCommandLineSwitch", "about:blank"], { env, stdio: "ignore" });

let state = async () => ({});
try {
  await until("the app", () => {
    if (app.exitCode !== null) throw new Error(`the app ended with ${app.exitCode}`);
    return existsSync(join(data, "inbox/up.answer"));
  }, 180_000);
  // Only now: an extension that has nothing to do is put to sleep.
  browser = startBrowser();
  const port = await until("the browser", () => existsSync(join(profile, "DevToolsActivePort")) && readFileSync(join(profile, "DevToolsActivePort"), "utf8").split("\n"));
  const ws = new WebSocket(`ws://127.0.0.1:${port[0]}${port[1]}`);
  await new Promise((r, no) => { ws.onopen = r; ws.onerror = no; });
  const waiting = new Map();
  let n = 0;
  ws.onmessage = (m) => { const d = JSON.parse(m.data); if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } };
  const cdp = async (method, params = {}, sessionId) => {
    const at = ++n;
    ws.send(JSON.stringify({ id: at, method, params, sessionId }));
    const d = await new Promise((r) => waiting.set(at, r));
    if (d.error) throw new Error(`${method}: ${d.error.message}`);
    return d.result;
  };
  const targets = async () => (await cdp("Target.getTargets", { filter: [{}] })).targetInfos;
  const worker = await until("the extension", async () => (await targets()).find((t) => t.url.startsWith(`chrome-extension://${id}/background`)));
  ok(`the extension runs, under the ID the app knows (${id})`);
  const attach = async (targetId) => (await cdp("Target.attachToTarget", { targetId, flatten: true })).sessionId;
  const run = async (session, expression, userGesture) => {
    const { result, exceptionDetails: e } = await cdp("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture }, session);
    if (e) throw new Error(e.exception?.description ?? e.text);
    return result.value;
  };
  const back = await attach(worker.targetId);
  await until("its scripts", () => run(back, "typeof flowzip === 'function'"));
  state = () => run(back, "Promise.all([settings(), ext.downloads.search({})])");
  const open = async (url) => attach((await cdp("Target.createTarget", { url })).targetId);
  await open(`${site}/`);
  await wait(500);
  // A tab for each: a page that starts several is asked about.
  const download = (url) => cdp("Target.createTarget", { url });
  const theirs = () => readdirSync(browserDownloads).filter((f) => !/\.(crdownload|tmp)$/.test(f) && !f.startsWith("."));

  // Chromium's own builds call themselves Chrome.
  ok(`it says which browser it is in (${await until("its first word", () => existsSync(join(data, "browsers")) && readdirSync(join(data, "browsers")).find((f) => f.endsWith(".seen")))})`);
  is("it reaches the app's program", (await run(back, "flowzip({ hello: true })")).ok, true);

  await download(`${zips}/zip/files.zip`);
  const zip = await until("the ZIP", () => items().find((i) => i.name === "files.zip" && i.status === "done"));
  is("a ZIP clicked in the browser is extracted by FlowZip", [zip.kind, zip.files], ["extract", 7]);
  await wait(400);
  is("and the browser keeps nothing of it", [theirs(), await run(back, "ext.downloads.search({}).then((d) => d.length)")], [[], 0]);

  await run(back, "ext.storage.local.set({ signins: false }).then(() => 1)");
  // Without the sign-in FlowZip is refused: the browser goes on with it.
  await download(`${site}/private.pdf.bin`);
  await until("the browser's own", () => theirs().some((f) => f.startsWith("private")));
  is("what FlowZip can't have stays with the browser", items().length, 1);
  is("and the popup can say why", /403/.test((await run(back, "settings()")).problem.why), true);

  // The same with it.
  await run(back, "ext.storage.local.set({ signins: true }).then(() => 1)");
  await download(`${site}/private.pdf.bin`);
  await until("the signed-in file", () => items().find((i) => i.name.startsWith("private") && i.status === "done"));
  ok("a file behind a sign-in comes with it");
  // One that only the browser gets, whatever is sent along.
  await download(`${site}/once.bin`);
  await until("the browser's once.bin", () => theirs().includes("once.bin"));
  ok("what only the browser can get stays with it, sign-in or not");

  await run(back, "ext.storage.local.set({ kinds: 'archives' })");
  await download(`${zips}/gen/30K/notes.bin`);
  await until("notes", () => theirs().some((f) => f.includes("notes")));
  is("only archives, when asked to", items().length, 2);
  await run(back, "ext.storage.local.set({ kinds: 'all' })");

  const wanted = (item) => run(back, `wanted(${JSON.stringify({ url: "https://a.test/x.bin", totalBytes: 5e6, ...item })})`);
  await run(back, "ext.storage.local.set({ kinds: 'archives', least: 10, sites: 'https://b.test/, *.c.test' })");
  is("a .torrent is taken, however small; a small ZIP, other files and named sites are not", [
    await wanted({ url: "https://a.test/x.torrent", totalBytes: 900 }), await wanted({ mime: "application/x-bittorrent", totalBytes: 900 }), await wanted({ url: "https://a.test/x.zip", totalBytes: 5e7 }),
    await wanted({ url: "https://a.test/x.zip" }), await wanted({ totalBytes: 5e7 }), await wanted({ url: "https://b.test/x.zip", totalBytes: 5e7 }), await wanted({ url: "https://a.test/x.zip", totalBytes: 5e7, referrer: "https://www.c.test/" }), await wanted({ url: "https://notc.test/x.zip", totalBytes: 5e7 }),
  ], [true, true, true, false, false, false, false, true]);
  await run(back, "ext.storage.local.set({ kinds: 'all', least: 0, sites: '' })");

  // Every link of a page, to choose from.
  const page = await open(`${site}/page`);
  await wait(600);
  await run(back, `ext.tabs.query({}).then((t) => pickLinks(t.find((t) => t.url?.endsWith("/page"))))`);
  const list = await attach((await until("the links' window", async () => (await targets()).find((t) => t.url.endsWith("/links.html")))).targetId);
  await until("the links", () => run(list, "typeof all !== 'undefined' && all.length > 0"));
  is("a page's links are listed, its files first", await run(list, "[all.length, shown().length, $('kind').value]"), [5, 4, "files"]);
  await run(list, "$('kind').value = 'music'; $('kind').onchange(); $('all').click(); 1");
  is("those chosen are counted", await run(list, "$('go').textContent"), "Download 2 files");
  if (process.argv[3]) { await cdp("Emulation.setDeviceMetricsOverride", { width: 640, height: 520, deviceScaleFactor: 2, mobile: false }, list); writeFileSync(process.argv[3].replace(/\.png$/, "-links.png"), Buffer.from((await cdp("Page.captureScreenshot", {}, list)).data, "base64")); }
  run(list, "$('go').click()").catch(() => {});
  await until("both songs", () => ["one.mp3", "two.mp3"].every((n) => items().some((i) => i.name === n && i.status === "done")));
  ok("and FlowZip downloads them all");

  // On web pages. What would be shown in FlowZip's window is only noted here.
  await run(back, "globalThis.really = flowzip; globalThis.said = []; flowzip = async (m) => (said.push(m), { ok: true }); ext.storage.local.set({ pages: true })");
  await until("pages.js", () => run(back, "ext.scripting.getRegisteredContentScripts().then((s) => s.length === 1)"));
  await cdp("Page.reload", {}, page);
  await wait(900);
  const mouse = async (type, x, y) => cdp("Input.dispatchMouseEvent", { type, x, y, button: type === "mouseMoved" ? "none" : "left", clickCount: 1 }, page);
  const click = async (x, y) => { await mouse("mouseMoved", x, y); await mouse("mousePressed", x, y); await mouse("mouseReleased", x, y); };
  await click(20, 18);
  is("a magnet link that is clicked goes to FlowZip", (await until("the magnet", () => run(back, "said[0]"))).show.slice(0, 20), "magnet:?xt=urn:btih:");
  // (Prevented: the browser would ask what to open it with, and take no more input meanwhile.)
  await run(page, "addEventListener('click', (e) => e.preventDefault()); document.querySelector('#magnet').click(); 1");
  await wait(300);
  is("but not one a script clicks", await run(back, "said.length"), 1);
  await mouse("mouseMoved", 300, 220);
  const at = await until("the button", () => run(page, "(() => { const b = document.querySelector('flowzip-button')?.getBoundingClientRect(); return b?.width ? [b.x + b.width / 2, b.y + b.height / 2] : null; })()"));
  await click(...at);
  is("a video has a button that sends its page", (await until("the video", () => run(back, "said[1]"))), { show: `${site}/page` });
  // A player that plays a stream: the extension sees the page load its playlist.
  await run(page, "fetch('/clip.m3u8').then((r) => r.text())");
  const seenNow = () => run(back, "ext.tabs.query({}).then(async (t) => (await Promise.all(t.map((x) => seenIn(x.id)))).flat().map((v) => [v.kind, v.url]))");
  is("a stream the page plays is seen", await until("the stream", async () => (await seenNow()).length && seenNow()), [["stream", `${site}/clip.m3u8`]]);
  await mouse("mouseMoved", 310, 230);
  await click(...(await until("the button again", () => run(page, "(() => { const b = document.querySelector('flowzip-button')?.getBoundingClientRect(); return b?.width ? [b.x + b.width / 2, b.y + b.height / 2] : null; })()"))));
  is("and the button sends the stream", (await until("the stream sent", () => run(back, "said[2]"))), { show: `${site}/clip.m3u8` });
  await run(back, "flowzip = really; ext.storage.local.set({ pages: false })");
  await until("no pages.js", () => run(back, "ext.scripting.getRegisteredContentScripts().then((s) => s.length === 0)"));
  ok("and it leaves the pages when it is turned off");

  // The app isn't running: it is started, and has it all the same.
  app.kill();
  await wait(1500);
  await download(`${zips}/zip/zip64.zip`);
  await until("the app started by the browser", () => items().find((i) => i.name === "zip64.zip" && i.status === "done"));
  ok("a download starts FlowZip when it isn't running");

  // FlowZip is gone. (Without a manifest here, the browser would find the one of a FlowZip that is
  // installed on this computer.)
  tell(join(tmp, "nothing"));
  const before = theirs().length;
  await download(`${zips}/zip/files.zip`);
  await until("the browser's ZIP", () => theirs().length > before);
  ok("without FlowZip the browser downloads as ever");
  const popup = await open(`chrome-extension://${id}/popup.html`);
  await wait(700);
  is("and the popup says where to get it", await run(popup, "[$('state').textContent, $('missing').hidden]"), ["App not found", false]);
  tell();
  await cdp("Page.reload", {}, popup);
  await wait(900);
  is("connected, it says so", await run(popup, "[$('state').textContent, $('missing').hidden, $('open').hidden]"), ["Connected", true, false]);
  is("and lists what FlowZip has", await until("the list", () => run(popup, "[...document.querySelectorAll('#list b')].map((b) => b.textContent).slice(0, 2)")), ["zip64.zip", "two.mp3"]);
  if (process.argv[3]) {
    await cdp("Emulation.setDeviceMetricsOverride", { width: 360, height: 470, deviceScaleFactor: 2, mobile: false }, popup);
    writeFileSync(process.argv[3], Buffer.from((await cdp("Page.captureScreenshot", {}, popup)).data, "base64"));
  }
  console.log("all passed");
} catch (e) {
  // Said where everyone can read it: the log is only for those who are signed in.
  if (process.env.GITHUB_ACTIONS) console.log(`::error::${`${e.stack}\n${JSON.stringify({ items: items(), inbox: readdirSync(join(data, "inbox")), app: app.exitCode })}`.slice(0, 3000).replaceAll("%", "%25").replaceAll("\n", "%0A")}`);
  const browserSays = await Promise.race([state(), wait(3000)]).catch(String);
  console.error(JSON.stringify({ browserSays, items: items(), inbox: readdirSync(join(data, "inbox")), downloads: readdirSync(browserDownloads), app: app.exitCode, browser: browser?.exitCode }, null, 1));
  throw e;
} finally {
  browser?.kill();
  app.kill();
  lab.kill();
  server.close();
  // The one the browser started.
  if (process.platform === "win32") {
    for (const [what, args] of [["taskkill", ["/F", "/IM", "flowzip-app.exe"]], ["reg", ["delete", key, "/f"]]]) {
      try { execFileSync(what, args, { stdio: "ignore" }); } catch { /* it isn't there */ }
    }
  } else spawn("pkill", ["-f", program]);
  await wait(800);
  rmSync(tmp, { recursive: true, force: true });
}
