// A small window (`src/small.rs`): what the browser handed over is started here, and then watched. The
// same page extracts the user's own archives (`extract.js`), and says that the computer is about to be turned off.
import { drawMap } from "./map.js";
import { extractPage } from "./extract.js";
import { modes, queueChoice, THENS } from "./queues.js";
import { folderOf, icon, make } from "./settings.js";
import { windowButtons } from "./window.js";
import { bytes, count, from, left, short, speedIn } from "./words.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const call = (name, args) => core.invoke(name, args);

let view = { items: [], queues: [], settings: {}, free: null, power: null };
let look = null, folder = null, id = null, busy = false;
// Archives extracted from the right-click menu, all watched here: `id` is the one that is shown.
let batch = null, leaves = null;

const PAGES = ["ask", "extract", "watch", "power"];
/** Exactly as high as what is in it. */
let height = 0;
function fit() {
  const shown = PAGES.map($).find((el) => !el.hidden);
  const now = shown ? Math.ceil(shown.getBoundingClientRect().bottom) : 0;
  if (now && now !== height) call("fit", { height: height = now });
}

function show(which) {
  for (const one of PAGES) $(one).hidden = one !== which;
  fit();
}
function wrong(e) {
  const text = String(e);
  $("error").textContent = `${text[0].toUpperCase()}${text.slice(1)}`;
  $("error").hidden = false;
  fit();
}
const set = (el, text) => { if (el.textContent !== text) el.textContent = text; };

function type(el, name, category, kind) {
  const c = view.settings.categories?.find((c) => c.id === category) ?? view.settings.categories?.at(-1);
  el.style.setProperty("--c", `var(--${c?.colour ?? "sand"})`);
  const end = name.includes(".") ? name.split(".").pop() : "";
  const sign = { torrent: "magnet", video: "video" }[kind] ?? (/^[a-z0-9]{1,4}$/i.test(end) ? null : "arrow-down-to-line");
  el.replaceChildren(sign ? icon(sign) : end.toUpperCase());
}

// ---- Before it starts

const kind = () => look.torrent ? "torrent" : look.video ? "video" : document.querySelector("[name=kind]:checked")?.value;
const quality = () => look.video?.[$("quality").value || 0] ?? null;

// Of a torrent, files can be left out, unless there is only one.
const FILES_SHOWN = 300;
let left_out = new Set();
const picking = () => !!look?.torrent && look.files?.length > 1;
const picked = () => look.files.filter((f) => !left_out.has(f[0]));
const total = (files) => files.reduce((n, f) => n + f[1], 0);

function fillFiles() {
  const search = $("pick-search").value.toLowerCase();
  const files = look.files.filter((f) => f[0].toLowerCase().includes(search));
  $("files").replaceChildren(...files.slice(0, FILES_SHOWN).map(([name, size]) => {
    const box = make("input", { type: "checkbox", checked: !left_out.has(name) });
    box.onchange = () => { left_out[box.checked ? "delete" : "add"](name); fill(); };
    return make("li", {}, make("label", {}, box, make("span", { className: "name", title: name }, make("bdi", {}, name)), make("span", { className: "mono" }, bytes(size))));
  }));
  const hidden = files.length - FILES_SHOWN;
  $("files-more").hidden = hidden <= 0;
  set($("files-more"), hidden > 0 ? `${count(hidden, "more file")}. Use Find a file to see them.` : "");
}

function fillPicked() {
  const some = picked().length, all = look.files.length;
  set($("picked"), some === all ? `All ${count(all, "file")}` : `${some.toLocaleString("en")} of ${count(all, "file")}`);
  $("pick-all").checked = some === all;
  $("pick-all").indeterminate = some > 0 && some < all;
}

function found(it) {
  look = it;
  const { settings } = view;
  set($("title"), look.name);
  $("title").title = look.name;
  set($("where"), from(look.url).split("/")[0]);
  $("name").value = look.name;
  $("name").readOnly = !!look.torrent;
  $("category").replaceChildren(...settings.categories.map((c) => new Option(c.name, c.id)));
  $("category").value = look.category;
  $("kinds").hidden = !look.zip && !look.later;
  const extract = look.zip ? settings.extract : look.later && settings.unpack;
  for (const r of document.getElementsByName("kind")) r.checked = r.value === (extract ? "extract" : "file");
  set($("kind-extract"), look.zip ? "Extract while downloading" : "Extract after downloading");
  set($("kind-file"), `Save the ${look.name.split(".").pop().toUpperCase().replace("7Z", "7z")}`);
  $("quality-field").hidden = !look.video;
  $("quality").replaceChildren(...(look.video ?? []).map((q, i) => new Option(q.size ? `${q.label}, ${bytes(q.size)}` : q.label, i)));
  $("note").hidden = !look.note;
  set($("note"), look.note ?? "");
  $("again").hidden = !look.again;
  set($("again"), look.torrent ? "This torrent is already in your list. Remove it there first to download it again." : "This link is already in your list. Adding it again downloads a second copy.");
  left_out = new Set();
  $("pick-search").value = "";
  $("inside").hidden = !picking();
  if (picking()) fillFiles();
  $("looking").hidden = true;
  $("choices").hidden = false;
  fill();
  $("start").focus();
}

/** What depends on what is chosen. */
function fill() {
  type($("type"), look?.name ?? "", look?.category, look?.torrent ? "torrent" : look?.video ? "video" : "");
  if (picking()) fillPicked();
  const size = look?.video ? quality().size : picking() ? total(picked()) : look?.size;
  set($("size"), look ? (look.video && size == null ? "" : bytes(size)) : "");
  if (look) {
    set(document.querySelector("#folder span"), short(folder ?? folderOf(view.settings, $("category").value)));
    queueChoice($("queue"), view, true);
  }
  const queue = $("queue").value, running = view.queues.find((q) => String(q.id) === queue)?.running;
  $("new-queue").hidden = queue !== "new";
  set($("later"), queue ? "Add to queue" : "Download later");
  set($("start"), !queue ? "Start download" : running ? "Add to queue" : "Start queue");
  // To a queue that runs it is only added.
  $("later").hidden = !!running;
  $("later").disabled = $("start").disabled = !look || busy || !!(look.torrent && look.again) || (picking() && !picked().length);
  fit();
}

async function add(start) {
  if (!look || busy) return;
  if (!$("name").value.trim()) return $("name").focus();
  busy = true;
  $("error").hidden = true;
  fill();
  try {
    let queue = $("queue").value;
    if (queue === "new") {
      queue = await call("queue_add", { name: $("queue-name").value, mode: document.querySelector("[name=mode]:checked").value });
      // Should the rest fail, it is there to be chosen.
      view = await call("view");
      queueChoice($("queue"), view, true);
      $("queue").value = queue;
    }
    const extract = kind() === "extract";
    const order = {
      url: look.url, name: $("name").value, category: $("category").value, kind: kind(), folder,
      size: look.video ? quality().size : extract && look.zip ? look.files?.reduce((n, f) => n + (f[2] ? 0 : f[1]), 0) ?? null : picking() ? total(picked()) : look.size,
      offer: look.offer, torrent: look.torrent, quality: quality(), picked: picking() && left_out.size ? picked().map((f) => f[0]) : null, queue: queue ? Number(queue) : null, start, then: $("then").value,
    };
    const added = await call("add", { order });
    if (!start) return await call("close_small");
    id = added;
    view = await call("view");
    $("its-then").value = order.then;
    render();
    show("watch");
    $("hide").focus();
  } catch (e) {
    wrong(e);
  } finally {
    busy = false;
    if (id == null) fill();
  }
}

$("ask").onsubmit = (e) => { e.preventDefault(); add(true); };
$("later").onclick = () => add(false);
$("more").onclick = () => call("to_main", { ask: true }).catch(wrong);
$("category").onchange = $("kinds").onchange = $("quality").onchange = fill;
$("pick-search").oninput = () => { fillFiles(); fit(); };
$("pick-search").onkeydown = (e) => { if (e.key === "Enter") e.preventDefault(); };
$("pick-all").onchange = (e) => { left_out = new Set(e.target.checked ? [] : look.files.map((f) => f[0])); fillFiles(); fill(); };
$("queue").onchange = () => { fill(); if ($("queue").value === "new") $("queue-name").select(); };
$("folder").onclick = async () => { folder = (await call("choose_folder")) ?? folder; fill(); };
$("queue-name").value = "Main queue";
$("queue-modes").append(modes("mode", "one"));
for (const select of ["then", "its-then"]) $(select).append(...THENS.map(([id, text]) => new Option(text, id)));

// ---- While it downloads

let finished = false;
// Until when a second click on Cancel does it: what has come of a file is deleted.
let sure = 0;
function render() {
  if (view.power) renderPower();
  const its = (batch ?? [id]).map((id) => view.items.find((i) => i.id === id)).filter(Boolean);
  const bad = its.filter((i) => i.error);
  const item = its.find((i) => !["done", "failed"].includes(i.status)) ?? bad[0] ?? its.at(-1);
  if (!item) return call("close_small");
  id = item.id;
  finished = item.status === "done" || item.sharing;
  const queue = view.queues.find((q) => q.id === item.queue);
  type($("its-type"), item.name, item.category, item.kind);
  set($("its-name"), item.kind === "extract" && item.own && !item.local ? item.path.split(/[\\/]/).pop() : item.name);
  $("its-name").title = item.path;
  set($("its-folder"), short(item.kind === "extract" ? item.path : item.path.replace(/[\\/][^\\/]*$/, "")));
  const percent = item.size ? Math.min(100, Math.floor((100 * item.downloaded) / item.size)) : 0;
  set($("percent"), finished ? "" : item.size ? `${percent}%` : "");
  document.title = finished ? `Done: ${item.name}` : `${item.size ? `${percent}% ` : ""}${item.name}`;
  $("map").setAttribute("aria-valuenow", percent);
  $("map").setAttribute("aria-label", item.name);
  const colour = view.settings.categories.find((c) => c.id === item.category)?.colour ?? "sand";
  drawMap($("map").firstElementChild, { ...item, ...(finished && { status: "active", parts: [[0, 1]] }) }, colour);
  // Of several archives, each that failed.
  const problems = its.length > 1 ? bad.map((i) => `${i.name}: ${i.error}`) : item.error ? [`${item.error[0].toUpperCase()}${item.error.slice(1)}.`] : [];
  const missed = item.local ? its.flatMap((i) => i.skipped) : [];
  if (missed.length) problems.push(`${count(missed.length, "file")} couldn't be extracted: ${missed.slice(0, 2).join("; ")}${missed.length > 2 ? "…" : ""}`);
  $("problem").hidden = !problems.length;
  set($("problem"), problems.join("\n"));
  const extract = item.kind === "extract" && !(item.archive && !item.unpack), runs = item.status === "active" && !finished;
  const state = finished ? (extract ? "Extracted" : "Finished") : {
    queued: item.tries ? "Trying again soon" : item.local ? "Starting" : queue ? `Waits its turn in ${queue.name}` : "Waits for the others", active: item.doing ?? (item.local ? "Extracting" : extract ? "Extracting as it downloads" : "Downloading"), paused: "Paused", failed: "Failed",
  }[item.status];
  facts([
    ["Status", state],
    its.length > 1 && ["Archives", `${its.filter((i) => i.status === "done").length} of ${its.length} extracted`],
    !(its.length > 1 && finished) && [finished ? "Size" : item.local ? "Extracted" : "Downloaded", finished || !item.size ? bytes(item.size ?? item.downloaded) : `${bytes(item.downloaded)} of ${bytes(item.size)}`],
    runs && ["Speed", `${speedIn(item.speed, view.settings.bits)}${item.connections ? `, ${item.connections} ${item.kind === "torrent" ? "peers" : "connections"}` : ""}`],
    runs && ["Time left", item.speed && item.size ? left((item.size - item.downloaded) / item.speed).replace(/ left$/, "") : "Working it out"],
    extract && item.files > 0 && !(its.length > 1 && finished) && [item.local ? "Files" : "Files ready", item.files.toLocaleString("en")],
    queue && ["Queue", queue.name],
  ].filter(Boolean));
  $("then-field").hidden = finished || item.local;
  if (document.activeElement !== $("its-then")) $("its-then").value = item.then;
  set($("cancel"), finished ? "Show in folder" : Date.now() < sure ? "Really cancel?" : "Cancel");
  $("cancel").classList.toggle("red", !finished && Date.now() < sure);
  set($("hide"), finished ? "Close" : "Hide");
  set($("toggle"), finished ? "Open" : { paused: "Resume", failed: "Try again" }[item.status] ?? "Pause");
  fit();
  // It was a click in a menu: with nothing left to say, the window goes by itself.
  if (batch && leaves == null && its.every((i) => i.status === "done") && !problems.length) leaves = setTimeout(() => call("close_small"), 2500);
}
// Unless somebody is at it.
for (const what of ["pointermove", "keydown"]) addEventListener(what, () => leaves && clearTimeout(leaves));

function facts(all) {
  const list = $("facts"), names = all.map((f) => f[0]).join();
  if (list.names !== names) {
    list.names = names;
    list.replaceChildren(...all.map(([name]) => make("div", {}, make("dt", {}, name), make("dd", {}))));
  }
  all.forEach(([, text], n) => set(list.children[n].lastChild, text));
}

const said = (e) => { $("problem").textContent = String(e); $("problem").hidden = false; fit(); };
$("toggle").onclick = () => {
  const { status } = view.items.find((i) => i.id === id) ?? {};
  (finished ? call("open", { id, reveal: false }).then(() => call("close_small")) : call(["paused", "failed"].includes(status) ? "resume" : "pause", { id })).catch(said);
};
$("cancel").onclick = () => {
  if (finished) return call("open", { id, reveal: true }).catch(said);
  if (Date.now() > sure) {
    sure = Date.now() + 4000;
    setTimeout(render, 4001);
    return render();
  }
  // Half of an archive is of no use. Of a download, its part goes by itself.
  const ids = (batch ?? [id]).filter((id) => view.items.some((i) => i.id === id && i.status !== "done"));
  Promise.all(ids.map((id) => call("remove", { id, files: !!view.items.find((i) => i.id === id).local }))).then(() => call("close_small")).catch(said);
};
$("hide").onclick = () => call("close_small");
$("show-main").onclick = () => call("to_main", { ask: false });
$("its-then").onchange = () => call("set_then", { id, then: $("its-then").value });

// ---- Before the computer is turned off

const POWER = { sleep: ["Going to sleep", "Sleep now"], restart: ["Restarting", "Restart now"], shutdown: ["Shutting down", "Shut down now"] };
function renderPower() {
  if ($("power").hidden || !view.power) return;
  const [what, seconds] = view.power;
  set($("power-title"), `${POWER[what][0]} in ${seconds} s`);
  set($("power-now"), POWER[what][1]);
  $("power-left").style.setProperty("--left", `${(seconds / 60) * 100}%`);
  fit();
}
$("power-now").onclick = () => call("power", { go: true });
$("power-stop").onclick = () => call("power", { go: false });

// ---- The window

const leave = () => { if (!$("power").hidden) $("power-stop").click(); else call("close_small"); };
$("frame").hidden = !windowButtons(core, $("frame"), { small: true, close: leave });
addEventListener("keydown", (e) => { if (e.key === "Escape") leave(); });
addEventListener("contextmenu", (e) => { if (!e.target.closest("input, .error")) e.preventDefault(); });
// The fonts come later, and change how high it is.
document.fonts.ready.then(fit);

const extract = extractPage({ $, call, set, type, fit, removes: () => !!view.settings.remove_archive, started: async (added) => { id = added; view = await call("view"); render(); show("watch"); $("hide").focus(); } });
const given = await call("given");
event.listen("view", (e) => {
  view = e.payload;
  if (!$("power").hidden) renderPower();
  else if (!$("watch").hidden) render();
  else if (!$("ask").hidden) fill();
});
view = await call("view");
if (given === "power") {
  show("power");
  renderPower();
  $("power-stop").focus();
} else if (given?.archive) {
  show("extract");
  await extract(given.archive);
} else if (given?.watch) {
  batch = given.watch;
  render();
  show("watch");
} else {
  show("ask");
  if (given?.look) found(given.look);
  else if (given?.url) {
    set($("title"), /^magnet:/i.test(given.url) ? "Torrent" : from(given.url).split("/")[0]);
    $("looking").hidden = false;
    fill();
    try {
      found(await call("look", { url: given.url, password: null }));
    } catch (e) {
      // The tools for videos are fetched in the main window.
      if (String(e) === "video-tools") await call("to_main", { ask: true });
      else { $("looking").hidden = true; wrong(e); }
    }
  }
}
