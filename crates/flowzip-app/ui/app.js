// FlowZip's window. What there is to show comes from the Rust side as a whole ("view"); what is
// done here is asked of it (`call`), which answers with a new view.
import { appsPage } from "./apps.js";
import { folderOf, icon, settingsPage } from "./settings.js";
import { updates } from "./updates.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);

let view = { items: [], settings: {}, free: null };
let shown = { status: "all", category: "all", search: "", sort: "added", folded: false };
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
  if (/^file:/i.test(url)) return "on this computer";
   const u = new URL(url); return decodeURI(u.host + u.pathname).replace(/\/$/, ""); };

function stateOf(item) {
  if (item.doing && item.status === "active") return item.doing;
  if (item.kind === "pack" && ["active", "done"].includes(item.status)) return item.status === "done" ? "Created" : "Creating";
  const extract = item.kind === "extract" && !(item.archive && !item.unpack);
  switch (item.status) {
    case "queued": return item.tries ? "Retrying soon" : "Waiting";
    case "active": return item.sharing ? "Sharing" : extract ? "Extracting" : "Downloading";
    case "paused": return "Paused";
    case "failed": return "Failed";
    default: return extract ? "Extracted" : "Saved";
  }
}

/** What is said under a download's name. */
function aboutOf(item) {
  const files = ["extract", "pack"].includes(item.kind) && item.files ? count(item.files, "file") : null;
  const size = item.size ?? item.downloaded;
  if (item.status === "done") return [bytes(size), files, from(item.url).split("/")[0], ago(item.finished ?? item.added)];
  if (item.sharing) return ["Sharing", bytes(size), `${bytes(item.uploaded)} shared`, count(item.connections, "peer")];
  const done = !item.downloaded ? bytes(item.size) : item.size ? `${bytes(item.downloaded)} of ${bytes(item.size)}` : bytes(item.downloaded);
  const running = item.status === "active" && item.speed > 0 && item.size;
  return [stateOf(item) !== "Downloading" && stateOf(item), done, running && left((item.size - item.downloaded) / item.speed), files];
}

/** A download's kind, as its few letters or an icon. */
function typeOf(item) {
  if (item.kind === "torrent") return "#magnet";
  if (item.kind === "video") return "#video";
  const type = item.name.includes(".") ? item.name.split(".").pop() : "";
  return /^[a-z0-9]{1,4}$/i.test(type) ? type.toUpperCase() : "#arrow-down-to-line";
}

// ---- The downloads

const cards = new Map();

function makeCard(id) {
  const el = $("card").content.firstElementChild.cloneNode(true);
  const q = (s) => el.querySelector(s);
  const card = { el, q, drawn: "" };
  const ask = (on) => { q(".ask").hidden = !on; q(".acts").hidden = on; if (on) q(".ask .cancel").focus(); };
  q(".what").ondblclick = () => finished(card.item) && call("open", { id, reveal: false });
  q(".toggle").onclick = () => call(["paused", "failed"].includes(card.item.status) ? "resume" : "pause", { id });
  q(".reveal").onclick = () => call("open", { id, reveal: true });
  q(".open").onclick = () => call("open", { id, reveal: false });
  q(".remove").onclick = () => {
    const { item } = card;
    if (!view.settings.confirm_remove) return call("remove", { id, files: false });
    const partial = !finished(item) && item.kind !== "pack" && !item.unpack && (item.kind !== "extract" || !!item.archive);
    q(".ask p").textContent = partial ? "Stop and remove this download? The part already downloaded is deleted." : "Remove this download?";
    if (item.kind === "pack" && !finished(item)) q(".ask p").textContent = "Stop making this ZIP? Your files stay as they are.";
    q(".ask .trash").textContent = item.kind === "pack" ? "Move ZIP to trash" : "Move files to trash";
    q(".ask .trash").hidden = partial || (item.kind === "pack" && !finished(item)) || !item.own || (item.kind === "extract" && !item.files && !item.unpack);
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
  el.dataset.status = item.status;
  const name = item.kind !== "extract" ? item.name : item.own ? item.path.split(/[\\/]/).pop() : item.name.replace(/\.zip$/i, "");
  set(q("h3"), name);
  q("h3").title = `${name}\n${item.path}\n${from(item.url)}`;
  const type = typeOf(item);
  if (card.type !== type) {
    card.type = type;
    q(".type").replaceChildren(type[0] === "#" ? icon(type.slice(1)) : type);
  }
  q(".type").title = category.name;
  const skipped = item.skipped.length;
  const problem = item.error ? `${item.error[0].toUpperCase()}${item.error.slice(1)}.` : skipped ? `${count(skipped, "file")} ${item.kind === "pack" ? "left out" : "couldn't be extracted"}: ${item.skipped.slice(0, 2).join("; ")}${skipped > 2 ? "…" : ""}` : "";
  set(q(".numbers"), problem || aboutOf(item).filter(Boolean).join("  ·  "));
  q(".numbers").title = problem;
  q(".numbers").classList.toggle("problem", !!problem);
  set(q(".rate"), item.sharing ? (item.up ? `↑ ${speed(item.up)}` : "") : item.status === "active" && item.speed ? `${item.local ? "" : "↓ "}${speed(item.speed)}` : "");
  q(".rate").title = item.connections ? count(item.connections, item.kind === "torrent" ? "peer" : "connection") + (item.up && !item.sharing ? `, ${speed(item.up)} up` : "") : "";
  const toggle = item.sharing ? ["pause", "Stop sharing"] : { active: ["pause", "Pause"], queued: ["pause", "Pause"], paused: ["play", "Resume"], failed: ["rotate-cw", "Try again"] }[item.status];
  q(".toggle").hidden = !toggle;
  if (toggle && q(".toggle").title !== toggle[1]) {
    q(".toggle use").setAttribute("href", `icons.svg#${toggle[0]}`);
    q(".toggle").title = toggle[1];
    q(".toggle").setAttribute("aria-label", toggle[1]);
  }
  // Sharing has one more to press: two clicks on its name open it.
  q(".open").hidden = item.status !== "done";
  q(".reveal").hidden = !finished(item) && !(item.kind === "extract" && item.files);
  const percent = item.size ? Math.floor((100 * item.downloaded) / item.size) : 0;
  q(".map").hidden = finished(item);
  q(".map").setAttribute("aria-valuenow", percent);
  q(".map").setAttribute("aria-label", `${name}: ${percent}%`);
  drawMap(card);
}

/** The download as a line of blocks, lit where its bytes are. */
function drawMap(card) {
  const canvas = card.q("canvas"), w = canvas.clientWidth;
  if (!w) return;
  const { item } = card;
  const size = 5, step = 7, cells = Math.floor((w + 2) / step);
  const key = JSON.stringify([w, devicePixelRatio, item.status, card.colour, item.parts.map((p) => p.map((x) => Math.round(x * cells * 4)))]);
  if (key === card.drawn) return;
  card.drawn = key;
  canvas.width = w * devicePixelRatio;
  canvas.height = size * devicePixelRatio;
  const c = canvas.getContext("2d");
  c.scale(devicePixelRatio, devicePixelRatio);
  const style = getComputedStyle(card.el);
  const colour = style.getPropertyValue("--" + card.colour), off = style.getPropertyValue("--line-soft");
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
    .filter((i) => status[2](i) && (shown.category === "all" || categoryOf(i).id === shown.category || !settings.categories.some((c) => c.id === shown.category)))
    .filter((i) => !search || `${i.name} ${i.url}`.toLowerCase().includes(search))
    .sort(SORTS[shown.sort] ?? SORTS.added);
  // What still needs time comes first.
  const groups = [["In progress", matches.filter((i) => !finished(i))], ["Finished", matches.filter(finished)]].filter((g) => g[1].length);

  const box = $("downloads");
  const keep = new Set(items.map((i) => i.id));
  for (const [id, card] of cards) if (!keep.has(id)) { card.el.remove(); cards.delete(id); }
  for (const i of items) if (!cards.has(i.id)) cards.set(i.id, makeCard(i.id));
  const order = groups.flatMap(([name, its]) => [...(groups.length > 1 ? [heading(name)] : []), ...its.map((i) => cards.get(i.id).el)]);
  if (order.length !== box.children.length || order.some((el, n) => box.children[n] !== el)) box.replaceChildren(...order);
  for (const i of matches) fillCard(cards.get(i.id), i);

  tabs(STATUSES.map(([id, name, is]) => ({ id, name, n: items.filter(is).length })).filter((t) => t.n || t.id === "all" || t.id === shown.status));
  types([{ id: "all", name: "All types", colour: "text-2", n: items.length },
    ...settings.categories.map((c) => ({ ...c, n: items.filter((i) => categoryOf(i) === c).length }))]);
  $("sort").value = shown.sort;
  const total = items.reduce((n, i) => n + (i.local ? 0 : i.speed), 0);
  set($("speed"), total ? `↓ ${speed(total)}` : "");
  const running = items.some(STATUSES[1][2]);
  set($("all"), running ? "Pause all" : "Resume all");
  $("all").hidden = !running && !items.some((i) => i.status === "paused");
  $("bar").hidden = !items.length;
  $("welcome").hidden = items.length > 0;
  $("nothing").hidden = !items.length || matches.length > 0;
  $("downloads").hidden = !matches.length;
  set($("disk-folder"), short(settings.folder));
  $("disk-folder").title = settings.folder ?? "";
  set($("disk-free"), view.free == null ? "" : `${bytes(view.free)} free`);
}

const headings = {};
function heading(name) {
  headings[name] ??= Object.assign(document.createElement("h2"), { textContent: name });
  return headings[name];
}

const short = (folder) => (folder ?? "").replace(/^(\/Users|\/home)\/[^/]+/, "~").replace(/^[A-Z]:\\Users\\[^\\]+/, "~");

function tabs(entries) {
  const list = $("statuses"), made = JSON.stringify(entries.map((e) => e.id));
  if (list.made !== made) {
    list.made = made;
    list.replaceChildren(...entries.map((e) => {
      const li = document.createElement("li"), b = document.createElement("button"), n = document.createElement("span");
      n.className = "mono";
      b.append(e.name, n);
      b.onclick = () => change({ status: e.id });
      li.append(b);
      return li;
    }));
  }
  entries.forEach((e, n) => {
    const b = list.children[n].firstChild;
    b.setAttribute("aria-pressed", shown.status === e.id);
    set(b.lastChild, String(e.n));
  });
}

const ICONS = ["archive", "video", "music", "image", "document", "program", "other"];

/** The sidebar: what kinds of downloads there are, or only their icons while it is folded. */
function types(entries) {
  const list = $("categories"), made = JSON.stringify(entries.map((e) => [e.id, e.name, e.colour]));
  if (list.made !== made) {
    list.made = made;
    list.replaceChildren(...entries.map((e) => {
      const li = document.createElement("li"), b = document.createElement("button"), name = document.createElement("span"), n = document.createElement("span");
      name.textContent = e.name;
      n.className = "mono";
      const sign = icon(e.id === "all" ? "layers" : ICONS.includes(e.id) ? e.id : "folder");
      sign.style.color = `var(--${e.colour})`;
      b.append(sign, name, n);
      b.onclick = () => change({ category: e.id });
      li.append(b);
      return li;
    }));
  }
  // One that was deleted.
  const chosen = entries.some((e) => e.id === shown.category) ? shown.category : "all";
  entries.forEach((e, n) => {
    const b = list.children[n].firstChild;
    b.setAttribute("aria-pressed", chosen === e.id);
    b.setAttribute("aria-label", `${e.name}, ${count(e.n, "download")}`);
    b.title = shown.folded ? `${e.name} (${e.n})` : "";
    b.classList.toggle("none", !e.n);
    set(b.lastChild, e.n ? String(e.n) : "");
  });
  $("types").classList.toggle("folded", shown.folded);
  $("fold").setAttribute("aria-expanded", !shown.folded);
  $("fold").title = `${shown.folded ? "Show" : "Fold"} the sidebar (${navigator.userAgent.includes("Mac") ? "⌘" : "Ctrl+"}B)`;
}

function change(to) {
  Object.assign(shown, to);
  localStorage.shown = JSON.stringify(shown);
  render();
}

$("search").oninput = (e) => change({ search: e.target.value });
$("sort").onchange = (e) => change({ sort: e.target.value });
$("fold").onclick = () => change({ folded: !shown.folded });
$("clear").onclick = () => { $("search").value = ""; change({ status: "all", category: "all", search: "" }); };
$("all").onclick = () => {
  const running = view.items.filter(STATUSES[1][2]);
  if (running.length) for (const i of running) call("pause", { id: i.id });
  else for (const i of view.items.filter((i) => i.status === "paused")) call("resume", { id: i.id });
};
addEventListener("resize", () => { for (const c of cards.values()) if (c.item) drawMap(c); });

// ---- Add a link

/** A file on this computer, as the system or a drop names it. */
const isPath = (text) => /^(\/|[a-z]:\\|\\\\)/i.test(text);
const OPENS = /\.(zip|rar|7z|tar|t?gz|t?xz|t?bz2|t?zst|torrent|[rz]\d+|(7z|zip)\.\d+)$/i;
const LINK = /^(https?:\/\/|magnet:\?)\S+$/i;

let found = null, looks = 0, left_out = new Set(), folder = null, typing;
const FILES_SHOWN = 300;

function openAdd(url = "", look = null) {
  if ($("add").open) $("add").close();
  $("url").value = url;
  folder = null;
  forget();
  // A file of the user's own has no address to change.
  $("address").hidden = isPath(url);
  $("add-title").textContent = isPath(url) && !/\.torrent$/i.test(url) ? "Extract archive" : "New download";
  $("add").showModal();
  if (isPath(url)) $("start").focus();
  else $("url").focus();
  if (look) found_is(look);
  else if (url) lookAt();
}

/** Nothing is known of the link. */
function forget() {
  looks++;
  found = null;
  $("open-torrent").hidden = false;
  $("fetch-tools").hidden = true;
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
  $("looking").firstChild.textContent = isPath(url) ? "Opening the file" : /^magnet:/i.test(url) ? "Asking the people who share it for its file list" : /(youtube\.com|youtu\.be|vimeo\.com|tiktok\.com)/i.test(url) ? "Looking for the video" : "Checking the link";
  try {
    const look = await call("look", { url }, true);
    if (mine === looks) found_is(look);
  } catch (e) {
    if (mine !== looks) return;
    const text = String(e);
    if (text === "video-tools") return offerTools();
    $("add-error").textContent = `${text[0].toUpperCase()}${text.slice(1)}`;
    $("add-error").hidden = false;
  } finally {
    if (mine === looks) $("looking").hidden = true;
  }
}

/** The page may have a video, and there is nothing to look for it with yet. */
async function offerTools() {
  const mine = looks;
  $("fetch-tools").hidden = false;
  $("open-torrent").hidden = $("start").disabled = true;
  const fill = (t) => {
    const on = t.getting != null;
    $("get-tools").disabled = on;
    $("get-tools").textContent = on ? `Getting the tools, ${Math.floor(t.getting * 100)}%` : t.problem ? "Try again" : "Get the tools";
    $("tools-meter").hidden = !on;
    $("tools-meter").setAttribute("aria-valuenow", Math.floor((t.getting ?? 0) * 100));
    $("tools-meter").firstElementChild.style.width = `${(t.getting ?? 0) * 100}%`;
    $("tools-error").hidden = on || !t.problem;
    $("tools-error").textContent = t.problem ?? "";
  };
  const watch = async () => {
    for (;;) {
      const t = await call("video_tools");
      // Another link is looked at, or none: they are fetched all the same.
      if (mine !== looks || !t) return;
      fill(t);
      if (t.ready) return lookAt();
      if (t.getting == null) return;
      await new Promise((r) => setTimeout(r, 300));
    }
  };
  $("get-tools").onclick = () => { call("get_video_tools", {}, true).catch(() => {}); fill({ getting: 0 }); setTimeout(watch, 200); };
  watch();
}

/** Show what the link leads to. */
function found_is(look) {
  found = look;
  left_out = new Set();
  $("pick-search").value = $("password").value = "";
  $("unlock-error").hidden = true;
  const extract = look.local || (look.zip ? view.settings.extract : look.later && view.settings.unpack);
  for (const r of document.getElementsByName("kind")) r.checked = r.value === (extract ? "extract" : "file");
  $("found-name").value = look.name;
  $("quality-field").hidden = !look.video;
  $("quality").replaceChildren(...(look.video ?? []).map((q, i) => new Option(q.size ? `${q.label}, ${bytes(q.size)}` : q.label, i)));
  $("name-is").textContent = look.local ? "Into a new folder named" : "Save as";
  $("category-field").hidden = look.local;
  // Its files were named by whoever made it.
  $("found-name").readOnly = !!look.torrent;
  $("again").textContent = look.torrent
    ? "This torrent is already in your list. Remove it there first to download it again."
    : "This link is already in your list. Adding it again downloads a second copy.";
  $("again").hidden = !look.again;
  $("add-category").replaceChildren(...view.settings.categories.map((c) => new Option(c.name, c.id)));
  $("add-category").value = look.category;
  $("found").hidden = false;
  if (look.locked) setTimeout(() => $("password").focus());
  $("open-torrent").hidden = true;
  fillFound();
}

/** The chosen way to have a video. */
const quality = () => found?.video?.[$("quality").value || 0] ?? null;
const kind = () => found?.torrent ? "torrent" : found?.video ? "video" : document.querySelector("[name=kind]:checked")?.value;
/** Whether files can be left out. */
const picking = () => !!found?.files && kind() !== "file";
const good = () => found.files.filter((f) => !f[2]);
const picked = () => good().filter((f) => !left_out.has(f[0]));
const total = (files) => files.reduce((n, f) => n + f[1], 0);

function fillFound() {
  if (found.video) found.size = quality().size;
  $("found-size").textContent = found.size == null && found.video ? "" : bytes(found.size);
  $("kinds").hidden = found.local || (!found.zip && !found.later);
  $("unlock").hidden = !found.locked;
  const type = found.name.split(".").pop().toUpperCase().replace("7Z", "7z");
  $("kind-extract").textContent = found.zip ? "Extract while downloading" : "Extract after downloading";
  $("kind-file").textContent = `Save the ${type}`;
  $("kind-hint").textContent = kind() !== "extract" ? "The archive as it is, to open later."
    : found.zip ? "Only the files inside. The ZIP itself is never saved."
    : `Its files, in a folder of their own. The ${type} is ${view.settings.keep_archive ? "kept too" : "deleted once its files are out"}.`;
  $("note").textContent = found.note ?? "";
  $("note").hidden = !found.note;
  $("inside").hidden = !picking();
  document.querySelector("#add-folder span").textContent = short(folder ?? (found.local ? beside($("url").value) : folderOf(view.settings, $("add-category").value)));
  if (!$("inside").hidden) fillFiles();
  fillStart();
}

/** Open one file of an archive, the rest of which stays there. An archive in it is shown here. */
async function peek(name, row) {
  const mine = looks, into = folder ?? beside($("url").value);
  for (const r of $("files").querySelectorAll(".opening")) r.classList.remove("opening");
  row.classList.add("opening");
  $("unlock-error").hidden = true;
  try {
    const inner = await call("peek", { url: found.url, name, password: found.password ?? null }, true);
    if (!inner || mine !== looks) return;
    openAdd(inner);
    // Not beside it, where FlowZip keeps it only for now.
    folder = into;
  } catch (e) {
    if (mine !== looks) return;
    $("unlock-error").textContent = `${name.split("/").pop()}: ${e}`;
    $("unlock-error").hidden = false;
    $("unlock-error").scrollIntoView({ block: "nearest" });
  } finally {
    row.classList.remove("opening");
  }
}

/** The folder the file `path` is in. */
const beside = (path) => path.replace(/[\\/][^\\/]*$/, "") || "/";

/** Look into an archive again, with its password. */
async function unlock() {
  const password = $("password").value, mine = looks;
  if (!password) return $("password").focus();
  $("unlock-it").disabled = true;
  try {
    const look = await call("look", { url: $("url").value, password }, true);
    if (mine !== looks) return;
    const named = $("found-name").value;
    found_is({ ...look, password });
    $("found-name").value = named;
    $("start").focus();
  } catch (e) {
    if (mine !== looks) return;
    $("unlock-error").textContent = `${e}`;
    $("unlock-error").hidden = false;
    $("password").select();
  } finally {
    $("unlock-it").disabled = false;
  }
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
    if (found.local && !why && !found.locked) {
      const open = document.createElement("button");
      Object.assign(open, { type: "button", className: "act", title: "Open without extracting", onclick: () => peek(name, li) });
      open.setAttribute("aria-label", `Open ${name} without extracting it`);
      open.append(icon("external"));
      label.ondblclick = () => peek(name, li);
      li.append(open);
    }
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
  $("start").textContent = !found ? "Check link" : found.local ? "Extract" : extract ? "Download and extract" : "Download";
  $("start").disabled = none || !!found?.locked || (!found && isPath($("url").value)) || !!(found?.torrent && found.again);
  $("need").textContent = none ? "Choose at least one file" : need == null ? "" : `${extract && found.later && !picking() ? "Needs more than" : "Needs"} ${bytes(need)}${folder || view.free == null ? "" : `, ${bytes(view.free)} free`}`;
  $("need").style.color = tight ? "var(--rose)" : "";
}

$("paste").onsubmit = (e) => { e.preventDefault(); openAdd($("link").value.trim()); $("link").value = ""; };
// A pasted link is looked at without another key.
$("link").addEventListener("paste", (e) => {
  const text = e.clipboardData.getData("text").trim();
  if (LINK.test(text)) { e.preventDefault(); openAdd(text); }
});
$("url").oninput = () => { forget(); clearTimeout(typing); typing = setTimeout(() => /^(https?:\/\/\S+\.\S+|magnet:\?\S+)/i.test($("url").value.trim()) && lookAt(), 600); };
$("open-torrent").onclick = $("open-file").onclick = async () => { const path = await call("choose_file"); if (path) openAdd(path); };
$("unlock-it").onclick = unlock;
$("password").onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); unlock(); } };
$("kinds").onchange = $("add-category").onchange = $("quality").onchange = fillFound;
$("pick-search").oninput = fillFiles;
$("pick-search").onkeydown = (e) => { if (e.key === "Enter") e.preventDefault(); };
$("pick-all").onchange = (e) => { left_out = new Set(e.target.checked ? [] : good().map((f) => f[0])); fillFiles(); };
$("add-folder").onclick = async () => { folder = (await call("choose_folder")) ?? folder; fillFound(); };
$("add-form").onsubmit = async (e) => {
  e.preventDefault();
  if (!found) return lookAt();
  if (found.locked) return unlock();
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
    quality: quality(),
    local: found.local,
    password: found.password ?? null,
    picked: some ? picked().map((f) => f[0]) : null,
  };
  $("start").disabled = true;
  if ((await call("add", { order })) != null) { $("add").close(); showSettings(false); $("clear").click(); }
  $("start").disabled = false;
};

// ---- Create a ZIP

/** What goes in: path, whether it is a folder, bytes, files. */
let sources = [], into = null, named = false, gathers = 0, leftOut = 0;

function openPack(paths = []) {
  if ($("add").open) $("add").close();
  if (!$("pack").open) {
    [sources, into, named, leftOut] = [[], null, false, 0];
    $("pack-name").value = $("pack-password").value = "";
    $("pack-error").hidden = true;
    reveal(false);
    $("pack").showModal();
  }
  fillPack();
  if (paths.length) gather(paths);
}

async function gather(paths) {
  const all = [...sources.map((s) => s[0]), ...paths.filter((p) => !sources.some((s) => s[0] === p))];
  if (!all.length) { sources = []; leftOut = 0; return fillPack(); }
  const mine = ++gathers;
  $("pack-error").hidden = true;
  $("pack-count").textContent = "Looking at them…";
  try {
    const got = await call("gather", { paths: all }, true);
    if (mine !== gathers || !$("pack").open) return;
    sources = got.sources;
    leftOut = got.left_out;
    into ??= got.folder;
    if (!named) $("pack-name").value = got.name;
  } catch (e) {
    if (mine !== gathers) return;
    $("pack-error").textContent = `${e}`;
    $("pack-error").hidden = false;
  }
  fillPack();
}

function fillPack() {
  const size = sources.reduce((n, s) => n + s[2], 0), files = sources.reduce((n, s) => n + s[3], 0);
  $("pack-sources").replaceChildren(...sources.map(([path, folder, bytesIn, filesIn], at) => {
    const li = document.createElement("li"), name = document.createElement("span"), right = document.createElement("span"), gone = document.createElement("button");
    name.className = "plain";
    name.textContent = path.split(/[\\/]/).pop();
    name.title = path;
    right.className = "mono";
    right.textContent = folder ? `${count(filesIn, "file")}, ${bytes(bytesIn)}` : bytes(bytesIn);
    Object.assign(gone, { type: "button", className: "act", title: "Take out", onclick: () => { sources.splice(at, 1); gather([]); } });
    gone.setAttribute("aria-label", `Take out ${name.textContent}`);
    gone.append(icon("x"));
    li.append(icon(folder ? "folder" : "other"), name, right, gone);
    return li;
  }));
  if (!sources.length) {
    const li = document.createElement("li");
    li.className = "empty";
    li.textContent = "Add files or folders, or drop them here.";
    $("pack-sources").append(li);
  }
  $("pack-count").textContent = sources.length ? count(files, "file") : "";
  $("pack-note").hidden = !leftOut;
  $("pack-note").textContent = `${count(leftOut, "link")} in there will be left out.`;
  document.querySelector("#pack-folder span").textContent = into ? short(into) : "Beside your files";
  $("pack-need").textContent = sources.length ? `${bytes(size)} before compressing` : "";
  $("pack-sealed").hidden = !$("pack-password").value;
  $("pack-start").disabled = !sources.length;
}

function reveal(on) {
  $("pack-password").type = on ? "text" : "password";
  $("pack-show").textContent = on ? "Hide" : "Show";
  $("pack-show").setAttribute("aria-pressed", on);
}

$("open-pack").onclick = $("make-zip").onclick = () => openPack();
for (const [id, folders] of [["pack-files", false], ["pack-folders", true]]) $(id).onclick = async () => { const paths = await call("choose_sources", { folders }); if (paths?.length) gather(paths); };
$("pack-folder").onclick = async () => { into = (await call("choose_folder")) ?? into; fillPack(); };
$("pack-name").oninput = () => (named = true);
$("pack-password").oninput = fillPack;
$("pack-show").onclick = () => reveal($("pack-password").type === "password");
$("pack-form").onsubmit = async (e) => {
  e.preventDefault();
  if (!sources.length) return;
  $("pack-start").disabled = true;
  try {
    await call("pack", { order: { sources: sources.map((s) => s[0]), name: $("pack-name").value, folder: into, press: $("pack-press").value, password: $("pack-password").value || null } }, true);
    $("pack-password").value = "";
    $("pack").close();
    showSettings(false);
    $("clear").click();
  } catch (e) {
    $("pack-error").textContent = `${e}`;
    $("pack-error").hidden = false;
  }
  fillPack();
};

// ---- Adding the extension to a browser, which only the user can do

/** Show how to add it to `browser`, and say so once it works; `then` is called when closed. */
async function extend(browser, then) {
  const mac = navigator.userAgent.includes("Mac");
  const folder = await call("place_extension");
  if (!folder) return;
  if (browser.store) return call("open_browser", { id: browser.id });
  const since = Math.floor(Date.now() / 1000);
  const copy = (text) => navigator.clipboard.writeText(text).then(() => true, () => false);
  $("extend-title").textContent = `Add to ${browser.name}`;
  $("extend-why").textContent = `${browser.name} lets nobody but you add an extension. This takes about half a minute, once.`;
  $("extend-open-text").textContent = `Open ${browser.page}`;
  $("extend-open").textContent = `Copy and open ${browser.name}`;
  $("extend-where").textContent = { edge: "The switch on the left side of that page.", opera: "The switch in the upper right of that page." }[browser.id] ?? "The switch in the upper right of that page.";
  $("extend-paste").textContent = mac ? "In the window that opens, press ⇧⌘G, paste the location, and press Enter twice." : "Paste the location into the Folder box, and press Select folder.";
  $("extend-copy").textContent = "Copy location";
  $("extend-state").textContent = `Waiting for ${browser.name}…`;
  $("extend-state").className = "";
  $("extend-done").className = "button";
  $("extend-done").textContent = "Close";
  $("extend-open").onclick = async () => { if (!(await copy(browser.page))) toast(`Type ${browser.page} into its address bar.`); call("open_browser", { id: browser.id }); };
  $("extend-copy").onclick = async () => {
    const copied = await copy(folder);
    $("extend-copy").textContent = copied ? "Copied" : "Copy location";
    // To be typed, or the folder dragged.
    if (!copied) $("extend-paste").textContent = `The folder is ${folder}`;
  };
  $("extend-show").onclick = () => call("show_extension");
  $("extend-done").onclick = () => $("extend").close();
  $("extend").onclose = then;
  $("extend").showModal();
  $("extend-open").focus();
  while ($("extend").open) {
    await new Promise((r) => setTimeout(r, 700));
    const now = (await call("browsers"))?.find((b) => b.id === browser.id);
    if (now?.seen >= since && $("extend").open) {
      $("extend-state").textContent = `Connected. ${browser.name}'s downloads now go to FlowZip.`;
      $("extend-state").className = "good";
      $("extend-done").className = "button blue";
      $("extend-done").textContent = "Done";
      $("extend-done").focus();
      return;
    }
  }
}

// ---- Settings

const news = updates({ $, call, event, items: () => view.items, settings: () => view.settings });
const page = settingsPage({ root: $("settings-page"), nav: $("sections"), get: () => view.settings, call, short, extend, news });
const hub = appsPage({ $, call, bytes, count });
/** One of the three pages: "home", "settings" or "apps". */
function show(which) {
  for (const id of ["home", "settings", "apps"]) $(id).hidden = id !== which;
  for (const id of ["settings", "apps"]) $(`open-${id}`).setAttribute("aria-pressed", id === which);
  ({ home: render, settings: page.open, apps: hub.open })[which]();
}
const showSettings = (on) => show(on ? "settings" : "home");
$("open-apps").onclick = () => show($("apps").hidden ? "apps" : "home");
$("close-apps").onclick = () => show("home");
event.listen("apps", hub.refresh);
$("welcome-extend").onclick = () => { showSettings(true); page.show("Browsers"); };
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
  if (e.key === "/" && !busy(e)) { e.preventDefault(); if ($("apps").hidden) showSettings(false); $($("apps").hidden ? "search" : "apps-search").select(); }
  if ((e.metaKey || e.ctrlKey) && e.key === ",") { e.preventDefault(); showSettings(true); }
  if ((e.metaKey || e.ctrlKey) && e.key === "b" && !$("home").hidden) { e.preventDefault(); $("fold").click(); }
  if (e.key === "Escape" && $("home").hidden && !busy(e)) showSettings(false);
  if ((e.metaKey || e.ctrlKey) && e.key === "n" && !document.querySelector("dialog[open]")) { e.preventDefault(); openAdd(); }
});
addEventListener("paste", (e) => {
  const text = e.clipboardData.getData("text").trim();
  if (!busy(e) && LINK.test(text)) openAdd(text);
});
addEventListener("contextmenu", (e) => { if (!e.target.closest("input, .problem, .error")) e.preventDefault(); });
if (navigator.userAgent.includes("Mac")) document.documentElement.classList.add("mac");

event.listen("view", (e) => { view = e.payload; render(); });
// From the browser's extension; and what the system had us open or was dropped here, each a magnet link or a path.
const offers = [];
const offer = (one) => { offers.push(one); nextOffer(); };
event.listen("offer", (e) => offer(e.payload));
event.listen("open", (e) => offer(e.payload));
event.listen("said", (e) => toast(e.payload));
event.listen("zip", (e) => { show("home"); openPack(e.payload); });
event.listen("tauri://drag-drop", (e) => {
  const { paths } = e.payload;
  // Archives are opened. Anything else is for a ZIP, and all of it while one is being put together.
  if (paths.length && ($("pack").open || !paths.every((p) => OPENS.test(p)))) openPack(paths);
  else paths.forEach(offer);
});
function nextOffer() {
  if ($("add").open || $("pack").open || !offers.length) return;
  const next = offers.shift();
  if (typeof next === "string") return openAdd(next);
  openAdd(next.url, next);
  $("start").focus();
}
for (const id of ["add", "pack"]) $(id).addEventListener("close", () => setTimeout(nextOffer));
$("add").addEventListener("close", () => call("stop_peek"));
view = (await call("view")) ?? view;
render();
// "5 min ago" moves on.
setInterval(render, 30_000);
