import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { REPO } from "./release";

/** One version's notes. No `version`: what is done since the last. `date`: when it was released, if it was. */
export type Notes = { version: string | null; date: string | null; lines: string[] };

/** CHANGELOG.md, which the releases take their notes from too: beside this folder, else as it is on GitHub. */
const changelog = () => readFile(join(process.cwd(), "..", "CHANGELOG.md"), "utf8").catch(async () => {
  const answer = await fetch("https://raw.githubusercontent.com/Laksii-fr/FlowZip/master/CHANGELOG.md", { next: { revalidate: 300 } });
  if (!answer.ok) throw new Error(`GitHub answered ${answer.status} for the changelog`);
  return answer.text();
});

/** When each version was released; null when GitHub doesn't say. */
async function dates(): Promise<Record<string, string> | null> {
  try {
    const answer = await fetch(`https://api.github.com/repos/${new URL(REPO).pathname.slice(1)}/releases?per_page=100`, { headers: { Accept: "application/vnd.github+json" }, next: { revalidate: 300 } });
    if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);
    const all = (await answer.json()) as { tag_name: string; published_at: string }[];
    return Object.fromEntries(all.map((r) => [r.tag_name.replace(/^v/, ""), r.published_at]));
  } catch (e) {
    console.error("The releases' dates aren't known:", e);
    return null;
  }
}

/** Every version's notes, newest first: those on their way, and those released. */
export async function patchNotes(): Promise<{ coming: Notes[]; released: Notes[] }> {
  const [text, when] = await Promise.all([changelog(), dates()]);
  const all = text.split(/^## /m).slice(1).map((part): Notes => {
    const [head, ...rest] = part.split("\n"), version = /^\d/.test(head) ? head.trim() : null;
    const lines = rest.join("\n").split(/^- /m).map((l) => l.replace(/\s+/g, " ").trim()).filter(Boolean);
    return { version, date: (version && when?.[version]) || null, lines };
  });
  const isOut = (n: Notes) => !!n.version && (!when || !!n.date);
  return { coming: all.filter((n) => !isOut(n) && n.lines.length), released: all.filter(isOut) };
}
