// The feeds, in the settings: `src/feeds.rs` looks at them.
import { icon, make } from "./settings.js";
import { count } from "./words.js";

const ago = (at) => { const s = Date.now() / 1000 - at; return s < 90 ? "just now" : s < 5400 ? `${Math.round(s / 60)} min ago` : s < 129600 ? `${Math.round(s / 3600)} h ago` : `${Math.round(s / 86400)} days ago`; };

export function feedsList({ call, get }) {
  const box = make("div", { className: "own" });
  let open = null, wrong = "";
  async function draw() {
    const all = (await call("feeds")) ?? [];
    box.replaceChildren(
      all.length ? make("ul", { className: "cats" }, ...all.map(one)) : "",
      make("form", { className: "new-site", onsubmit: add }, make("input", { type: "text", className: "mono", placeholder: "https://example.com/feed.xml", spellcheck: false, "aria-label": "Address of a feed", required: true }), make("button", { className: "button" }, icon("plus"), "Add")),
      wrong ? make("p", { className: "error", role: "alert", textContent: wrong }) : "",
      all.length ? make("button", { type: "button", className: "link", textContent: "Look at them now", onclick: async (e) => { e.target.disabled = true; e.target.textContent = "Looking…"; await call("feeds_look"); draw(); } }) : "");
  }
  async function add(e) {
    e.preventDefault();
    const field = e.target.querySelector("input"), button = e.target.querySelector("button");
    button.disabled = true;
    wrong = "";
    try { const [feed] = await call("feed_add", { url: field.value }, true); open = feed.id; } catch (why) { wrong = String(why); }
    await draw();
    if (wrong) box.querySelector(".new-site input").value = field.value;
  }
  function one(f) {
    const set = (change) => call("feed_set", { feed: { ...f, ...change } }).then(draw);
    const words = (key, name, place) => make("label", { className: "field" }, name, make("input", { type: "text", value: f[key], placeholder: place, spellcheck: false, onchange: (e) => set({ [key]: e.target.value }) }));
    const said = f.why ? `Couldn't be read: ${f.why}` : [f.on ? null : "off", f.got ? `${count(f.got, "download")}` : "nothing new yet", f.looked ? `looked ${ago(f.looked)}` : null].filter(Boolean).join(", ");
    const head = make("button", { type: "button", className: "cat", "aria-expanded": open === f.id, onclick: () => { open = open === f.id ? null : f.id; draw(); } }, make("b", { textContent: f.name }), make("span", { className: "mono types", textContent: said, title: f.last ? `Last: ${f.last}` : said }), make("span", { className: "mono where", textContent: f.with ? `only ${f.with}` : "" }), icon("chevron-down"));
    if (open !== f.id) return make("li", {}, head);
    const queue = make("select", { onchange: (e) => set({ queue: e.target.value ? Number(e.target.value) : null }) }, new Option("No queue", ""), ...get().queues.map((q) => new Option(q.name, q.id)));
    queue.value = f.queue ?? "";
    return make("li", { className: "open" }, head, make("div", { className: "edit" },
      make("p", { className: "note", textContent: "What is in it now stays there. Whatever comes from now on is downloaded, if its title fits." }),
      words("with", "Only with all of these words", "1080p"), words("without", "Never with any of these", "trailer"),
      make("label", { className: "field" }, "Into the queue", make("span", { className: "select" }, queue, icon("chevron-down"))),
      make("label", { className: "check" }, make("input", { type: "checkbox", checked: f.on, onchange: (e) => set({ on: e.target.checked }) }), "Download from it"),
      make("div", { className: "pair" }, make("button", { type: "button", className: "button danger", onclick: () => call("feed_remove", { id: f.id }).then(draw) }, icon("trash-2"), "Delete feed"))));
  }
  draw();
  return box;
}
