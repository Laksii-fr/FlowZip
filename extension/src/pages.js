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
    button { all: unset; box-sizing: border-box; display: flex; align-items: center; gap: 7px; height: 32px; padding: 0 11px 0 9px; background: #0f0f11; color: #f1f1f3; border: 1px solid #3b3b42; font: 600 13px system-ui, sans-serif; cursor: pointer; white-space: nowrap; }
    button:hover { background: #202024; } button:focus-visible { outline: 2px solid #8ccaa5; outline-offset: 2px; }
    svg { width: 16px; height: 16px; shape-rendering: crispEdges; }`;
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
    make("svg", { viewBox: "3 3 10 10", "aria-hidden": "true" },
      make("path", { fill: "#8ccaa5", d: "M7 3h2v1H7zM7 5h2v3h2v1h-1v1H9v1H7v-1H6V9H5V8h2z" }),
      make("path", { fill: "#8fa5cf", d: "M3 9h1v3h8V9h1v4H3z" })),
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
    const src = video.currentSrc;
    const file = /^https?:/i.test(src) && !/\.(m3u8|mpd)(\?|$)/i.test(src) && !/(^|\.)(youtube|vimeo|tiktok|facebook|instagram|x|twitter)\.com$/.test(location.hostname);
    say("Asking FlowZip…");
    // A plain file is one; anything else is found by its page.
    const ok = await ask(file ? { file: src } : { show: location.href });
    say(ok ? "Sent to FlowZip" : "FlowZip didn't answer");
    later(2500);
  };
  // <video
})();
