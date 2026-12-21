// What the background and the extension's pages share. Loaded first in each.
const ext = globalThis.browser ?? globalThis.chrome;
const SAFARI = location.protocol === "safari-web-extension:";
// Whether it offers to get videos from pages. build.py makes a package without.
const VIDEO = true;
const EVERYWHERE = "<all_urls>";
const DEFAULTS = {
  on: true,
  kinds: "all",
  /** Sites whose downloads stay with the browser, as typed. */
  sites: "",
  /** Smaller files stay with it too, in MB. */
  least: 0,
  /** It works on web pages: takes magnet links that are clicked, and has a button on videos. */
  pages: true,
  /** The browser's cookies go with a download, for files on sites the user is signed in to. */
  signins: true,
  problem: null,
};

const settings = () => ext.storage.local.get(DEFAULTS);
const may = (what) => ext.permissions.contains(what).catch(() => false);

/** The browser's name, as `extension.rs` in the app has it. */
const BROWSER = (() => {
  const agent = navigator.userAgent;
  if (navigator.brave) return "brave";
  return [["Edg/", "edge"], ["OPR/", "opera"], ["Vivaldi/", "vivaldi"], ["Firefox/", "firefox"]].find(([s]) => agent.includes(s))?.[1] ?? "chrome";
})();

/** Ask FlowZip. Never fails: `why` says what went wrong, "missing" when it isn't installed. */
async function flowzip(message) {
  try {
    const host = SAFARI ? "io.github.laksii-fr.flowzip" : "io.github.laksii_fr.flowzip";
    return (await ext.runtime.sendNativeMessage(host, message)) ?? { ok: false, why: "missing" };
  } catch {
    return { ok: false, why: "missing" };
  }
}

/** Show the links of the page in `tab` in a window of their own, to choose from. */
async function pickLinks(tab) {
  const [got] = await ext.scripting.executeScript({ target: { tabId: tab.id }, func: linksHere });
  await ext.storage.session.set({ links: { page: tab.url ?? "", title: tab.title ?? "", all: got?.result ?? [] } });
  await ext.windows.create({ url: ext.runtime.getURL("links.html"), type: "popup", width: 640, height: 640 });
}

/** Runs in the page. */
function linksHere() {
  const found = new Map();
  const add = (url, text) => {
    if (!/^(https?:|magnet:)/i.test(url ?? "") || found.size >= 3000) return;
    url = url.split("#")[0];
    const said = (text ?? "").trim().replace(/\s+/g, " ").slice(0, 120);
    if (!found.get(url)) found.set(url, said);
  };
  for (const a of document.querySelectorAll("a[href], area[href]")) add(a.href, a.textContent || a.title);
  for (const m of document.querySelectorAll("video, audio, source")) add(m.currentSrc || m.src, "");
  return [...found];
}
