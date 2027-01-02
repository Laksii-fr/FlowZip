// The look of the windows is the one that was chosen, whatever it was when FlowZip started, and
// whatever the player is, which is always dark.
const dark = () => matchMedia("(prefers-color-scheme: dark)").matches;
const choose = async (theme) => { const { settings } = await invoke("view"); await invoke("set", { settings: { ...settings, theme } }); };
const looks = (what, want) => until(what, () => dark() === want, 4000).then(() => tell(`ok  ${what}`));
await choose("light");
await looks("light", false);
await choose("dark");
await looks("dark after light", true);
await choose("light");
await looks("light again", false);
await invoke("play", { id: 1 });
await until("the film", async () => (await invoke("player_state"))["time-pos"] > 0.3);
await wait(500);
is("light beside the player", !dark());
await choose("dark");
await looks("dark beside the player", true);
await choose("light");
await looks("light beside the player, again", false);
