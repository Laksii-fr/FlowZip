"use client";

import { useState } from "react";
import type { Testimonial } from "./testimonials";
import { Write } from "./Write";

const FEW = 3;

/** What visitors wrote: the newest few, and the others when asked for. */
export function Said({ said, sample }: { said: Testimonial[]; sample: boolean }) {
  const [all, setAll] = useState(false);
  return (
    <>
      <div className="head">
        <h2>What people say</h2>
        <div className="links">
          {said.length > FEW && <button type="button" className="text-link" aria-expanded={all} aria-controls="said" onClick={() => setAll(!all)}>{all ? "Show fewer" : `Show all ${said.length}`}</button>}
          <Write />
        </div>
      </div>
      {sample && <p>Sample testimonials for a presentation. They were not written by users.</p>}
      {said.length
        ? <ul className="said" id="said">{said.slice(0, all ? undefined : FEW).map((t) => <li key={t.id}><blockquote>{t.message}</blockquote><p>{t.name}{t.about && `, ${t.about}`}</p></li>)}</ul>
        : <p>Nobody has written anything yet. If you use FlowZip, yours can be the first.</p>}
    </>
  );
}
