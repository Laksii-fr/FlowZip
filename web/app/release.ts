export const REPO = "https://github.com/Laksii-fr/FlowZip";

export type File = { url: string; size: number };
export type Release = { version: string | null; files: Record<string, File> };

/** The latest release's files by the end of their names ("windows-x64-setup.exe"), asked of GitHub
 * once an hour. Until there is one, every download leads to the releases page. */
export async function latestRelease(): Promise<Release> {
  try {
    const answer = await fetch("https://api.github.com/repos/Laksii-fr/FlowZip/releases/latest", {
      headers: { Accept: "application/vnd.github+json" },
      next: { revalidate: 3600 },
    });
    if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);
    const { tag_name, assets } = (await answer.json()) as {
      tag_name: string;
      assets: { name: string; size: number; browser_download_url: string }[];
    };
    const version = tag_name.replace(/^v/, "");
    const files: Release["files"] = {};
    for (const a of assets) {
      const end = a.name.split(`-${version}-`)[1];
      if (end) files[a.name.startsWith("flowzip-cli") ? `cli-${end}` : end] = { url: a.browser_download_url, size: a.size };
    }
    return { version, files };
  } catch (e) {
    console.error("No release to show:", e);
    return { version: null, files: {} };
  }
}
