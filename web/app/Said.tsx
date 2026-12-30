"use client";

import { useState } from "react";
import type { Testimonial } from "./testimonials";
import { Write } from "./Write";

/** One is set large: the newest that is long enough to say something and short enough to be read at that size. */
const large = (said: Testimonial[]) => said.find(({ message: { length } }) => length > 60 && length < 190) ?? said[0];
const By = ({ of: { name, about } }: { of: Testimonial }) => <figcaption>{name}{about && `, ${about}`}</figcaption>;

/** What visitors wrote: two of them, and the others when asked for. */
export function Said({ said, sample }: { said: Testimonial[]; sample: boolean }) {
  const [all, setAll] = useState(false);
  const first = large(said), others = said.filter((t) => t !== first), [second, ...rest] = others;
  return (
    <>
      <h2 className="unseen">What people say</h2>
      {first ? <figure className="large"><blockquote>{first.message}</blockquote><By of={first} /></figure> : <p className="large">Nobody has written anything yet. If you use FlowZip, yours can be the first.</p>}
      <div>
        {second && <figure><blockquote>{second.message}</blockquote><By of={second} /></figure>}
        {sample && <p>Sample testimonials for a presentation. They were not written by users.</p>}
        <div className="links">
          {rest.length > 0 && <button type="button" className="text-link" aria-expanded={all} aria-controls="said" onClick={() => setAll(!all)}>{all ? "Show fewer" : `Read all ${said.length}`}</button>}
          <Write />
        </div>
      </div>
      <div className="said" id="said" hidden={!all}>{all && rest.map((t) => <figure key={t.id}><blockquote>{t.message}</blockquote><By of={t} /></figure>)}</div>
    </>
  );
}
