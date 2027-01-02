// FlowZip's window. What there is to show comes from the Rust side as a whole ("view"); what is
// done here is asked of it (`call`), which answers with a new view.
import { appsPage } from "./apps.js";
import { openMenu } from "./menu.js";
import { fileIcon, folderOf, icon, make, settingsPage, wear } from "./settings.js";
import { inQueue, queueChoice, queuesPage, THENS } from "./queues.js";
import { updates } from "./updates.js";
import { watched } from "./watched.js";
import { details } from "./details.js";
import { feedsList } from "./feeds.js";
import { extras, phone } from "./extras.js";
import { reports } from "./report.js";
import { openDialog, windowButtons } from "./window.js";
import { bytes, count, fileSign, from, left, plays, short, speedIn, watchable } from "./words.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const mac = navigator.userAgent.includes("Mac");

let view = { items: [], settings: {}, queues: [], free: null };
let shown = { queue: null, status: "all", category: "all", search: "", sort: "added", folded: false };
/** Which of the three pages is there: "home", "settings" or "apps". */
let place = "home";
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

/** At work, or about to be. */
const goes = (i) => (i.status === "active" && !i.sharing) || i.status === "queued";

const STATUSES = [
  ["all", "All downloads", "arrow-down-to-line", () => true],
  ["active", "In progress", "play", (i) => goes(i) || i.status === "paused"],
  ["done", "Finished", "check", finished],
  ["failed", "Failed", "warn", (i) => i.status === "failed"],
];

const speed = (n) => speedIn(n, view.settings.bits);
function ago(time) {
  const s = Date.now() / 1000 - time;
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return new Date(time * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short" });
}
function stateOf(item) {
  if (item.doing && item.status === "active") return item.doing;
  if (item.kind === "convert" && ["active", "done"].includes(item.status)) return item.status === "done" ? "Converted" : "Converting";
  if (item.kind === "pack" && ["active", "done"].includes(item.status)) return item.status === "done" ? "Created" : "Creating";
  const extract = item.kind === "extract" && !(item.archive && !item.unpack);
  switch (item.status) {
    case "queued": return inQueue(view, item) ? `waits in ${inQueue(view, item).name}` : item.tries ? "Retrying soon" : "Waiting";
    case "active": return item.sharing ? "Sharing" : extract ? "Extracting" : "Downloading";
    case "paused": return "Paused";
    case "failed": return "Failed";
    default: return extract ? "Extracted" : "Saved";
  }
}

/** A ZIP that isn't all here yet, in a folder of its own: its finished files can be told and opened. */
const hasReady = (i) => i.kind === "extract" && !i.archive && i.own && i.files > 0 && !finished(i);

/** What there is to say of a download, under its name. */
function tell(item, percent) {
  const files = ["extract", "pack"].includes(item.kind) && item.files ? count(item.files, "file") : null, all = (...s) => s.filter(Boolean).join(", ");
  const size = item.kind === "convert" && !finished(item) ? null : item.size ?? (finished(item) ? item.downloaded : null);
  if (item.sharing) return all(`Sharing with ${count(item.connections, "person", "people")}`, `${bytes(item.uploaded)} given`, item.up ? speed(item.up) : null);
  if (item.status === "done") return all(files, size == null ? null : bytes(size), `${{ Saved: "finished" }[stateOf(item)] ?? stateOf(item).toLowerCase()} ${ago(item.finished ?? item.added)}`);
  const got = item.kind === "convert" ? null : item.size ? (item.downloaded ? `${bytes(item.downloaded)} of ${bytes(item.size)}` : bytes(item.size)) : item.downloaded ? bytes(item.downloaded) : null;
  if (item.status === "active") {
    const time = item.speed > 0 && item.size ? left((item.size - item.downloaded) / item.speed) : null;
    const what = hasReady(item) ? `${count(item.files, "file")} ready` : got;
    if (item.doing || !item.speed) return all(item.doing ?? stateOf(item), what);
    return all(hasReady(item) ? `${what}, ${speed(item.speed)}` : `${what ?? stateOf(item)} at ${speed(item.speed)}`, item.kind === "torrent" && item.connections ? `from ${count(item.connections, "person", "people")}` : null, time);
  }
  if (item.status === "failed") return item.downloaded && item.size ? `Stopped at ${percent}%, ${got}` : "Failed";
  if (item.status === "paused") return all("Paused", got);
  const state = stateOf(item);
  return all(got, state.startsWith("waits") ? state : state.toLowerCase());
}


// ---- The downloads

const cards = new Map();

function makeCard(id) {
  const el = $("card").content.firstElementChild.cloneNode(true);
  const q = (s) => el.querySelector(s);
  const card = { el, q };
  const ask = (on) => { q(".ask").hidden = !on; q(".acts").hidden = on; if (on) q(".ask .cancel").focus(); };
  q(".what").ondblclick = () => watchable(card.item) ? call("play", { id }) : !finished(card.item) ? showDetails(id) : (plays(card.item) ? call("play", { id }) : call("open", { id, reveal: false }));
  q(".play").onclick = () => call("play", { id });
  q(".toggle").onclick = () => call(["paused", "failed"].includes(card.item.status) || inQueue(view, card.item) ? "resume" : "pause", { id });
  q(".reveal").onclick = () => call("open", { id, reveal: true });
  q(".open").onclick = () => call("open", { id, reveal: false });
  q(".remove").onclick = () => {
    const { item } = card;
    if (!view.settings.confirm_remove) return call("remove", { id, files: false });
    const partial = !finished(item) && !["pack", "convert"].includes(item.kind) && !item.unpack && (item.kind !== "extract" || !!item.archive);
    q(".ask p").textContent = partial ? "Stop and remove this download? The part already downloaded is deleted." : "Remove this download?";
    if (item.kind === "convert" && !finished(item)) q(".ask p").textContent = "Stop converting? The original stays as it is.";
    if (item.kind === "pack" && !finished(item)) q(".ask p").textContent = "Stop making this ZIP? Your files stay as they are.";
    q(".ask .trash").textContent = item.kind === "pack" ? "Move ZIP to trash" : "Move files to trash";
    q(".ask .trash").hidden = partial || (["pack", "convert"].includes(item.kind) && !finished(item)) || !item.own || (item.kind === "extract" && !item.files && !item.unpack);
    ask(true);
  };
  q(".ask .cancel").onclick = () => { ask(false); q(".remove").focus(); };
  q(".ask .keep").onclick = () => call("remove", { id, files: false });
  q(".ask .trash").onclick = () => call("remove", { id, files: true });
  q(".ready-toggle").onclick = () => {
    card.ready = card.ready ? null : {};
    q(".ready").hidden = !card.ready;
    q(".ready-toggle").setAttribute("aria-expanded", !!card.ready);
    if (card.ready) fillReady(card);
  };
  q(".ready input").oninput = () => fillReady(card);
  q(".folder-too").onclick = () => call("open", { id, reveal: false });
  el.onkeydown = (e) => { if (e.key === "Escape" && !q(".ask").hidden) ask(false); };
  const menu = (at) => {
    el.classList.add("menued");
    openMenu(at, q("h3").textContent, offers_of(card), () => el.classList.remove("menued"));
  };
  el.oncontextmenu = (e) => {
    if (e.target.closest("input, .files")) return;
    e.preventDefault();
    menu(e);
  };
  q(".more-acts").onclick = (e) => { const at = e.currentTarget.getBoundingClientRect(); menu({ clientX: at.left, clientY: at.bottom + 4 }); };
  return card;
}

/** What a right click on a download offers: what its buttons do, in words. */
function offers_of({ q, item }) {
  const { id } = item, waits = !finished(item) && !item.local, there = (name) => !q(name).hidden, press = (name) => () => q(name).click();
  const choose = (text, sign, all, now, run) => ({ text, icon: sign, more: all.map(([value, name]) => ({ text: name, checked: value === now, run: () => run(value) })) });
  return [
    there(".play") && { text: q(".play").title, icon: "play", run: press(".play") },
    there(".toggle") && { text: q(".toggle").title, icon: q(".toggle use").getAttribute("href").split("#")[1], run: press(".toggle") },
    finished(item) && { text: "Open", icon: "external", run: () => call("open", { id, reveal: false }) },
    (finished(item) || (item.kind === "extract" && item.files > 0)) && { text: "Show in folder", icon: "folder-open", run: press(".reveal") },
    { text: "Details", icon: "search", run: () => showDetails(id) },
    item.status === "failed" && { text: "Report this problem", icon: "chat", run: () => report(item) },
    finished(item) && plays(item) && { text: "Convert", icon: "video", run: () => more.convert(item, categoryOf(item).id === "music") },
    finished(item) && item.kind !== "torrent" && { text: "Make a torrent of it", icon: "magnet", run: () => makeTorrent(item.path) },
    waits && "line",
    waits && choose("Move to queue", "list", [[null, "No queue"], ...view.queues.map((q) => [q.id, q.name])], item.queue ?? null, (queue) => call("assign", { id, queue })),
    waits && choose("When done", "check", THENS, item.then, (then) => call("set_then", { id, then })),
    "line",
    { text: "Remove", icon: "trash-2", red: true, run: press(".remove") },
  ].filter(Boolean);
}

/** The picture of a finished film or photo, once the Rust side has made one. */
async function picture(card) {
  const { item, q } = card;
  if (card.pictured || !finished(item) || !["video", "image"].includes(categoryOf(item).id) || !["file", "video", "convert"].includes(item.kind)) return;
  card.pictured = true;
  const src = await call("picture", { id: item.id }, true).catch(() => null);
  if (!src) return;
  card.sign = src;
  q(".sign").replaceChildren(make("img", { src, alt: "", draggable: false }));
  q(".sign").classList.add("seen");
}

/** List the finished files of `card`'s ZIP. They come by the thousand: once it was asked for them, it
 * is asked again only for what is new since, and not more than once a second. */
async function fillReady(card) {
  const { q, ready } = card;
  if (ready.asking) return (ready.again = true);
  Object.assign(ready, { asking: true, again: false, files: card.item.files });
  const search = q(".ready input").value;
  const answer = await call("ready", { id: card.item.id, search });
  if (card.ready !== ready) return;
  if (answer) {
    const [files, found] = answer;
    const drawn = JSON.stringify(files);
    if (ready.drawn !== drawn) {
      ready.drawn = drawn;
      q(".files").replaceChildren(...files.map(([name, size]) => {
        const li = document.createElement("li"), open = document.createElement("button");
        const path = document.createElement("span"), text = document.createElement("bdi"), right = document.createElement("span");
        text.textContent = name;
        path.className = "name";
        path.append(text);
        right.className = "mono";
        right.textContent = bytes(size);
        Object.assign(open, { type: "button", title: `Open ${name}`, onclick: () => call("open_ready", { id: card.item.id, name }) });
        open.append(path, right, icon("external"));
        li.append(open);
        return li;
      }));
    }
    q(".files").hidden = !files.length;
    const hidden = found - files.length;
    q(".more").hidden = files.length > 0 && !hidden;
    set(q(".more"), files.length ? `${count(hidden, "more file")}. Use Find a file to see them.` : search ? "No finished file has that in its name." : "They are no longer in their folder.");
  }
  setTimeout(() => {
    ready.asking = false;
    if (card.ready === ready && (ready.again || ready.files !== card.item.files)) fillReady(card);
  }, ready.again ? 0 : 1000);
}

const set = (el, text) => { if (el.textContent !== text) el.textContent = text; };

function fillCard(card, item) {
  const { el, q } = card;
  card.item = item;
  el.dataset.status = item.status;
  const name = item.kind !== "extract" ? item.name : item.own ? item.path.split(/[\\/]/).pop() : item.name.replace(/\.zip$/i, "");
  set(q("h3"), name);
  q("h3").title = `${name}\n${item.path}\n${from(item.url)}`;
  const sign = fileSign(item.name, item.category, item.kind);
  if (card.sign !== sign && !q(".sign").classList.contains("seen")) q(".sign").replaceChildren(fileIcon(card.sign = sign));
  picture(card);
  const skipped = item.skipped.length;
  const problem = item.error ? `${item.error[0].toUpperCase()}${item.error.slice(1)}.` : skipped ? `${count(skipped, "file")} ${item.kind === "pack" ? "left out" : "couldn't be extracted"}: ${item.skipped.slice(0, 2).join("; ")}${skipped > 2 ? "…" : ""}` : "";
  set(q(".numbers"), problem);
  q(".numbers").title = problem;
  q(".numbers").hidden = !problem;
  const some = hasReady(item);
  q(".ready-toggle").hidden = !some;
  q(".ready").hidden = !some || !card.ready;
  if (some && card.ready && card.ready.files !== item.files && !card.ready.asking) fillReady(card);
  const percent = item.size ? Math.min(100, Math.floor((100 * item.downloaded) / item.size)) : 0;
  const going = !finished(item) && item.size > 0 && (item.status === "active" || (item.downloaded > 0 && item.status !== "failed"));
  el.classList.toggle("going", going);
  // A ZIP that is opened as it comes is a zipper.
  el.classList.toggle("zip", item.kind === "extract" && !item.archive);
  el.style.setProperty("--done", percent);
  q(".meter").hidden = !going && !(item.status === "failed" && percent);
  q(".meter").classList.toggle("still", item.status !== "active");
  q(".meter").setAttribute("aria-valuenow", percent);
  q(".meter").setAttribute("aria-label", `${name}: ${percent}%`);
  q(".meter i").style.width = `${percent}%`;
  set(q(".line"), tell(item, percent));
  q(".line").title = item.connections ? count(item.connections, item.kind === "torrent" ? "peer" : "connection") + (item.up && !item.sharing ? `, ${speed(item.up)} up` : "") : "";
  set(q(".percent"), going ? `${percent}%` : "");
  const toggle = item.sharing ? ["pause", "Stop sharing"] : { active: ["pause", "Pause"], queued: ["pause", "Pause"], paused: ["play", "Resume"], failed: ["rotate-cw", "Try again"] }[inQueue(view, item) ? "paused" : item.status];
  q(".toggle").hidden = !toggle;
  if (toggle && q(".toggle").title !== toggle[1]) {
    q(".toggle use").setAttribute("href", `icons.svg#${toggle[0]}`);
    q(".toggle").title = toggle[1];
    q(".toggle").setAttribute("aria-label", toggle[1]);
  }
  const play = finished(item) && plays(item), early = watchable(item);
  q(".play").hidden = !play && !early;
  q(".play").title = early ? "Play while it downloads" : "Play";
  // One of the two: a film is played.
  q(".open").hidden = item.status !== "done" || play;
  q(".reveal").hidden = !finished(item) || item.sharing;
}

const SORTS = {
  added: (a, b) => b.id - a.id,
  name: (a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }),
  size: (a, b) => (b.size ?? 0) - (a.size ?? 0),
};

function render() {
  const { items, settings } = view;
  if (!settings.categories) return;
  wear(settings);
  const search = shown.search.toLowerCase();
  const status = STATUSES.find((s) => s[0] === shown.status) ?? STATUSES[0];
  const queue = view.queues.find((q) => q.id === shown.queue);
  const within = queue ? items.filter((i) => i.queue === queue.id) : items;
  drawQueues();
  const matches = within
    .filter((i) => queue || (status[3](i) && (shown.category === "all" || categoryOf(i).id === shown.category || !settings.categories.some((c) => c.id === shown.category))))
    .filter((i) => queue || !search || `${i.name} ${i.url}`.toLowerCase().includes(search))
    .sort(queue ? (a, b) => a.id - b.id : SORTS[shown.sort] ?? SORTS.added);

  const box = $("downloads");
  const keep = new Set(items.map((i) => i.id));
  for (const [id, card] of cards) if (!keep.has(id)) { card.el.remove(); cards.delete(id); }
  for (const i of items) if (!cards.has(i.id)) cards.set(i.id, makeCard(i.id));
  // What still needs time comes first, and in the whole list each part has its name.
  const stands = (i) => !finished(i) && ["paused", "failed"].includes(i.status), later = (i) => !finished(i) && !!inQueue(view, i), now = (i) => !finished(i) && !stands(i) && !later(i);
  const parts = [["In progress", (i) => now(i) && i.status === "active"], [null, (i) => now(i) && i.status !== "active"], ["Waiting for you", stands], ["In a queue", later], ["Finished", finished]];
  const named = !queue && status[0] === "all";
  const order = parts.flatMap(([name, is]) => { const its = matches.filter(is).map((i) => cards.get(i.id).el); return named && its.length && (name || !matches.some((i) => now(i) && i.status === "active")) ? [heading(name ?? "In progress"), ...its] : its; });
  box.className = queue || status[0] === "all" ? "" : status[0];
  if (order.length !== box.children.length || order.some((el, n) => box.children[n] !== el)) box.replaceChildren(...order);
  for (const i of matches) fillCard(cards.get(i.id), i);

  statuses(queue ? null : status[0]);
  types([["all", "All types"], ...settings.categories.map((c) => [c.id, c.name])]);
  set($("shown"), status[1]);
  $("sort").value = shown.sort;
  const total = items.reduce((n, i) => n + (i.local ? 0 : i.speed), 0);
  const busy = items.filter((i) => i.status === "active" && !i.sharing).length;
  set($("speed"), status[0] === "failed" ? "What went wrong, and what to do about it" : status[0] === "done" ? "Everything is where you saved it" : busy ? `${busy} going${total ? ` at ${speed(total)}` : ""}` : items.some(finished) ? "Everything is where you saved it" : "");
  const running = items.some((i) => goes(i) && !inQueue(view, i));
  set($("all"), running ? "Pause all" : "Resume all");
  $("all").hidden = ["done", "failed"].includes(status[0]) || !running && !items.some((i) => i.status === "paused");
  $("bar").hidden = !items.length || !!queue;
  $("welcome").hidden = items.length > 0 || !!queue;
  set($("nothing").firstChild, queue ? `Nothing here yet. Choose ${queue.name} when you add a download. ` : "No downloads match. ");
  $("nothing").hidden = (!items.length && !queue) || matches.length > 0;
  $("downloads").hidden = !matches.length;
  set($("disk-free"), view.free == null ? "Free up space" : `${bytes(view.free)} free`);
  $("open-tidy").lastElementChild.hidden = view.free == null;
  document.body.classList.toggle("folded", shown.folded);
  for (const id of ["fold", "unfold"]) $(id).title = `${shown.folded ? "Show" : "Hide"} the sidebar (${mac ? "⌘" : "Ctrl+"}B)`;
}

const headings = {};
const heading = (name) => (headings[name] ??= make("h2", { textContent: name }));

/** The sidebar's first part: which downloads are shown. */
function statuses(chosen) {
  const list = $("statuses");
  if (!list.childElementCount) list.append(...STATUSES.map(([id, name, sign]) => make("li", {}, make("button", { type: "button", className: "place", onclick: () => { change({ status: id, queue: null }); show("home"); } }, icon(sign), make("span", {}, name), make("span", { className: "mono" })))));
  STATUSES.forEach(([id, , , is], n) => {
    const b = list.children[n].firstChild, its = view.items.filter(is).length;
    b.setAttribute("aria-pressed", place === "home" && chosen === id);
    set(b.lastChild, its ? String(its) : "");
  });
}

function types(all) {
  const select = $("types"), made = JSON.stringify(all);
  if (select.made !== made) { select.made = made; select.replaceChildren(...all.map(([id, name]) => new Option(name, id))); }
  // It may be one that was deleted.
  select.value = all.some(([id]) => id === shown.category) ? shown.category : "all";
}

function change(to) {
  Object.assign(shown, to);
  localStorage.shown = JSON.stringify(shown);
  render();
}

$("sort").onchange = (e) => change({ sort: e.target.value });
$("types").onchange = (e) => change({ category: e.target.value });
$("fold").onclick = $("unfold").onclick = () => change({ folded: !shown.folded });
$("clear").onclick = () => { $("link").value = ""; fillSmart(); change({ status: "all", category: "all", search: "", queue: null }); };
$("all").onclick = () => {
  const running = view.items.filter((i) => goes(i) && !inQueue(view, i));
  if (running.length) for (const i of running) call("pause", { id: i.id });
  else for (const i of view.items.filter((i) => i.status === "paused")) call("resume", { id: i.id });
};

// ---- Add a link

/** A file on this computer, as the system or a drop names it. */
const isPath = (text) => /^(\/|[a-z]:\\|\\\\)/i.test(text);
const OPENS = /\.(zip|rar|7z|tar|t?gz|t?xz|t?bz2|t?zst|torrent|[rz]\d+|(7z|zip)\.\d+)$/i;
const LINK = /^((?:https?|ftps?):\/\/|magnet:\?)\S+$/i;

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
  openDialog($("add"));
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
  $("found").hidden = $("looking").hidden = $("add-error").hidden = $("care-rescue").hidden = $("care-rescue-too").hidden = true;
  care.sure = 0;
  careSays("");
  if (care.testing) call("stop_test");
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
    $("care-rescue-too").hidden = !isPath(url) || !/\.zip(\.001)?$/i.test(url);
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

/** A list of videos, or a page of links: which of them are wanted. */
let many = null;
function chooseMany(look) {
  $("add").close();
  many = { look, left: new Set() };
  $("many-title").textContent = look.name;
  $("many-search").value = "";
  $("many-quality-field").hidden = !look.video;
  $("many-note").hidden = !look.note;
  $("many-note").textContent = look.note ?? "";
  $("many-error").hidden = true;
  queueChoice($("many-queue"), view, false);
  fillMany();
  openDialog($("many"));
}
function fillMany() {
  const { look, left } = many, search = $("many-search").value.toLowerCase(), what = look.video ? "video" : "file";
  const some = look.many.map((m, n) => [...m, n]).filter(([name, url]) => `${name} ${look.video ? "" : url}`.toLowerCase().includes(search));
  $("many-list").replaceChildren(...some.map(([name, url, n]) => {
    const box = make("input", { type: "checkbox", checked: !left.has(n), onchange: () => { box.checked ? left.delete(n) : left.add(n); tell(); } });
    return make("li", {}, make("label", { title: url }, box, make("span", { className: "name" }, make("bdi", { textContent: name }))));
  }));
  const tell = () => {
    const picked = some.filter(([, , n]) => !left.has(n)).length, all = look.many.length - left.size;
    $("many-all").checked = picked === some.length && picked > 0;
    $("many-all").indeterminate = picked > 0 && picked < some.length;
    $("many-picked").textContent = `${all} of ${count(look.many.length, what)}`;
    $("many-start").textContent = `Download ${count(all, what)}`;
    $("many-start").disabled = !all;
  };
  $("many-all").onchange = (e) => { for (const [, , n] of some) e.target.checked ? left.delete(n) : left.add(n); fillMany(); };
  tell();
}
$("many-search").oninput = fillMany;
$("many-form").onsubmit = async (e) => {
  e.preventDefault();
  const { look, left } = many, picked = look.many.filter((_, n) => !left.has(n)), queue = $("many-queue").value ? Number($("many-queue").value) : null;
  try {
    if (look.video) await call("add_videos", { picked, height: Number($("many-quality").value), queue }, true);
    else await call("add_links", { links: picked.map((m) => m[1]), queue }, true);
    $("many").close();
    show("home");
  } catch (wrong) { $("many-error").textContent = String(wrong); $("many-error").hidden = false; }
};

/** Give files of the user's own to others. */
async function makeTorrent(from) {
  toast("Reading the files to make a torrent of them");
  const to = await call("make_torrent", { from, trackers: "" });
  if (to) toast(`Saved as ${to.split(/[\\/]/).pop()}, and shared from here. Send that file or its magnet link to others.`);
}

/** Show what the link leads to. */
function found_is(look) {
  if (look.many) return chooseMany(look);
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
  $("add-extra").hidden = look.local;
  $("remove").checked = look.local && !!view.settings.remove_archive;
  queueChoice($("add-queue"), view, false);
  $("add-queue").value = view.queues.some((q) => q.id === shown.queue) ? shown.queue : "";
  $("add-then").value = "nothing";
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
  $("kind-extract-is").textContent = found.zip ? "Only the files inside. The ZIP itself is never saved."
    : `Its files, in a folder of their own. The ${type} is ${view.settings.keep_archive ? "kept too" : "deleted once its files are out"}.`;
  $("note").textContent = found.note ?? "";
  $("note").hidden = !found.note;
  $("inside").hidden = !picking();
  document.querySelector("#add-folder span").textContent = short(folder ?? (found.local ? beside($("url").value) : folderOf(view.settings, $("add-category").value)));
  if (!$("inside").hidden) fillFiles();
  queueChoice($("add-queue"), view, false);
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
  // The user's own archive can go, once all of it is out.
  const removable = !!found?.local && !(picking() && left_out.size > 0);
  $("care").hidden = !found?.local || !found.files || found.locked;
  const zip = /\.zip$/i.test($("url").value) && !/^\/.*\/data\/opened\//.test($("url").value), some = picking() ? picked().length : 0;
  $("care-add").hidden = $("care-delete").hidden = !zip;
  $("care-delete").disabled = !some || some === found?.files?.length;
  $("care-delete").textContent = Date.now() < care.sure ? `Really delete ${count(some, "file")}?` : "Delete the ticked ones from it";
  $("remove-field").hidden = !removable;
  $("start").textContent = !found ? "Check link" : found.local ? (removable && $("remove").checked ? "Extract and remove" : "Extract") : $("add-queue").value ? "Add to queue" : extract ? "Download and extract" : "Download";
  $("start").disabled = none || !!found?.locked || (!found && isPath($("url").value)) || !!(found?.torrent && found.again);
  $("need").textContent = none ? "Choose at least one file" : need == null ? "" : `${extract && found.later && !picking() ? "Needs more than" : "Needs"} ${bytes(need)}${folder || view.free == null ? "" : `, ${bytes(view.free)} free`}`;
  $("need").style.color = tight ? "var(--bad)" : "";
}

// One field: a link in it is downloaded, any other words are searched for.
function fillSmart() {
  const text = $("link").value.trim(), link = isLink(text);
  $("go-link").hidden = !link;
  $("clear-link").hidden = !text || link;
  $("paste").firstElementChild.firstElementChild.setAttribute("href", `icons.svg#${link ? "link" : "search"}`);
}
const isLink = (text) => LINK.test(text) || /^(www\.)?[\w-]+(\.[\w-]+)*\.[a-z]{2,}\/\S*$/i.test(text) || /^www\.\S+\.\S+$/i.test(text);
$("link").oninput = () => {
  fillSmart();
  const text = $("link").value.trim();
  if (isLink(text) || /^(https?|ftps?|magnet):/i.test(text)) return;
  // The whole list is searched, whichever part of it was shown.
  change(text && shown.queue != null ? { search: text, queue: null } : { search: text });
};
$("clear-link").onclick = () => { $("link").value = ""; fillSmart(); change({ search: "" }); $("link").focus(); };
$("paste").onsubmit = (e) => {
  e.preventDefault();
  const text = $("link").value.trim();
  if (!isLink(text)) return;
  openAdd(LINK.test(text) ? text : `https://${text}`);
  $("link").value = "";
  fillSmart();
  change({ search: "" });
};
// A pasted link is looked at without another key.
$("link").addEventListener("paste", (e) => {
  const text = e.clipboardData.getData("text").trim();
  if (LINK.test(text)) { e.preventDefault(); $("link").value = ""; fillSmart(); change({ search: "" }); openAdd(text); }
});
$("url").oninput = () => { forget(); clearTimeout(typing); typing = setTimeout(() => /^((?:https?|ftps?):\/\/\S+\.\S+|magnet:\?\S+)/i.test($("url").value.trim()) && lookAt(), 600); };
$("open-torrent").onclick = $("open-file").onclick = $("open-archive").onclick = async () => { const path = await call("choose_file"); if (path) openAdd(path); };
$("unlock-it").onclick = unlock;
$("password").onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); unlock(); } };
$("kinds").onchange = $("add-category").onchange = $("quality").onchange = fillFound;
$("add-queue").onchange = $("remove").onchange = fillStart;
$("add-then").append(...THENS.map(([id, text]) => new Option(text, id)));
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
    remove: found.local && !some && $("remove").checked,
    password: found.password ?? null,
    picked: some ? picked().map((f) => f[0]) : null,
    queue: !found.local && $("add-queue").value ? Number($("add-queue").value) : null,
    then: $("add-then").value,
  };
  $("start").disabled = true;
  if ((await call("add", { order })) != null) { $("add").close(); showSettings(false); $("clear").click(); if (order.queue) change({ queue: order.queue }); }
  $("start").disabled = false;
};

// ---- An archive of the user's own: whether it is whole, what is in it, and what can be rescued of it
const care = { sure: 0, testing: false };
const careSays = (text) => { $("care-said").textContent = text; $("care-said").hidden = !text; };
$("care-test").onclick = async () => {
  if (care.testing) return call("stop_test");
  const mine = looks;
  care.testing = true;
  $("care-test").textContent = "Stop the test";
  careSays("Reading all of it…");
  try {
    const got = await call("test_archive", { path: $("url").value, password: found.password ?? null }, true);
    if (mine !== looks) return;
    const [good, bad] = got ?? [];
    careSays(!got ? "" : !bad.length ? `${good === 1 ? "Its file is" : `All ${good.toLocaleString("en")} files are`} whole.` : `Damaged: ${bad.slice(0, 5).join(", ")}${bad.length > 5 ? ` and ${bad.length - 5} more` : ""}. ${count(good, "file")} whole.`);
    $("care-rescue").hidden = !bad?.length || !/\.zip(\.001)?$/i.test($("url").value);
  } catch (e) { if (mine === looks) careSays(`${e}.`); }
  finally { care.testing = false; $("care-test").textContent = "Test the archive"; }
};
event.listen("tested", (e) => { if (care.testing) careSays(`Reading all of it: ${Math.floor(e.payload * 100)}%`); });
const changed = async (without, from) => {
  const id = await call("change_zip", { path: $("url").value, without, sources: from, password: found.password ?? null });
  if (id != null) { $("add").close(); showSettings(false); }
};
$("care-add").onclick = async () => { const from = await call("choose_sources", { folders: false }); if (from?.length) changed([], from); };
$("care-delete").onclick = () => {
  if (Date.now() < care.sure) { care.sure = 0; return changed(picked().map((f) => f[0]), []); }
  care.sure = Date.now() + 4000;
  setTimeout(fillStart, 4050);
  fillStart();
};
$("care-rescue").onclick = async () => { if ((await call("rescue", { path: $("url").value })) != null) { $("add").close(); showSettings(false); } };
$("care-rescue-too").onclick = $("care-rescue").onclick;

// ---- Create a ZIP or a 7z

/** What goes in: path, whether it is a folder, bytes, files. */
let sources = [], into = null, named = false, gathers = 0, leftOut = 0;

function openPack(paths = []) {
  if ($("add").open) $("add").close();
  if (!$("pack").open) {
    [sources, into, named, leftOut] = [[], null, false, 0];
    $("pack-name").value = $("pack-password").value = "";
    $("pack-error").hidden = true;
    reveal(false);
    openDialog($("pack"));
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
    li.append(folder ? icon("folder") : fileIcon(fileSign(name.textContent)), name, right, gone);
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
  $("pack-names").textContent = $("pack-type").value === "7z" ? "Their names are hidden too. The 7z opens in FlowZip, 7-Zip or WinRAR." : "Their names stay readable. The ZIP opens in FlowZip, 7-Zip or WinRAR, but not in Windows' own folder view.";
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
$("pack-password").oninput = $("pack-type").onchange = fillPack;
$("pack-show").onclick = () => reveal($("pack-password").type === "password");
$("pack-form").onsubmit = async (e) => {
  e.preventDefault();
  if (!sources.length) return;
  $("pack-start").disabled = true;
  try {
    await call("pack", { order: { sources: sources.map((s) => s[0]), name: $("pack-name").value, folder: into, press: $("pack-press").value, password: $("pack-password").value || null, seven: $("pack-type").value === "7z", split: $("pack-split").value ? Number($("pack-split").value) : null } }, true);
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
  openDialog($("extend"));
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

watched({ $, call });
const news = updates({ $, call, event, items: () => view.items, settings: () => view.settings });
const showDetails = details({ $, call, bytes, count, get: () => view });
const report = reports({ $, call, toast });
const more = extras({ $, call, bytes, count, toast, home: () => showSettings(false) });
$("open-tidy").onclick = more.tidy;
const page = settingsPage({ phone: () => phone({ call }), tidy: more.tidy, report, feeds: () => feedsList({ call, get: () => view }), makeTorrent, root: $("settings-page"), nav: $("sections"), title: $("settings-title"), search: $("settings-search"), get: () => view.settings, call, short, extend, news });
const drawQueues = queuesPage({ $, call, get: () => view, shown: () => (place === "home" ? shown.queue : null), choose: (queue) => { change({ queue, status: "all", category: "all" }); show("home"); } });
const hub = appsPage({ $, call, bytes, count });
function show(which) {
  place = which;
  for (const id of ["home", "settings", "apps"]) $(id).hidden = id !== which;
  which === "apps" ? $("open-apps").setAttribute("aria-current", "page") : $("open-apps").removeAttribute("aria-current");
  // The settings have the sidebar for themselves.
  $("main-nav").hidden = which === "settings";
  $("settings-nav").hidden = which !== "settings";
  render();
  ({ home: () => {}, settings: page.open, apps: hub.open })[which]();
}
const showSettings = (on) => show(on ? "settings" : "home");
$("open-apps").onclick = $("welcome-apps").onclick = () => show("apps");
event.listen("apps", hub.refresh);
$("welcome-extend").onclick = () => { showSettings(true); page.show("Browsers"); };
$("open-settings").onclick = () => showSettings(true);
$("leave-settings").onclick = () => { showSettings(false); $("open-settings").focus(); };

// ---- The window

for (const d of document.querySelectorAll("dialog")) {
  d.querySelector("[data-close]").onclick = () => d.close();
}
const busy = (e) => document.querySelector("dialog[open]") || e.target.closest?.("input, select, textarea");
addEventListener("keydown", (e) => {
  const open = document.querySelector("dialog[open]");
  if (e.key === "Escape" && open) return open.close();
  // Once to search for nothing, and then to leave it.
  if (e.key === "Escape" && (e.target.type === "search" || e.target.id === "link") && e.target.value) { e.preventDefault(); e.target.value = ""; return e.target.dispatchEvent(new Event("input")); }
  if (e.key === "/" && !busy(e)) { e.preventDefault(); $({ home: "link", settings: "settings-search", apps: "apps-search" }[place]).select(); }
  if ((e.metaKey || e.ctrlKey) && e.key === ",") { e.preventDefault(); showSettings(true); }
  if ((e.metaKey || e.ctrlKey) && e.key === "b") { e.preventDefault(); $("fold").click(); }
  if (e.key === "Escape" && $("home").hidden && !busy(e)) showSettings(false);
  if ((e.metaKey || e.ctrlKey) && e.key === "n" && !document.querySelector("dialog[open]")) { e.preventDefault(); openAdd(); }
});
addEventListener("paste", (e) => {
  const text = e.clipboardData.getData("text").trim();
  if (!busy(e) && LINK.test(text)) openAdd(text);
});
addEventListener("contextmenu", (e) => { if (!e.target.closest("input, .problem, .error")) e.preventDefault(); });
if (mac) document.documentElement.classList.add("mac");
document.querySelector(".titlebar").hidden = !windowButtons(core, document.querySelector(".titlebar"));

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
}, { target: "main" });
function nextOffer() {
  if ($("add").open || $("pack").open || $("many").open || !offers.length) return;
  const next = offers.shift();
  if (typeof next === "string") return openAdd(next);
  openAdd(next.url, next);
  $("start").focus();
}
for (const id of ["add", "pack", "many"]) $(id).addEventListener("close", () => setTimeout(nextOffer));
$("add").addEventListener("close", () => call("stop_peek"));
view = (await call("view")) ?? view;
render();
// "5 min ago" moves on.
setInterval(render, 30_000);
