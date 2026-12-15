"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "./icons";

// Measured on a Mac with a 5.41 GB ZIP that extracts to 7.2 GB, over a link held to 100 MB/s:
// FlowZip took 54 s. curl, unzip and rm took 79 s, 54 of them for the download.
const ARCHIVE = 5.4, FILES = 7.2, DOWNLOADED = 54, UNZIPPED = 79;
const PLAYED = 9000; // ms for all of it
const CELL = 0.1; // GB
const CELLS = Math.round((ARCHIVE + FILES) / CELL);

const part = (t: number, from: number, to: number) => Math.min(1, Math.max(0, (t - from) / (to - from)));

/** What is on the disk after `t` seconds, in GB. */
const usual = (t: number) => ({ archive: ARCHIVE * part(t, 0, DOWNLOADED), files: FILES * part(t, DOWNLOADED, UNZIPPED) });
const flowzip = (t: number) => ({ archive: 0, files: FILES * part(t, 0, DOWNLOADED) });

/** `deleted`: the ZIP is gone by now, its room was needed all the same. */
function Disk({ archive, files, deleted }: { archive: number; files: number; deleted: boolean }) {
  const a = Math.round(archive / CELL), f = Math.round(files / CELL);
  return (
    <div className="cells" aria-hidden="true">
      {Array.from({ length: CELLS }, (_, i) => (
        <i key={i} className={i < a ? (deleted ? "archive gone" : "archive") : i < a + f ? "file" : undefined} />
      ))}
    </div>
  );
}

export function Race() {
  const box = useRef<HTMLDivElement>(null);
  const frame = useRef(0);
  // It is shown finished until it plays, and where motion isn't wanted.
  const [t, setT] = useState(UNZIPPED);

  const play = useCallback(() => {
    cancelAnimationFrame(frame.current);
    const began = performance.now();
    const step = (now: number) => {
      const at = Math.min(1, (now - began) / PLAYED) * UNZIPPED;
      setT(at);
      if (at < UNZIPPED) frame.current = requestAnimationFrame(step);
    };
    frame.current = requestAnimationFrame(step);
  }, []);

  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const seen = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      seen.disconnect();
      play();
    }, { threshold: 0.45 });
    seen.observe(box.current!);
    return () => {
      seen.disconnect();
      cancelAnimationFrame(frame.current);
    };
  }, [play]);

  const lanes = [
    { name: "FlowZip", now: flowzip(t), peak: FILES, took: DOWNLOADED, doing: "Extracting as it downloads", colour: "green" },
    { name: "Download, then unzip", now: usual(t), peak: ARCHIVE + FILES, took: UNZIPPED, doing: t < DOWNLOADED ? "Downloading the ZIP" : "Unzipping it", colour: "tan" },
  ];
  return (
    <div className="race" ref={box}>
      {lanes.map((l) => {
        const done = t >= l.took;
        return (
          <article className="card" key={l.name} style={{ "--c": `var(--${l.colour})` } as React.CSSProperties}>
            <div className="strip"><i /><i /><i /><span>{!done ? l.doing : l.now.archive ? "Files ready, ZIP deleted" : "Files ready"}</span></div>
            <Disk {...l.now} deleted={done} />
            <div className="about">
              <h3>{l.name}</h3>
              <dl>
                <div><dt>Time</dt><dd>{Math.round(Math.min(t, l.took))} s</dd></div>
                <div><dt>Disk space needed</dt><dd>{(done ? l.peak : l.now.archive + l.now.files).toFixed(1)} GB</dd></div>
              </dl>
            </div>
          </article>
        );
      })}
      <div className="race-foot">
        <p><i className="archive" /> The ZIP <i className="file" /> Your files. One block is 100 MB.</p>
        <button className="button" onClick={play}><Icon name="replay" />Play again</button>
      </div>
    </div>
  );
}
