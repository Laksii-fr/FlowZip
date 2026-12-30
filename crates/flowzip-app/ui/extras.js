// Making another video or song of one that is there, and freeing up space.
import { make } from "./settings.js";
import { openDialog } from "./window.js";

const WHY = { extracted: ["Archives whose files are out", "Their files are in a folder beside them."], twice: ["Files you have twice", "The oldest of each stays."], installer: ["Old installers", "Programs you downloaded more than two weeks ago."] };
const seconds = (text) => { const all = text.trim().split(":").map(Number); return !text.trim() || all.length > 3 || all.some((n) => !Number.isFinite(n) || n < 0) ? null : all.reduce((s, n) => s * 60 + n, 0); };

export function extras({ $, call, bytes, count, toast, home }) {
  // ---- Convert
  let of = null;
  const how = () => document.querySelector("[name=make]:checked").value;
  function fill() {
    $("make-small").hidden = how() !== "small";
    $("make-part").hidden = how() !== "part";
    $("convert-error").hidden = true;
  }
  $("convert-form").onchange = fill;
  $("convert-form").onsubmit = async (e) => {
    e.preventDefault();
    const wrong = (text) => { $("convert-error").textContent = text; $("convert-error").hidden = false; };
    const from = seconds($("part-from").value), to = seconds($("part-to").value);
    if (how() === "part" && (from == null || to == null)) return wrong("Type both times, such as 1:30 and 12:05.");
    const make = { mp3: { what: "mp3" }, small: { what: "small", height: Number($("small-height").value) }, part: { what: "part", from, to } }[how()];
    try { await call("convert", { id: of.id, make }, true); $("convert").close(); home(); }
    catch (why) {
      if (String(why) !== "video-tools") return wrong(String(why));
      $("convert-start").disabled = true;
      wrong("Getting ffmpeg, which does this. It is kept for the next time…");
      try { await call("get_video_tools", {}, true); await call("convert", { id: of.id, make }, true); $("convert").close(); home(); } catch (e) { wrong(String(e)); }
      $("convert-start").disabled = false;
    }
  };
  const convert = (item, song) => { of = item; $("convert-of").textContent = item.name; $("make-small-choice").hidden = song; document.querySelector("[name=make][value=mp3]").checked = true; fill(); openDialog($("convert")); };

  // ---- Free up space
  async function tidy() {
    $("tidy-list").replaceChildren(make("p", { className: "note", textContent: "Looking through your download folders…" }));
    $("tidy-start").disabled = true;
    $("tidy-sum").textContent = "";
    openDialog($("tidy"));
    const found = (await call("tidy")) ?? [], picked = new Set();
    const sum = () => { const all = found.filter((f) => picked.has(f.path)).reduce((n, f) => n + f.size, 0); $("tidy-sum").textContent = picked.size ? `${count(picked.size, "file")}, ${bytes(all)}` : "Nothing is ticked for you: look first."; $("tidy-start").disabled = !picked.size; };
    // How much there is of each, side by side.
    const sums = Object.entries(WHY).map(([why, [name]]) => [why, name, found.filter((f) => f.why === why).reduce((n, f) => n + f.size, 0)]).filter(([, , size]) => size);
    const chart = !sums.length ? [] : [make("div", { className: "chart" }, make("div", {}, ...sums.map(([why, , size]) => { const part = make("i", { className: `is-${why}` }); part.style.flexGrow = size; return part; })),
      make("p", {}, ...sums.map(([why, name, size]) => make("span", {}, make("i", { className: `is-${why}` }), `${name}, ${bytes(size)}`))))];
    $("tidy-list").replaceChildren(...chart, ...Object.entries(WHY).flatMap(([why, [name, hint]]) => {
      const its = found.filter((f) => f.why === why);
      if (!its.length) return [];
      const boxes = its.map((f) => make("input", { type: "checkbox", onchange: (e) => { e.target.checked ? picked.add(f.path) : picked.delete(f.path); sum(); } }));
      const all = make("button", { type: "button", className: "link", textContent: "Tick all", onclick: () => { for (const b of boxes) if (!b.checked) b.click(); } });
      return [make("div", { className: "inside-head" }, make("span", {}, make("b", { textContent: name }), make("small", { textContent: ` ${hint}` })), all),
        make("ul", { className: "files" }, ...its.map((f, n) => make("li", {}, make("label", { title: f.other ? `${f.path}\n${why === "twice" ? "The same as" : "Its files:"} ${f.other}` : f.path }, boxes[n], make("span", { className: "name" }, make("bdi", { textContent: f.path.split(/[\\/]/).pop() })), make("span", { className: "mono", textContent: bytes(f.size) })))))];
    }));
    if (!found.length) $("tidy-list").replaceChildren(make("p", { className: "note", textContent: "Nothing to clean up: no old installers, extracted archives or files you have twice." }));
    sum();
    $("tidy-form").onsubmit = async (e) => {
      e.preventDefault();
      $("tidy-start").disabled = true;
      const gone = await call("tidy_trash", { paths: [...picked] });
      if (gone != null) { $("tidy").close(); toast(`${count(gone, "file")} moved to the trash. Empty it to get the room back.`); } else sum();
    };
  }
  return { convert, tidy };
}

/** The page for a phone, in the settings. */
export function phone({ call }) {
  const box = make("div", { className: "own phone" });
  function draw(at) {
    const on = make("input", { type: "checkbox", checked: !!at, onchange: async (e) => { e.target.disabled = true; draw(await call("remote_on", { on: e.target.checked })); } });
    const parts = [make("label", { className: "check" }, on, "On")];
    if (at) {
      const code = make("div", { className: "code", role: "img", "aria-label": "Its address as a code for your phone's camera" });
      code.innerHTML = at[1];
      parts.push(code, make("p", { className: "mono", textContent: at[0] }), make("p", { className: "note" }, "Point your phone's camera at it, in the same Wi-Fi. Anyone there who has this address can add, pause and resume downloads, but not delete or open anything. ",
        make("button", { type: "button", className: "link", textContent: "Make a new address", onclick: async () => draw(await call("remote_on", { on: true })) })));
    }
    box.replaceChildren(...parts);
  }
  call("remote_address").then(draw);
  return box;
}
