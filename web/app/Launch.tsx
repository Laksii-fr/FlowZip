import { memo } from "react";

/** The film the player on the page shows, drawn for it: a rocket leaves at night. */
export const LENGTH = 14;
/** What is said, from when to when. The lamps and the engine keep to the same times. */
export const LINES: [from: number, to: number, text: string][] = [
  [0.5, 2.1, "All quiet out here."],
  [2.6, 3.6, "Three."],
  [3.8, 4.8, "Two."],
  [5, 6, "One."],
  [6.2, 8.2, "Lift off!"],
  [9, 11.6, "There she goes."],
];
const LAMPS = [LINES[1][0], LINES[2][0], LINES[3][0]], FIRE = LINES[4][0];
const part = (t: number, from: number, to: number) => Math.min(1, Math.max(0, (t - from) / (to - from)));

const STARS = [[42, 88], [98, 126], [151, 78], [188, 148], [231, 98], [262, 72], [287, 122], [352, 84], [398, 134], [421, 74], [468, 108], [512, 80], [548, 142], [604, 96], [128, 166], [446, 164], [22, 148], [330, 152]];
const Sky = memo(function Sky() {
  return (
    <>
      <rect width="640" height="420" fill="#141a30" />
      <path d="M0 176h640v184H0z" fill="#2b2c4c" /><path d="M0 222h640v138H0z" fill="#5a3f58" /><path d="M0 254h640v106H0z" fill="#a8603f" /><path d="M0 276h640v84H0z" fill="#e39a45" />
      {STARS.map(([x, y], i) => <circle key={i} cx={x} cy={y} r={i % 3 ? 1.1 : 1.8} fill="#fff" fillOpacity={i % 2 ? 0.6 : 0.9} />)}
      <circle cx="238" cy="150" r="17" fill="#f7e7c4" /><circle cx="246" cy="145" r="15" fill="#141a30" />
      <path d="M0 292c60-26 112-30 170-12s96 14 150-4 128-30 190-8 90 16 130 6v120H0z" fill="#3a2a3f" />
    </>
  );
});

export function Launch({ t }: { t: number }) {
  const gone = Math.max(0, t - FIRE - 0.5), up = 9 * gone * gone + 6 * gone;
  // It strains before it goes, and the smoke stays when it has gone.
  const fire = part(t, FIRE, FIRE + 0.15), shake = fire && gone < 1 ? Math.sin(t * 70) * 0.9 : 0;
  const smoke = part(t, FIRE, FIRE + 3), clear = 1 - part(t, 9.5, 13), flicker = 1 + Math.sin(t * 47) * 0.12;
  return (
    <svg viewBox="0 56 640 360" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <Sky />
      {fire > 0 && gone < 3 && <ellipse cx="320" cy="312" rx={150} ry={56} fill="#ffb938" fillOpacity={0.3 * fire * (1 - gone / 3) * flicker} />}
      <g transform={`translate(${320 + shake} ${-up})`}>
        {fire > 0 && <><path d={`M-9 296Q0 ${296 + 78 * flicker} 9 296z`} fill="#ffb938" fillOpacity={fire} /><path d={`M-5 296Q0 ${296 + 40 * flicker} 5 296z`} fill="#fff6dc" fillOpacity={fire} /></>}
        <path d="M-14 262-27 292v8l15-8zM14 262l13 30v8l-15-8z" fill="#ffb938" />
        <path d="M0 176c12 14 17 32 17 54v66h-34v-66c0-22 5-40 17-54z" fill="#fff" /><path d="M0 176c12 14 17 32 17 54v66H4v-66c0-22-1-40-4-54z" fill="#d9dbe3" />
        <circle cx="0" cy="228" r="7.5" fill="#24272e" /><path d="M-17 264h34v6h-34z" fill="#24272e" />
      </g>
      <g stroke="#17131d" strokeWidth="4" fill="none"><path d="M364 312V178M386 312V178M364 200l22 24-22 24 22 24-22 24M364 178h22" /><path d="M364 214h-22" strokeWidth={5} opacity={1 - part(t, 5.4, 6)} /></g>
      {LAMPS.map((at, i) => { const on = t >= at && t < 11; return <g key={at}>{on && <circle cx="400" cy={196 + i * 26} r="15" fill="#ffb938" fillOpacity={0.35 - 0.15 * part(t, at, at + 0.6)} />}<circle cx="400" cy={196 + i * 26} r="7" fill={on ? "#ffd27a" : "#17131d"} stroke="#17131d" strokeWidth="2.5" /></g>; })}
      <path d="M0 312c90-10 170-6 250-2h140c80-6 170-8 250 0v110H0z" fill="#241c2c" /><path d="M270 304h100v10H270z" fill="#241c2c" />
      {smoke > 0 && clear > 0 && [-1, 1].flatMap((side) => [0, 1, 2, 3].map((i) => (
        <circle key={`${side}${i}`} cx={320 + side * (10 + smoke ** 0.6 * (26 + i * 34))} cy={312 - smoke * (i % 2 ? 9 : 3)} r={(9 + smoke * (22 - i * 3)) * part(smoke, i * 0.06, i * 0.06 + 0.25)} fill={i % 2 ? "#e9dfe0" : "#cdbfc6"} fillOpacity={0.92 * clear} />
      )))}
    </svg>
  );
}
