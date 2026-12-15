// What the background and the popup share. Loaded first in both.
const ext = globalThis.browser ?? globalThis.chrome;
const SAFARI = location.protocol === "safari-web-extension:";
const SIGN_INS = { permissions: ["cookies"], origins: ["<all_urls>"] };
const DEFAULTS = { on: true, kinds: "all", problem: null };

const settings = () => ext.storage.local.get(DEFAULTS);

/** Ask FlowZip. Never fails: `why` says what went wrong, "missing" when it isn't installed. */
async function flowzip(message) {
  try {
    const host = SAFARI ? "io.github.laksii-fr.flowzip" : "io.github.laksii_fr.flowzip";
    return (await ext.runtime.sendNativeMessage(host, message)) ?? { ok: false, why: "missing" };
  } catch {
    return { ok: false, why: "missing" };
  }
}
