"use client";
import { useEffect, useRef, useState } from "react";
import { Icon } from "./icons";
import type { Testimonial } from "./testimonials";

/** The testimonials in a row, to swipe or to step through. It never moves by itself. */
export function Quotes({ said, sample }: { said: Testimonial[]; sample: boolean }) {
  const row = useRef<HTMLUListElement>(null);
  const [seen, setSeen] = useState({ first: 1, last: 0 });
  const newest = said[0].id;

  useEffect(() => {
    const ul = row.current!;
    const look = () => {
      const step = ul.children.length > 1 ? (ul.children[1] as HTMLElement).offsetLeft - (ul.children[0] as HTMLElement).offsetLeft : ul.clientWidth;
      const first = Math.round(ul.scrollLeft / step) + 1;
      const last = Math.min(said.length, first + Math.max(1, Math.round(ul.clientWidth / step)) - 1);
      setSeen((was) => (was.first === first && was.last === last ? was : { first, last }));
    };
    const size = new ResizeObserver(look);
    size.observe(ul);
    ul.addEventListener("scroll", look, { passive: true });
    return () => { size.disconnect(); ul.removeEventListener("scroll", look); };
  }, [said.length]);

  // One just written comes first: go there to see it.
  useEffect(() => { row.current!.scrollTo({ left: 0 }); }, [newest]);

  const turn = (way: 1 | -1) => row.current!.scrollBy({ left: way * row.current!.clientWidth });
  const { first, last } = seen;
  return (
    <div role="group" aria-roledescription="carousel" aria-label="Testimonials">
      <ul className="quotes" ref={row} tabIndex={0} aria-label="Testimonials, scrolls sideways">
        {said.map((t) => <li key={t.id} className={sample ? "sample" : undefined}><blockquote>{t.message}</blockquote><p><b>{t.name}</b>{t.about && <span>{t.about}</span>}</p></li>)}
      </ul>
      {last > 0 && (first > 1 || last < said.length) && (
        <div className="turn">
          <p aria-live="polite">{first === last ? first : `${first}–${last}`} of {said.length}</p>
          <button className="button" type="button" aria-label="Previous testimonials" disabled={first === 1} onClick={() => turn(-1)}><Icon name="left" /></button>
          <button className="button" type="button" aria-label="Next testimonials" disabled={last === said.length} onClick={() => turn(1)}><Icon name="right" /></button>
        </div>
      )}
    </div>
  );
}
