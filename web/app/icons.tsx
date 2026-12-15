// Lucide icons (lucide.dev), ISC License.
const PATHS = {
  download: <><path d="M12 15V3" /><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" /><path d="m7 10 5 5 5-5" /></>,
  arrow: <><path d="M5 12h14" /><path d="m12 5 7 7-7 7" /></>,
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
