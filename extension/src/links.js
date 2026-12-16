const $ = (id) => document.getElementById(id);
const KINDS = [
  ["files", "All files", null],
  ["archives", "Archives", "zip rar 7z tar gz tgz xz bz2 zst iso"],
  ["video", "Video", "mp4 mkv webm mov avi m4v wmv mpg"],
  ["music", "Music", "mp3 flac wav m4a aac ogg opus wma"],
  ["images", "Images", "jpg jpeg png gif webp svg bmp tif tiff heic avif psd"],
  ["documents", "Documents", "pdf doc docx xls xlsx ppt pptx txt csv epub odt rtf"],
  ["programs", "Programs", "exe msi dmg pkg deb rpm appimage apk"],
  ["torrents", "Torrents", "torrent magnet"],
  ["all", "All links", undefined],
];
const typeOf = (url) => (/^magnet:/i.test(url) ? "magnet" : (/\.([a-z0-9]{2,8})$/i.exec(new URL(url).pathname)?.[1] ?? "").toLowerCase());
const KNOWN = new Set(KINDS.flatMap(([, , types]) => (types ? types.split(" ") : [])));
const nameOf = (url) => { try { return /^magnet:/i.test(url) ? new URL(url).searchParams.get("dn") ?? "Magnet link" : decodeURIComponent(new URL(url).pathname.split("/").pop()) || new URL(url).hostname; } catch { return url; } };

let all = [];
const chosen = new Set();

const ofKind = (l, id) => { const types = KINDS.find((k) => k[0] === id)[2]; return types === undefined || (types === null ? KNOWN.has(l.type) : types.split(" ").includes(l.type)); };
const shown = () => { const s = $("search").value.trim().toLowerCase(); return all.filter((l) => ofKind(l, $("kind").value) && (!s || `${l.url} ${l.text}`.toLowerCase().includes(s))); };

function draw() {
  const now = shown();
  $("links").replaceChildren(...now.slice(0, 1000).map((l) => {
    const li = document.createElement("li"), label = document.createElement("label"), box = document.createElement("input"), what = document.createElement("span"), name = document.createElement("b"), where = document.createElement("small");
    Object.assign(box, { type: "checkbox", checked: chosen.has(l.url), onchange: () => { chosen[box.checked ? "add" : "delete"](l.url); foot(); } });
    name.textContent = nameOf(l.url);
    where.textContent = l.text && l.text !== name.textContent ? l.text : l.url;
    label.title = l.url;
    what.append(name, where);
    label.append(box, what);
    li.append(label);
    return li;
  }));
  $("none").hidden = now.length > 0;
  foot();
}

function foot() {
  const now = shown(), ticked = now.filter((l) => chosen.has(l.url)).length;
  $("all").checked = ticked > 0 && ticked === now.length;
  $("all").indeterminate = ticked > 0 && ticked < now.length;
  $("count").textContent = `${now.length} ${now.length === 1 ? "link" : "links"}`;
  $("go").textContent = chosen.size > 1 ? `Download ${chosen.size} files` : "Download";
  $("go").disabled = !chosen.size;
}

$("kind").onchange = $("search").oninput = draw;
$("all").onchange = (e) => { for (const l of shown()) chosen[e.target.checked ? "add" : "delete"](l.url); draw(); };
$("go").onclick = async () => {
  $("go").disabled = true;
  $("said").textContent = "Asking FlowZip…";
  const answer = await flowzip({ links: [...chosen] });
  if (answer.ok) return window.close();
  $("said").textContent = answer.why === "missing" ? "FlowZip isn't installed, or was never opened." : `FlowZip didn't take them: ${answer.why}`;
  foot();
};

(async () => {
  const { links } = await ext.storage.session.get("links");
  all = (links?.all ?? []).map(([url, text]) => ({ url, text, type: typeOf(url) }));
  $("page").textContent = links?.title || links?.page || "";
  $("kind").replaceChildren(...KINDS.map(([id, name]) => [id, name, all.filter((l) => ofKind(l, id)).length]).filter(([id, , n]) => n || id === "files" || id === "all").map(([id, name, n]) => new Option(`${name} (${n})`, id)));
  if (!all.some((l) => ofKind(l, "files"))) $("kind").value = "all";
  draw();
})();
