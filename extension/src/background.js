// Hands downloads to the FlowZip app. A download is the browser's until FlowZip says that it has
// it: whatever goes wrong, the browser goes on with it.
if (typeof ext === "undefined") importScripts("shared.js");

const ARCHIVE = /\.(zip|rar|7z)$/i;
const ARCHIVE_TYPE = /^application\/(zip|x-zip-compressed|vnd\.rar|x-rar(-compressed)?|x-7z-compressed)$/i;

/** Whether FlowZip is to be offered the download `item`. */
async function wanted(item) {
  const { on, kinds } = await settings();
  if (!on || !/^https?:/i.test(item.url) || item.incognito) return false;
  if (item.byExtensionId && item.byExtensionId !== ext.runtime.id) return false;
  if (kinds === "all") return true;
  const path = (url) => { try { return new URL(url).pathname; } catch { return ""; } };
  return ARCHIVE.test(item.filename ?? "") || ARCHIVE.test(path(item.finalUrl ?? item.url)) || ARCHIVE.test(path(item.url)) || ARCHIVE_TYPE.test(item.mime ?? "");
}

/** The cookies the browser would send to `url`, if it may be asked for them. */
async function cookies(url, storeId) {
  if (!(await ext.permissions.contains(SIGN_INS).catch(() => false))) return null;
  const all = await ext.cookies.getAll({ url, ...(storeId ? { storeId } : {}) }).catch(() => []);
  return all.map((c) => `${c.name}=${c.value}`).join("; ") || null;
}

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
  await ext.storage.local.set({ problem: answer.ok ? null : { why: answer.why ?? "", url, at: Date.now() } });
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

ext.runtime.onInstalled.addListener(async () => {
  await ext.contextMenus.removeAll();
  ext.contextMenus.create({ id: "link", title: "Download with FlowZip", contexts: ["link"] });
  ext.contextMenus.create({ id: "media", title: "Download with FlowZip", contexts: ["image", "video", "audio"] });
});

ext.contextMenus.onClicked.addListener(async (info, tab) => {
  const url = info.menuItemId === "link" ? info.linkUrl : info.srcUrl;
  if (!/^https?:/i.test(url ?? "")) return warn(true);
  warn(!(await offer({ url, referrer: info.frameUrl ?? info.pageUrl, cookieStoreId: tab?.cookieStoreId })));
});

/** A mark on the button: what was asked for didn't work, and the popup says why. */
async function warn(on) {
  await ext.action.setBadgeBackgroundColor({ color: "#cc9090" });
  await ext.action.setBadgeText({ text: on ? "!" : "" });
}
