"use client";

import { type CSSProperties, useEffect, useState } from "react";

const write = (n: number) => n.toLocaleString("en-US");

const KEPT = "downloads", DAY = 86_400_000;

/** The number this visitor last got to by clicking, from today. A browser may refuse to keep any. */
function kept() {
  try {
    const { n, when } = JSON.parse(localStorage.getItem(KEPT) ?? "{}");
    return Number.isSafeInteger(n) && Date.now() - when < DAY ? (n as number) : 0;
  } catch { return 0; }
}

/** The number of downloads. Its digits roll up from 0 when the page opens, those further right for
 * longer, and a click on any download link adds one at once. GitHub's own number, `to`, takes minutes
 * to follow, so until it has, the visitor's is kept for when they come back. The number itself is the
 * text, and the digits that pass by are drawn above it by the stylesheet: without animations, or for a
 * screen reader, it is simply there. */
export function Rolling({ to }: { to: number }) {
  // What the page opened with, and what clicks made of it.
  const [own, setOwn] = useState({ opened: 0, reached: 0 });
  useEffect(() => { const n = kept(); setOwn({ opened: n, reached: n }); }, []);
  const now = Math.max(to, own.reached);
  useEffect(() => {
    const click = (e: MouseEvent) => {
      if (!(e.target as Element).closest?.("a")?.getAttribute("href")?.startsWith("/download")) return;
      const n = Math.max(now, kept()) + 1;
      setOwn((was) => ({ ...was, reached: n }));
      try { localStorage.setItem(KEPT, JSON.stringify({ n, when: Date.now() })); } catch {}
    };
    document.addEventListener("click", click);
    return () => document.removeEventListener("click", click);
  }, [now]);

  const text = write(now);
  const [first, before] = [write(Math.max(to, own.opened)), write(now - 1)];
  let turns = 0;
  return (
    <span className="rolling" role="img" aria-label={text}>
      {[...text].map((c, i) => {
        if (c === ",") return c;
        const place = text.length - i;
        const turn = Math.min(turns++, 3);
        // A digit that a click changed only moves on from the one before it.
        const passed = c === first.at(-place)
          ? Array.from({ length: Number(c) + 10 * turn }, (_, n) => n % 10)
          : [before.at(-place) ?? " "];
        return <i key={`${place} ${c}`} data-passed={passed.join("\n")} style={{ "--passed": passed.length, "--i": i } as CSSProperties}>{c}</i>;
      })}
    </span>
  );
}
