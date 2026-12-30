// The player's controls (`src/player.rs`). The picture and the panels under them are the window's own.
const { core, event, window: win } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const SIGNS = {
  play: '<path d="M8 5.2v13.6a1 1 0 0 0 1.5.86l11-6.8a1 1 0 0 0 0-1.72l-11-6.8A1 1 0 0 0 8 5.2z" fill="currentColor" stroke="none"/>',
  pause: '<rect x="6" y="4.5" width="4.4" height="15" rx="1.4" fill="currentColor" stroke="none"/><rect x="13.6" y="4.5" width="4.4" height="15" rx="1.4" fill="currentColor" stroke="none"/>',
  // Three quarters of a circle, its end an arrow, around the number.
  back: '<path d="M14 5.5A9.5 9.5 0 1 1 5.77 10.25"/><path d="M14.6 1.9v7.2L9 5.5z" fill="currentColor" stroke-width="1"/>', fwd: '<path d="M14 5.5A9.5 9.5 0 1 0 22.23 10.25"/><path d="M13.4 1.9v7.2L19 5.5z" fill="currentColor" stroke-width="1"/>',
  sound: '<path d="M11 5 6.5 9H3v6h3.5L11 19z"/><path d="M15 9.2a4 4 0 0 1 0 5.6M17.8 6.6a7.8 7.8 0 0 1 0 10.8"/>', silent: '<path d="M11 5 6.5 9H3v6h3.5L11 19zM16 10l5 5M21 10l-5 5"/>',
  tracks: '<rect x="3" y="5" width="18" height="14" rx="3"/><path d="M7 14.5h5M15 14.5h2M7 11h2M12 11h5"/>', speed: '<path d="M4.5 17a9 9 0 1 1 15 0M12 14l4-5"/>',
  full: '<path d="M9 4H6a2 2 0 0 0-2 2v3M15 4h3a2 2 0 0 1 2 2v3M9 20H6a2 2 0 0 1-2-2v-3M15 20h3a2 2 0 0 0 2-2v-3"/>', check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
};
const TEN = '<text x="14" y="18.1" text-anchor="middle" font-size="8.6" font-weight="700" fill="currentColor" stroke="none">10</text>';
const draw = (el, name) => { const ten = name === "back" || name === "fwd"; if (el.sign !== name) el.innerHTML = `<svg viewBox="0 0 ${ten ? "28 28" : "24 24"}" aria-hidden="true">${SIGNS[(el.sign = name)]}${ten ? TEN : ""}</svg>`; };
// The panels are frosted by a Mac only; elsewhere the page has them darker.
const mac = navigator.userAgent.includes("Mac"), FONT = mac ? "Helvetica Neue" : navigator.userAgent.includes("Windows") ? "Segoe UI" : "sans-serif";
document.documentElement.classList.toggle("plain", !mac);
const call = (what, value = "") => core.invoke("player_do", { what, value: String(value) });
const clock = (s) => { s = Math.max(0, Math.floor(s || 0)); const p = (n) => String(n).padStart(2, "0"), h = Math.floor(s / 3600); return h ? `${h}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}` : `${Math.floor(s / 60)}:${p(s % 60)}`; };
for (const [id, sign] of [["back", "back"], ["fwd", "fwd"], ["mute", "sound"], ["open-tracks", "tracks"], ["open-speed", "speed"], ["full", "full"], ["play", "pause"]]) draw($(id), sign);

// ---- The frosted panel is the system's, behind this page: it is told where it goes.
const told = {};
function glass() {
  lift();
  if (!mac) return;
  for (const el of document.querySelectorAll("[data-glass]")) {
    const shown = !el.hidden && !(el.id === "bar" && document.body.classList.contains("idle"));
    const r = el.hidden ? told[el.id]?.r : (({ x, width, height }) => ({ x, y: innerHeight - parseFloat(getComputedStyle(el).bottom) - height, width, height }))(el.getBoundingClientRect());
    if (!r) continue;
    const key = JSON.stringify([r, shown]);
    if (told[el.id]?.key === key) continue;
    told[el.id] = { key, r };
    core.invoke("player_panel", { id: el.id, at: [r.x, r.y, r.width, r.height], r: Number(el.dataset.glass), shown });
  }
}
/** Subtitles stay clear of the controls while those are there. */
function lift() {
  const to = document.body.classList.contains("idle") ? 98 : Math.round(((innerHeight - 134) / innerHeight) * 100);
  if (lift.to !== to) call("sub-pos", (lift.to = to));
}
addEventListener("resize", () => { glass(); song.key = null; });

// ---- A song: its cover, or a note, and what it is called, where a film has its picture
const SONGS = /\.(mp3|m4a|aac|flac|wav|ogg|opus|wma|aiff?)$/i;
function song(tracks) {
  const pictures = tracks.filter((t) => t.type === "video"), cover = pictures.some((t) => t.selected && (t.albumart || t.image));
  // Without mpv, on a Mac, only its name says what it is.
  const is = !now.error && !!now.duration && (tracks.length ? tracks.some((t) => t.type === "audio") && pictures.every((t) => t.albumart || t.image) : SONGS.test(now["media-title"] ?? ""));
  document.body.classList.toggle("plays", is && !now.pause && !now["eof-reached"]);
  const key = JSON.stringify([is, cover, now["media-title"], now.metadata]);
  if (key === song.key) return;
  song.key = key; song.is = is;
  $("song").hidden = !is;
  document.body.classList.toggle("is-song", is);
  document.body.classList.toggle("bare", is && !cover);
  let tags = {};
  try { tags = Object.fromEntries(Object.entries(JSON.parse(now.metadata ?? "{}")).map(([k, v]) => [k.toLowerCase(), v])); } catch { /* it has none */ }
  $("song-title").textContent = tags.title || (now["media-title"] ?? "").replace(/\.\w{2,4}$/, "");
  $("song-by").textContent = tags.artist || tags.album_artist || "";
  $("song-album").textContent = tags.album || "";
  // mpv draws the cover into the hole, and a film over all of the window.
  const r = $("art").getBoundingClientRect(), hole = is && cover;
  const sides = { left: r.left / innerWidth, right: 1 - r.right / innerWidth, top: r.top / innerHeight, bottom: 1 - r.bottom / innerHeight };
  if (hole || song.hole) for (const [side, much] of Object.entries(sides)) call(`video-margin-ratio-${side}`, hole ? Math.max(0, much).toFixed(4) : 0);
  if (hole !== !!song.hole) call("panscan", hole ? 1 : 0);
  song.hole = hole;
  if (is) awake();
}

let now = {}, holding = false, idle;
const fill = (el) => el.style.setProperty("--at", `${((el.value - el.min) / (el.max - el.min)) * 100}%`);
async function look() {
  now = await core.invoke("player_state");
  const all = now.duration || 0, at = now["time-pos"] || 0;
  draw($("play"), now.pause || now["eof-reached"] ? "play" : "pause");
  $("play").setAttribute("aria-label", now.pause ? "Play" : "Pause");
  if (!holding) { $("at").value = all ? (at / all) * 1000 : 0; fill($("at")); $("now").textContent = clock(at); $("left").textContent = `-${clock(all - at)}`; }
  $("title").textContent = (now.error ? "" : now["media-title"] ?? "").replace(/\.\w{2,4}$/, "");
  const empty = !now.error && !now["media-title"] && !now.duration;
  $("wrong").hidden = !now.error && !empty; $("wrong").textContent = now.error ?? "Drop a video or a song here";
  // The next film's subtitles are on time until somebody says otherwise.
  if (look.opened !== now.opened) { look.opened = now.opened; delay = now["sub-delay"] ?? 0; timing(); awake(); }
  $("add-subs").hidden = $("timing").hidden = now.engine !== "mpv";
  const tracks = JSON.parse(now["track-list"] ?? "[]"), key = JSON.stringify(tracks.map((t) => [t.id, t.type, t.selected]));
  if (key !== look.key) { look.key = key; choices(tracks); }
  song(tracks);
  onItsWay(empty);
}

// ---- A download that is played before it is finished: what is there of it, and that it is waited for
const WAITS = { paused: "The download is paused. Resume it in FlowZip to go on.", failed: "The download failed. Try it again in FlowZip to go on.", gone: "The download was removed." };
function onItsWay(empty) {
  const { download } = now, at = now["time-pos"], way = !!download && download.status !== "done";
  const there = way ? download.parts.flatMap(([a, b]) => [`transparent ${a * 100}%`, `rgb(255 255 255 / .4) ${a * 100}% ${b * 100}%`, `transparent ${b * 100}%`]).join(", ") : "";
  if (onItsWay.there !== there) { onItsWay.there = there; if (there) $("at").style.setProperty("--there", `linear-gradient(90deg, ${there})`); else $("at").style.removeProperty("--there"); }
  // Nothing has moved for a moment, though it is to play.
  if (at !== onItsWay.at || now.pause || now["eof-reached"]) Object.assign(onItsWay, { at, since: Date.now() });
  const waits = way && !now.error && Date.now() - (onItsWay.since ?? Date.now()) > 700;
  $("wait").hidden = !waits;
  if (waits) $("wait").textContent = WAITS[download.status] ?? "Waiting for the download";
  if (way && empty) $("wrong").hidden = true;
}
function choices(tracks) {
  const name = (t) => t.title || (t.lang ? new Intl.DisplayNames("en", { type: "language" }).of(t.lang) : `Track ${t.id}`);
  const row = (text, on, run, more = "") => { const b = document.createElement("button"); b.setAttribute("aria-checked", !!on); b.title = text; b.append(Object.assign(document.createElement("span"), { textContent: text })); if (more) b.append(Object.assign(document.createElement("small"), { textContent: more })); b.onclick = run; return b; };
  const subs = tracks.filter((t) => t.type === "sub"), sounds = tracks.filter((t) => t.type === "audio");
  $("subs").replaceChildren(row("Off", !subs.some((t) => t.selected), () => call("sid", "no")), ...subs.map((t) => row(name(t), t.selected, () => call("sid", t.id))));
  $("sounds").replaceChildren(...sounds.map((t) => row(name(t), t.selected, () => call("aid", t.id), t["demux-channel-count"] > 2 ? "5.1" : "Stereo")));
  $("speeds").replaceChildren(...[0.5, 0.75, 1, 1.25, 1.5, 2].map((s) => row(`${s}x`, s === (now.speed ?? 1), () => { call("speed", s); now.speed = s; for (const b of $("speeds").children) b.setAttribute("aria-checked", b.textContent === `${s}x`); })));
  setTimeout(glass);
  $("subs").querySelector("[aria-checked=true]")?.scrollIntoView({ block: "nearest" });
}
// ---- Subtitles: files of the user's own, and when they are shown

let saying;
function say(text, wrong) { if (!$("tracks").hidden && !wrong) return; $("say").textContent = text; $("say").hidden = false; clearTimeout(saying); saying = setTimeout(() => ($("say").hidden = true), wrong ? 4500 : 1600); }
const tenths = (n) => Math.round(n * 10) / 10;
const when = (d) => !d ? "On time" : `${Math.abs(d).toFixed(1)} s ${d > 0 ? "later" : "earlier"}`;
let delay = 0, scale = 1;
function timing() { $("delay").textContent = when(delay); $("scale").textContent = `${Math.round(scale * 100)}%`; }
function shift(by) { delay = by ? Math.max(-600, Math.min(600, tenths(delay + by))) : 0; call("sub-delay", delay); timing(); say(`Subtitles: ${when(delay).toLowerCase()}`); }
function size(by) { scale = Math.max(0.5, Math.min(3, tenths(scale + by))); call("sub-scale", scale); kept("scale", scale); timing(); }
/** `run` once, and again and again while the button is held. */
function held(button, run) {
  let again;
  const stop = () => clearTimeout(again);
  const go = (wait) => { again = setTimeout(() => { run(); go(80); }, wait); };
  button.onpointerdown = (e) => { if (!e.button) { run(); go(400); } };
  for (const what of ["pointerup", "pointerleave", "pointercancel"]) button.addEventListener(what, stop);
  button.onclick = (e) => e.detail || run(); // by the keyboard
}
held($("earlier"), () => shift(-0.1));
held($("later"), () => shift(0.1));
held($("smaller"), () => size(-0.1));
held($("larger"), () => size(0.1));
$("delay").ondblclick = () => shift(0);
$("delay").title = "Double-click to set it back";
const SUBTITLES = /\.(srt|ass|ssa|vtt|sub|sup|txt)$/i;
async function add(path) {
  const name = path.split(/[\\/]/).pop(), there = JSON.parse(now["track-list"] ?? "[]").find((t) => t["external-filename"] === path);
  if (there) { call("sid", there.id); return say(`Subtitles: ${name}`); }
  try { await core.invoke("player_subtitles", { path }); say(`Subtitles: ${name}`); }
  catch (e) { say(`${name} can't be used. ${e}`, true); }
}
$("add-subs").onclick = async () => { const path = await core.invoke("choose_subtitles"); if (path) add(path); };
// A font that is chosen is used for every kind of subtitles; else those with a look of their own keep it.
function font(name) {
  call("sub-font", name || FONT);
  call("sub-ass-override", name ? "force" : "scale");
}
const kept = (key, value) => { try { return value === undefined ? localStorage[key] ?? "" : (localStorage[key] = value); } catch { return ""; } };
core.invoke("player_fonts").then((all) => {
  $("font").replaceChildren(new Option("As the subtitles have it", ""), ...all.map((name) => new Option(name, name)));
  $("font").value = all.includes(kept("font")) ? kept("font") : "";
  font($("font").value);
});
$("font").onchange = () => { font(kept("font", $("font").value)); };
scale = Number(kept("scale")) || 1;
call("sub-scale", scale);
timing();

/** Go to the second `to`. While the timeline is dragged there are more of them than anybody can see. */
function seek(to) {
  if (seek.wait) return (seek.next = to);
  call("seek", to);
  seek.wait = setTimeout(() => { seek.wait = 0; if (seek.next != null) { const next = seek.next; seek.next = null; seek(next); } }, 50);
}
$("at").oninput = () => { if (!now.duration) { $("at").value = 0; return fill($("at")); } holding = true; fill($("at")); const s = ($("at").value / 1000) * now.duration; $("now").textContent = clock(s); $("left").textContent = `-${clock(now.duration - s)}`; seek(s); };
$("at").onchange = () => setTimeout(() => (holding = false), 250);
$("volume").oninput = () => { fill($("volume")); call("volume", $("volume").value); draw($("mute"), +$("volume").value ? "sound" : "silent"); $("mute").setAttribute("aria-label", +$("volume").value ? "Mute" : "Unmute"); };
let loud = 100;
$("mute").onclick = () => { const v = $("volume"); if (+v.value) { loud = v.value; v.value = 0; } else v.value = loud; v.oninput(); };
const toggle = () => { if (now["eof-reached"]) call("seek", 0); call("pause", now.pause || now["eof-reached"] ? "no" : "yes").then(() => setTimeout(look, 60)); };
$("play").onclick = toggle;
$("back").onclick = () => call("skip", -10);
$("fwd").onclick = () => call("skip", 10);
const full = async (on) => { const w = win.getCurrentWindow(), is = await w.isFullscreen(); if (is !== (on ?? !is)) w.setFullscreen(!is); };
$("full").onclick = () => full();
function pop(id) {
  for (const [button, box] of [["open-tracks", "tracks"], ["open-speed", "speed"]]) { const on = box === id && $(box).hidden; $(box).hidden = !on; $(button).setAttribute("aria-expanded", on); }
  glass();
  if (id === "tracks") $("subs").querySelector("[aria-checked=true]")?.scrollIntoView({ block: "nearest" });
}
$("open-tracks").onclick = () => pop("tracks");
$("open-speed").onclick = () => pop("speed");
function awake() {
  document.body.classList.remove("idle"); glass(); clearTimeout(idle);
  idle = setTimeout(() => { if (now.pause || song.is || holding || !$("tracks").hidden || !$("speed").hidden || document.querySelector("#bar:hover")) return awake(); document.body.classList.add("idle"); glass(); }, 2600);
}
for (const what of ["pointermove", "pointerdown", "keydown"]) addEventListener(what, awake);
document.body.onclick = (e) => { if (e.target === document.body || e.target === document.documentElement) $("tracks").hidden && $("speed").hidden ? toggle() : pop(null); };
document.body.ondblclick = (e) => { if (e.target === document.body) $("full").click(); };
addEventListener("keydown", (e) => {
  if (e.target.tagName === "SELECT") return;
  const run = { " ": toggle, ArrowLeft: () => call("skip", -10), ArrowRight: () => call("skip", 10), f: () => $("full").click(), m: () => $("mute").click(), ".": () => call("frame"), g: () => shift(-0.1), h: () => shift(0.1), Escape: () => ($("tracks").hidden && $("speed").hidden ? full(false) : pop(null)) }[e.key];
  if (run && !(e.target.type === "range" && e.key.startsWith("Arrow"))) { e.preventDefault(); run(); }
});
event.listen("tauri://drag-drop", (e) => {
  const subs = e.payload.paths.filter((p) => SUBTITLES.test(p)), film = e.payload.paths.find((p) => !SUBTITLES.test(p));
  if (film) call("open", film);
  setTimeout(() => subs.forEach(add), film ? 600 : 0);
}, { target: "player" });
fill($("volume")); choices([]); awake();
setInterval(look, 200);
