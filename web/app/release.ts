export const REPO = "https://github.com/Laksii-fr/FlowZip";

/** Every file a release has, by the end of its name. */
const FILES = [
  "windows-x64-setup.exe", "windows-x64.msi", "macos-universal.dmg",
  "linux-x64.AppImage", "linux-x64.deb", "linux-x64.rpm",
  "linux-arm64.AppImage", "linux-arm64.deb", "linux-arm64.rpm",
  "cli-windows-x64.zip", "cli-macos-universal.tar.gz", "cli-linux-x64.tar.gz", "cli-linux-arm64.tar.gz",
];

/** Seconds. */
const FRESH = 300;

export type File = { url: string; size?: number };
export type Release = { version: string | null; files: Record<string, File> };

/** The latest release's files by the end of their names ("windows-x64-setup.exe"), asked of GitHub
 * every five minutes: the page and its download links each keep their own answer, and shouldn't
 * disagree for long after a release. */
export async function latestRelease(): Promise<Release> {
  try {
    const answer = await fetch("https://api.github.com/repos/Laksii-fr/FlowZip/releases/latest", {
      headers: { Accept: "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28" },
      next: { revalidate: FRESH },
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
    console.error("GitHub's API has no release to show:", e);
    return releaseByName();
  }
}

/** How often FlowZip's files were downloaded, over every release. Not counted are the checksums and
 * latest.json, which the app itself reads to look for updates. Null when GitHub doesn't say. */
export async function totalDownloads(): Promise<number | null> {
  try {
    let total = 0;
    for (let page = 1; ; page++) {
      const answer = await fetch(`https://api.github.com/repos/Laksii-fr/FlowZip/releases?per_page=100&page=${page}`, {
        headers: { Accept: "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28" },
        next: { revalidate: FRESH },
      });
      if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);
      const releases = (await answer.json()) as { assets: { name: string; download_count: number }[] }[];
      for (const a of releases.flatMap((r) => r.assets))
        if (a.name !== "latest.json" && a.name !== "SHA256SUMS.txt") total += a.download_count;
      if (releases.length < 100) return total;
    }
  } catch (e) {
    console.error("No number of downloads to show:", e);
    return null;
  }
}

/** The same as latestRelease without the API, which only answers so often: the releases page leads to the latest
 * version, and the files' names follow from it. Their sizes stay unknown. */
async function releaseByName(): Promise<Release> {
  try {
    const answer = await fetch(`${REPO}/releases/latest`, { redirect: "manual", next: { revalidate: FRESH } });
    const version = answer.headers.get("location")?.match(/\/tag\/v([^/]+)$/)?.[1];
    if (!version) throw new Error(`GitHub answered ${answer.status}`);
    const url = (end: string) => {
      const name = end.startsWith("cli-") ? `flowzip-cli-${version}-${end.slice(4)}` : `FlowZip-${version}-${end}`;
      return `${REPO}/releases/download/v${version}/${name}`;
    };
    return { version, files: Object.fromEntries(FILES.map((end) => [end, { url: url(end) }])) };
  } catch (e) {
    console.error("No release to show:", e);
    return { version: null, files: {} };
  }
}
