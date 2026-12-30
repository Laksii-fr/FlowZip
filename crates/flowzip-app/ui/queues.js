// Queues, and what is done once downloads are: the same choices in the main window and the small ones.
import { hoursFields, icon, make } from "./settings.js";
import { openDialog } from "./window.js";
import { count } from "./words.js";

/** `src/queues.rs`'s `Then`, in words; the last are for a queue as well. */
export const THENS = [["nothing", "Do nothing"], ["open", "Open it"], ["folder", "Show it in its folder"], ["quit", "Close FlowZip"], ["sleep", "Put the computer to sleep"], ["restart", "Restart the computer"], ["shutdown", "Shut down the computer"]];
export const QUEUE_THENS = THENS.filter(([id]) => id !== "open" && id !== "folder");
const MODES = [["one", "One by one"], ["all", "All at once"]];

const waits = (i) => ["queued", "active", "paused", "failed"].includes(i.status) && !i.sharing;
/** The queue of `view` that `item` waits in, which isn't started. */
export const inQueue = (view, item) => item.status === "queued" && !item.now ? view.queues.find((q) => q.id === item.queue && !q.running) : undefined;

export const queueNote = (view, q) => {
  const n = view.items.filter((i) => i.queue === q.id && waits(i)).length;
  return `${q.mode === "one" ? "one by one" : "all at once"}, ${n ? `${n} to go` : "empty"}`;
};

/** Fill `select` with the queues there are; what was chosen stays. `fresh`: and a new one. */
export function queueChoice(select, view, fresh, none = "No queue") {
  const made = JSON.stringify([view.queues.map((q) => [q.id, q.name, queueNote(view, q)]), none]);
  if (select.made === made) return;
  const was = select.value;
  select.made = made;
  select.replaceChildren(new Option(none, ""), ...view.queues.map((q) => new Option(`${q.name} (${queueNote(view, q)})`, q.id)), ...(fresh ? [new Option("New queue…", "new")] : []));
  select.value = [...select.options].some((o) => o.value === was) ? was : "";
}

/** Two buttons to choose how a queue goes. */
export function modes(name, value, then) {
  return make("div", { className: "modes", role: "radiogroup", "aria-label": "How its downloads run" }, ...MODES.map(([id, text]) =>
    make("label", {}, make("input", { type: "radio", name, value: id, checked: id === value, onchange: () => then?.(id) }), make("span", {}, text))));
}

const drop = (props, options, value) => {
  const select = make("select", props, ...options.map(([id, text]) => new Option(text, id)));
  select.value = value;
  return make("span", { className: "select" }, select, icon("chevron-down"));
};

/** The queues in the main window: their list at the side, and the one that is shown. `get`: what there
 * is; `shown`: which one is chosen; `choose`: choose another, or none. */
export function queuesPage({ $, call, get, shown, choose }) {
  let drawn = "";
  const dialog = $("queue");
  $("queue-modes").append(modes("new-queue", "one"));
  $("new-queue").onclick = () => { $("queue-name").value = get().queues.length ? "" : "Main queue"; $("queue-error").hidden = true; openDialog(dialog); $("queue-name").select(); };
  $("queue-form").onsubmit = async (e) => {
    e.preventDefault();
    try {
      const id = await call("queue_add", { name: $("queue-name").value, mode: dialog.querySelector("[name=new-queue]:checked").value }, true);
      dialog.close();
      choose(id);
    } catch (wrong) {
      $("queue-error").textContent = String(wrong);
      $("queue-error").hidden = false;
    }
  };

  /** What can be done with the queue `q`. */
  function strip(q) {
    const set = (change) => call("queue_set", { queue: { ...get().queues.find((o) => o.id === q.id), ...change } });
    const name = make("input", { type: "text", value: q.name, maxLength: 40, "aria-label": "Name of the queue", onchange: () => set({ name: name.value }) });
    name.onkeydown = (e) => e.key === "Enter" && name.blur();
    return [
      name,
      modes("queue-mode", q.mode, (mode) => set({ mode })),
      make("label", { className: "when" }, "When done", drop({ onchange: (e) => set({ then: e.target.value }) }, QUEUE_THENS, q.then)),
      make("span", { className: "pair" },
        make("button", { type: "button", className: q.running ? "button" : "button blue", onclick: () => call("queue_run", { id: q.id, on: !q.running }) }, icon(q.running ? "pause" : "play"), q.running ? "Stop queue" : "Start queue"),
        make("button", { type: "button", className: "square", title: "Delete the queue. Its downloads stay in the list.", "aria-label": "Delete the queue", onclick: () => { call("queue_remove", { id: q.id }); choose(null); } }, icon("trash-2"))),
      make("div", { className: "hours" }, make("label", { className: "check" }, make("input", { type: "checkbox", checked: !!q.hours, onchange: (e) => set({ hours: e.target.checked ? { from: 60, to: 420, days: Array(7).fill(true) } : null }) }), "Start and stop by itself"),
        ...(q.hours ? hoursFields(q.hours, (hours) => set({ hours })) : [])),
    ];
  }

  return function draw() {
    const { queues, items } = get(), chosen = queues.find((q) => q.id === shown());
    const list = JSON.stringify([queues, chosen?.id, queues.map((q) => items.filter((i) => i.queue === q.id && waits(i)).length)]);
    if (list === drawn) return;
    drawn = list;
    $("queues").replaceChildren(...queues.map((q) => {
      const n = items.filter((i) => i.queue === q.id && waits(i)).length;
      const sign = icon(q.running ? "play" : "list");
      return make("li", {}, make("button", { type: "button", className: q.running ? "on" : "", "aria-pressed": q.id === chosen?.id, title: `${q.name}: ${q.running ? "running" : "stopped"}, ${count(n, "download")} to go`, onclick: () => choose(q.id === chosen?.id ? null : q.id) },
        sign, make("span", {}, q.name), make("span", { className: "mono" }, n || "")));
    }));
    $("queue-strip").hidden = !chosen;
    // Not while its name is being typed.
    if (chosen && !$("queue-strip").contains(document.activeElement?.closest("input[type=text], input[type=time]"))) $("queue-strip").replaceChildren(...strip(chosen));
  };
}
