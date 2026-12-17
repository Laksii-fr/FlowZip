// Windows' real right-click menu and the browser's small window, with the real app, as File Explorer uses both. The app runs with
// its usual data, so only where nobody has any: node crates/flowzip-app/tests/menu.mjs
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

if (process.platform !== "win32" || !process.env.CI) throw new Error("only for Windows on CI");
const root = resolve(import.meta.dirname, "../../.."), program = join(root, "target/debug/flowzip-app.exe");
const dir = join(mkdtempSync(join(tmpdir(), "flowzip-menu-")), "my files");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (what, test, ms = 60_000) => { const end = Date.now() + ms; for (;;) { const v = await test(); if (v) return v; if (Date.now() > end) throw new Error(`not in time: ${what}`); await wait(200); } };
const ok = (what) => console.log(`ok  ${what}`);
const shell = (script) => execFileSync("powershell", ["-NoProfile", "-Command", `$ErrorActionPreference = 'Stop'; $f = (New-Object -ComObject Shell.Application).NameSpace('${dir}'); ${script}`], { encoding: "utf8" }).split(/\r?\n/).filter(Boolean);
const verbs = (name) => shell(`$f.ParseName('${name}').Verbs() | % { $_.Name }`).map((v) => v.replace("&", "")).filter((v) => v.includes("FlowZip"));
const click = (name, verb) => shell(`$f.ParseName('${name}').InvokeVerb('${verb}')`);
const is = (what, a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${what}: ${JSON.stringify(a)}, not ${JSON.stringify(b)}`); ok(what); };

mkdirSync(join(dir, "in"), { recursive: true });
for (const name of ["one.txt", "two.txt", "in/three.txt"]) writeFileSync(join(dir, name), name);
execFileSync("tar", ["-a", "-cf", "some & all.zip", "one.txt", "in"], { cwd: dir });

// The window is looked into through a port, which only its own settings open: WebView2 takes no word for
// it from the environment of a program that runs as administrator, as all do here.
const { app: { windows: [window] } } = JSON.parse(readFileSync(join(root, "crates/flowzip-app/tauri.conf.json"), "utf8"));
window.additionalBrowserArgs = "--remote-debugging-port=9333 --remote-allow-origins=*";
execFileSync("cargo", ["build", "--locked", "-p", "flowzip-app"], { cwd: root, stdio: "inherit", env: { ...process.env, TAURI_CONFIG: JSON.stringify({ app: { windows: [window] } }) } });
const app = spawn(program, { stdio: "inherit" });
try {
  const page = await until("the window", async () => {
    if (app.exitCode !== null) throw new Error(`the app ended with ${app.exitCode}`);
    return (await fetch("http://127.0.0.1:9333/json").then((r) => r.json()).catch(() => [])).find((t) => t.type === "page");
  }, 120_000);
  const look = async (page) => {
    const ws = new WebSocket(page.webSocketDebuggerUrl), waiting = new Map();
    await new Promise((r, no) => { ws.onopen = r; ws.onerror = no; });
    ws.onmessage = (m) => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d.result); };
    let n = 0;
    return (expression) => new Promise((r) => { waiting.set(++n, (d) => r(d.result.value)); ws.send(JSON.stringify({ id: n, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } })); });
  };
  const run = await look(page);
  await until("its list", () => run("!!document.querySelector('#categories li')"));

  const zip = "Create ZIP with FlowZip";
  is("an archive's menu", verbs("some & all.zip").sort(), [zip, "Extract here with FlowZip", "Extract to a folder with FlowZip", "Open with FlowZip"]);
  is("another file's", verbs("two.txt"), [zip]);
  is("a folder's", verbs("in"), [zip]);

  // Extracting has a small window, which goes by itself.
  const extracting = async () => (await fetch("http://127.0.0.1:9333/json").then((r) => r.json())).some((t) => t.url.includes("download.html"));
  click("some & all.zip", "FlowZip.2");
  await until("its small window", extracting);
  await until("the files beside it", () => existsSync(join(dir, "in (1)/three.txt")) && existsSync(join(dir, "one (1).txt")));
  await until("no folder left over", () => !existsSync(join(dir, "some & all")) && !existsSync(join(dir, "some & all (extracting)")));
  is("what was there stays", readFileSync(join(dir, "one.txt"), "utf8"), "one.txt");
  click("some & all.zip", "FlowZip.3");
  await until("the files in a folder", () => existsSync(join(dir, "some & all/in/three.txt")));
  ok("extracted into a folder");
  await until("the small windows to close", async () => !(await extracting()));
  ok("the small windows close by themselves");

  // A program start for each of them, and one list in the end.
  shell("$all = $f.Items(); $all.Filter(0x40, '*.txt'); $all.InvokeVerbEx('FlowZip.Zip')");
  await until("a ZIP of them all", () => run("document.querySelectorAll('#pack-sources .plain').length === 3"));
  ok("three files make one ZIP");

  const set = (on) => run(`(async () => { const { invoke } = window.__TAURI__.core, { settings } = await invoke("view"); await invoke("set", { settings: { ...settings, menu: ${on} } }); return 1; })()`);
  await set(false);
  is("switched off, it is gone", [verbs("some & all.zip"), verbs("in")], [[], []]);
  await set(true);
  is("and back again", verbs("in"), [zip]);

  // A download the browser hands over, as its extension leaves it: a small window of its own.
  const body = Buffer.alloc(300_000, "x");
  const server = createServer((_, res) => res.writeHead(200, { "content-type": "application/octet-stream", "content-length": body.length }).end(body)).listen(0, "127.0.0.1");
  await until("the site", () => server.address());
  const asked = join(process.env.APPDATA, "io.github.laksii-fr.flowzip/inbox/test.ask");
  writeFileSync(`${asked}.part`, JSON.stringify({ download: { url: `http://127.0.0.1:${server.address().port}/from-the-browser.bin`, size: body.length } }));
  renameSync(`${asked}.part`, asked);
  const small = await until("the small window", async () => (await fetch("http://127.0.0.1:9333/json").then((r) => r.json())).find((t) => t.url.includes("download.html")));
  const there = await look(small);
  await until("what it is", () => there("document.querySelector('#choices')?.hidden === false"));
  is("the small window shows the browser's download", await there("[document.querySelector('#name').value, document.querySelector('#start').textContent]"), ["from-the-browser.bin", "Start download"]);
  is("and the main one asks nothing", await run("document.querySelector('#add').open"), false);
  await there(`(() => { const $ = (s) => document.querySelector(s); $("#name").value = "renamed.bin"; $("#queue").value = "new"; $("#queue").onchange(); $("#start").click(); return 1; })()`);
  await until("the download", () => there("document.querySelector('#facts').textContent.includes('Finished')"));
  is("started in a new queue, it is downloaded and watched there", await run("window.__TAURI__.core.invoke('view').then((v) => [v.items.at(-1).name, v.items.at(-1).status, v.queues[0].name])"), ["renamed.bin", "done", "Main queue"]);
  await there("document.querySelector('#hide').click()");
  await until("it to close", async () => !(await fetch("http://127.0.0.1:9333/json").then((r) => r.json())).some((t) => t.url.includes("download.html")));
  ok("and it closes");
  server.close();
} catch (e) {
  // Said where everyone can read it: the log is only for those who are signed in.
  if (process.env.GITHUB_ACTIONS) console.log(`::error::${`${e.stack}\n${JSON.stringify({ app: app.exitCode })}`.slice(0, 3000).replaceAll("%", "%25").replaceAll("\n", "%0A")}`);
  const ps = (script) => execFileSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" });
  console.log(`the app: ${app.exitCode ?? "runs"}`);
  console.log(ps("Get-CimInstance Win32_Process -Filter \"Name = 'msedgewebview2.exe' OR Name = 'flowzip-app.exe'\" | % { $_.CommandLine.Substring(0, [Math]::Min(400, $_.CommandLine.Length)) }"));
  console.log(ps(`Get-ChildItem -Recurse -Name '${dir}'; reg query 'HKCU\\Software\\Classes\\*\\shell' /s; (New-Object -ComObject Shell.Application).NameSpace('${dir}').ParseName('some & all.zip').Verbs() | % { $_.Name }`));
  throw e;
} finally {
  app.kill();
}
