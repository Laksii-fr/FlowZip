"use client";

import { useState } from "react";
import type { Testimonial } from "./testimonials";
import { Write } from "./Write";

const One = ({ of: { name, about, message } }: { of: Testimonial }) => <figure className="card"><blockquote>{message}</blockquote><figcaption>{name}{about && `, ${about}`}</figcaption></figure>;

/** What visitors wrote: two of them, and the others when asked for. The first is the newest that is long enough
 * to say something and short enough to be read at that size. */
export function Said({ said, sample }: { said: Testimonial[]; sample: boolean }) {
  const [all, setAll] = useState(false);
  const first = said.find(({ message: { length } }) => length > 60 && length < 190) ?? said[0];
  const [second, ...rest] = said.filter((t) => t !== first);
  return (
    <>
      <div className="people-top">
        <h2>What people say</h2>
        <div>
          {rest.length > 0 && <button type="button" className="text-link" aria-expanded={all} aria-controls="said" onClick={() => setAll(!all)}>{all ? "Show fewer" : `Read all ${said.length}`}</button>}
          <Write />
        </div>
      </div>
      {!first && <p className="nobody">Nobody has written anything yet. If you use FlowZip, yours can be the first.</p>}
      <div className="cards" id="said">{first && <One of={first} />}{second && <One of={second} />}{all && rest.map((t) => <One key={t.id} of={t} />)}</div>
      {sample && <p className="nobody">Sample testimonials for a presentation. They were not written by users.</p>}
    </>
  );
}
