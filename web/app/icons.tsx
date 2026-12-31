// Lucide icons (lucide.dev), ISC License.
const PATHS = {
  download: <><path d="M12 17V3" /><path d="m6 11 6 6 6-6" /><path d="M19 21H5" /></>,
  play: <path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z" />,
  pause: <><rect x="14" y="3" width="5" height="18" rx="1" /><rect x="5" y="3" width="5" height="18" rx="1" /></>,
  check: <path d="M20 6 9 17l-5-5" />,
  close: <><path d="M18 6 6 18" /><path d="m6 6 12 12" /></>,
  down: <path d="m6 9 6 6 6-6" />,
  search: <><path d="m21 21-4.34-4.34" /><circle cx="11" cy="11" r="8" /></>,
  retry: <><path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8" /><path d="M21 3v5h-5" /></>,
  list: <><path d="M3 5h.01" /><path d="M3 12h.01" /><path d="M3 19h.01" /><path d="M8 5h13" /><path d="M8 12h13" /><path d="M8 19h13" /></>,
  apps: <><rect width="7" height="7" x="3" y="3" rx="1" /><rect width="7" height="7" x="14" y="3" rx="1" /><rect width="7" height="7" x="14" y="14" rx="1" /><rect width="7" height="7" x="3" y="14" rx="1" /></>,
  settings: <><path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" /><circle cx="12" cy="12" r="3" /></>,
  folder: <path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" />,
  image: <><rect width="18" height="18" x="3" y="3" rx="2" /><circle cx="9" cy="9" r="2" /><path d="m21 15-5-5L5 21" /></>,
  music: <><path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" /></>,
  video: <><rect width="18" height="18" x="3" y="3" rx="2" /><path d="M7 3v18" /><path d="M17 3v18" /><path d="M3 8h4" /><path d="M3 12h18" /><path d="M3 16h4" /><path d="M17 8h4" /><path d="M17 16h4" /></>,
  archive: <><rect width="20" height="5" x="2" y="3" rx="1" /><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" /><path d="M10 12h4" /></>,
  magnet: <><path d="M6 4v8a6 6 0 0 0 12 0V4" /><path d="M6 4h4v8a2 2 0 0 0 4 0V4h4" /><path d="M6 8h4" /><path d="M14 8h4" /></>,
  globe: <><circle cx="12" cy="12" r="10" /><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" /><path d="M2 12h20" /></>,
  document: <><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" /><path d="M14 2v6h6" /><path d="M8 13h8" /><path d="M8 17h6" /></>,
};
export type IconName = keyof typeof PATHS;

export const Icon = ({ name }: { name: IconName }) => (
  <svg className="icon" viewBox="0 0 24 24" aria-hidden="true">{PATHS[name]}</svg>
);

/** The logo: a dark tile being unzipped (crates/flowzip-app/icons/icon.svg). */
export const Mark = () => (
  <svg className="mark" viewBox="0 0 96 96" aria-hidden="true">
    <defs><linearGradient id="mark-tile" x2="0" y2="1"><stop stopColor="#3b3f49" /><stop offset="1" stopColor="#17191f" /></linearGradient><linearGradient id="mark-in" x2="0" y2="1"><stop stopColor="#ffcf5c" /><stop offset="1" stopColor="#ffa51f" /></linearGradient></defs>
    <rect width="96" height="96" rx="22" fill="url(#mark-tile)" stroke="#50535c" strokeWidth="1.5" />
    <path d="M27 0C28 24 41 36 48 52C55 36 68 24 69 0Z" fill="url(#mark-in)" />
    <rect x="41" y="48" width="14" height="13" rx="4" fill="#fff" /><rect x="44" y="58" width="8" height="24" rx="4" fill="#fff" />
  </svg>
);

const COLOURS = { ZIP: "#a85f00", RAR: "#7a3fb0", "7Z": "#565c6b", TAR: "#85552f", GZ: "#bf3a2e", XZ: "#0c7570", ZST: "#2c7a3a", image: "#0c7570", music: "#7a3fb0", video: "#b03a68", document: "#2a5fc7" };
export type FileKind = keyof typeof COLOURS;

/** The app's file icons, solid pages (crates/flowzip-app/icons/files). */
export const FileIcon = ({ kind }: { kind: FileKind }) => (
  <svg className="file-icon" viewBox="6 1 48 62" aria-hidden="true">
    <path d="M14 3h23l15 15v37a6 6 0 0 1-6 6H14a6 6 0 0 1-6-6V9a6 6 0 0 1 6-6z" fill={COLOURS[kind]} />
    <path d="M37 3v10a5 5 0 0 0 5 5h10z" fill="#fff" fillOpacity=".38" />
    {kind in PATHS
      ? <svg x="15" y="23" width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">{PATHS[kind as IconName]}</svg>
      : <><text x="30" y="53.5" textAnchor="middle" fontSize="14.5" fontWeight="600" fill="#fff">{kind}</text><path d="M18 9h6v3.4h-6zM23 14h6v3.4h-6zM18 19h6v3.4h-6zM23 24h6v3.4h-6z" fill="#fff" fillOpacity=".9" /></>}
  </svg>
);
