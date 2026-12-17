// Other programs: what there is, and installing many of them at once. `src/hub.rs` does it.
import { icon, make } from "./settings.js";

const CATEGORIES = [
  ["all", "All apps", "layers", "text-2"],
  ["browsers", "Browsers", "globe", "blue"],
  ["development", "Development", "code", "teal"],
  ["ai", "AI", "sparkle", "purple"],
  ["communication", "Communication", "chat", "green"],
  ["media", "Media", "video", "rose"],
  ["utilities", "Utilities", "wrench", "sand"],
  ["gaming", "Gaming", "gamepad", "tan"],
  ["productivity", "Productivity", "document", "blue"],
  ["drivers", "Drivers", "chip", "teal"],
];
const TOOLS = { winget: "winget", brew: "Homebrew", flatpak: "Flatpak" };
const DOING = { install: "Installing", update: "Updating", uninstall: "Uninstalling" };
const windows = navigator.userAgent.includes("Windows"), mac = navigator.userAgent.includes("Mac");

export function appsPage({ $, call, bytes, count }) {
  let view = { apps: [], tool: null, looked: false };
  let category = "all", tab = "all", asking = null, looking = false, wrong = "";
  const picked = new Set(), asked = new Set(), logos = new Map();
  const wanted = [];
  let busy = 0;

  const running = (a) => a.task && ["waiting", "running"].includes(a.task.stage);
  const installable = (a) => a.facts.offered && !a.facts.installed && !running(a);
  const TABS = [["all", "All", () => true], ["installed", "Installed", (a) => a.facts.installed], ["updates", "Updates", (a) => a.facts.update]];

  /** Ask what is installed and what is new. */
  async function look() {
    if (looking) return;
    looking = true;
    wrong = "";
    draw();
    try { await call("apps_look", {}, true); } catch (e) { wrong = String(e); }
    looking = false;
    await refresh();
  }
  async function refresh() {
    view = (await call("apps")) ?? view;
    for (const id of picked) if (!view.apps.some((a) => a.id === id && installable(a))) picked.delete(id);
    badge();
    if (!$("apps").hidden) draw();
  }

  /** Sizes are asked of each maker's server, a few at a time, for what is shown. */
  function more(apps) {
    for (const a of apps) if (a.facts.offered && a.facts.size == null && !asked.has(a.id)) { asked.add(a.id); wanted.push(a.id); }
    while (busy < 3 && wanted.length) {
      busy++;
      call("app_more", { id: wanted.shift() }, true).catch(() => {}).finally(() => { busy--; more([]); });
    }
  }

  const button = (text, onclick, className = "button") => make("button", { type: "button", className, textContent: text, onclick });
  const run = (act, ids) => { asking = null; call("apps_run", { act, ids }); };

  /** One app. What can be installed is ticked by a press anywhere on it. */
  function card(a) {
    const { facts, task } = a, free = installable(a);
    const failed = task?.stage === "failed" && task.why;
    const version = facts.update ? `${facts.has ?? "Installed"} to ${facts.version}` : facts.has ?? facts.version;
    const about = [version, facts.size && bytes(facts.size)].filter(Boolean).join("  ·  ");
    const tick = free ? make("input", { type: "checkbox", checked: picked.has(a.id), "aria-label": `Choose ${a.name}`, onchange: (e) => { picked[e.target.checked ? "add" : "delete"](a.id); draw(); } }) : null;
    // The same picture each time, so that it doesn't blink.
    if (!logos.has(a.id)) logos.set(a.id, make("img", { className: "logo", src: `logos/${a.logo}`, alt: "", draggable: false }));
    const acts = make("div", { className: "do" });
    if (running(a)) acts.append(make("span", { className: "busy", textContent: task.stage === "waiting" ? "Waiting" : DOING[task.act] }));
    else if (asking === a.id) acts.append(button("Uninstall", () => run("uninstall", [a.id]), "button red"), button("Cancel", () => { asking = null; draw(); }));
    else if (facts.installed) {
      if (facts.update) acts.append(button("Update", () => run("update", [a.id]), "button blue"));
      else acts.append(make("span", { className: "has", title: facts.apart ? "Not installed by FlowZip: it updates itself" : "" }, icon("check"), "Installed"));
      if (!facts.apart) acts.append(make("button", { type: "button", className: "act", title: "Uninstall", "aria-label": `Uninstall ${a.name}`, onclick: () => { asking = a.id; draw(); } }, icon("trash-2")));
    } else if (failed && facts.offered) acts.append(button("Try again", () => run("install", [a.id])));
    else if (!facts.offered && view.looked) acts.append(button("Get it from its page", () => call("app_page", { id: a.id }), "link"));
    const el = make(free ? "label" : "div", { className: "app", title: failed || (facts.url ? `${facts.url}${facts.checked ? "\nChecked against its published checksum" : ""}` : "") },
      logos.get(a.id),
      make("div", { className: "what" }, make("h3", { textContent: a.name }), make("p", { textContent: a.about, title: `${a.about}, by ${a.by}` })),
      tick,
      make("div", { className: "foot" }, make("p", { className: failed ? "numbers problem" : "numbers", textContent: failed ? `${task.why}.`.replace(/\.\.$/, ".") : about }), acts.childElementCount ? acts : null));
    el.classList.toggle("chosen", picked.has(a.id));
    el.classList.toggle("working", !!running(a));
    el.dataset.id = a.id;
    return make("li", {}, el);
  }

  function note() {
    if (wrong) return [`${TOOLS[view.tool] ?? "The package manager"} couldn't be asked: ${wrong}`, button("Try again", look, "link")];
    if (!view.looked || view.tool) return null;
    const why = windows ? "FlowZip installs apps with winget, a part of Windows that is missing here. Get App Installer from the Microsoft Store."
      : mac ? "FlowZip installs apps with Homebrew, which isn't on this Mac yet."
      : "FlowZip installs apps with Flatpak, which isn't on this computer yet.";
    return [why, button("How to get it", () => call("app_page", { id: "" }), "link")];
  }

  function draw() {
    const search = $("apps-search").value.trim().toLowerCase();
    const of = TABS.find((t) => t[0] === tab)[2];
    const shown = view.apps.filter((a) => of(a) && (category === "all" || a.category === category) && `${a.name} ${a.by} ${a.about}`.toLowerCase().includes(search));
    const focus = document.activeElement?.closest?.(".app")?.dataset.id, top = $("apps-list").scrollTop;
    $("apps-categories").replaceChildren(...CATEGORIES.map(([id, name, sign, colour]) => {
      const n = view.apps.filter((a) => id === "all" || a.category === id).length, i = icon(sign);
      i.style.color = `var(--${colour})`;
      return make("li", {}, make("button", { type: "button", "aria-pressed": category === id, onclick: () => { category = id; draw(); $("apps-list").scrollTop = 0; } }, i, make("span", { textContent: name }), make("span", { className: "mono", textContent: n })));
    }));
    $("apps-tabs").replaceChildren(...TABS.map(([id, name, is]) => {
      const n = view.apps.filter(is).length;
      return make("li", {}, make("button", { type: "button", "aria-pressed": tab === id, onclick: () => { tab = id; draw(); } }, name, make("span", { className: "mono", textContent: n })));
    }));
    const said = note();
    $("apps-note").hidden = !said;
    if (said) $("apps-note").replaceChildren(said[0], " ", said[1]);
    // All of them: each category under its name.
    $("apps-rows").replaceChildren(...CATEGORIES.flatMap(([id, name, sign, colour]) => {
      const its = shown.filter((a) => a.category === id);
      if (!its.length) return [];
      const i = icon(sign);
      i.style.color = `var(--${colour})`;
      const grid = make("ul", { className: "cards" }, ...its.map(card));
      return category === "all" ? [make("h2", {}, i, name), grid] : [grid];
    }));
    $("apps-none").hidden = shown.length > 0;
    $("apps-none").textContent = !view.looked || looking ? "Looking at what is installed…" : tab === "updates" ? "Everything is up to date." : tab === "installed" && !search ? "None of these apps is installed." : "No apps match.";
    $("apps-again").disabled = looking;
    $("apps-again").textContent = looking ? "Checking…" : "Check again";
    foot();
    $("apps-list").scrollTop = top;
    if (focus) document.querySelector(`.app[data-id="${focus}"] :is(input, button)`)?.focus({ preventScroll: true });
    if (view.looked) more(shown);
  }

  /** The bottom: what is chosen, and the one button that installs it all. */
  function foot() {
    const tasks = view.apps.filter(running), now = tasks.find((a) => a.task.stage === "running"), waits = tasks.length - (now ? 1 : 0);
    const ups = view.apps.filter((a) => a.facts.update && !running(a)), some = view.apps.filter((a) => picked.has(a.id));
    const size = some.reduce((n, a) => n + (a.facts.size ?? 0), 0), acts = [];
    const known = size ? `, ${bytes(size)}${some.every((a) => a.facts.size) ? "" : " or more"}` : "";
    const doing = now ? `${DOING[now.task.act]} ${now.name}${waits ? `, ${waits} more to go` : ""}` : "";
    $("apps-said").textContent = some.length ? `${count(some.length, "app")} chosen${known}` : doing || "No apps chosen yet";
    const source = view.tool === "flatpak" ? "From Flathub, by Flatpak" : view.tool ? `From each maker, by ${TOOLS[view.tool]}` : "";
    $("apps-terms").textContent = some.length && doing ? doing : source && `${source}. Installing accepts each app's licence.`;
    const faces = some.length ? some : tasks;
    $("apps-chosen").replaceChildren(...faces.slice(0, 5).map((a) => make("img", { src: `logos/${a.logo}`, alt: "", title: a.name })), faces.length > 5 ? make("span", { className: "mono", textContent: `+${faces.length - 5}` }) : "");
    if (now && waits && !some.length) acts.push(button("Stop after this one", () => call("apps_stop")));
    if (some.length) acts.push(button("Clear", () => { picked.clear(); draw(); }));
    else if (ups.length > 1 && !now) acts.push(button(`Update all ${ups.length}`, () => run("update", ups.map((a) => a.id))));
    if (some.length || !now) acts.push(make("button", { type: "button", className: "button blue", disabled: !some.length, onclick: () => { run("install", [...picked]); picked.clear(); draw(); } }, icon("arrow-down-to-line"), some.length ? `Install ${count(some.length, "app")}` : "Install"));
    $("apps-do").replaceChildren(...acts);
  }

  /** Beside the page's name, wherever the user is: how many are still to be done. */
  function badge() {
    const n = view.apps.filter(running).length;
    $("apps-busy").hidden = !n;
    $("apps-busy").textContent = n;
    $("apps-busy").title = `${count(n, "app")} to go`;
  }

  $("apps-search").oninput = draw;
  $("apps-again").onclick = look;
  return { refresh, open: async () => { draw(); await refresh(); if (!view.looked) look(); } };
}
