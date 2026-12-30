"use client";

import { useEffect, useState } from "react";

const FILES = 10722;

/** A ZIP on its way, as FlowZip shows it: made up, and it starts over once it is done. */
export function ZipCard() {
  const [at, setAt] = useState(39);
  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const timer = setInterval(() => { if (!document.hidden) setAt((n) => (n >= 108 ? 4 : n + 1)); }, 450);
    return () => clearInterval(timer);
  }, []);
  const done = Math.min(100, at);
  return (
    <div className="zip-card" role="img" aria-label="A ZIP that is still downloading, with thousands of its files ready to use.">
      <div>
        <svg className="kind" aria-hidden="true"><use href="/files.svg#zip" /></svg>
        <p><b>street-scenes-2026.zip</b>{Math.round((done / 100) * FILES).toLocaleString("en-US")} files ready to use</p>
        <strong>{done}%</strong>
      </div>
      <span className="progress"><i style={{ width: `${done}%` }} /></span>
    </div>
  );
}
