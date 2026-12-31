export type System = "Windows" | "Mac" | "Linux";

/** The file for the system a browser says it runs on, when FlowZip runs there. */
export function fileFor(agent: string): { system: System; file: string } | null {
  if (/Android|iPhone|iPad|Mobile|CrOS/.test(agent)) return null;
  if (agent.includes("Windows")) return { system: "Windows", file: "windows-x64-setup.exe" };
  if (agent.includes("Macintosh")) return { system: "Mac", file: "macos-universal.dmg" };
  if (agent.includes("Linux")) return { system: "Linux", file: /aarch64|arm64/.test(agent) ? "linux-arm64.AppImage" : "linux-x64.AppImage" };
  return null;
}

/** The system a release's installer is for; none for other files and for what isn't one. */
export const systemOf = (file: string): System | null => (/^windows-x64(-setup\.exe|\.msi)$/.test(file) ? "Windows" : file === "macos-universal.dmg" ? "Mac" : /^linux-(x64|arm64)\.(AppImage|deb|rpm)$/.test(file) ? "Linux" : null);

/** The visitor's own system, only in the browser. An iPad says it is a Mac, but Macs have no touch screen. */
export const here = (): System | "none" => (navigator.maxTouchPoints > 1 && navigator.userAgent.includes("Macintosh") ? "none" : fileFor(navigator.userAgent)?.system ?? "none");

/** Where a download's link leads: an installer to the page that starts it and says how to open it, others to the file. */
export const linkTo = (file: string) => (systemOf(file) ? `/get?file=${file}` : `/download/${file}`);

export const mb = (bytes?: number) => bytes && `${(bytes / 2 ** 20).toFixed(bytes < 10 * 2 ** 20 ? 1 : 0)} MB`;

/** What to do the first time, as FlowZip isn't signed with a paid certificate yet. */
export const FIRST_OPEN: Record<System, React.ReactNode> = {
  Windows: <>Windows warns about apps it doesn’t know yet. Choose <b>More info</b>, then <b>Run anyway</b>.</>,
  Mac: <>Open it once, then go to <b>System Settings → Privacy &amp; Security</b> and choose <b>Open Anyway</b>.</>,
  Linux: <>Make the AppImage executable first: <code>chmod +x FlowZip-*.AppImage</code></>,
};
