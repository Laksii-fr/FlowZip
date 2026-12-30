// New versions of FlowZip itself: a button once there is one, what is new in it, and the row for it
// in the settings. `src/updates.rs` does the work.
import { make } from "./settings.js";
import { openDialog } from "./window.js";

/** A release's notes as plain lines: they are written in Markdown. */
const lines = (notes) => (notes ?? "").split(/^- /m).map((l) => l.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/[`*]/g, "").replace(/\s+/g, " ").trim()).filter(Boolean);

export function updates({ $, call, event, items, settings }) {
  let now = { stage: "idle", version: "" };
  const busy = () => ["getting", "installing"].includes(now.stage);

  function fill() {
    const found = !!now.new, zip = items().some((i) => i.kind === "pack" && ["active", "queued"].includes(i.status));
    $("open-update").hidden = !found;
    // Just updated: what is new in it, until that was looked at.
    $("open-notes").hidden = !now.updated || found;
    $("open-notes").lastElementChild.textContent = `New in ${now.version}`;
    $("open-notes").title = `See the patch notes of FlowZip ${now.version}`;
    $("update-title").textContent = `FlowZip ${now.new}`;
    $("update-notes").replaceChildren(...lines(now.notes).map((textContent) => make("li", { textContent })));
    $("update-hint").textContent = zip ? "A ZIP is being made. Wait until it is finished."
      : settings().continue_on_open ? "FlowZip restarts for it. Unfinished downloads go on by themselves."
      : "FlowZip restarts for it. Unfinished downloads wait until you resume them.";
    $("update-now").disabled = busy() || zip;
    $("update-meter").hidden = !busy();
    $("update-meter").firstElementChild.style.width = `${(now.got ?? 0) * 100}%`;
    $("update-meter").setAttribute("aria-valuenow", Math.floor((now.got ?? 0) * 100));
    $("update-state").textContent = now.stage === "getting" ? `Downloading, ${Math.floor(now.got * 100)}%` : now.stage === "installing" ? "Installing" : `You have ${now.version}`;
    $("update-error").hidden = busy() || !now.why;
    $("update-error").textContent = now.why ?? "";
    for (const r of document.querySelectorAll(".row.version")) r.replaceWith(row());
  }

  const show = () => { fill(); openDialog($("update")); };
  const notes = () => call("patch_notes");
  const look = () => call("look_for_update", {}, true).catch(() => {});

  /** Which version this is, and the way to a newer one. */
  function row() {
    const said = now.new ? `FlowZip ${now.new} is ready to install.` : now.why ?? (now.stage === "latest" ? "This is the latest version." : "");
    const looking = now.stage === "looking";
    return make("div", { className: "row version" },
      make("span", { className: "text" }, make("b", { textContent: `FlowZip ${now.version}` }), said ? make("small", { textContent: said }) : null),
      make("button", { className: "button", type: "button", textContent: "Patch notes", onclick: notes }),
      now.new ? make("button", { className: "button blue", type: "button", textContent: "See what's new", onclick: show })
        : make("button", { className: "button", type: "button", disabled: looking, textContent: looking ? "Looking" : "Look for updates", onclick: look }));
  }

  $("open-update").onclick = show;
  $("open-notes").onclick = notes;
  // What went wrong is said in the window itself.
  $("update-now").onclick = () => call("install_update", {}, true).catch(() => {});
  event.listen("update", (e) => { now = e.payload; fill(); });
  call("update").then((v) => { if (v) { now = v; fill(); } });
  return { row };
}
