// Hands downloads to the FlowZip app. A download is the browser's until FlowZip says that it has
// it: whatever goes wrong, the browser goes on with it.
if (typeof ext === "undefined") importScripts("shared.js");

const ARCHIVE = /\.(zip|rar|7z|torrent)$/i;
const ARCHIVE_TYPE = /^application\/(zip|x-zip-compressed|vnd\.rar|x-rar(-compressed)?|x-7z-compressed|x-bittorrent)$/i;

const parsed = (url) => { try { return new URL(url); } catch { return null; } };

/** Whether `url` is on one of `sites`, as they were typed: names, with or without more. */
function on(sites, url) {
  const host = parsed(url)?.hostname ?? "";
  return sites.split(/[\s,]+/).filter(Boolean).some((s) => {
    const name = s.toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/^\*\./, "").split("/")[0];
    return host === name || host.endsWith(`.${name}`);
  });
}

/** Whether FlowZip is to be offered the download `item`. */
async function wanted(item) {
  const { on: active, kinds, sites, least } = await settings();
  if (!active || !/^https?:/i.test(item.url) || item.incognito) return false;
  if (item.byExtensionId && item.byExtensionId !== ext.runtime.id) return false;
  if ([item.url, item.finalUrl, item.referrer].some((u) => u && on(sites, u))) return false;
  const path = (url) => parsed(url)?.pathname ?? "";
  const archive = ARCHIVE.test(item.filename ?? "") || ARCHIVE.test(path(item.finalUrl ?? item.url)) || ARCHIVE.test(path(item.url)) || ARCHIVE_TYPE.test(item.mime ?? "");
  // A .torrent is small, and what it stands for isn't.
  const torrent = /\.torrent$/i.test(path(item.finalUrl ?? item.url)) || /bittorrent/i.test(item.mime ?? "");
  if (!torrent && least > 0 && item.totalBytes > 0 && item.totalBytes < least * 2 ** 20) return false;
  return kinds === "all" || archive;
}

/** The cookies the browser would send to `url`, unless the user said not to send them. */
async function cookies(url, storeId) {
  if (!(await settings()).signins || !(await may({ permissions: ["cookies"], origins: [EVERYWHERE] }))) return null;
  const all = await ext.cookies.getAll({ url, ...(storeId ? { storeId } : {}) }).catch(() => []);
  return all.map((c) => `${c.name}=${c.value}`).join("; ") || null;
}

const keep = (url, answer) => ext.storage.local.set({ problem: answer.ok ? null : { why: answer.why ?? "", url, at: Date.now() } });

/** Offer a download to FlowZip; whether it took it. */
async function offer({ url, finalUrl, referrer, totalBytes, cookieStoreId }) {
  const answer = await flowzip({
    download: {
      url,
      finalUrl: finalUrl && finalUrl !== url ? finalUrl : null,
      referrer: referrer || null,
      size: totalBytes > 0 ? totalBytes : null,
      cookies: await cookies(url, cookieStoreId),
      agent: navigator.userAgent,
    },
  });
  await keep(url, answer);
  return answer.ok === true;
}

/** Have FlowZip show `url`: a magnet link, or a page with a video. Whether it did. */
async function show(url) {
  const answer = await flowzip({ show: url });
  await keep(url, answer);
  return answer.ok === true;
}

async function drop(item) {
  await ext.downloads.cancel(item.id).catch(() => {});
  // A small file can be there already.
  const [now] = await ext.downloads.search({ id: item.id }).catch(() => []);
  if (now?.state === "complete") await ext.downloads.removeFile(item.id).catch(() => {});
  await ext.downloads.erase({ id: item.id }).catch(() => {});
}

if (ext.downloads?.onDeterminingFilename) {
  // Chromium: the download waits for `suggest` with its first bytes held, and no window is shown.
  ext.downloads.onDeterminingFilename.addListener((item, suggest) => {
    (async () => ((await wanted(item)) && (await offer(item)) ? drop(item) : suggest()))().catch(() => suggest());
    return true;
  });
} else if (ext.downloads?.onCreated) {
  // Firefox: there is no such wait, so it is paused meanwhile.
  ext.downloads.onCreated.addListener(async (item) => {
    if (item.state !== "in_progress" && item.state !== "complete") return;
    if (!(await wanted(item).catch(() => false))) return;
    const paused = await ext.downloads.pause(item.id).then(() => true, () => false);
    if (await offer(item).catch(() => false)) await drop(item);
    else if (paused) await ext.downloads.resume(item.id).catch(() => {});
  });
}

// ---- The right-click menu: in Safari, which has no downloads to listen to, the way in

// FlowZip waits for this while it shows how to add the extension.
const hello = () => flowzip({ hello: true, browser: BROWSER });
ext.runtime.onStartup?.addListener(hello);
ext.runtime.onStartup?.addListener(() => onPages());

ext.runtime.onInstalled.addListener(async () => {
  hello();
  await ext.contextMenus.removeAll();
  ext.contextMenus.create({ id: "link", title: "Download with FlowZip", contexts: ["link"] });
  ext.contextMenus.create({ id: "media", title: "Download with FlowZip", contexts: ["image", "video", "audio"] });
  if (ext.scripting) ext.contextMenus.create({ id: "links", title: "Choose from all links on this page", contexts: ["page"] });
  if (VIDEO) ext.contextMenus.create({ id: "video", title: "Get this page's video", contexts: ["page"], documentUrlPatterns: ["http://*/*", "https://*/*"] });
  await onPages();
});

ext.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === "links") return pickLinks(tab).catch(() => warn(true));
  if (info.menuItemId === "video") return warn(!(await getVideo(tab, null, info.frameUrl ?? info.pageUrl)));
  const url = info.menuItemId === "link" ? info.linkUrl : info.srcUrl;
  if (/^magnet:/i.test(url ?? "")) return warn(!(await show(url)));
  if (!/^https?:/i.test(url ?? "")) {
    // A player's own stream, not a file: the stream the page loaded, or its page.
    if (VIDEO && info.menuItemId === "media") return warn(!(await getVideo(tab, url, info.frameUrl ?? info.pageUrl)));
    return warn(true);
  }
  warn(!(await offer({ url, referrer: info.frameUrl ?? info.pageUrl, cookieStoreId: tab?.cookieStoreId })));
});

/** A mark on the button: what was asked for didn't work, and the popup says why. */
async function warn(wrong) {
  await ext.action.setBadgeBackgroundColor({ color: "#cc9090" });
  await ext.action.setBadgeText({ text: wrong ? "!" : "" });
}

// ---- On web pages, where the user allowed it: pages.js

/** Have pages.js in every page, or in none, as the settings and the permission say. */
async function onPages() {
  if (!ext.scripting?.registerContentScripts) return;
  const { pages } = await settings();
  const wantedThere = pages && (await may({ origins: [EVERYWHERE] }));
  const there = (await ext.scripting.getRegisteredContentScripts({ ids: ["pages"] })).length > 0;
  if (wantedThere && !there) await ext.scripting.registerContentScripts([{ id: "pages", matches: [EVERYWHERE], js: ["pages.js"], allFrames: true, runAt: "document_idle" }]);
  if (!wantedThere && there) await ext.scripting.unregisterContentScripts({ ids: ["pages"] });
}
ext.storage.onChanged.addListener((what) => what.pages && onPages());
ext.permissions.onRemoved?.addListener(onPages);

// What pages.js and the popup ask for; a page itself can't ask.
ext.runtime.onMessage.addListener((m, from, answer) => {
  if (from.id !== ext.runtime.id) return;
  if (!from.tab) {
    // The popup: one of the videos it lists.
    if (!m.seen || typeof m.seen.url !== "string") return;
    ext.tabs.get(m.tab).then((tab) => getSeen(tab, m.seen)).then((ok) => { warn(!ok); answer(ok); }, () => answer(false));
    return true;
  }
  const done = typeof m.show === "string" ? show(m.show)
    : typeof m.file === "string" ? offer({ url: m.file, referrer: from.url, cookieStoreId: from.tab.cookieStoreId })
    : VIDEO && "video" in m ? getVideo(from.tab, typeof m.video === "string" ? m.video : null, from.url)
    : null;
  if (!done) return;
  done.then((ok) => { warn(!ok); answer(ok); });
  return true;
});

// ---- Videos: those the pages load, seen as the browser loads them (as FlowZip finds them)

// A player asks for its video as a file, or as a stream: a playlist (HLS, DASH) of many small pieces.
const STREAM = /\.(m3u8|mpd)(\?|#|$)/i;
const STREAM_TYPE = /mpegurl|dash\+xml/i;
const FILE_TYPE = /^video\/(?!mp2t|iso\.segment)|^application\/(x-)?(mp4|matroska)/i;
// A stream's pieces, and a file asked for a piece at a time by its address: not videos of their own.
const PIECE = /\.(ts|m4s|m4f|cmfv|cmfa|aac|vtt|key)(\?|#|$)|[?&](range|bytes|sq|segment)=/i;
// Shorter files are previews and adverts.
const LEAST_VIDEO = 1 << 20;
// Sites whose pages the video tools know better than any stream seen in them.
const KNOWN = /(^|\.)(youtube\.com|youtu\.be|vimeo\.com|tiktok\.com|facebook\.com|instagram\.com|x\.com|twitter\.com|dailymotion\.com|twitch\.tv|reddit\.com|bilibili\.com|soundcloud\.com)$/i;
const MOST_SEEN = 30;

const seenKey = (tabId) => `seen-${tabId}`;
/** The videos seen in tab `tabId` since its page was loaded, newest first. */
const seenIn = async (tabId) => (await ext.storage.session.get(seenKey(tabId)).catch(() => ({})))[seenKey(tabId)] ?? [];

/** What `d`, an answer the browser got, is: "stream", "file", or nothing to show. */
function videoIn(d) {
  if (d.statusCode < 200 || d.statusCode >= 300) return null;
  const header = (name) => d.responseHeaders?.find((h) => h.name.toLowerCase() === name)?.value ?? "";
  const type = header("content-type");
  if (STREAM.test(d.url) || STREAM_TYPE.test(type)) return { kind: "stream" };
  if (!FILE_TYPE.test(type) || PIECE.test(d.url)) return null;
  // A player asks for a piece at a time: Content-Range says how large the whole is.
  const size = Number(header("content-range").split("/")[1]) || Number(header("content-length")) || 0;
  return size && size < LEAST_VIDEO ? null : { kind: "file", size };
}

// One tab's list is written at a time.
let noting = Promise.resolve();
function note(tabId, video) {
  noting = noting.then(async () => {
    const all = await seenIn(tabId);
    const same = (v) => v.url.split(/[?#]/)[0] === video.url.split(/[?#]/)[0];
    if (all.some(same)) return;
    all.unshift(video);
    await ext.storage.session.set({ [seenKey(tabId)]: all.slice(0, MOST_SEEN) });
    await ext.action.setBadgeBackgroundColor({ tabId, color: "#4c8a63" }).catch(() => {});
    await ext.action.setBadgeText({ tabId, text: String(Math.min(all.length, 99)) }).catch(() => {});
  }).catch(() => {});
}

if (VIDEO && ext.webRequest?.onResponseStarted && ext.storage.session) {
  ext.webRequest.onResponseStarted.addListener((d) => {
    if (d.tabId < 0) return;
    // Another page: what the last one played is gone.
    if (d.type === "main_frame") {
      noting = noting.then(() => ext.storage.session.remove(seenKey(d.tabId))).catch(() => {});
      return;
    }
    const found = videoIn(d);
    if (!found) return;
    note(d.tabId, { ...found, url: d.url, page: d.documentUrl ?? d.initiator ?? null, at: Date.now() });
  }, { urls: ["http://*/*", "https://*/*"], types: ["main_frame", "media", "xmlhttprequest", "other"] }, ["responseHeaders"]);
  ext.tabs.onRemoved.addListener((tabId) => ext.storage.session.remove(seenKey(tabId)).catch(() => {}));
}

/** Get a video seen in `tab`: a file as a download, a stream through FlowZip's video window. */
function getSeen(tab, seen) {
  if (seen.kind === "file") return offer({ url: seen.url, referrer: seen.page ?? tab.url, cookieStoreId: tab.cookieStoreId });
  return show(seen.url);
}

/** Get the video of `tab`, playing from `src` (a file's address, or a player's own blob:) in a page
 * at `frame`. What the video tools know best goes to them; else the file, or the stream it plays. */
async function getVideo(tab, src, frame) {
  const page = tab?.url ?? frame;
  const host = (u) => parsed(u)?.hostname ?? "";
  if (KNOWN.test(host(page)) || KNOWN.test(host(frame))) return show(page);
  if (/^https?:/i.test(src ?? "") && !STREAM.test(src)) return offer({ url: src, referrer: frame, cookieStoreId: tab?.cookieStoreId });
  if (/^https?:/i.test(src ?? "")) return show(src);
  const seen = tab ? await seenIn(tab.id) : [];
  // The stream that started first is the one that lists the others.
  const streams = seen.filter((v) => v.kind === "stream");
  const pick = streams.at(-1) ?? seen.find((v) => v.kind === "file");
  return pick ? getSeen(tab, pick) : show(page);
}
