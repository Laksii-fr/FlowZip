const $ = (id) => document.getElementById(id);
const store = (change) => ext.storage.local.set(change);
const EVERY_PAGE = { origins: [EVERYWHERE] };

async function show() {
  const { on, kinds, sites, least, pages, signins, problem } = await settings();
  $("on").checked = on;
  $("archives").checked = kinds === "archives";
  $("archives").disabled = $("least").disabled = $("sites").disabled = !on;
  $("least").value = least;
  $("sites").value = sites;
  $("pages").checked = pages && (await may(EVERY_PAGE));
  $("sign-ins").checked = signins;
  $("pages-hint").textContent = VIDEO ? "Puts a button on videos, and takes the magnet links you click." : "Takes the magnet links you click.";
  // Safari tells no extension of its downloads.
  for (const row of document.querySelectorAll("[data-downloads]")) row.hidden = !ext.downloads;
  const recent = problem && !["missing", "asleep"].includes(problem.why) && Date.now() - problem.at < 10 * 60_000;
  $("problem").hidden = !recent;
  if (recent) $("problem").firstElementChild.textContent = `FlowZip didn't take the last download: ${problem.why}`;
}

const bytes = (n) => { let u = 0; while (n >= 1000 && u < 4) { n /= 1024; u++; } return `${u && n < 10 ? n.toFixed(1) : Math.round(n)} ${["bytes", "KB", "MB", "GB", "TB"][u]}`; };
const said = (i) => {
  if (i.status === "failed") return i.error ?? "Failed";
  if (i.done) return i.size ? `Finished, ${bytes(i.size)}` : "Finished";
  if (i.status === "paused") return `Paused, ${Math.floor(i.part * 100)}%`;
  if (i.status === "queued") return "Waiting";
  return [i.doing ?? `${Math.floor(i.part * 100)}%`, i.speed && `${bytes(i.speed)}/s`].filter(Boolean).join(", ");
};

const rows = new Map();
function row(i) {
  const li = document.createElement("li");
  const [all, name, what, bar, button] = ["div", "b", "small", "i", "button"].map((n) => document.createElement(n));
  bar.append(document.createElement("i"));
  all.append(name, what, bar);
  button.className = "small";
  li.append(all, button);
  button.onclick = async () => { await flowzip(li.paused ? { resume: i.id } : { pause: i.id }); refresh(); };
  li.fill = (now) => {
    name.textContent = name.title = now.name;
    what.textContent = said(now);
    what.className = now.status === "failed" ? "bad" : "";
    bar.hidden = now.done || now.status === "failed";
    bar.firstElementChild.style.width = `${now.part * 100}%`;
    li.paused = ["paused", "failed"].includes(now.status);
    button.hidden = now.done;
    button.textContent = now.status === "failed" ? "Try again" : li.paused ? "Resume" : "Pause";
    button.setAttribute("aria-label", `${button.textContent} ${now.name}`);
  };
  return li;
}

/** The videos the extension saw `tab` load, each to be got. */
async function videos(tab) {
  const key = `seen-${tab.id}`;
  const seen = (await ext.storage.session?.get(key).catch(() => ({})))?.[key] ?? [];
  $("videos").hidden = seen.length === 0;
  $("videos").replaceChildren(...seen.map((v) => {
    const li = document.createElement("li");
    const [about, name, what, get] = ["div", "b", "small", "button"].map((n) => document.createElement(n));
    const path = parsed(v.url)?.pathname ?? "";
    name.textContent = name.title = decodeURIComponent(path.split("/").filter(Boolean).pop() ?? "") || tab.title || v.url;
    what.textContent = v.kind === "stream" ? `Stream, ${/\.mpd/i.test(path) ? "DASH" : "HLS"}` : v.size ? `Video file, ${bytes(v.size)}` : "Video file";
    about.append(name, what);
    get.className = "small";
    get.textContent = "Get";
    get.setAttribute("aria-label", `Get ${name.textContent}`);
    get.onclick = async () => {
      get.disabled = true;
      get.textContent = "Asking…";
      if (await ext.runtime.sendMessage({ seen: v, tab: tab.id }).catch(() => false)) window.close();
      else { get.textContent = "Didn't work"; get.disabled = false; }
    };
    li.append(about, get);
    return li;
  }));
}

const parsed = (url) => { try { return new URL(url); } catch { return null; } };

/** What FlowZip is doing. "asleep": it is installed and doesn't run. */
async function refresh() {
  const got = await flowzip({ list: true, browser: BROWSER });
  const there = got.ok || got.why === "asleep";
  $("state").textContent = got.ok ? "Connected" : there ? "Ready" : "App not found";
  $("state").className = there ? "good" : "bad";
  $("missing").hidden = there;
  $("main").hidden = $("open").hidden = !there;
  const items = got.items ?? [];
  for (const [id, li] of rows) if (!items.some((i) => i.id === id)) { li.remove(); rows.delete(id); }
  items.forEach((i, at) => {
    if (!rows.has(i.id)) rows.set(i.id, row(i));
    const li = rows.get(i.id);
    li.fill(i);
    if ($("list").children[at] !== li) $("list").insertBefore(li, $("list").children[at] ?? null);
  });
  return got.ok;
}

$("paste").onsubmit = async (e) => {
  e.preventDefault();
  let url = $("url").value.trim();
  if (!url) return $("url").focus();
  if (!/^(https?:|magnet:)/i.test(url)) url = `https://${url}`;
  if ((await flowzip({ show: url })).ok) window.close();
};
$("on").onchange = async (e) => { await store({ on: e.target.checked }); show(); };
$("archives").onchange = (e) => store({ kinds: e.target.checked ? "archives" : "all" });
$("least").onchange = (e) => { const n = Math.min(10000, Math.max(0, Math.round(+e.target.value || 0))); e.target.value = n; store({ least: n }); };
$("sites").onchange = (e) => store({ sites: e.target.value.trim() });
// Firefox lets the user take the extension's access to sites back: asked for again here, which
// only a click may do.
$("pages").onchange = async (e) => {
  const on = e.target.checked && (await may(EVERY_PAGE) || (await ext.permissions.request(EVERY_PAGE).catch(() => false)));
  await store({ pages: on });
  show();
};
$("sign-ins").onchange = async (e) => { await store({ signins: e.target.checked }); show(); };
$("open").onclick = async () => { await flowzip({ open: true }); window.close(); };

(async () => {
  show();
  ext.action.setBadgeText({ text: "" });
  const [tab] = await ext.tabs.query({ active: true, currentWindow: true }).catch(() => []);
  const web = /^https?:/i.test(tab?.url ?? "");
  $("links").hidden = !web || !ext.scripting;
  $("video").hidden = !web || !VIDEO;
  $("links").onclick = () => pickLinks(tab).then(() => window.close(), () => { $("links").textContent = "Not on this page"; $("links").disabled = true; });
  $("video").onclick = async () => { if ((await flowzip({ show: tab.url })).ok) window.close(); };
  if (web && VIDEO) videos(tab);
  // For as long as it is open.
  for (;;) { const on = await refresh(); await new Promise((r) => setTimeout(r, on ? 1000 : 3000)); }
})();
