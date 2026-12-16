// FlowZip's window. What there is to show comes from the Rust side as a whole ("view"); what is
// done here is asked of it (`call`), which answers with a new view.
import { folderOf, settingsPage } from "./settings.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);

let view = { items: [], settings: {}, free: null };
let shown = { status: "all", category: "all", search: "", sort: "added", list: false };
try { Object.assign(shown, JSON.parse(localStorage.shown ?? "{}"), { search: "" }); } catch { /* as new */ }

/** Ask the Rust side; what went wrong is said in the window, unless `quiet`. */
async function call(name, args, quiet) {
  try {
    const answer = await core.invoke(name, args);
    if (name === "set") view = await core.invoke("view");
    return answer;
  } catch (e) {
    if (quiet) throw e;
    toast(String(e));
  }
}

let toasted;
function toast(text) {
  $("toast").textContent = text;
  $("toast").hidden = false;
  clearTimeout(toasted);
  toasted = setTimeout(() => ($("toast").hidden = true), 6000);
}

// ---- Words

const categoryOf = (item) => {
  const all = view.settings.categories ?? [];
  return all.find((c) => c.id === item.category) ?? all.at(-1);
};

/** All of it is here, though a torrent may still be given to others. */
const finished = (i) => i.status === "done" || i.sharing;

const STATUSES = [
  ["all", "All", () => true],
  ["active", "Downloading", (i) => (i.status === "active" && !i.sharing) || i.status === "queued"],
  ["paused", "Paused", (i) => i.status === "paused"],
  ["done", "Finished", finished],
  ["failed", "Failed", (i) => i.status === "failed"],
];

function bytes(n) {
  if (n == null) return "size unknown";
  let unit = 0;
  while (n >= 1000 && unit < 4) { n /= 1024; unit++; }
  return `${unit && n < 10 ? n.toFixed(2) : unit && n < 100 ? n.toFixed(1) : Math.round(n)} ${["bytes", "KB", "MB", "GB", "TB"][unit]}`;
}
const speed = (n) => {
  if (!view.settings.bits) return `${bytes(n)}/s`;
  const m = (n * 8) / 1e6;
  return `${m < 10 ? m.toFixed(1) : Math.round(m)} Mbit/s`;
};
const count = (n, one, many = one + "s") => `${n.toLocaleString("en")} ${n === 1 ? one : many}`;
function left(seconds) {
  if (!isFinite(seconds)) return "";
  if (seconds < 60) return `${Math.max(1, Math.round(seconds))} s left`;
  if (seconds < 3600) return `${Math.round(seconds / 60)} min left`;
  return `${Math.floor(seconds / 3600)} h ${Math.round((seconds % 3600) / 60)} min left`;
}
function ago(time) {
  const s = Date.now() / 1000 - time;
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return new Date(time * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short" });
}
const from = (url) => {
  if (/^magnet:/i.test(url)) return "torrent";
   const u = new URL(url); return decodeURI(u.host + u.pathname).replace(/\/$/, ""); };

function stateOf(item) {
  const extract = item.kind === "extract" && !(item.archive && !item.unpack);
  switch (item.status) {
    case "queued": return item.tries ? "Retrying soon" : "Waiting";
    case "active": return item.sharing ? "Sharing" : extract ? "Extracting" : "Downloading";
    case "paused": return "Paused";
    case "failed": return "Failed";
    default: return extract ? "Extracted" : "Saved";
  }
}

function numbersOf(item) {
  const files = item.kind === "extract" && item.files ? count(item.files, "file") : null;
  if (item.status === "done") return [files, bytes(item.size ?? item.downloaded)];
  if (item.sharing) return [bytes(item.size), `${bytes(item.uploaded)} shared`, item.up > 0 && `${speed(item.up)} up`];
  if (item.status === "queued" && !item.downloaded) return [bytes(item.size)];
  const done = item.size ? `${bytes(item.downloaded)} of ${bytes(item.size)}` : bytes(item.downloaded || null);
  const running = item.status === "active" && item.speed > 0;
  return [done, running && speed(item.speed), running && item.size && left((item.size - item.downloaded) / item.speed), item.up > 0 && `${speed(item.up)} up`, files];
}

// ---- The downloads

const cards = new Map();

function makeCard(id) {
  const el = $("card").content.firstElementChild.cloneNode(true);
  const q = (s) => el.querySelector(s);
  const card = { el, q, drawn: "" };
  const ask = (on) => { q(".ask").hidden = !on; q(".foot").hidden = on; if (on) q(".ask .cancel").focus(); };
  q(".toggle").onclick = () => call(["paused", "failed"].includes(card.item.status) ? "resume" : "pause", { id });
  q(".reveal").onclick = () => call("open", { id, reveal: true });
  q(".open").onclick = () => call("open", { id, reveal: false });
  q(".remove").onclick = () => {
    const { item } = card;
    if (!view.settings.confirm_remove) return call("remove", { id, files: false });
    const partial = !finished(item) && !item.unpack && (item.kind !== "extract" || !!item.archive);
    q(".ask p").textContent = partial ? "Stop and remove this download? The part already downloaded is deleted." : "Remove this download?";
    q(".ask .trash").hidden = partial || !item.own || (item.kind === "extract" && !item.files && !item.unpack);
    ask(true);
  };
  q(".ask .cancel").onclick = () => { ask(false); q(".remove").focus(); };
  q(".ask .keep").onclick = () => call("remove", { id, files: false });
  q(".ask .trash").onclick = () => call("remove", { id, files: true });
  el.onkeydown = (e) => { if (e.key === "Escape" && !q(".ask").hidden) ask(false); };
  return card;
}

const set = (el, text) => { if (el.textContent !== text) el.textContent = text; };

function fillCard(card, item) {
  const { el, q } = card;
  const category = categoryOf(item);
  card.item = item;
  card.colour = category.colour;
  el.style.setProperty("--c", `var(--${category.colour})`);
  const name = item.kind !== "extract" ? item.name : item.own ? item.path.split(/[\\/]/).pop() : item.name.replace(/\.zip$/i, "");
  set(q("h3"), name);
  q("h3").title = item.path;
  set(q(".from"), from(item.url));
  set(q(".numbers"), numbersOf(item).filter(Boolean).join("  ·  "));
  const skipped = item.skipped.length;
  set(q(".problem"), item.error ? item.error[0].toUpperCase() + item.error.slice(1) + "." : skipped ? `${count(skipped, "file")} couldn't be extracted: ${item.skipped.slice(0, 2).join("; ")}${skipped > 2 ? "…" : ""}` : "");
  set(q(".category"), category.name);
  set(q(".state"), stateOf(item));
  set(q("time"), item.status === "active" && item.connections ? count(item.connections, item.kind === "torrent" ? "peer" : "connection") : ago(item.finished ?? item.added));
  const toggle = item.sharing ? ["pause", "Stop sharing"] : { active: ["pause", "Pause"], queued: ["pause", "Pause"], paused: ["play", "Resume"], failed: ["rotate-cw", "Try again"] }[item.status];
  q(".toggle").hidden = !toggle;
  if (toggle && q(".toggle").title !== toggle[1]) {
    q(".toggle use").setAttribute("href", `icons.svg#${toggle[0]}`);
    q(".toggle").title = toggle[1];
    q(".toggle").setAttribute("aria-label", toggle[1]);
  }
  q(".open").hidden = !finished(item);
  q(".reveal").hidden = !finished(item) && !(item.kind === "extract" && item.files);
  const percent = item.size ? Math.floor((100 * item.downloaded) / item.size) : 0;
  q(".map").setAttribute("aria-valuenow", percent);
  q(".map").setAttribute("aria-label", `${name}: ${percent}%`);
  drawMap(card);
}

/** The download as a wall of blocks, lit where its bytes are. */
function drawMap(card) {
  const canvas = card.q("canvas");
  const { clientWidth: w, clientHeight: h } = canvas;
  if (!w) return;
  const { item } = card;
  const size = shown.list ? 8 : 10, step = size + 3;
  const across = Math.floor((w + 3) / step), down = Math.max(1, Math.floor((h + 3) / step)), cells = across * down;
  const key = JSON.stringify([w, h, item.status, card.colour, item.parts.map((p) => p.map((x) => Math.round(x * cells * 4)))]);
  if (key === card.drawn) return;
  card.drawn = key;
  const scale = devicePixelRatio;
  canvas.width = w * scale;
  canvas.height = h * scale;
  const c = canvas.getContext("2d");
  c.scale(scale, scale);
  const style = getComputedStyle(card.el);
  const colour = style.getPropertyValue("--" + card.colour), off = style.getPropertyValue("--line-soft");
  const dim = { active: 1, done: 0.8, failed: 0.35 }[item.status] ?? 0.5;
  // Centred, whatever is left over.
  const x0 = Math.floor((w - across * step + 3) / 2), y0 = Math.floor((h - down * step + 3) / 2);
  for (let i = 0; i < cells; i++) {
    const [a, b] = [i / cells, (i + 1) / cells];
    let lit = 0;
    for (const [s, e] of item.parts) lit += Math.max(0, Math.min(b, e) - Math.max(a, s)) * cells;
    const x = x0 + (i % across) * step, y = y0 + Math.floor(i / across) * step;
    c.globalAlpha = 1;
    c.fillStyle = off;
    c.fillRect(x, y, size, size);
    if (lit > 0.01) {
      c.globalAlpha = dim * (0.3 + 0.7 * Math.min(1, lit));
      c.fillStyle = colour;
      c.fillRect(x, y, size, size);
    }
  }
}

const SORTS = {
  added: (a, b) => b.id - a.id,
  name: (a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }),
  size: (a, b) => (b.size ?? 0) - (a.size ?? 0),
};

function render() {
  const { items, settings } = view;
  if (!settings.categories) return;
  const search = shown.search.toLowerCase();
  const status = STATUSES.find((s) => s[0] === shown.status) ?? STATUSES[0];
  const matches = items
    .filter((i) => status[2](i) && (shown.category === "all" || categoryOf(i).id === shown.category))
    .filter((i) => !search || `${i.name} ${i.url}`.toLowerCase().includes(search))
    .sort(SORTS[shown.sort] ?? SORTS.added);

  const box = $("downloads");
  box.classList.toggle("list", shown.list);
  const keep = new Set(items.map((i) => i.id));
  for (const [id, card] of cards) if (!keep.has(id)) { card.el.remove(); cards.delete(id); }
  for (const i of items) if (!cards.has(i.id)) cards.set(i.id, makeCard(i.id));
  const order = matches.map((i) => cards.get(i.id).el);
  if (order.length !== box.children.length || order.some((el, n) => box.children[n] !== el)) box.replaceChildren(...order);
  for (const i of matches) fillCard(cards.get(i.id), i);

  side($("statuses"), STATUSES.map(([id, name, is]) => ({ id, name, n: items.filter(is).length })), "status");
  side($("categories"), settings.categories.map((c) => ({ ...c, n: items.filter((i) => categoryOf(i) === c).length })), "category");
  set($("count"), matches.length.toLocaleString("en"));
  set($("count-what"), matches.length === 1 ? "download" : "downloads");
  const total = items.reduce((n, i) => n + i.speed, 0);
  set($("speed"), total ? speed(total) : "");
  const running = items.some(STATUSES[1][2]);
  set($("all"), running ? "Pause all" : "Resume all");
  $("all").hidden = !running && !items.some((i) => i.status === "paused");
  $("view-cards").setAttribute("aria-pressed", !shown.list);
  $("view-list").setAttribute("aria-pressed", shown.list);
  $("sort").value = shown.sort;
  $("bar").hidden = $("downloads").hidden = !items.length;
  $("welcome").hidden = items.length > 0;
  $("nothing").hidden = !items.length || matches.length > 0;
  $("downloads").hidden ||= !matches.length;
  set($("disk-folder"), short(settings.folder));
  $("disk-folder").title = settings.folder ?? "";
  set($("disk-free"), view.free == null ? "" : `${bytes(view.free)} free`);
}

const short = (folder) => (folder ?? "").replace(/^(\/Users|\/home)\/[^/]+/, "~").replace(/^[A-Z]:\\Users\\[^\\]+/, "~");

/** A list of filters; pressing the chosen one shows everything again. */
function side(list, entries, what) {
  const made = JSON.stringify(entries.map((e) => [e.id, e.name, e.colour]));
  if (list.made !== made) {
    list.made = made;
    list.replaceChildren(...entries.map((e) => {
      const li = document.createElement("li"), b = document.createElement("button");
      if (e.colour) {
        const i = document.createElement("i");
        i.style.setProperty("--c", `var(--${e.colour})`);
        b.append(i);
      }
      const n = document.createElement("span");
      n.className = "mono";
      b.append(e.name, n);
      b.onclick = () => change({ [what]: shown[what] === e.id ? "all" : e.id });
      li.append(b);
      return li;
    }));
  }
  entries.forEach((e, n) => {
    const b = list.children[n].firstChild;
    b.setAttribute("aria-pressed", shown[what] === e.id);
    set(b.lastChild, String(e.n));
  });
}

function change(to) {
  Object.assign(shown, to);
  localStorage.shown = JSON.stringify(shown);
  render();
}

$("search").onfocus = () => $("settings").hidden || showSettings(false);
$("search").oninput = (e) => change({ search: e.target.value });
$("sort").onchange = (e) => change({ sort: e.target.value });
$("view-cards").onclick = () => change({ list: false });
$("view-list").onclick = () => change({ list: true });
$("clear").onclick = () => { $("search").value = ""; change({ status: "all", category: "all", search: "" }); };
$("all").onclick = () => {
  const running = view.items.filter(STATUSES[1][2]);
  if (running.length) for (const i of running) call("pause", { id: i.id });
  else for (const i of view.items.filter((i) => i.status === "paused")) call("resume", { id: i.id });
};
addEventListener("resize", () => { for (const c of cards.values()) if (c.item) drawMap(c); });

// ---- Add a link

let found = null, looks = 0, left_out = new Set(), folder = null, typing;
const FILES_SHOWN = 300;

function openAdd(url = "", look = null) {
  if ($("add").open) $("add").close();
  $("url").value = url;
  folder = null;
  forget();
  $("add").showModal();
  $("url").focus();
  if (look) found_is(look);
  else if (url) lookAt();
}

/** Nothing is known of the link. */
function forget() {
  looks++;
  found = null;
  $("found").hidden = $("looking").hidden = $("add-error").hidden = true;
  fillStart();
}

async function lookAt() {
  clearTimeout(typing);
  const url = $("url").value.trim();
  if (!url) return;
  forget();
  const mine = looks;
  $("looking").hidden = false;
  $("looking").firstChild.textContent = /^magnet:/i.test(url) ? "Asking the people who share it for its file list" : "Checking the link";
  try {
    const look = await call("look", { url }, true);
    if (mine === looks) found_is(look);
  } catch (e) {
    if (mine !== looks) return;
    const text = String(e);
    $("add-error").textContent = `${text[0].toUpperCase()}${text.slice(1)}`;
    $("add-error").hidden = false;
  } finally {
    if (mine === looks) $("looking").hidden = true;
  }
}

/** Show what the link leads to. */
function found_is(look) {
  found = look;
  left_out = new Set();
  $("pick-search").value = "";
  const extract = look.zip ? view.settings.extract : look.later && view.settings.unpack;
  for (const r of document.getElementsByName("kind")) r.checked = r.value === (extract ? "extract" : "file");
  $("found-name").value = look.name;
  // Its files were named by whoever made it.
  $("found-name").readOnly = !!look.torrent;
  $("again").textContent = look.torrent
    ? "This torrent is already in your list. Remove it there first to download it again."
    : "This link is already in your list. Adding it again downloads a second copy.";
  $("again").hidden = !look.again;
  $("add-category").replaceChildren(...view.settings.categories.map((c) => new Option(c.name, c.id)));
  $("add-category").value = look.category;
  $("found").hidden = false;
  fillFound();
}

const kind = () => found?.torrent ? "torrent" : document.querySelector("[name=kind]:checked")?.value;
/** Whether files can be left out. */
const picking = () => !!found?.files && kind() !== "file";
const good = () => found.files.filter((f) => !f[2]);
const picked = () => good().filter((f) => !left_out.has(f[0]));
const total = (files) => files.reduce((n, f) => n + f[1], 0);

function fillFound() {
  $("found-size").textContent = bytes(found.size);
  $("kinds").hidden = !found.zip && !found.later;
  const type = found.name.split(".").pop().toUpperCase().replace("7Z", "7z");
  option("kind-extract", ...(found.zip
    ? ["Extract while downloading", "Only the files inside. The ZIP itself is never saved."]
    : ["Extract after downloading", `Its files, in a folder of their own. The ${type} is ${view.settings.keep_archive ? "kept too" : "deleted once its files are out"}.`]));
  option("kind-file", `Save the ${type}`, "The archive as it is, to open later.");
  $("note").textContent = found.note ?? "";
  $("note").hidden = !found.note;
  $("inside").hidden = !picking();
  document.querySelector("#add-folder span").textContent = short(folder ?? folderOf(view.settings, $("add-category").value));
  if (!$("inside").hidden) fillFiles();
  fillStart();
}

function option(id, name, text) {
  const b = document.createElement("b");
  b.textContent = name;
  $(id).replaceChildren(b, text);
}

function fillFiles() {
  const search = $("pick-search").value.toLowerCase();
  const files = found.files.filter((f) => f[0].toLowerCase().includes(search));
  $("files").replaceChildren(...files.slice(0, FILES_SHOWN).map(([name, size, why]) => {
    const li = document.createElement("li"), label = document.createElement("label"), box = document.createElement("input");
    box.type = "checkbox";
    box.disabled = !!why;
    box.checked = !why && !left_out.has(name);
    box.onchange = () => { left_out[box.checked ? "delete" : "add"](name); fillPicked(); };
    const text = document.createElement("bdi"), path = document.createElement("span"), right = document.createElement("span");
    text.textContent = name;
    path.className = why ? "name no" : "name";
    path.title = why ? `${name}: ${why}` : name;
    path.append(text);
    right.className = "mono";
    right.textContent = why ? "can't extract" : bytes(size);
    label.append(box, path, right);
    li.append(label);
    return li;
  }));
  const hidden = files.length - FILES_SHOWN;
  $("more").hidden = hidden <= 0 && !found.unsafe_names;
  $("more").textContent = [
    hidden > 0 && `${count(hidden, "more file")}. Use Find a file to see them.`,
    found.unsafe_names > 0 && `${count(found.unsafe_names, "entry", "entries")} with an unsafe name will be skipped.`,
  ].filter(Boolean).join(" ");
  fillPicked();
}

function fillPicked() {
  const [some, all] = [picked(), good()];
  $("picked").textContent = some.length === all.length ? `All ${count(all.length, "file")}` : `${some.length.toLocaleString("en")} of ${count(all.length, "file")}`;
  $("pick-all").checked = some.length > 0 && some.length === all.length;
  $("pick-all").indeterminate = some.length > 0 && some.length < all.length;
  fillStart();
}

function fillStart() {
  const extract = found && kind() === "extract";
  const need = !found ? null : picking() ? total(picked()) : extract && found.zip ? null : found.size;
  const none = picking() && !picked().length;
  const tight = need != null && !folder && view.free != null && need > view.free;
  $("start").textContent = !found ? "Check link" : extract ? "Download and extract" : "Download";
  $("start").disabled = none || !!(found?.torrent && found.again);
  $("need").textContent = none ? "Choose at least one file" : need == null ? "" : `${extract && found.later ? "Needs more than" : "Needs"} ${bytes(need)}${folder || view.free == null ? "" : `, ${bytes(view.free)} free`}`;
  $("need").style.color = tight ? "var(--rose)" : "";
}

$("open-add").onclick = $("welcome-add").onclick = () => openAdd();
$("url").oninput = () => { forget(); clearTimeout(typing); typing = setTimeout(() => /^(https?:\/\/\S+\.\S+|magnet:\?\S+)/i.test($("url").value.trim()) && lookAt(), 600); };
$("open-torrent").onclick = async () => { const path = await call("choose_torrent"); if (path) openAdd(path); };
$("kinds").onchange = $("add-category").onchange = fillFound;
$("pick-search").oninput = fillFiles;
$("pick-search").onkeydown = (e) => { if (e.key === "Enter") e.preventDefault(); };
$("pick-all").onchange = (e) => { left_out = new Set(e.target.checked ? [] : good().map((f) => f[0])); fillFiles(); };
$("add-folder").onclick = async () => { folder = (await call("choose_folder")) ?? folder; fillFound(); };
$("add-form").onsubmit = async (e) => {
  e.preventDefault();
  if (!found) return lookAt();
  const extract = kind() === "extract", some = picking() && left_out.size > 0;
  const order = {
    url: found.url,
    name: $("found-name").value,
    category: $("add-category").value,
    size: picking() ? total(picked()) : extract && found.zip ? null : found.size,
    kind: kind(),
    folder,
    offer: found.offer,
    torrent: found.torrent,
    picked: some ? picked().map((f) => f[0]) : null,
  };
  $("start").disabled = true;
  if ((await call("add", { order })) != null) { $("add").close(); showSettings(false); $("clear").click(); }
  $("start").disabled = false;
};

// ---- Settings

const page = settingsPage({ root: $("settings-page"), nav: $("sections"), get: () => view.settings, call, short });
function showSettings(on) {
  $("settings").hidden = !on;
  $("home").hidden = on;
  $("open-settings").setAttribute("aria-pressed", on);
  if (on) page.open();
  else render();
}
$("open-settings").onclick = () => showSettings($("settings").hidden);
$("close-settings").onclick = () => showSettings(false);

// ---- The window

for (const d of document.querySelectorAll("dialog")) {
  d.querySelector("[data-close]").onclick = () => d.close();
  // Pressed beside it.
  d.onpointerdown = (e) => { if (e.target === d) d.close(); };
}
const busy = (e) => document.querySelector("dialog[open]") || e.target.closest?.("input, select, textarea");
addEventListener("keydown", (e) => {
  if (e.key === "/" && !busy(e)) { e.preventDefault(); $("search").select(); }
  if ((e.metaKey || e.ctrlKey) && e.key === ",") { e.preventDefault(); showSettings(true); }
  if (e.key === "Escape" && !$("settings").hidden && !busy(e)) showSettings(false);
  if ((e.metaKey || e.ctrlKey) && e.key === "n" && !document.querySelector("dialog[open]")) { e.preventDefault(); openAdd(); }
});
addEventListener("paste", (e) => {
  const text = e.clipboardData.getData("text").trim();
  if (!busy(e) && /^(https?:\/\/|magnet:\?)\S+$/i.test(text)) openAdd(text);
});
addEventListener("contextmenu", (e) => { if (!e.target.closest("input, .problem, .error")) e.preventDefault(); });
if (navigator.userAgent.includes("Mac")) document.documentElement.classList.add("mac");

event.listen("view", (e) => { view = e.payload; render(); });
// From the browser's extension; and torrents opened or dropped here, each a magnet link or a path.
const offers = [];
const offer = (one) => { offers.push(one); nextOffer(); };
event.listen("offer", (e) => offer(e.payload));
event.listen("torrent", (e) => offer(e.payload));
event.listen("tauri://drag-drop", (e) => e.payload.paths.filter((p) => /\.torrent$/i.test(p)).forEach(offer));
function nextOffer() {
  if ($("add").open || !offers.length) return;
  const next = offers.shift();
  if (typeof next === "string") return openAdd(next);
  openAdd(next.url, next);
  $("start").focus();
}
$("add").addEventListener("close", () => setTimeout(nextOffer));
view = (await call("view")) ?? view;
render();
// "5 min ago" moves on.
setInterval(render, 30_000);
