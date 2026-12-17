import { REPO } from "./release";

/** Drawn by hand: an arrow up to the GitHub button above it, and a star that fills in under the pointer. */
export const StarDoodle = () => (
  <a className="doodle" href={REPO}>
    <svg className="arrow" viewBox="0 0 48 60" aria-hidden="true">
      <path pathLength="1" d="M44 53C28 55 13 47 14 34c1-9 14-9 13 0-1 8-13 7-16-3C8 22 11 13 15 5" />
      <path pathLength="1" d="M5 15C9 12 13 9 15.5 4c2 4 5 7 9 9" />
    </svg>
    <span>Star on GitHub</span>
    <svg className="star" viewBox="0 0 60 60" aria-hidden="true">
      <path className="ink" d="M30 8c2 6 4 11 7 15 5 0 11 0 16 1-4 4-9 7-13 11 1 5 3 11 4 16-5-2-9-6-14-9-5 3-9 7-14 9 1-5 3-11 4-16-4-4-9-7-13-11 5-1 11-1 16-1 3-4 5-9 7-15z" />
      <path pathLength="1" d="M31 6c1 6 4 12 6 17 6-1 12 0 17 0-4 5-10 8-14 12 2 6 3 11 5 17-6-2-10-7-15-10-5 4-9 8-15 10 1-6 3-11 4-17-4-4-9-7-13-11 5-2 11-1 17-2 3-5 4-11 8-17" />
      <path pathLength="1" d="M47 8l4-5M54 14l5-2M8 12L4 8" />
    </svg>
  </a>
);
