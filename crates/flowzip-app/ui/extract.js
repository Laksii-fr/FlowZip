// An archive of the user's own in a small window: what is in it, where it goes, and its password.
import { icon } from "./settings.js";
import { bytes, count, short } from "./words.js";

const SHOWN = 200;
const beside = (path) => path.replace(/[\\/][^\\/]*$/, "") || "/";

/** `type` draws an archive's badge, `fit` makes the window as high as it needs; `started` is called with
 * the extraction's number. Returned is what opens an archive: its path, and whether its files are to go
 * `here`, beside it. */
export function extractPage({ $, call, set, type, fit, started, removes = () => false }) {
  let path = "", look = null, folder = null, busy = false, looks = 0;
  const here = () => document.querySelector("[name=into]:checked").value === "here";
  function wrong(e) {
    const text = String(e);
    set($("x-error"), `${text[0].toUpperCase()}${text.slice(1)}`);
    $("x-error").hidden = false;
    fit();
  }

  function fill() {
    const name = path.split(/[\\/]/).pop(), files = look?.files?.filter((f) => !f[2]);
    type($("x-type"), name, "archive");
    set($("x-title"), name);
    $("x-title").title = path;
    set($("x-about"), look?.locked ? "It has a password" : files ? `${count(files.length, "file")}, ${bytes(files.reduce((n, f) => n + f[1], 0))} once extracted` : short(beside(path)));
    set($("x-size"), look ? bytes(look.size) : "");
    $("x-lock").hidden = !look?.locked;
    $("x-name-field").hidden = here();
    $("x-where").classList.toggle("halves", !here());
    $("x-where").classList.toggle("alone", here());
    set(document.querySelector("#x-folder span"), short(folder ?? beside(path)));
    $("x-folder").title = folder ?? beside(path);
    $("x-start").disabled = !look || busy;
    set($("x-start"), $("x-remove").checked && !$("x-remove-field").hidden ? "Extract and remove" : "Extract");
    fit();
  }

  function list() {
    const files = look.files ?? [];
    $("x-inside").hidden = !files.length;
    $("x-hint").hidden = look.locked;
    $("x-files").replaceChildren(...files.slice(0, SHOWN).map(([name, size, why]) => {
      const li = document.createElement("li"), row = document.createElement("button"), where = document.createElement("span"), text = document.createElement("bdi"), right = document.createElement("span");
      text.textContent = name;
      where.className = why ? "name no" : "name";
      where.append(text);
      right.className = "mono";
      right.textContent = why ? "can't extract" : bytes(size);
      Object.assign(row, { type: "button", disabled: !!why || look.locked, title: why ? `${name}: ${why}` : look.locked ? name : `Open ${name} without extracting the rest`, onclick: () => peek(name, row) });
      row.append(where, right, icon("external"));
      li.append(row);
      return li;
    }));
    $("x-more").hidden = files.length <= SHOWN;
    set($("x-more"), `and ${count(files.length - SHOWN, "more file")}`);
  }

  /** Open one file of it, the rest of which stays there. An archive in it is shown here. */
  async function peek(name, row) {
    const mine = looks;
    $("x-error").hidden = true;
    row.classList.add("opening");
    try {
      const inner = await call("peek", { url: look.url, name, password: look.password ?? null });
      // Not beside it, where FlowZip keeps it only for now.
      if (inner && mine === looks) await open({ path: inner, here: here() }, folder ?? beside(path));
    } catch (e) {
      if (mine === looks) wrong(`${name.split("/").pop()}: ${e}`);
    }
    row.classList.remove("opening");
  }

  /** Look into it, with `password` if there is one. Whether it can be extracted now. */
  async function see(password) {
    const mine = ++looks;
    $("x-error").hidden = true;
    $("x-looking").hidden = false;
    fit();
    try {
      const found = await call("look", { url: path, password });
      if (mine !== looks) return false;
      if (!look) $("x-name").value = found.name;
      look = { ...found, password };
      list();
      return !look.locked;
    } catch (e) {
      if (mine === looks) wrong(e);
      return false;
    } finally {
      if (mine === looks) $("x-looking").hidden = true;
    }
  }

  async function open(given, into = null) {
    [path, look, folder] = [given.path, null, into];
    for (const r of document.getElementsByName("into")) r.checked = r.value === (given.here ? "here" : "folder");
    // Not for one FlowZip took out of another archive, which it keeps only for now.
    $("x-remove").checked = !into && removes();
    $("x-remove-field").hidden = !!into;
    $("x-inside").hidden = true;
    $("x-password").value = "";
    fill();
    const ready = await see(null);
    fill();
    (ready || !look ? $("x-start") : $("x-password")).focus();
  }

  $("extract").onsubmit = async (e) => {
    e.preventDefault();
    if (!look || busy) return;
    if (look.locked && !$("x-password").value) return $("x-password").focus();
    if (!here() && !$("x-name").value.trim()) return $("x-name").focus();
    busy = true;
    fill();
    try {
      if (look.locked && !(await see($("x-password").value))) return $("x-password").select();
      const order = {
        url: look.url, name: here() ? look.name : $("x-name").value, category: look.category, kind: "extract", folder,
        size: look.files?.reduce((n, f) => n + (f[2] ? 0 : f[1]), 0) ?? null, local: true, here: here(), remove: !$("x-remove-field").hidden && $("x-remove").checked, password: look.password ?? null,
        offer: null, torrent: null, quality: null, picked: null, queue: null, start: true, then: "nothing",
      };
      await started(await call("add", { order }));
    } catch (e) {
      wrong(e);
    } finally {
      busy = false;
      fill();
    }
  };
  $("x-into").onchange = $("x-remove").onchange = fill;
  $("x-folder").onclick = async () => { folder = (await call("choose_folder")) ?? folder; fill(); };
  $("x-cancel").onclick = () => call("close_small");
  $("x-options").onclick = () => call("to_main", { ask: true }).catch(wrong);
  return open;
}
