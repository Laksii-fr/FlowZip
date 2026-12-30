// How things are said, the same in every window.

/** Which of `files.svg` a file called `name` has. */
const ENDS = { zip: "zip", rar: "rar", "7z": "7z", tar: "tar", gz: "gz", tgz: "gz", xz: "xz", txz: "xz", bz2: "bz2", tbz2: "bz2", zst: "zst", tzst: "zst", torrent: "torrent" };
const KNOWN = { video: "mp4 m4v mov mkv webm avi wmv mpg mpeg ts m2ts flv 3gp ogv", music: "mp3 m4a aac flac wav ogg opus wma aif aiff", image: "jpg jpeg png gif webp svg bmp tif tiff heic avif psd", document: "pdf doc docx xls xlsx ppt pptx txt md csv rtf odt ods epub", program: "exe msi dmg pkg deb rpm appimage apk iso" };
for (const [sort, ends] of Object.entries(KNOWN)) for (const end of ends.split(" ")) ENDS[end] ??= sort;
const SORTS = ["archive", "video", "music", "image", "document", "program"];
export const fileSign = (name, category, kind) => kind === "torrent" ? "torrent" : kind === "video" ? "video" : kind === "pack" ? "zip" : ENDS[/\.(\w+)$/.exec(name ?? "")?.[1].toLowerCase()] ?? (SORTS.includes(category) ? category : "other");
/** Whether FlowZip's player is for the finished download `item` (`src/player.rs`). */
const PLAYS = /\.(mp4|m4v|mov|mkv|webm|avi|wmv|mpe?g|m?2?ts|flv|3gp|ogv|mp3|m4a|aac|flac|wav|ogg|opus|wma|aiff?)$/i;
export const plays = (item) => PLAYS.test(item.path) || (item.kind === "torrent" && ["video", "music"].includes(item.category));

/** Whether the download `item` can be played while it is on its way (`src/stream.rs`). */
export const watchable = (item) => item.status === "active" && !item.sharing && (item.early || (["file", "torrent"].includes(item.kind) && item.size > 0 && item.downloaded > 0)) && plays(item);

export function bytes(n) {
  if (n == null) return "size unknown";
  let unit = 0;
  while (n >= 1000 && unit < 4) { n /= 1024; unit++; }
  // "6 MB", not "6.00 MB".
  return `${Number(unit && n < 10 ? n.toFixed(2) : unit && n < 100 ? n.toFixed(1) : Math.round(n))} ${["bytes", "KB", "MB", "GB", "TB"][unit]}`;
}
export const speedIn = (n, bits) => {
  if (!bits) return `${bytes(n)}/s`;
  const m = (n * 8) / 1e6;
  return `${m < 10 ? m.toFixed(1) : Math.round(m)} Mbit/s`;
};
export const count = (n, one, many = one + "s") => `${n.toLocaleString("en")} ${n === 1 ? one : many}`;
export function left(seconds) {
  if (!isFinite(seconds)) return "";
  if (seconds < 60) return `${Math.max(1, Math.round(seconds))} s left`;
  if (seconds < 3600) return `${Math.round(seconds / 60)} min left`;
  return `${Math.floor(seconds / 3600)} h ${Math.round((seconds % 3600) / 60)} min left`;
}
export const from = (url) => {
  if (/^magnet:/i.test(url)) return "torrent";
  if (/^file:/i.test(url)) return "on this computer";
   const u = new URL(url); return decodeURI(u.host + u.pathname).replace(/\/$/, ""); };
/** A folder without the part that is the same for all of the user's. */
export const short = (folder) => (folder ?? "").replace(/^(\/Users|\/home)\/[^/]+/, "~").replace(/^[A-Z]:\\Users\\[^\\]+/, "~");
