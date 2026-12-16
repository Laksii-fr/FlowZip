"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "./icons";

// Measured on a Mac with a 5.41 GB ZIP that extracts to 7.2 GB, over a link held to 100 MB/s:
// FlowZip took 54 s. curl, unzip and rm took 79 s, 54 of them for the download. Other sizes and
// speeds are worked out from that: so much bigger are the files, so fast are they unzipped.
const GROWS = 7.2 / 5.41, UNZIPS = 7200 / 25;
const CELLS = 126, PLAYED = 7000;
const SIZES = [1, 5, 10, 25, 50, 100], SPEEDS = [50, 100, 250, 500, 1000, 2500];

const part = (t: number, from: number, to: number) => Math.min(1, Math.max(0, (t - from) / (to - from)));
const time = (s: number) => (s < 90 ? `${Math.round(s)} s` : s < 5400 ? `${Math.round(s / 60)} min` : `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`);
const gb = (n: number) => `${n < 10 ? n.toFixed(1) : Math.round(n)} GB`;

/** `deleted`: the ZIP is gone by now, its room was needed all the same. */
function Disk({ archive, files, all, deleted }: { archive: number; files: number; all: number; deleted: boolean }) {
  const a = Math.round((archive / all) * CELLS), f = Math.round((files / all) * CELLS);
  return (
    <div className="cells" aria-hidden="true">
      {Array.from({ length: CELLS }, (_, i) => <i key={i} className={i < a ? (deleted ? "archive gone" : "archive") : i < a + f ? "file" : undefined} />)}
    </div>
  );
}

function Pick({ name, values, at, say, change }: { name: string; values: number[]; at: number; say: (n: number) => string; change: (i: number) => void }) {
  return (
    <label className="slide">
      <span>{name}<b>{say(values[at])}</b></span>
      <input type="range" min={0} max={values.length - 1} value={at} aria-valuetext={say(values[at])} onChange={(e) => change(+e.target.value)} />
    </label>
  );
}

export function Race() {
  const box = useRef<HTMLDivElement>(null), frame = useRef(0);
  const [size, setSize] = useState(2), [speed, setSpeed] = useState(3);
  // How far it has played. It is shown finished until it plays, and where motion isn't wanted.
  const [p, setP] = useState(1);

  const archive = SIZES[size], files = archive * GROWS;
  const download = (archive * 1000) / (SPEEDS[speed] / 8), unzip = (files * 1000) / UNZIPS;
  const ours = Math.max(download, unzip), theirs = download + unzip, t = p * theirs;

  const play = useCallback(() => {
    cancelAnimationFrame(frame.current);
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return setP(1);
    const began = performance.now();
    const step = (now: number) => {
      const at = Math.min(1, (now - began) / PLAYED);
      setP(at);
      if (at < 1) frame.current = requestAnimationFrame(step);
    };
    frame.current = requestAnimationFrame(step);
  }, []);
  useEffect(() => {
    const seen = new IntersectionObserver(([e]) => { if (e.isIntersecting) { seen.disconnect(); play(); } }, { threshold: 0.45 });
    seen.observe(box.current!);
    return () => { seen.disconnect(); cancelAnimationFrame(frame.current); };
  }, [play]);

  const lanes = [
    { name: "FlowZip", archive: 0, files: files * part(t, 0, ours), peak: files, took: ours, doing: "Extracting as it downloads" },
    { name: "Download, then unzip", archive: archive * part(t, 0, download), files: files * part(t, download, theirs), peak: archive + files, took: theirs, doing: t < download ? "Downloading the ZIP" : "Unzipping it" },
  ];
  const change = (set: (n: number) => void) => (i: number) => { set(i); play(); };
  return (
    <div className="race panel" ref={box}>
      <div className="slides">
        <Pick name="Your ZIP" values={SIZES} at={size} say={(n) => `${n} GB`} change={change(setSize)} />
        <Pick name="Your connection" values={SPEEDS} at={speed} say={(n) => `${n} Mbit/s`} change={change(setSpeed)} />
        <p>You save <b>{time(theirs - ours)}</b> and <b>{gb(archive)}</b> of disk space</p>
      </div>
      {lanes.map((l) => {
        const done = t >= l.took - 1e-6;
        return (
          <article className="lane" key={l.name}>
            <div><h3>{l.name}</h3><p>{!done ? l.doing : l.archive ? "Files ready, ZIP deleted" : "Files ready"}</p></div>
            <Disk archive={l.archive} files={l.files} all={archive + files} deleted={done} />
            <dl>
              <div><dt>Time</dt><dd>{time(Math.min(t, l.took))}</dd></div>
              <div><dt>Disk space</dt><dd>{gb(done ? l.peak : l.archive + l.files)}</dd></div>
            </dl>
          </article>
        );
      })}
      <div className="race-foot">
        <p><span><i className="archive" />The ZIP</span><span><i className="file" />Your files</span></p>
        <button className="button" onClick={play}><Icon name="replay" />Play again</button>
      </div>
    </div>
  );
}
