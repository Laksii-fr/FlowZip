// All there is to know about one download, and what can be set for it alone: its limit, and a torrent's
// files, peers and trackers.
import { icon, make } from "./settings.js";
import { openDialog } from "./window.js";

const LEVELS = [["skip", "Skip"], ["0", "Normal"], ["1", "High"], ["2", "First"]];
const FILES = 500;

export function details({ $, call, bytes, count, get }) {
  let id = null, tab = "about", data = null, timer;
  const item = () => get().items.find((i) => i.id === id);
  const root = $("one-page");

  async function look() {
    clearTimeout(timer);
    if (!$("one").open || !item()) return $("one").open && $("one").close();
    try { data = await call("details", { id }, true); draw(); } catch (e) { say(String(e)); }
    timer = setTimeout(look, 1000);
  }
  const say = (text) => { $("one-said").textContent = text; clearTimeout(say.gone); say.gone = setTimeout(() => ($("one-said").textContent = ""), 5000); };
  const tune = async (change) => { await call("tune", { id, tune: { ...data.tune, ...change } }); look(); };
  const about = async (what, text, said) => { try { const n = await call("about_torrent", { id, what, text }, true); say(said(n)); look(); } catch (e) { say(String(e)); } };

  const fact = (name, value) => value == null || value === "" ? null : make("div", {}, make("dt", { textContent: name }), make("dd", { textContent: value, title: value }));
  const limit = (key, name) => make("label", { className: "fact" }, make("span", { textContent: name }), make("span", { className: "with-unit" },
    make("input", { type: "number", className: "mono", min: 0, max: 100000000, value: data.tune[key], "aria-label": name, onchange: (e) => e.target.checkValidity() && tune({ [key]: Math.round(e.target.valueAsNumber) || 0 }) }), make("span", { className: "mono", textContent: "KB/s" })));
  /** Which parts of it are here, from its start to its end. */
  const map = (parts) => make("div", { className: "map", "aria-hidden": "true" }, ...Array.from({ length: 144 }, (_, n) => make("i", { className: parts.some(([from, to]) => from <= (n + 0.5) / 144 && (n + 0.5) / 144 < to) ? "here" : "" })));
  const table = (heads, rows, empty) => rows.length ? make("table", { className: `of-${heads.length}` }, make("thead", {}, make("tr", {}, ...heads.map((h) => make("th", { textContent: h })))), make("tbody", {}, ...rows)) : make("p", { className: "note", textContent: empty });
  const cell = (text, title) => make("td", { textContent: text, title: title ?? "" });

  const TABS = {
    about: ["Overview", () => { const i = item(), t = data.torrent, runs = i.status === "active"; return [
      i.parts?.length && i.status !== "done" ? map(i.parts) : null,
      make("dl", { className: "facts" }, fact("From", /^magnet:/.test(i.url) ? null : i.url), fact("Saved to", i.path), fact("Size", i.size ? `${bytes(i.downloaded)} of ${bytes(i.size)}` : bytes(i.downloaded)),
        t ? fact("Pieces", t.pieces[1] ? `${t.pieces[0].toLocaleString("en")} of ${t.pieces[1].toLocaleString("en")}` : null) : fact("Resumes after a pause", data.resumable == null ? null : data.resumable ? "Yes" : "No, its server can't"),
        t ? fact("Given to others", bytes(t.uploaded)) : null, t ? fact("Peers", `${t.peers.length} connected, ${t.seen} found, ${t.seeds} with all of it`) : null, t ? fact("Hash", t.hash) : null),
      i.local ? null : make("div", { className: "limits" }, limit("limit", "Limit its speed"), t ? limit("up", "Limit what it gives") : null, make("p", { className: "note", textContent: "0: no limit of its own. It changes at once." })),
      t ? make("label", { className: "check" }, make("input", { type: "checkbox", checked: data.tune.in_order, onchange: (e) => tune({ in_order: e.target.checked }) }), "Download its pieces in order, not the rarest first") : null,
      !t && data.connections.length ? table(["Connection", "Speed", "Received", ""], data.connections.map(([n, got, speed, how]) => make("tr", {}, cell(String(n + 1)), cell(speed ? `${bytes(speed)}/s` : ""), cell(bytes(got)), cell(how))), "") : null,
      data.events.length ? make("details", { className: "log" }, make("summary", { textContent: "What happened" }), make("pre", { textContent: data.events.join("\n") })) : null,
      t ? make("div", { className: "pair" },
        make("button", { type: "button", className: "button", textContent: "Copy magnet link", onclick: () => navigator.clipboard.writeText(t.magnet).then(() => say("Copied"), () => say("It couldn't be copied.")) }),
        make("button", { type: "button", className: "button", disabled: !runs, textContent: "Check its files", onclick: () => about("check", "", () => "All of it is read and checked again.") })) : null]; }],
    files: ["Files", () => {
      const all = data.torrent.files, search = root.search?.toLowerCase() ?? "", some = all.filter((f) => f[1].toLowerCase().includes(search));
      const choose = async (n, level) => {
        if (level === "skip" || !all.find((f) => f[0] === n)[5]) {
          const picked = all.filter((f) => (f[0] === n ? level !== "skip" : f[5])).map((f) => f[1]);
          try { await call("pick_files", { id, picked }, true); } catch (e) { say(String(e)); return look(); }
        }
        if (level !== "skip") { const levels = [...data.tune.levels]; while (levels.length <= n) levels.push(0); levels[n] = Number(level); await tune({ levels }); }
        look();
      };
      return [all.length > 12 ? make("input", { type: "search", placeholder: "Find a file", "aria-label": "Find a file", value: root.search ?? "", oninput: (e) => { root.search = e.target.value; draw(true); } }) : null,
        table(["File", "Size", "Done", "Priority"], some.slice(0, FILES).map(([n, name, size, there, level, wanted]) => {
          const select = make("select", { "aria-label": `Priority of ${name}`, onchange: (e) => choose(n, e.target.value) }, ...LEVELS.map(([v, text]) => new Option(text, v)));
          select.value = wanted ? String(level) : "skip";
          return make("tr", { className: wanted ? "" : "off" }, cell(name, name), cell(bytes(size)), cell(size ? `${Math.floor((there / size) * 100)}%` : ""), make("td", {}, make("span", { className: "select" }, select, icon("updown"))));
        }), "No file has that in its name."),
        some.length > FILES ? make("p", { className: "note", textContent: `${count(some.length - FILES, "more file")}. Use Find a file to see them.` }) : null];
    }],
    peers: ["Peers", () => [table(["Address", "Program", "From it", "To it", ""], data.torrent.peers.map(([at, program, from, to, locked]) => make("tr", {}, cell(at), cell(`${program || "Unknown"}${locked ? ", encrypted" : ""}`), cell(bytes(from)), cell(bytes(to)),
      make("td", {}, make("button", { type: "button", className: "link", textContent: "Ban", title: "Never connect to it again, for any torrent", onclick: async () => { try { await call("ban", { id, address: at }, true); say(`${at} is banned. Settings, Torrents has the list.`); } catch (e) { say(String(e)); } look(); } })))), "Nobody is connected now."), ask("Add peers", "1.2.3.4:6881")]],
    trackers: ["Trackers", () => [table(["Tracker"], [...data.torrent.trackers, ...data.torrent.web_seeds].map((t) => make("tr", {}, cell(t, t))), "It has none: peers are found through the public network."), ask("Add trackers", "udp://tracker.example:1337/announce"),
      make("div", { className: "pair" }, make("button", { type: "button", className: "button", disabled: item().status !== "active", textContent: "Ask them now", onclick: () => about("announce", "", () => "The trackers are asked.") }))]],
  };
  const ask = (name, place) => {
    const box = make("input", { type: "text", className: "mono", placeholder: place, "aria-label": name, spellcheck: false });
    return make("form", { className: "ask-too", onsubmit: (e) => { e.preventDefault(); if (box.value.trim()) about("ask", box.value, (n) => (n ? `${n} added` : "It has them already.")); box.value = ""; } }, box, make("button", { className: "button" }, icon("plus"), "Add"));
  };

  /** Not while something in it is being typed or chosen, unless that is why (`now`). */
  function draw(now) {
    const on = document.activeElement;
    if (!now && root.contains(on) && on.matches("input:not([type=checkbox]), select")) return;
    const top = root.scrollTop, open = root.querySelector(".log")?.open, typed = root.querySelector(".ask-too input")?.value;
    const i = item();
    $("one-title").textContent = i.name;
    const tabs = data.torrent ? Object.keys(TABS) : ["about"];
    if (!tabs.includes(tab)) tab = "about";
    $("one-tabs").hidden = tabs.length < 2;
    $("one-tabs").replaceChildren(...tabs.map((t) => make("li", {}, make("button", { type: "button", textContent: TABS[t][0], "aria-pressed": t === tab, onclick: () => { tab = t; draw(true); root.scrollTop = 0; } }))));
    root.replaceChildren(...TABS[tab][1]().filter(Boolean));
    if (open) root.querySelector(".log").open = true;
    if (typed) root.querySelector(".ask-too input").value = typed;
    if (now && on?.type === "search") { const s = root.querySelector("[type=search]"); s?.focus(); s?.setSelectionRange(s.value.length, s.value.length); }
    root.scrollTop = top;
  }
  $("one").addEventListener("close", () => clearTimeout(timer));
  return async (which) => { id = which; tab = "about"; root.search = ""; data = await call("details", { id }); if (data) { draw(true); openDialog($("one")); look(); } };
}
