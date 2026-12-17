"use client";

import { type CSSProperties, useEffect, useState } from "react";

const write = (n: number) => n.toLocaleString("en-US");

/** The number of downloads. Its digits roll up from 0 when the page opens, those further right for
 * longer, and a click on any download link adds one at once: GitHub's own number, `to`, takes minutes
 * to follow. The number itself is the text, and the digits that pass by are drawn above it by the
 * stylesheet: without animations, or for a screen reader, it is simply there. */
export function Rolling({ to }: { to: number }) {
  // Clicks count on top of the number they were made at: a newer one from GitHub has them already.
  const [clicked, setClicked] = useState({ at: to, times: 0 });
  useEffect(() => {
    const click = (e: MouseEvent) => {
      if ((e.target as Element).closest?.("a")?.getAttribute("href")?.startsWith("/download"))
        setClicked((was) => ({ at: to, times: was.at === to ? was.times + 1 : 1 }));
    };
    document.addEventListener("click", click);
    return () => document.removeEventListener("click", click);
  }, [to]);

  const now = to + (clicked.at === to ? clicked.times : 0);
  const text = write(now);
  const [first, before] = [write(to), write(now - 1)];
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
