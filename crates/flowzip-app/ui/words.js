// How things are said, the same in every window.

/** Whether FlowZip's player is for the finished download `item` (`src/player.rs`). */
const PLAYS = /\.(mp4|m4v|mov|mkv|webm|avi|wmv|mpe?g|m?2?ts|flv|3gp|ogv|mp3|m4a|aac|flac|wav|ogg|opus|wma|aiff?)$/i;
export const plays = (item) => /Mac|Windows/.test(navigator.userAgent) && (PLAYS.test(item.path) || (item.kind === "torrent" && ["video", "music"].includes(item.category)));

export function bytes(n) {
  if (n == null) return "size unknown";
  let unit = 0;
  while (n >= 1000 && unit < 4) { n /= 1024; unit++; }
  return `${unit && n < 10 ? n.toFixed(2) : unit && n < 100 ? n.toFixed(1) : Math.round(n)} ${["bytes", "KB", "MB", "GB", "TB"][unit]}`;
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
