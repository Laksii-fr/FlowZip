// Windows' real right-click menu, with the real app, as File Explorer uses both. The app runs with
// its usual data, so only where nobody has any: cargo build -p flowzip-app && node crates/flowzip-app/tests/menu.mjs
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

if (process.platform !== "win32" || !process.env.CI) throw new Error("only for Windows on CI");
const program = resolve(import.meta.dirname, "../../../target/debug/flowzip-app.exe");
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

const app = spawn(program, { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333" }, stdio: "inherit" });
try {
  const page = await until("the window", async () => {
    if (app.exitCode !== null) throw new Error(`the app ended with ${app.exitCode}`);
    return (await fetch("http://127.0.0.1:9333/json").then((r) => r.json()).catch(() => [])).find((t) => t.type === "page");
  }, 120_000);
  const ws = new WebSocket(page.webSocketDebuggerUrl), waiting = new Map();
  await new Promise((r, no) => { ws.onopen = r; ws.onerror = no; });
  ws.onmessage = (m) => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d.result); };
  let n = 0;
  const run = (expression) => new Promise((r) => { waiting.set(++n, (d) => r(d.result.value)); ws.send(JSON.stringify({ id: n, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } })); });
  await until("its list", () => run("!!document.querySelector('#categories li')"));

  const zip = "Create ZIP with FlowZip";
  is("an archive's menu", verbs("some & all.zip").sort(), [zip, "Extract here with FlowZip", "Extract to a folder with FlowZip", "Open with FlowZip"]);
  is("another file's", verbs("two.txt"), [zip]);
  is("a folder's", verbs("in"), [zip]);

  click("some & all.zip", "FlowZip.2");
  await until("the files beside it", () => existsSync(join(dir, "in (1)/three.txt")) && existsSync(join(dir, "one (1).txt")));
  await until("no folder left over", () => !existsSync(join(dir, "some & all")) && !existsSync(join(dir, "some & all (extracting)")));
  is("what was there stays", readFileSync(join(dir, "one.txt"), "utf8"), "one.txt");
  click("some & all.zip", "FlowZip.3");
  await until("the files in a folder", () => existsSync(join(dir, "some & all/in/three.txt")));
  ok("extracted into a folder");

  // A program start for each of them, and one list in the end.
  shell("$all = $f.Items(); $all.Filter(0x40, '*.txt'); $all.InvokeVerbEx('FlowZip.Zip')");
  await until("a ZIP of them all", () => run("document.querySelectorAll('#pack-sources .plain').length === 3"));
  ok("three files make one ZIP");

  const set = (on) => run(`(async () => { const { invoke } = window.__TAURI__.core, { settings } = await invoke("view"); await invoke("set", { settings: { ...settings, menu: ${on} } }); return 1; })()`);
  await set(false);
  is("switched off, it is gone", [verbs("some & all.zip"), verbs("in")], [[], []]);
  await set(true);
  is("and back again", verbs("in"), [zip]);
} finally {
  app.kill();
}
