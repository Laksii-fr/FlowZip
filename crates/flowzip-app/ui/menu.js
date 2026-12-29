// The menu a right click opens. A choice with choices of its own (`more`) shows them in its place.
import { icon, make } from "./settings.js";

let close = () => {};
const tick = (on) => { const i = icon("check"); i.style.visibility = on ? "" : "hidden"; return i; };

/** Open one at the event `at`, for what is called `label`. Of `all`, each is "line" or says its
 * `text`, `icon`, and what to `run`. `then` is called once it is closed. */
export function openMenu(at, label, all, then) {
  close();
  const from = document.activeElement;
  const box = make("div", { className: "menu", role: "menu", "aria-label": label });
  const abort = new AbortController(), listen = (what, run) => addEventListener(what, run, { signal: abort.signal, capture: true });
  close = () => {
    close = () => {};
    abort.abort();
    box.remove();
    if (from?.isConnected) from.focus({ preventScroll: true });
    then?.();
  };
  const leave = () => close();

  function fill(choices, back) {
    const row = (one) => {
      if (one === "line") return make("hr", { role: "separator" });
      const kind = "checked" in one ? "menuitemradio" : "menuitem";
      const b = make("button", { type: "button", role: kind, tabIndex: -1, className: one.red ? "red" : "", onclick: () => one.more ? fill(one.more, one) : (leave(), one.run()), onpointermove: () => b.focus({ preventScroll: true }) },
        "checked" in one ? tick(one.checked) : icon(one.icon), make("span", { textContent: one.text }));
      if ("checked" in one) b.setAttribute("aria-checked", one.checked);
      if (one.more) { b.append(icon("chevron-down")); b.lastChild.classList.add("more"); b.setAttribute("aria-haspopup", "menu"); }
      return b;
    };
    const head = back && make("button", { type: "button", role: "menuitem", tabIndex: -1, onclick: () => fill(all) }, icon("chevron-down"), make("span", { textContent: back.text }));
    head?.firstChild.classList.add("back");
    box.replaceChildren(...(head ? [head, row("line")] : []), ...choices.map(row));
    const { width, height } = box.getBoundingClientRect();
    box.style.left = `${Math.max(8, Math.min(at.clientX, innerWidth - width - 8))}px`;
    box.style.top = `${Math.max(8, Math.min(at.clientY, innerHeight - height - 8))}px`;
    (box.querySelector("[aria-checked=true]") ?? box.querySelector("button")).focus({ preventScroll: true });
  }

  document.body.append(box);
  fill(all);
  listen("pointerdown", (e) => box.contains(e.target) || leave());
  listen("wheel", (e) => box.contains(e.target) || leave());
  for (const what of ["blur", "resize"]) listen(what, (e) => e.target === window && leave());
  listen("keydown", (e) => {
    const its = [...box.querySelectorAll("button")], at = its.indexOf(document.activeElement);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: its.length - 1 }[e.key];
    if (to != null) its[(to + its.length) % its.length].focus();
    else if (e.key === "ArrowRight" && its[at]?.getAttribute("aria-haspopup")) its[at].click();
    else if (e.key === "ArrowLeft" && box.querySelector(".back")) fill(all);
    else if (e.key === "Escape" || e.key === "Tab") leave();
    else return;
    e.preventDefault();
    e.stopPropagation();
  });
}
