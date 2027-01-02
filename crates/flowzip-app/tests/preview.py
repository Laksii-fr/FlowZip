#!/usr/bin/env python3
"""FlowZip's window in a browser, with made-up downloads instead of the Rust side, to work on how
it looks: python3 crates/flowzip-app/tests/preview.py, then http://localhost:8123 (?empty for a
list with nothing in it, ?windows for the frame it has there). The small windows: /download.html, with ?, and an address, "power", "watch=7" (a number
of the list) or "archive"
(?archive=secret for one with a password, which is anything but "wrong")."""
import http.server, os

MOCK = """<script>
if (location.search == "?windows") Object.defineProperty(navigator, "userAgent", { value: "Windows" });
const GB = 2 ** 30, MB = 2 ** 20, now = Date.now() / 1000;
const category = (u) => ({ mp4: 'video', zip: 'archive', rar: 'archive', '7z': 'archive', flac: 'music', pdf: 'document', exe: 'program', png: 'image' })[u.split('.').pop()] ?? 'other';
const item = (id, url, kind, status, size, downloaded, more) => ({ id, url, name: url.split("/").pop(), kind, status,
  path: "/Users/me/Downloads/" + url.split("/").pop().replace(kind == "extract" ? ".zip" : "", ""), size, downloaded,
  files: 0, skipped: [], error: null, added: now - 400 * (12 - id), finished: status == "done" ? now - 4000 * (9 - id) : null,
  speed: 0, up: 0, uploaded: 0, sharing: false, connections: 0, own: true, tries: 0, queue: null, now: false, then: "nothing", archive: null, unpack: false, category: category(url), parts: [[0, downloaded / size]], ...more });
const view = { free: 214 * GB, power: null, queues: location.search == "?empty" ? [] : [{ id: 1, name: "Tonight", mode: "one", running: false, then: "shutdown", hours: { from: 60, to: 420, days: Array(7).fill(true) } }, { id: 2, name: "Music", mode: "all", running: true, then: "nothing" }], settings: { folder: "/Users/me/Downloads", by_category: true, remember_folder: false, extract: true, unpack: true, keep_archive: false, own_folder: true, skip_junk: false, at_once: 3, start_now: true,
    continue_on_open: true, retries: 3, server_time: false, ignore_mtime: false, confirm_remove: true, ask_browser: true, connections: 8, sites: [{ site: "slow.example.com", connections: 2 }], limit: 0, agent: "", dns: "system",
    proxy: "none", proxy_url: "", notify: true, show_done: true, keep_awake: true, share_ratio: 0, upload_limit: 0, torrent_listen: true, torrent_port: 0, encryption: "prefer", blocklist: null, banned: ["10.0.0.7"], copied: false, quiet: { on: true, limit: 500, hours: { from: 540, to: 1020, days: [true, true, true, true, true, false, false] } }, keep_running: false, open_at_login: false, quit_when_done: false, bits: false, updates: true, menu: true, theme: "system", accent: "blue",
    categories: [["archive", "Archives", "tan", "zip rar 7z tar gz tgz xz bz2 zst iso"], ["video", "Video", "rose", "mp4 mkv webm mov avi m4v wmv mpg"], ["music", "Music", "green", "mp3 flac wav m4a aac ogg opus wma"],
      ["image", "Images", "purple", "jpg jpeg png gif webp svg bmp tif tiff heic avif psd"], ["document", "Documents", "blue", "pdf doc docx xls xlsx ppt pptx txt md csv epub odt rtf json"],
      ["program", "Programs", "teal", "exe msi dmg pkg deb rpm appimage apk jar bat sh"], ["other", "Other", "sand", ""]].map(([id, name, colour, types]) => ({ id, name, colour, types, sites: "", folder: id == "video" ? "/Volumes/Films/New" : null })) },
  items: location.search == "?empty" ? [] : [
  item(1, "https://static.example.org/talks/opening-keynote-2026.mp4", "file", "done", 812 * MB, 812 * MB),
  item(2, "https://fonts.example.com/release/grotesk-family.zip", "extract", "done", 48 * MB, 48 * MB, { files: 214 }),
  item(3, "https://archive.example.net/field-recordings/forest.flac", "file", "paused", 390 * MB, 140 * MB),
  item(4, "https://cdn.example.com/mixed-assets.zip", "extract", "done", 96 * MB, 96 * MB, { files: 61, skipped: ["secret.txt: the file is encrypted in the ZIP"] }),
  item(5, "https://files.example.io/expired/annual-report.pdf", "file", "failed", 12 * MB, 2 * MB, { error: "the link has expired: get a fresh one and add it again" }),
  item(6, "https://downloads.example.dev/toolkit/setup-x64.exe", "file", "active", 640 * MB, 330 * MB, { speed: 21 * MB, connections: 6, parts: [[0, .2], [.25, .37], [.5, .6], [.75, .85]] }),
  item(7, "https://datasets.example.org/vision/street-scenes-2026-full-resolution.zip", "extract", "active", 18.4 * GB, 7.1 * GB, { speed: 84 * MB, connections: 8, files: 4182 }),
  item(11, "https://files.example.org/photos/summer-2026.zip", "extract", "failed", 10 * GB, 4.6 * GB, { files: 31, tries: 3, error: "the connection was lost: couldn't reach files.example.org" }),
  item(8, "https://mirror.example.org/wallpapers/aerial.png", "file", "queued", 24 * MB, 0),
  item(12, "https://files.example.org/series/episode-01.mkv", "file", "queued", 1.4 * GB, 0, { queue: 1 }),
  item(13, "https://files.example.org/series/episode-02.mkv", "file", "queued", 1.5 * GB, 0, { queue: 1 }),
  item(9, "magnet:?xt=urn:btih:aa", "torrent", "active", 3.6 * GB, 1.2 * GB, { name: "Open Film Archive", category: "video", speed: 6 * MB, up: 300 * 1024, connections: 24, parts: [[.02, .2], [.4, .49], [.8, .87]] }),
  item(10, "magnet:?xt=urn:btih:bb", "torrent", "active", 620 * MB, 620 * MB, { name: "linux-live.iso", category: "archive", sharing: true, up: 900 * 1024, uploaded: 210 * MB, connections: 7 })] };
const names = ["README.md", "LICENSE.txt", ...[..."abcdefghijkl"].flatMap((c) => [1, 2, 3].map((n) => `scenes/${c}/frame-000${n}.png`)), "video/flythrough.mp4", "private/keys.bin"];
let watched = [["The Long Way Round/Episode 02.mkv", 1312, 5640], ["opening-keynote-2026.mp4", 4100, 6000]].map(([p, at, length]) => ({ path: `/Users/me/Downloads/Video/${p}`, at, length, when: 1 }));
let tune = { limit: 0, up: 0, levels: [2], in_order: false }, feeds = [{ id: 1, url: "https://example.org/shows.xml", name: "Open Film Weekly", with: "1080p", without: "trailer", on: true, queue: null, looked: now - 700, why: null, got: 14, last: "Open Film Weekly 32 1080p" }, { id: 2, url: "https://example.org/pod.xml", name: "Field Notes podcast", with: "", without: "", on: true, queue: null, looked: now - 9000, why: "the server answered 503", got: 3, last: null }];
const heard = {}, listen = (e) => heard.view?.(e);
const APPS = __CATALOG__, notHere = ["git", "cursor", "7zip", "sharex", "everything", "powertoys", "nvidia", "amd", "intel", "ghub", "options", "zoom"];
APPS.forEach((a, i) => { const off = notHere.includes(a.id), has = ["slack", "discord", "vlc", "obsidian"].includes(a.id);
  a.facts = { offered: !off, installed: has, has: has && a.id != "slack" ? "1.9" : null, version: off ? null : `2.${i}`, update: ["vlc", "obsidian"].includes(a.id), apart: a.id == "slack", url: off ? null : "https://example.com/a.dmg", size: null, arch: off ? null : i % 3 ? "ARM64" : "Universal", checked: true }; a.task = null; });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
async function work() { let a; while ((a = APPS.find((a) => a.task?.stage == "waiting"))) { a.task.stage = "running"; heard.apps(); await wait(window.pace ?? 1200);
  if (a.id == "postman") { a.task.stage = "failed"; a.task.why = "Download failed: the server didn't answer"; } else { a.task.stage = "done"; a.facts.installed = a.task.act != "uninstall"; a.facts.has = a.facts.installed ? a.facts.version : null; a.facts.update = false; } heard.apps(); } }
let looked = false;
const news = { version: "0.6.0", stage: "idle", new: null, notes: null, got: 0, why: null, updated: location.search == "?updated" }, say = async (v, ms) => { Object.assign(news, { why: null }, v); heard.update({ payload: { ...news } }); await wait(ms); };
const tools = { ready: false, getting: null, problem: null };
const calls = { "plugin:window|is_maximized": () => !!window.full, "plugin:window|toggle_maximize": () => { window.full = !window.full; dispatchEvent(new Event("resize")); }, "plugin:window|minimize": () => null, "plugin:window|close": () => { window.gone = true; },
  apps: () => ({ tool: location.search == "?notool" ? null : "brew", looked, apps: APPS }), apps_look: async () => { await wait(300); looked = true; }, app_page: () => null,
  app_more: async ({ id }) => { const a = APPS.find((a) => a.id == id); await wait(50); a.facts.size = (60 + a.name.length * 17) * MB; heard.apps(); },
  apps_run: ({ act, ids }) => { for (const a of APPS) if (ids.includes(a.id)) a.task = { id: a.id, act, stage: "waiting", why: null }; heard.apps(); work(); }, apps_stop: () => { for (const a of APPS) if (a.task?.stage == "waiting") a.task = null; heard.apps(); },
  report_facts: () => "FlowZip 0.6.0 on macOS 26.1 (aarch64)", report: () => null,
  extension_page: () => null, place_extension: () => "/Users/me/Library/Application Support/io.github.laksii-fr.flowzip/Browser extension", open_browser: ({ id }) => { setTimeout(() => (window.seen = { ...window.seen, [id]: Date.now() / 1000 | 0 }), 1500); }, show_extension: () => null,
  browsers: () => [["chrome", "Chrome", "chrome://extensions"], ["edge", "Edge", "edge://extensions"], ["firefox", "Firefox", ""]].map(([id, name, page]) => ({ id, name, page, store: false, seen: window.seen?.[id] ?? (id == "edge" ? 1 : null) })), view: () => view, choose_file: () => window.file ?? "/Users/me/Desktop/Holiday Photos.zip", default_apps: () => null, choose_folder: () => "/Volumes/Work/assets", defaults: () => ({ ...view.settings, sites: [] }), set: ({ settings }) => { if (settings.proxy == 'manual' && !settings.proxy_url.includes('://') && settings.proxy_url) throw "The proxy's address should look like http://host:8080 or socks5://host:1080"; view.settings = settings; listen({ payload: view }); },
  video_tools: () => { if (tools.getting != null && (tools.getting += .12) >= 1) Object.assign(tools, { ready: true, getting: null }); return { ...tools }; }, get_video_tools: async () => { tools.getting = 0; },
  look: async ({ url, password }) => {
    if (url.includes("youtube")) { await wait(400); if (!tools.ready) throw "video-tools";
      return { url, name: "Big Buck Bunny", size: 292 * MB, zip: false, later: false, category: "video", again: false, unsafe_names: 0, note: null, files: null,
        video: [["1080p, plays everywhere", "mp4", 292], ["2160p (AV1)", "mp4", 732], ["1440p (AV1)", "mp4", 357], ["720p (AV1)", "mp4", 100], ["Sound only (M4A)", "m4a", 31], ["Sound only, as MP3", "mp3", 15]].map(([label, ext, mb]) => ({ label, ext, selector: label, size: mb * MB })) }; }
    if (url.startsWith("/") && !url.endsWith("torrent")) {
      const locked = url.includes("secret") && !password;
      if (password == "wrong") throw "That password is wrong";
      return { url: "file://" + encodeURI(url), name: url.split("/").pop().replace(/\\.[^.]*$/, ""), size: 80 * MB, zip: false, later: true, local: true, locked, category: "archive", again: false, unsafe_names: 0, note: null,
        files: ["itinerary.pdf", "tickets.pdf", "photos/beach.jpg", "photos/harbour.jpg", "photos/market.jpg"].map((n, i) => [n, (i + 1) * 3 * MB, null]) };
    } await new Promise((r) => setTimeout(r, 900));
    if (/playlist|links/.test(url)) return { url, name: url.includes("playlist") ? "Building a boat, every episode" : "files.example.org", size: null, zip: false, later: false, category: "video", again: false, unsafe_names: 0, note: url.includes("playlist") ? "Only the first 500 are shown." : null, files: null, video: url.includes("playlist") ? [] : null, many: Array.from({ length: 24 }, (_, i) => [url.includes("playlist") ? `Episode ${i + 1}: the ${["keel", "ribs", "planks", "deck"][i % 4]}` : `album-${i + 1}.flac`, `https://example.org/v/${i}`]) };
    if (url.includes("missing")) throw "server answered 404 Not Found";
    if (/^magnet:|torrent$/.test(url)) return { url: "magnet:?xt=urn:btih:cc", torrent: "cc", name: "Field Recordings", size: 702 * MB, zip: false, later: false, category: "music", again: url.includes("bb"), unsafe_names: 0, note: null,
      files: [["cover.jpg", 2 * MB, null], ...[1, 2, 3, 4, 5, 6, 7].map((n) => [`disc/0${n} forest.flac`, 100 * MB, null])] };
    const later = /\\.(rar|7z)$/.test(url), zip = url.endsWith(".zip"), plain = url.includes("plain");
    return { url, name: url.split("/").pop(), size: 1.3 * GB, zip, later, category: category(url), again: view.items.some((i) => i.url == url), unsafe_names: zip && !plain ? 1 : 0, note: plain ? "This server can't show what is inside first. The whole ZIP can still be extracted as it downloads, but not resumed after a pause." : null,
      files: zip && !plain ? names.map((n, i) => [n, n.endsWith("mp4") ? 1.1 * GB : 4000 * (i + 1) ** 2, n.includes("keys") ? "the file is encrypted in the ZIP" : null]) : null }; },
  add: ({ order }) => { window.ordered = order; const id = Math.max(0, ...view.items.map((i) => i.id)) + 1; view.items.push(item(id, order.url, order.kind, "queued", order.size, 0, { queue: order.queue, then: order.then, name: order.name })); listen({ payload: view }); return id; },
  queue_add: ({ name, mode }) => { if (!name.trim()) throw "A queue needs a name."; if (view.queues.some((q) => q.name == name)) throw `There is a queue called ${name} already.`; const id = Math.max(0, ...view.queues.map((q) => q.id)) + 1; view.queues.push({ id, name, mode, running: false, then: "nothing" }); listen({ payload: view }); return id; },
  queue_set: ({ queue }) => { Object.assign(view.queues.find((q) => q.id == queue.id), queue); listen({ payload: view }); },
  queue_run: ({ id, on }) => { view.queues.find((q) => q.id == id).running = on; listen({ payload: view }); },
  queue_remove: ({ id }) => { view.queues = view.queues.filter((q) => q.id != id); for (const i of view.items) if (i.queue == id) i.queue = null; listen({ payload: view }); },
  assign: ({ id, queue }) => { view.items.find((i) => i.id == id).queue = queue; listen({ payload: view }); }, set_then: ({ id, then }) => { view.items.find((i) => i.id == id).then = then; listen({ payload: view }); },
  given: async () => location.search.startsWith("?archive") ? { archive: { path: `/Users/me/Desktop/${location.search.slice(9) || "Holiday Photos"}.zip`, here: false } } : location.search.startsWith("?watch=") ? { watch: [Number(location.search.slice(7))] } : location.search == "?power" ? (view.power = ["shutdown", 42], "power") : location.search.startsWith("?url=") ? { url: decodeURIComponent(location.search.slice(5)) } : { look: { ...(await calls.look({ url: decodeURIComponent(location.search.slice(1)) || "https://files.example.org/photos/summer-2026.zip" })), offer: 1 } },
  fit: ({ height }) => { window.height = height; }, close_small: () => { window.gone = true; }, to_main: () => { window.gone = "main"; }, power: ({ go }) => { window.powered = go; },
  pause: ({ id }) => { const i = view.items.find((i) => i.id == id); i.status = "paused"; i.speed = 0; listen({ payload: view }); },
  resume: ({ id }) => { view.items.find((i) => i.id == id).status = "active"; listen({ payload: view }); },
  remove: ({ id }) => { view.items = view.items.filter((i) => i.id != id); listen({ payload: view }); },
  choose_sources: ({ folders }) => folders ? ["/Users/me/Pictures/Lisbon"] : ["/Users/me/Documents/itinerary.pdf", "/Users/me/Documents/budget.xlsx"],
  gather: async ({ paths }) => { await wait(200); return { sources: paths.map((p) => p.includes(".") ? [p, false, 2.4 * MB, 1] : [p, true, 318 * MB, 124]), name: paths.length == 1 ? paths[0].split("/").pop() : "Documents", folder: "/Users/me/Documents", left_out: paths.length > 2 ? 1 : 0 }; },
  pack: ({ order }) => { window.packed = order; view.items.push({ ...item(view.items.length + 1, "file:///Users/me/Documents/" + order.name + ".zip", "pack", "active", 320 * MB, 140 * MB), speed: 160 * MB, files: 41, local: true }); listen({ payload: view }); return 1; },
  peek: async ({ name }) => { window.peeked = name; await wait(500); if (name.endsWith("market.jpg")) throw "that password is wrong"; return name.endsWith("tickets.pdf") ? "/data/opened/0/Inner.zip" : null; }, stop_peek: () => null,
  update: () => news, look_for_update: async () => { await say({ stage: "looking" }, 500); await say({ stage: "found", new: "0.7.0", notes: "- Opens a file inside an archive without\\n  extracting the rest.\\n- `Updates` come by themselves. See [how](https://example.com).\\n" }, 0); },
  install_update: async () => { for (let got = 0; got < 1; got += .2) await say({ stage: "getting", got }, 250); await say({ stage: "installing", got: 1 }, 600); await say({ stage: "found", why: "The update couldn't be installed: FlowZip is on a disk that can't be written to" }, 0); },
  ready: async ({ id, search }) => { await wait(60); const n = view.items.find((i) => i.id == id).files, all = Array.from({ length: n }, (_, i) => [`${["beach", "city", "hills"][i % 3]}/photo-${String(i).padStart(4, "0")}.jpg`, (i % 9 + 1) * MB]).sort().filter((f) => f[0].includes(search.toLowerCase())); return [all.slice(0, 300), all.length]; },
  open_ready: ({ name }) => { window.opened = name; return null; },
  play: ({ id }) => { window.played = id; }, play_file: ({ path }) => { window.played = path; }, patch_notes: () => { news.updated = false; heard.update({ payload: { ...news } }); },
  details: ({ id }) => { const torrent = view.items.find((i) => i.id == id).kind == "torrent"; return { tune, resumable: true, connections: torrent ? [] : [0, 1, 2, 3].map((n) => [n, (n + 3) * 21 * MB, (4 - n) * MB, n == 3 ? "Trying again: the server is busy" : "Receiving"]), events: torrent ? [] : ["Asked the server for the file", "The server takes 8 connections", "Connection 4: the server is busy, again in 5 s"],
    torrent: torrent ? { files: [["The Long Way Round.mkv", 2.8 * GB, 1.1 * GB], ["Extras/Making of.mkv", 700 * MB, 90 * MB], ["cover.jpg", 2 * MB, 2 * MB]].map(([n, s, d], i) => [i, n, s, d, tune.levels[i] ?? 0, !(tune.off ?? []).includes(n)]), peers: [["81.2.69.142:51413", "qBittorrent 5.1", 410 * MB, 3 * MB, true], ["2.125.160.216:6881", "Transmission 4", 120 * MB, 0, false]], seen: 57, seeds: 12, trackers: ["udp://tracker.example.org:1337/announce", "https://tracker.example.net/announce"], web_seeds: [], pieces: [612, 1840], uploaded: 31 * MB, hash: "c9e15763f722f23e98a29decdfae341b98d53056", magnet: "magnet:?xt=urn:btih:c9e1" } : null }; },
  tune: ({ tune: t }) => { tune = t; }, pick_files: ({ picked }) => { window.picked = picked; }, about_torrent: ({ what }) => { window.about = what; return 1; }, ban: () => null, make_torrent: () => "/Users/me/Downloads/Holiday.torrent", choose_blocklist: () => "/Users/me/level1.gz",
  feeds: () => feeds, feed_add: ({ url }) => { if (url.includes("bad")) throw "That isn't a feed."; const f = { id: feeds.length + 1, url, name: "New feed", with: "", without: "", on: true, queue: null, looked: now, why: null, got: 0, last: null }; feeds.push(f); return [f, []]; }, feed_set: ({ feed }) => { feeds = feeds.map((f) => (f.id == feed.id ? feed : f)); }, feed_remove: ({ id }) => { feeds = feeds.filter((f) => f.id != id); }, feeds_look: () => 0,
  add_videos: (o) => { window.videos = o; return o.picked.length; }, add_links: (o) => { window.links = o; },
  test_archive: async () => { for (let i = 0; i < 4; i++) { heard.tested({ payload: i / 4 }); await wait(150); } return [4, ["photos/beach.jpg"]]; }, stop_test: () => null, change_zip: (o) => { window.changed = o; return 1; }, rescue: (o) => { window.rescued = o; return 1; },
  convert: (o) => { window.converted = o; return 1; }, tidy: async () => { await wait(300); return [["Installers/setup-x64.exe", 640, "installer"], ["photos.zip", 410, "extracted", "photos"], ["Video/keynote (1).mp4", 812, "twice", "Video/keynote.mp4"], ["old-app.dmg", 96, "installer"]].map(([p, s, why, o]) => ({ path: `/Users/me/Downloads/${p}`, size: s * MB, why, other: o ? `/Users/me/Downloads/${o}` : null })); }, tidy_trash: ({ paths }) => { window.trashed = paths; return paths.length; },
  remote_address: () => null, remote_on: ({ on }) => on ? ["http://192.168.1.20:47113/3f9a1c/", '<svg viewBox="0 0 10 10"><path d="M0 0h4v4H0zM6 0h4v4H6zM0 6h4v4H0z"/></svg>'] : null,
  unfinished: () => watched, forget_watched: ({ path }) => { watched = path ? watched.filter((w) => w.path != path) : []; },
  player_state: () => ({ engine: "mpv", opened: 1, duration: 5640, "time-pos": 1312, volume: 100, speed: 1, "media-title": "Episode 02.mkv", "track-list": JSON.stringify([{ id: 1, type: "video", selected: true }, { id: 1, type: "audio", lang: "en", selected: true, "demux-channel-count": 6 }, { id: 1, type: "sub", lang: "en" }]) }),
  player_do: ({ what, value }) => { (window.did ??= []).push([what, value]); }, player_fonts: () => ["Georgia"], player_panel: () => null, player_shot: () => "/Users/me/Pictures/FlowZip/Episode 02 001.png", player_on_top: () => null, player_open: () => null,
  player_list: () => [[1, 2, 3, 4, 5, 6, 7, 8].map((n) => `/Users/me/Downloads/Video/The Long Way Round/Episode 0${n}.mkv`), 1],
  picture: ({ id }) => [1, 4].includes(id) ? 'data:image/svg+xml,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 10"><path fill="#1b2440" d="M0 0h16v10H0z"/><circle cx="8" cy="4" r="2" fill="#ffb938"/></svg>') : null,
  drag_out: ({ id }) => { window.dragged = id; setTimeout(() => heard.dragged?.({}), 1500); },
  open: () => { throw "/Users/me/Downloads/opening-keynote-2026.mp4 was moved or deleted."; } };
window.offer = async (url) => heard.offer({ payload: { ...(await calls.look({ url })), offer: 1 } });
window.__TAURI__ = { core: { invoke: async (name, args) => structuredClone(await calls[name](args)) }, event: { listen: (name, f) => (heard[name] = f) }, window: { getCurrentWindow: () => ({ isFullscreen: async () => false, setFullscreen() {} }) } };
</script>"""


with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src", "catalog.json"), encoding="utf-8") as f:
    CATALOG = f.read()


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args):
        ui = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ui")
        super().__init__(*args, directory=ui)

    def do_GET(self):
        page = {"/": "index.html", "/download.html": "download.html", "/player.html": "player.html"}.get(self.path.split("?")[0])
        if not page:
            return super().do_GET()
        with open(os.path.join(self.directory, page), encoding="utf-8") as f:
            page = f.read().replace("<head>", "<head>" + MOCK.replace("__CATALOG__", CATALOG)).encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.end_headers()
        self.wfile.write(page)

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


http.server.ThreadingHTTPServer(("127.0.0.1", 8123), Handler).serve_forever()
