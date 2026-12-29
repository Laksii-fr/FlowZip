// The window's own frame: its buttons, where the system's title bar is left out (Windows; see
// `framed` in `src/main.rs`), and its dialogs, which leave those buttons and the dragging alone.
import { make } from "./settings.js";

const windows = navigator.userAgent.includes("Windows");
const SIGNS = { minimize: "M0 5.5h10", maximize: "M.5 .5h9v9h-9z", restore: "M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2", close: "M.5 .5l9 9M9.5 .5l-9 9" };

function sign(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg"), path = document.createElementNS(svg.namespaceURI, "path");
  svg.setAttribute("viewBox", "0 0 10 10");
  path.setAttribute("d", SIGNS[name]);
  svg.append(path);
  return svg;
}

/** Put the buttons into `bar`: minimize, close, and between them maximize unless the window is
 * `small`. Whether there are any. */
export function windowButtons(core, bar, { small = false, close } = {}) {
  if (!windows) return false;
  document.documentElement.classList.add("windows");
  const ask = (what) => core.invoke(`plugin:window|${what}`);
  // Out of the way of the Tab key, as the system's are.
  const button = (name, label, onclick) => make("button", { type: "button", className: name, title: label, "aria-label": label, tabIndex: -1, onclick }, sign(name));
  const size = button("maximize", "Maximize", () => ask("toggle_maximize"));
  bar.append(make("div", { className: "window-buttons" },
    button("minimize", "Minimize", () => ask("minimize")), small ? null : size, button("close", "Close", close ?? (() => ask("close")))));
  if (!small) {
    const look = async () => {
      const full = await ask("is_maximized");
      size.title = full ? "Restore" : "Maximize";
      size.setAttribute("aria-label", size.title);
      size.replaceChildren(sign(full ? "restore" : "maximize"));
    };
    addEventListener("resize", look);
    look();
  }
  const front = () => document.documentElement.classList.toggle("behind", !document.hasFocus());
  addEventListener("focus", front);
  addEventListener("blur", front);
  return true;
}

/** Open `dialog` over the page. Not with showModal(), under which the title bar would be dead too. */
export function openDialog(dialog) {
  if (dialog.open) return;
  const under = document.querySelectorAll("[data-under]"), from = document.activeElement;
  const veil = make("div", { className: "veil", onpointerdown: () => dialog.close() });
  // The window can be moved by its top all the same.
  const grab = make("div", { className: "grab", "data-tauri-drag-region": "" });
  for (const el of under) el.inert = true;
  dialog.before(veil, grab);
  dialog.setAttribute("aria-modal", "true");
  dialog.show();
  dialog.addEventListener("close", () => {
    veil.remove();
    grab.remove();
    // Another may have been opened in its place.
    if (document.querySelector("dialog[open]")) return;
    for (const el of under) el.inert = false;
    if (from?.isConnected) from.focus();
  }, { once: true });
}
