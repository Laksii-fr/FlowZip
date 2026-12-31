"use client";

import { useEffect, useRef, useState } from "react";

/** Measured on 31 December 2026: 1,000 files in a ZIP of 2.8 GB, over a line held to 100 MB/s. FlowZip had its first
 * file after 0.3 seconds, 427 after 14 and all after 27.9; curl was done after 27.8, and unzip 9.8 later. */
const FILES = 1000, OURS = 27.9, FETCHED = 27.8, THEIRS = 37.6;
/** Where it stands before anyone starts it, and how many times faster than it was it runs. */
const STILL = 14, PACE = 5;

const ours = (t: number) => (t < 0.3 ? 0 : t < 14 ? 1 + ((t - 0.3) / 13.7) * 426 : t >= OURS ? FILES : 427 + ((t - 14) / (OURS - 14)) * 573);
const unzipped = (t: number) => Math.min(1, Math.max(0, (t - FETCHED) / (THEIRS - FETCHED)));
const files = (n: number) => Math.floor(n).toLocaleString("en-US");

const Lane = ({ name, ready, says, children }: { name: string; ready: string; says: string; children: React.ReactNode }) => (
  <div className="lane"><h3>{name}</h3><p><strong>{ready}</strong> files ready</p><div className="track">{children}</div><small>{says}</small></div>
);

/** The same ZIP twice, with FlowZip and the usual way. */
export function Race() {
  const [t, setT] = useState(STILL), [runs, setRuns] = useState(false);
  const frame = useRef(0);
  useEffect(() => () => cancelAnimationFrame(frame.current), []);
  const start = () => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return setT(t >= THEIRS ? STILL : THEIRS);
    cancelAnimationFrame(frame.current);
    setRuns(true);
    const began = performance.now();
    const step = (now: number) => {
      const at = Math.min(THEIRS, (Math.max(0, now - began) / 1000) * PACE);
      setT(at);
      if (at < THEIRS) frame.current = requestAnimationFrame(step);
      else setRuns(false);
    };
    frame.current = requestAnimationFrame(step);
  };
  const over = t >= THEIRS, out = unzipped(t);
  return (
    <div className="race">
      <div className="lap"><p>{over ? "FlowZip was done 10 seconds sooner" : `${t.toFixed(1)} seconds in`}</p><button type="button" className="button" onClick={start}>{runs ? "Start again" : over ? "Race again" : "Start the race"}</button></div>
      <Lane name="FlowZip" ready={files(ours(t))} says={t >= OURS ? "Done after 28 seconds" : "Downloading and unpacking"}><i className="ours" style={{ width: `${Math.min(1, t / OURS) * 100}%` }} /></Lane>
      <Lane name="The usual way" ready={files(out * FILES)} says={over ? "Done after 38 seconds" : t < FETCHED ? "Downloading. Nothing to open yet" : "Downloaded. Now it unzips"}><i className="same" style={{ width: `${Math.min(1, t / FETCHED) * 74}%` }} /><i className="more" style={{ width: `${out * 26}%` }} /></Lane>
    </div>
  );
}
