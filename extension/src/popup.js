const $ = (id) => document.getElementById(id);
const store = (change) => ext.storage.local.set(change);

async function show() {
  const { on, kinds, problem } = await settings();
  $("on").checked = on;
  $("archives").checked = kinds === "archives";
  $("archives").disabled = !on;
  $("sign-ins").checked = await ext.permissions.contains(SIGN_INS).catch(() => false);
  // Safari tells no extension of its downloads.
  for (const row of document.querySelectorAll("[data-downloads]")) row.hidden = !ext.downloads;
  $("how").textContent = ext.downloads ? "Or right-click a link." : "Right-click a link and choose “Download with FlowZip”.";
  const recent = problem && problem.why !== "missing" && Date.now() - problem.at < 10 * 60_000;
  $("problem").hidden = !recent;
  if (recent) $("problem").firstElementChild.textContent = `FlowZip left the last download to the browser: ${problem.why}`;
}

async function connect() {
  const answer = await flowzip({ hello: true });
  $("state").textContent = answer.ok ? "Connected" : "App not found";
  $("state").className = answer.ok ? "good" : "bad";
  $("missing").hidden = answer.ok;
  $("open").hidden = !answer.ok;
}

$("on").onchange = async (e) => { await store({ on: e.target.checked }); show(); };
$("archives").onchange = (e) => store({ kinds: e.target.checked ? "archives" : "all" });
$("sign-ins").onchange = async (e) => {
  // Asked for at once: a browser only lets a click do that.
  await (e.target.checked ? ext.permissions.request(SIGN_INS) : ext.permissions.remove(SIGN_INS)).catch(() => {});
  show();
};
$("open").onclick = async () => { await flowzip({ open: true }); window.close(); };

show();
connect();
ext.action.setBadgeText({ text: "" });
