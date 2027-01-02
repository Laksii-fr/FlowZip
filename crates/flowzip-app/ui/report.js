// Telling the makers that something is wrong (`src/report.rs`): all of it is shown here first, and it is
// sent on GitHub's page, by the user.
import { openDialog } from "./window.js";

/** `error` without what is the user's own: addresses, and where things are on this computer. */
const bare = (error) => error.replace(/\b(?:https?|ftps?|magnet):\S+/gi, "(link)").replace(/(?:\b[a-z]:\\|\\\\|\/(?:home|Users|media|mnt|Volumes)\/)[^"'\n:]*/gi, "(path)");

/** Gives a function that opens the page, about the failed download it is given, if any. */
export function reports({ $, call, toast }) {
  let facts = "";
  const title = () => $("report-what").value.trim().split("\n")[0].slice(0, 80);
  const text = () => [
    `**What went wrong**\n\n${$("report-what").value.trim()}`,
    $("report-before").value.trim() && `**Just before**\n\n${$("report-before").value.trim()}`,
    facts,
  ].filter(Boolean).join("\n\n");
  const wrong = (e) => { $("report-error").textContent = String(e); $("report-error").hidden = false; };

  $("report-form").onsubmit = (e) => {
    e.preventDefault();
    $("report-error").hidden = true;
    call("report", { title: title(), text: text() }, true).then(() => $("report").close(), wrong);
  };
  $("report-copy").onclick = () => {
    if (!$("report-form").reportValidity()) return;
    navigator.clipboard.writeText(text()).then(() => toast("Copied"), () => wrong("It can't be copied."));
  };
  return async (item) => {
    $("report-form").reset();
    $("report-error").hidden = true;
    $("report-facts").textContent = facts = "";
    openDialog($("report"));
    $("report-what").focus();
    facts = [await call("report_facts"), item?.error && `A download failed (${item.kind}): ${bare(item.error)}`].filter(Boolean).join("\n");
    $("report-facts").textContent = facts;
  };
}
