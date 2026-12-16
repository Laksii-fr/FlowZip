// Lucide icons (lucide.dev), ISC License.
const PATHS = {
  download: <><path d="M12 15V3" /><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" /><path d="m7 10 5 5 5-5" /></>,
  apps: <><rect width="7" height="7" x="3" y="3" /><rect width="7" height="7" x="14" y="3" /><rect width="7" height="7" x="14" y="14" /><rect width="7" height="7" x="3" y="14" /></>,
  archive: <><rect width="20" height="5" x="2" y="3" /><path d="M4 8v13h16V8" /><path d="M10 12h4" /></>,
  magnet: <><path d="m12 15 4 4" /><path d="M2.352 10.648a1.205 1.205 0 0 0 0 1.704l2.296 2.296a1.205 1.205 0 0 0 1.704 0l6.029-6.029a1 1 0 1 1 3 3l-6.029 6.029a1.205 1.205 0 0 0 0 1.704l2.296 2.296a1.205 1.205 0 0 0 1.704 0l6.365-6.367A1 1 0 0 0 8.716 4.282z" /><path d="m5 8 4 4" /></>,
  check: <path d="M20 6 9 17l-5-5" />,
  plus: <><path d="M5 12h14" /><path d="M12 5v14" /></>,
  left: <path d="m15 18-6-6 6-6" />,
  right: <path d="m9 18 6-6-6-6" />,
  play: <path d="M6 4l14 8-14 8z" />,
  pause: <><path d="M8 4v16" /><path d="M16 4v16" /></>,
  file: <><path d="M14 2H4v20h16V8z" /><path d="M14 2v6h6" /></>,
  person: <><circle cx="12" cy="8" r="4" /><path d="M4 21v-2a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v2" /></>,
  close: <><path d="M18 6 6 18" /><path d="m6 6 12 12" /></>,
  replay: <><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" /><path d="M3 3v5h5" /></>,
};

export const Icon = ({ name }: { name: keyof typeof PATHS }) => (
  <svg className="icon" viewBox="0 0 24 24" aria-hidden="true">{PATHS[name]}</svg>
);

export const Mark = () => (
  <svg className="mark" viewBox="3 3 10 10" aria-hidden="true">
    <path fill="var(--green)" d="M7 3h2v1H7zM7 5h2v3h2v1h-1v1H9v1H7v-1H6V9H5V8h2z" />
    <path fill="var(--blue)" d="M3 9h1v3h8V9h1v4H3z" />
  </svg>
);
