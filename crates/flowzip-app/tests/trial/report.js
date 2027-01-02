// The report of a problem says all that is sent, and nothing of where things are.
const $ = (id) => document.getElementById(id);
const facts = await invoke("report_facts");
is("the version and the system", /^FlowZip \d+\.\d+\.\d+ on .{4,} \(\w+\)$/.test(facts), facts);
$("open-settings").click();
[...document.querySelectorAll("#sections button")].find((b) => b.textContent.trim() === "App").click();
[...document.querySelectorAll("#settings-page button")].find((b) => b.textContent === "Write a report").click();
await until("the form", () => $("report").open);
await until("the facts in it", () => $("report-facts").textContent === facts);
if (typeof LOOK !== "undefined") await wait(4000);
$("report").close();
