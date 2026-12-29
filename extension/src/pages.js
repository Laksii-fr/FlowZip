// In every web page, once the user has allowed it: magnet links that are clicked go to FlowZip,
// and a video has a button to get it.
(() => {
  const ext = globalThis.browser ?? globalThis.chrome;
  if (globalThis.flowzipHere) return;
  globalThis.flowzipHere = true;
  const ask = (what) => ext.runtime.sendMessage(what).catch(() => false);

  addEventListener("click", async (e) => {
    if (!e.isTrusted || e.defaultPrevented || e.button !== 0) return;
    const link = e.composedPath().find((n) => n.tagName === "A" && /^magnet:\?/i.test(n.href ?? ""));
    if (!link) return;
    e.preventDefault();
    // Whatever opens them otherwise still does, when FlowZip can't.
    if (!(await ask({ show: link.href }))) location.href = link.href;
  }, true);

  // video>
  const host = document.createElement("flowzip-button"), root = host.attachShadow({ mode: "closed" });
  const make = (name, with_, ...inside) => { const n = document.createElementNS(/svg|path/.test(name) ? "http://www.w3.org/2000/svg" : "http://www.w3.org/1999/xhtml", name); for (const [k, v] of Object.entries(with_)) n.setAttribute(k, v); n.append(...inside); return n; };
  const look = `
    button { all: unset; box-sizing: border-box; display: flex; align-items: center; gap: 7px; height: 32px; padding: 0 11px 0 9px; background: #1a1b1e; color: #ececee; border: 1px solid #3a3b41; border-radius: 8px; font: 500 13px system-ui, sans-serif; cursor: pointer; white-space: nowrap; }
    button:hover { background: #2a2b30; } button:focus-visible { outline: 2px solid #6f9ff0; outline-offset: 2px; }
    svg { width: 16px; height: 16px; }`;
  // A page can forbid styles within it, but not one made like this. Firefox hasn't always let an
  // extension do it.
  try {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(look);
    root.adoptedStyleSheets = [sheet];
  } catch {
    root.append(make("style", {}, look));
  }
  root.append(make("button", { type: "button" },
    make("svg", { viewBox: "0 0 96 96", "aria-hidden": "true" },
      make("path", { fill: "#24272e", d: "M22 0H74A22 22 0 0 1 96 22V74A22 22 0 0 1 74 96H22A22 22 0 0 1 0 74V22A22 22 0 0 1 22 0z" }),
      make("path", { fill: "#ffb938", d: "M27 0C28 24 41 36 48 52C55 36 68 24 69 0z" }),
      make("path", { fill: "#fff", d: "M42 48H54A4 4 0 0 1 58 52V57A4 4 0 0 1 54 61V78A4 4 0 0 1 50 82H46A4 4 0 0 1 42 78V61A4 4 0 0 1 38 57V52A4 4 0 0 1 42 48z" })),
    make("span", {})));
  const button = root.querySelector("button"), words = root.querySelector("span");
  Object.assign(host.style, { position: "absolute", zIndex: "2147483647", display: "none" });
  let video = null, hiding;
  const say = (text) => (words.textContent = text);

  /** Put the button into the upper right of `video`, in whatever fills the screen. */
  function place() {
    const box = video.getBoundingClientRect(), into = document.fullscreenElement && document.fullscreenElement !== video ? document.fullscreenElement : document.documentElement;
    if (host.parentNode !== into) into.append(host);
    host.style.display = "block";
    const from = host.offsetParent?.getBoundingClientRect() ?? { left: -scrollX, top: -scrollY };
    host.style.left = `${Math.max(4, box.right - from.left - host.offsetWidth - 12)}px`;
    host.style.top = `${Math.max(4, box.top - from.top + 12)}px`;
  }
  const hide = () => { host.style.display = "none"; video = null; };
  const later = (ms) => { clearTimeout(hiding); hiding = setTimeout(hide, ms); };

  addEventListener("pointermove", (e) => {
    if (e.target === host) return clearTimeout(hiding);
    // Players put their controls over the video.
    const there = document.elementsFromPoint(e.clientX, e.clientY).find((n) => n.tagName === "VIDEO");
    const large = there && there.offsetWidth >= 240 && there.offsetHeight >= 130;
    // A short clip without a sound is a picture that moves.
    if (!large || (there.muted && there.loop && there.duration < 15)) return video && later(400);
    if (there !== video) { video = there; say("Get video"); }
    place();
    later(2200);
  }, { passive: true });

  button.onclick = async (e) => {
    if (!e.isTrusted || !video) return;
    e.stopPropagation();
    clearTimeout(hiding);
    say("Asking FlowZip…");
    // The extension knows what the page loaded: the file, or the stream a player puts together.
    const ok = await ask({ video: video.currentSrc || null });
    say(ok ? "Sent to FlowZip" : "FlowZip didn't answer");
    later(2500);
  };
  // <video
})();
