// Archives, converting, the list a phone sees and the windows for them, in the real app.
const item = async (id) => (await invoke("view")).items.find((i) => i.id === id);
const done = (what, id) => until(what, async () => { const i = await item(id); if (i.status === "failed") throw new Error(`${what}: ${i.error}`); return i.status === "done" && i; }, 40000);
const $ = (id) => document.getElementById(id);
const pack = await invoke("pack", { order: { sources: [`${DIR}/Show`], name: "Shows", folder: DIR, press: "fast", password: "sesame", seven: true, split: 1 } });
const seven = await done("a 7z in parts", pack);
is("its parts", seven.path.endsWith("Shows.7z.001"), seven.path);
const locked = await invoke("look", { url: seven.path });
is("not even its names without the password", locked.locked && !locked.files, locked);
is("its files with it", (await invoke("look", { url: seven.path, password: "sesame" })).files.length === 3);
is("it is whole", JSON.stringify(await invoke("test_archive", { path: seven.path, password: "sesame" })) === "[3,[]]");
const id = await invoke("convert", { id: 1, make: { what: "part", from: 10, to: 20 } });
is("a part of a film", (await done("a part", id)).name === "Show 1 (part).mkv");
// The windows: each opens with something in it, and closes.
await invoke("play", { id });
await until("it plays", async () => (await invoke("player_state"))["time-pos"] > 0.2);
await invoke("player_do", { what: "volume", value: "0" });
$("open-tidy").click();
await until("the look for what can go", () => !/Looking/.test($("tidy-list").textContent));
$("tidy").close();
const row = [...document.querySelectorAll(".item")].find((i) => i.textContent.includes("Shows"));
row.dispatchEvent(new MouseEvent("contextmenu", { clientX: 300, clientY: 300, bubbles: true }));
[...document.querySelectorAll(".menu button")].find((b) => b.textContent === "Details").click();
await until("its page", () => $("one").open && $("one-title").textContent.includes("Shows"));
$("one").close();
const [url, code] = await invoke("remote_on", { on: true });
is("a page for a phone", /^http:\/\/[\d.]+:\d+\/[0-9a-f]{32}\/$/.test(url) && code.includes("<svg"), url);
is("and gone again", (await invoke("remote_on", { on: false })) === null);
is("no feeds yet", (await invoke("feeds")).length === 0);
$("open-settings").click();
for (const b of document.querySelectorAll("#sections button")) { b.click(); await wait(150); if (!$("settings-page").textContent) throw new Error(`nothing under ${b.textContent}`); }
tell("ok  every page of the settings");
await within("player", `tell(document.getElementById("wrong").hidden ? "ok  the player" : "FAILED " + document.getElementById("wrong").textContent)`);
await wait(300);
