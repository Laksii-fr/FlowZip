// The settings: every change is kept as it is made. What each one does is said in
// `src/settings.rs`, under the same name.

const ACCENTS = [["blue", "Blue"], ["purple", "Purple"], ["pink", "Pink"], ["red", "Red"], ["orange", "Orange"], ["green", "Green"], ["teal", "Teal"], ["graphite", "Graphite"]];
/** Show the page in the accent colour of `settings`, and the next one from its start. */
export function wear({ accent }) {
  if (!accent || document.documentElement.dataset.accent === accent) return;
  document.documentElement.dataset.accent = accent;
  try { localStorage.accent = accent; } catch { /* it comes a moment later */ }
}
try { wear({ accent: localStorage.accent }); } catch { /* as above */ }

// `also`: other words it is searched by.
// A line of text begins a part of its own, called that.
const SIGNS = { Saving: "folder", Archives: "archive", Downloads: "arrow-down-to-line", Feeds: "rss", Browsers: "globe", Network: "link", Torrents: "magnet", App: "settings" };
const SECTIONS = [
  ["Saving", [
    { key: "folder", is: "folder", name: "Main folder", hint: "Where downloads go unless their category has a folder of its own." },
    { key: "by_category", name: "Sort downloads into category folders", hint: "Videos go to Video, songs to Music, and so on. Off: everything goes to the main folder." },
    { key: "remember_folder", name: "Remember the folder I choose", hint: "When you pick another folder for a download, its category uses it from then on." },
    "Kinds of file",
    { is: "categories", name: "Categories", hint: "Which file types belong together, and where each kind is saved." },
    "Storage",
    { is: "tidy", name: "Free up space", hint: "Finds old installers, archives whose files are out, and files you have twice. You choose what goes.", also: "clean delete duplicates" },
  ]],
  ["Archives", [
    { is: "default_apps", when: () => navigator.userAgent.includes("Windows"), name: "Open archives, videos and music with FlowZip", hint: "Windows has you choose: press Set default, or pick FlowZip for .zip, .rar, .mp4, .mkv, .mp3 and the others. Torrents and magnet links are there too." },
    { is: "fact", when: () => navigator.userAgent.includes("Mac"), name: "Open archives, videos and music with FlowZip", hint: "In Finder, select a ZIP, press ⌘I, choose FlowZip under Open with, then press Change All. The same goes for .rar, .mp4, .mkv, .mp3 and the others." },
    { key: "menu", when: () => navigator.userAgent.includes("Windows"), name: "Show FlowZip in the right-click menu", hint: "Extract archives and create ZIPs from File Explorer. On Windows 11, they are under Show more options." },
    "Extracting",
    { key: "extract", name: "Extract ZIPs while downloading", hint: "Chosen for you when you add a ZIP. You can change it each time." },
    { key: "own_folder", name: "Put each ZIP's files in a folder of its own", hint: "The folder is named after the ZIP. Off: the files go straight into the save folder." },
    { key: "unpack", name: "Extract RAR and 7z files after downloading", hint: "Also chosen for you, and yours to change each time. Each one gets a folder of its own." },
    { key: "skip_junk", name: "Leave out system clutter", hint: "Skips __MACOSX, .DS_Store, Thumbs.db and desktop.ini inside ZIPs." },
    "Afterwards",
    { key: "remove_archive", name: "Remove archives I extract myself", hint: "Ticks Remove the archive for you when you open one, and the right-click menu's Extract deletes it too. Only once every file is out. A 7z is taken apart as it is read, so it needs little extra room." },
    { key: "keep_archive", name: "Keep RAR and 7z files after extracting", hint: "Off: each one is deleted once all of its files are out. Until then, your disk needs room for both." },
    "By itself",
    { is: "watch", name: "Extract what comes into a folder", hint: "Every new archive in it is extracted by itself, whichever program downloaded it. Those that are there already stay as they are.", also: "automatic watch" },
  ]],
  ["Downloads", [
    { key: "at_once", is: "number", min: 1, max: 20, name: "Downloads at once", hint: "The others wait their turn." },
    { key: "start_now", name: "Start downloads as I add them", hint: "Off: each one waits until you press Resume." },
    { key: "continue_on_open", name: "Continue unfinished downloads when FlowZip opens" },
    { key: "retries", is: "number", min: 0, max: 50, name: "Try failed downloads again", hint: "How many times, when the connection drops or the server is busy. 0: never by itself." },
    "Asking",
    { key: "copied", name: "Offer to download links I copy", hint: "Copy a link to a file, or a magnet link, and a small window offers to download it. FlowZip looks at what you copy for that, and keeps none of it.", also: "clipboard" },
    { key: "confirm_remove", name: "Ask before removing a download", hint: "Off: it leaves the list at once, and finished files stay where they are." },
    "Rarely needed",
    { key: "server_time", name: "Date files as the server does", hint: "Off: a file's date is when you downloaded it." },
    { key: "ignore_mtime", name: "Resume even if the server's file date changed", hint: "For servers that report a new date each time. Only use it if resuming keeps starting over." },
  ]],
  ["Feeds", [
    { is: "feeds", name: "Feeds", hint: "FlowZip looks at each one every half hour and downloads what is new. For shows, podcasts and releases that have an RSS or Atom feed.", also: "rss atom subscribe automatic" },
  ]],
  ["Browsers", [
    { is: "browsers", name: "The browser extension", hint: "Sends your browser's downloads, torrents and page links here, and shows how they are getting on." },
    "Downloads from the browser",
    { key: "ask_browser", name: "Ask me about downloads from the browser", hint: "A small window shows each one first, to choose its name, folder and queue, and what happens when it is done. Off: they start at once, where their category goes." },
    "Videos",
    { is: "fact", name: "Videos on web pages", hint: "Paste the address of a page with a video, such as YouTube's. Only download videos that are yours or that you are allowed to save. Protected ones, such as Netflix's, can't be downloaded." },
  ]],
  ["Network", [
    "Connections",
    { key: "connections", is: "number", min: 1, max: 32, name: "Connections for each download", hint: "More can be faster. Some servers allow only a few." },
    { is: "sites", name: "Sites with their own number", hint: "For servers that refuse many connections, or take more." },
    "Speed",
    { key: "limit", is: "number", min: 0, max: 100000000, unit: "KB/s", name: "Speed limit", hint: "For all downloads together. 0: no limit. Changes at once." },
    { is: "quiet", name: "Another limit at certain hours", hint: "To leave the line to others while you work, or to go faster at night.", also: "schedule time" },
    "Rarely needed",
    { key: "proxy", is: "select", options: [["none", "No proxy"], ["system", "The system's proxy"], ["manual", "My own proxy"]], name: "Proxy" },
    { key: "proxy_url", is: "text", when: (s) => s.proxy === "manual", place: "socks5://127.0.0.1:1080", name: "Proxy address", hint: "http:// or socks5://, with its port. Logins aren't supported yet." },
    { key: "dns", is: "select", options: [["system", "The system's DNS"], ["cloudflare", "Cloudflare"], ["google", "Google"], ["quad9", "Quad9"], ["adguard", "AdGuard"], ["nextdns", "NextDNS"]], name: "DNS", hint: "Who looks up servers' addresses. The others are asked over an encrypted connection." },
    { key: "agent", is: "text", place: "Automatic", name: "User-Agent", hint: "How FlowZip introduces itself to servers. Leave it empty unless a site needs another." },
  ]],
  ["Torrents", [
    "Sharing",
    { key: "share_ratio", is: "select", numeric: true, options: [["0", "Stop when finished"], ["1", "As much as I downloaded"], ["2", "Twice as much"], ["-1", "Until I stop it"]], name: "Share finished torrents", hint: "Torrents work because people who have the files pass them on. While one downloads, its finished pieces are always shared." },
    { key: "upload_limit", is: "number", min: 0, max: 100000000, unit: "KB/s", name: "Upload limit", hint: "For all torrents together. 0: no limit. Changes at once." },
    { is: "fact", name: "Others can see you", hint: "Everyone sharing a torrent can see your IP address. A SOCKS5 proxy under Network hides it; with any other kind of proxy, torrents won't start." },
    "Connections",
    { key: "torrent_listen", name: "Let others connect to me", hint: "Asks your router to open a port. Off: torrents still work, often slower." },
    { key: "torrent_port", is: "number", min: 0, max: 65535, name: "Port for others to connect to", hint: "0: one that is free." },
    { key: "encryption", is: "select", options: [["prefer", "When the other side can"], ["always", "Always"], ["off", "Never"]], name: "Encrypt connections", hint: "Keeps some providers from slowing torrents down. Always: fewer people to connect to." },
    "Keeping some out",
    { is: "blocklist", name: "Blocklist", hint: "A file of addresses to have nothing to do with, in the P2P or eMule format, also gzipped." },
    { is: "banned", when: (s) => s.banned.length > 0, name: "Banned peers", hint: "You ban one on a torrent's page, under Peers." },
    "Your own",
    { is: "make_torrent", name: "Make a torrent", hint: "Of files of your own, for others to download from you.", also: "create share seed" },
  ]],
  ["App", [
    { key: "theme", is: "looks", options: [["system", "Same as the computer"], ["light", "Light"], ["dark", "Dark"]], name: "Appearance", also: "theme mode night" },
    { key: "accent", is: "accent", name: "Accent colour", hint: "For buttons, links and progress.", also: "color theme" },
    { key: "bits", name: "Show speeds in Mbit/s", hint: "As internet providers do." },
    "Your phone",
    { is: "phone", name: "Control it from your phone", hint: "A page in your own network that shows your downloads, takes links, and pauses and resumes them.", also: "remote web mobile" },
    "While it works",
    { key: "show_done", name: "Show a window when a download finishes", hint: "In the corner, with what you can do with it: open it, play it or drag it out. Not while you watch a film.", also: "completion popup complete done" },
    { key: "notify", name: "Notify me when a download ends" },
    { key: "keep_awake", name: "Keep the computer awake while downloading" },
    { key: "keep_running", name: "Keep running when I close the window", hint: "Downloads go on. Open FlowZip again from its icon in the menu bar or the notification area." },
    { key: "open_at_login", name: "Open FlowZip when I log in", hint: "Without its window: it waits by its icon, so what the browser hands over comes up at once." },
    { key: "quit_when_done", name: "Quit when every download has finished", hint: "Stays open if one of them failed." },
    "About",
    { is: "updates", name: "Updates" },
    { key: "updates", name: "Look for updates by itself", hint: "Every 10 minutes. FlowZip tells you when there is one, and installs nothing until you say so." },
    { is: "report", name: "Report a problem", hint: "Something broken or missing? You see all that is sent before it goes.", also: "bug feedback issue help" },
    { is: "reset", name: "Restore the default settings", hint: "Your downloads and the main folder stay. Your own categories are removed." },
  ]],
];

export const make = (tag, props = {}, ...children) => {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) k.includes("-") ? el.setAttribute(k, v) : (el[k] = v);
  el.append(...children.filter((c) => c != null));
  return el;
};
export const icon = (name, from = "icons") => {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg"), use = document.createElementNS(svg.namespaceURI, "use");
  svg.setAttribute("class", "icon");
  use.setAttribute("href", `${from}.svg#${name}`);
  svg.append(use);
  return svg;
};
/** A file's icon: `name` as `fileSign` in `words.js` has it. */
export const fileIcon = (name) => { const svg = icon(name, "files"); svg.setAttribute("class", "file-icon"); return svg; };

export const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
/** Fields for `hours` as `src/settings.rs` has them; `then` is told what they are changed to. */
export function hoursFields(hours, then) {
  const now = structuredClone(hours);
  const at = (key, name) => make("input", { type: "time", required: true, "aria-label": name, value: `${String(Math.floor(now[key] / 60)).padStart(2, "0")}:${String(now[key] % 60).padStart(2, "0")}`, onchange: (e) => { const [h, m] = e.target.value.split(":").map(Number); if (Number.isFinite(h)) { now[key] = h * 60 + m; then(structuredClone(now)); } } });
  return [make("span", { className: "times" }, at("from", "From"), "to", at("to", "To")),
    make("span", { className: "days", role: "group", "aria-label": "Days" }, ...DAYS.map((d, n) => make("button", { type: "button", textContent: d, "aria-pressed": now.days[n], onclick: (e) => { now.days[n] = !now.days[n]; e.target.setAttribute("aria-pressed", now.days[n]); then(structuredClone(now)); } })))];
}

/** Where downloads of a category go: `folder_of` in `src/settings.rs`. */
export function folderOf(settings, id) {
  const c = settings.by_category && settings.categories.find((c) => c.id === id);
  if (!c || (c.id === "other" && !c.folder)) return settings.folder;
  return c.folder ?? settings.folder + (settings.folder.includes("\\") ? "\\" : "/") + c.name;
}

/** The page in `root`, its sections listed in `nav`, searched with `search`. `get` gives the settings as they are. */
export function settingsPage({ root, nav, title, search, get, call, short, extend, news, feeds, makeTorrent, phone, tidy, report }) {
  // `proxy_wanted`: a proxy of one's own is chosen, its address still to be typed.
  let section = 0, editing = null, asking = false, proxy_wanted = false;

  async function save(change) {
    const settings = structuredClone(get());
    change(settings);
    try {
      await call("set", { settings }, true);
      say("Saved");
      return true;
    } catch (e) {
      say(String(e), true);
      return false;
    }
  }

  const said = make("p", { className: "said", role: "status" });
  title.after(said);
  let quiet;
  function say(text, wrong) {
    said.textContent = text;
    said.classList.toggle("wrong", !!wrong);
    clearTimeout(quiet);
    if (!wrong) quiet = setTimeout(() => (said.textContent = ""), 1800);
  }

  /** Keep what `el` says now; put it back if it can't be. */
  const keep = (key, read) => async (e) => {
    const value = read(e.target);
    if (key === "proxy") {
      proxy_wanted = value === "manual" && !get().proxy_url;
      if (proxy_wanted) {
        draw();
        say("Type the proxy's address to start using it.");
        return root.querySelector("[aria-label='Proxy address']").focus();
      }
    }
    if (key === "proxy_url" && proxy_wanted) {
      if (await save((s) => Object.assign(s, { proxy: "manual", proxy_url: value }))) { proxy_wanted = false; draw(); }
      return;
    }
    if (value === undefined || !(await save((s) => (s[key] = value)))) return draw();
    if (key === "proxy" || key === "by_category" || key === "folder") draw();
  };

  const folderButton = (path, label, done) =>
    make("button", { className: "folder", type: "button", title: path, "aria-label": `${label}: ${path}`, onclick: async () => {
      const to = await call("choose_folder");
      if (to) done(to);
    } }, icon("folder"), make("span", { className: "mono", textContent: short(path) }));

  const number = (value, min, max, label, onchange) =>
    make("input", { type: "number", className: "mono", value, min, max, "aria-label": label, onchange });
  const whole = (el) => (el.checkValidity() && el.value !== "" ? Math.round(el.valueAsNumber) : (say(`Choose a number from ${el.min} to ${el.max}.`, true), undefined));

  const CONTROLS = {
    folder: (r, s) => folderButton(s[r.key], r.name, async (to) => (await save((s) => (s[r.key] = to))) && draw()),
    number: (r, s) => make("span", { className: "with-unit" }, number(s[r.key], r.min, r.max, r.name, keep(r.key, whole)), r.unit ? make("span", { className: "mono", textContent: r.unit }) : null),
    text: (r, s) => make("input", { type: "text", className: "mono", value: s[r.key], placeholder: r.place, spellcheck: false, "aria-label": r.name, onchange: keep(r.key, (el) => el.value) }),
    select: (r, s) => {
      const select = make("select", { "aria-label": r.name, onchange: keep(r.key, (el) => (r.numeric ? Number(el.value) : el.value)) }, ...r.options.map(([value, text]) => make("option", { value, textContent: text })));
      select.value = s[r.key];
      return make("label", { className: "select" }, select, icon("updown"));
    },
    fact: () => "",
    looks: (r, s) => make("div", { className: "looks", role: "radiogroup", "aria-label": r.name }, ...r.options.map(([value, text]) =>
      make("label", {}, make("input", { type: "radio", name: "theme", value, checked: s[r.key] === value, onchange: keep(r.key, (el) => el.value) }), make("span", { className: `look is-${value}` }, make("i"), make("i"), make("i")), text))),
    accent: (r, s) => {
      const choose = (id) => save((s) => (s.accent = id)).then(() => { draw(); root.querySelector(".accents [aria-checked=true]")?.focus(); });
      const at = ACCENTS.findIndex(([id]) => id === s.accent);
      return make("div", { className: "accents", role: "radiogroup", "aria-label": r.name, onkeydown: (e) => {
        const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
        if (by) { e.preventDefault(); choose(ACCENTS[(at + by + ACCENTS.length) % ACCENTS.length][0]); }
      } }, ...ACCENTS.map(([id, name], n) => make("button", { type: "button", role: "radio", title: name, tabIndex: n === at ? 0 : -1, "aria-label": name, "aria-checked": n === at, "data-accent": id, onclick: () => choose(id) }, icon("check"))));
    },
    blocklist: (r, s) => make("span", { className: "pair" }, s.blocklist ? make("button", { className: "button", type: "button", textContent: "Remove", onclick: async () => { await save((s) => (s.blocklist = null)); draw(); } }) : null,
      make("button", { className: "button", type: "button", title: s.blocklist ?? "", textContent: s.blocklist ? s.blocklist.split(/[\\/]/).pop() : "Choose a file", onclick: async () => { const to = await call("choose_blocklist"); if (to && (await save((s) => (s.blocklist = to)))) draw(); } })),
    banned: (r, s) => make("button", { className: "button", type: "button", title: s.banned.join(", "), textContent: `Allow ${s.banned.length === 1 ? s.banned[0] : `all ${s.banned.length}`} again`, onclick: async () => { await save((s) => (s.banned = [])); draw(); } }),
    make_torrent: () => make("span", { className: "pair" }, ...[["Of a file", false], ["Of a folder", true]].map(([textContent, folders]) => make("button", { className: "button", type: "button", textContent, onclick: async () => { const from = (await call("choose_sources", { folders }))?.[0]; if (from) makeTorrent(from); } }))),
    tidy: () => make("button", { className: "button", type: "button", textContent: "Have a look", onclick: tidy }),
    watch: (r, s) => make("span", { className: "pair" }, s.watch ? make("button", { className: "button", type: "button", textContent: "Turn off", onclick: async () => { await save((s) => (s.watch = null)); draw(); } }) : null,
      s.watch ? folderButton(s.watch, r.name, async (to) => (await save((s) => (s.watch = to))) && draw()) : make("button", { className: "button", type: "button", textContent: "Choose a folder", onclick: async () => { const to = await call("choose_folder"); if (to && (await save((s) => (s.watch = to)))) draw(); } })),
    report: () => make("button", { className: "button", type: "button", textContent: "Write a report", onclick: () => report() }),
    default_apps: () => make("button", { className: "button", textContent: "Choose in Windows", onclick: () => call("default_apps") }),
    reset: () => asking
      ? make("span", { className: "pair" },
          make("button", { className: "button red", textContent: "Restore", onclick: async () => { const d = await call("defaults"); asking = false; if (d && (await save((s) => Object.assign(s, d)))) draw(); } }),
          make("button", { className: "button", textContent: "Cancel", onclick: () => { asking = false; draw(); } }))
      : make("button", { className: "button", textContent: "Restore defaults", onclick: () => { asking = true; draw(); } }),
  };

  function row(r, s) {
    if (r.when && !r.when(s)) return null;
    const text = make("span", { className: "text" }, make("b", { textContent: r.name }), r.hint ? make("small", { textContent: r.hint }) : null);
    if (r.is === "categories") return make("div", { className: "row tall" }, text, categories(s));
    if (r.is === "browsers") return make("div", { className: "row tall" }, text, browsers());
    if (r.is === "updates") return news.row();
    if (r.is === "looks") return make("div", { className: "row tall" }, text, CONTROLS.looks(r, s));
    if (r.is === "phone") return make("div", { className: "row tall" }, text, phone());
    if (r.is === "feeds") return make("div", { className: "row tall" }, text, feeds());
    if (r.is === "quiet") return make("div", { className: "row tall" }, text, quietHours(s));
    if (r.is === "sites") return make("div", { className: "row tall" }, text, sites(s));
    if (r.is) return make("div", { className: "row" }, text, CONTROLS[r.is](r, s));
    return make("label", { className: "row" }, text, make("input", { type: "checkbox", className: "toggle-box", checked: s[r.key], onchange: keep(r.key, (el) => el.checked) }));
  }

  /** The hours at which there is another speed limit. */
  function quietHours(s) {
    const on = make("label", { className: "check" }, make("input", { type: "checkbox", checked: s.quiet.on, onchange: async (e) => { await save((s) => (s.quiet.on = e.target.checked)); draw(); } }), "On");
    return make("div", { className: "own" }, on, s.quiet.on ? make("div", { className: "hours" }, ...hoursFields(s.quiet.hours, (hours) => save((s) => (s.quiet.hours = hours))),
      make("label", { className: "with-unit" }, "at most ", number(s.quiet.limit, 0, 100000000, "Speed limit at these hours", async (e) => { const v = whole(e.target); if (v !== undefined) await save((s) => (s.quiet.limit = v)); }), make("span", { className: "mono", textContent: "KB/s" }))) : null);
  }

  // ---- Categories

  function categories(s) {
    const list = make("ul", { className: "cats" }, ...s.categories.map((c) => category(s, c)));
    const add = make("button", { className: "button", type: "button", onclick: async () => {
      const id = `own-${Date.now()}`;
      editing = id;
      if (await save((s) => s.categories.splice(-1, 0, { id, name: "New category", colour: "", types: "", sites: "", folder: null }))) {
        draw();
        root.querySelector(".cats .edit input")?.select();
      }
    } }, icon("plus"), "Add a category");
    return make("div", { className: "own" }, list, add);
  }

  function category(s, c) {
    const open = editing === c.id, other = c.id === "other";
    const change = (what, value) => save((s) => (s.categories.find((x) => x.id === c.id)[what] = value));
    const head = make("button", { className: "cat", type: "button", "aria-expanded": open, onclick: () => { editing = open ? null : c.id; draw(); } },
      make("b", { textContent: c.name }),
      make("span", { className: "mono types", textContent: other ? "everything else" : c.types || (c.sites ? `all from ${c.sites}` : "no file types yet") }),
      make("span", { className: "mono where", textContent: short(folderOf(s, c.id)), title: folderOf(s, c.id) }), icon("chevron-down"));
    if (!open) return make("li", {}, head);
    const field = (name, hint, el) => make("label", { className: "field" }, name, el, hint ? make("small", { textContent: hint }) : null);
    const input = (what, place = "") => make("input", { type: "text", className: what === "name" ? "" : "mono", value: c[what], placeholder: place, spellcheck: false, onchange: async (e) => { await change(what, e.target.value); draw(); } });
    const edit = make("div", { className: "edit" },
      field("Name", null, input("name")),
      other ? null : field("File types", "Extensions, separated by spaces.", input("types", "mp4 mkv webm")),
      other ? null : field("Only from these sites", "Leave it empty for any site. With no file types, everything from these sites.", input("sites", "example.com")),
      make("div", { className: "field" }, "Save in", folderButton(folderOf(s, c.id), `Folder for ${c.name}`, async (to) => { await change("folder", to); draw(); }),
        s.by_category ? null : make("small", { textContent: "Not used now: sorting into category folders is off." })),
      make("div", { className: "pair" },
        c.folder ? make("button", { className: "button", type: "button", textContent: "Use the usual folder", onclick: async () => { await change("folder", null); draw(); } }) : null,
        other ? null : make("button", { className: "button danger", type: "button", onclick: async () => { editing = null; await save((s) => (s.categories = s.categories.filter((x) => x.id !== c.id))); draw(); } }, icon("trash-2"), "Delete category")));
    return make("li", { className: "open" }, head, edit);
  }

  // ---- Browsers

  function browsers() {
    const list = make("ul", { className: "sites browsers" }, make("li", {}, make("span", { textContent: "Looking for your browsers…" })));
    call("browsers").then((all) => {
      if (!all) return;
      list.replaceChildren(...all.map((b) => {
        const name = make("b", { textContent: b.name });
        // Firefox keeps none that wasn't signed by its makers.
        if (!b.page && !b.store) return make("li", {}, name, make("span", { className: "quiet", textContent: "Coming to its store" }), make("button", { className: "link", type: "button", textContent: "Try it now", onclick: () => call("extension_page") }));
        return make("li", {}, name, make("span", { className: b.seen ? "good" : "quiet", textContent: b.seen ? "Connected" : "" }),
          make("button", { className: b.seen ? "link" : "button", type: "button", textContent: b.seen ? "Add again" : `Add to ${b.name}`, onclick: () => extend(b, draw) }));
      }));
      if (!all.length) list.replaceChildren(make("li", {}, make("span", { textContent: "No browser that the extension works in was found." })));
    });
    return make("div", { className: "own" }, list, navigator.userAgent.includes("Mac") ? make("small", { textContent: "Safari's comes with FlowZip: turn it on in Safari's settings, under Extensions." }) : null);
  }

  // ---- Sites

  function sites(s) {
    const rows = s.sites.map((r, n) => make("li", {},
      make("span", { className: "mono", textContent: r.site }),
      number(r.connections, 1, 32, `Connections for ${r.site}`, async (e) => { const v = whole(e.target); if (v !== undefined) await save((s) => (s.sites[n].connections = v)); draw(); }),
      make("button", { className: "square", type: "button", title: "Remove", "aria-label": `Remove ${r.site}`, onclick: async () => { await save((s) => s.sites.splice(n, 1)); draw(); } }, icon("x"))));
    const site = make("input", { type: "text", className: "mono", placeholder: "example.com", spellcheck: false, "aria-label": "Site", required: true });
    const count = number(2, 1, 32, "Connections");
    const form = make("form", { className: "new-site", onsubmit: async (e) => {
      e.preventDefault();
      const connections = whole(count);
      if (connections !== undefined && (await save((s) => s.sites.push({ site: site.value, connections })))) draw();
    } }, site, count, make("button", { className: "button" }, icon("plus"), "Add"));
    return make("div", { className: "own" }, rows.length ? make("ul", { className: "sites" }, ...rows) : null, form);
  }

  // ---- The page

  /** The rows that have every word that is searched for, each section's under its name. */
  function found(s) {
    const words = search.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return null;
    const all = SECTIONS.flatMap(([name, rows]) => {
      const its = rows.filter((r) => {
        if (typeof r === "string") return false;
        const text = [name, r.name, r.hint, r.also, ...(r.options ?? []).map((o) => o[1])].join(" ").toLowerCase();
        return words.every((w) => text.includes(w));
      }).map((r) => row(r, s)).filter(Boolean);
      return its.length ? [make("h2", { textContent: name }), make("div", { className: "grp" }, ...its)] : [];
    });
    return all.length ? all : [make("p", { className: "nothing", textContent: "No settings match." })];
  }

  /** The rows of a section, each part of them in a box. */
  function parts(rows, s) {
    const all = [[null, []]];
    for (const r of rows) typeof r === "string" ? all.push([r, []]) : all.at(-1)[1].push(row(r, s));
    return all.flatMap(([name, its]) => {
      its = its.filter(Boolean);
      return its.length ? [name ? make("h2", { textContent: name }) : null, make("div", { className: "grp" }, ...its)].filter(Boolean) : [];
    });
  }

  function draw() {
    const s = proxy_wanted ? { ...get(), proxy: "manual" } : get(), top = root.scrollTop;
    const [name, rows] = SECTIONS[section], hits = found(s);
    nav.replaceChildren(...SECTIONS.map(([name], n) => make("li", {}, make("button", { type: "button", className: "place", "aria-pressed": !hits && n === section, onclick: () => { section = n; search.value = ""; editing = null; asking = false; say(""); draw(); root.scrollTop = 0; } }, make("i", { className: `of-${name.toLowerCase()}` }, icon(SIGNS[name])), make("span", { textContent: name })))));
    title.textContent = hits ? "Search" : name;
    root.replaceChildren(make("div", { className: "page" }, ...(hits ?? parts(rows, s)),
      !hits && name === "App" ? make("p", { className: "credit", textContent: "FlowZip is free software under the GNU GPL 3, without any warranty." }) : ""));
    root.scrollTop = top;
  }
  search.oninput = () => { draw(); root.scrollTop = 0; };
  return { show: (name) => { search.value = ""; section = SECTIONS.findIndex((s) => s[0] === name); draw(); }, open: () => { search.value = ""; editing = null; asking = proxy_wanted = false; say(""); draw(); } };
}
