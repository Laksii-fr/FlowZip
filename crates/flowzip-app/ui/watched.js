// The films to go on with: a button once there is one, and a list of them. `src/history.rs` keeps them.
import { icon, make } from "./settings.js";
import { openDialog } from "./window.js";

const clock = (s) => { s = Math.max(0, Math.floor(s)); const p = (n) => String(n).padStart(2, "0"), h = Math.floor(s / 3600); return h ? `${h}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}` : `${Math.floor(s / 60)}:${p(s % 60)}`; };
const nameOf = (path) => path.split(/[\\/]/).pop().replace(/\.\w{2,4}$/, "");

export function watched({ $, call }) {
  async function look() {
    const all = (await call("unfinished")) ?? [];
    $("open-watched").hidden = !all.length;
    $("watched-clear").hidden = all.length < 2;
    $("watched-list").replaceChildren(...all.map(({ path, at, length }) => {
      const meter = make("span", { className: "meter" }, make("i"));
      meter.firstChild.style.width = `${(at / length) * 100}%`;
      return make("li", {},
        make("button", { type: "button", className: "watch", title: path, onclick: () => { $("watched").close(); call("play_file", { path }); } },
          make("b", { textContent: nameOf(path) }), make("small", { textContent: `${clock(length - at)} left` }), meter),
        make("button", { type: "button", className: "square", title: "Take it off the list", "aria-label": `Take ${nameOf(path)} off the list`, onclick: async () => { await call("forget_watched", { path }); look(); } }, icon("x")));
    }));
    if (!all.length && $("watched").open) $("watched").close();
  }
  $("open-watched").onclick = async () => { await look(); openDialog($("watched")); };
  $("watched-clear").onclick = async () => { await call("forget_watched", { path: null }); look(); };
  addEventListener("focus", look);
  look();
}
