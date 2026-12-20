"use client";
import { useEffect, useRef, useState } from "react";
import { Icon } from "./icons";
import type { Testimonial } from "./testimonials";

/** Pixels a second when the page is still. */
const DRIFT = 30;
/** How much of the page's own speed the row takes on, and at most how fast it goes, in pixels a second. */
const PULL = 0.8, FASTEST = 2400;
/** After a swipe or a press, how long the row stays where it was left. */
const REST = 2500;

/**
 * The testimonials in a row, to swipe or to step through. When there are more than fit, the row drifts
 * along by itself, round and round, and faster while the page is scrolled: it goes back when the page goes up.
 * It stops while a pointer or the keyboard is on it, and never moves for those who ask for less motion.
 */
export function Quotes({ said, sample }: { said: Testimonial[]; sample: boolean }) {
  const row = useRef<HTMLUListElement>(null);
  const [seen, setSeen] = useState({ first: 1, last: 0 });
  // More than fit: the row is shown twice over, so it can go round without a jump.
  const [endless, setEndless] = useState(false);
  const newest = said[0].id;
  const n = said.length;

  // Where one round ends: the first card of the second copy.
  const round = (ul: HTMLUListElement) => (ul.children[n] as HTMLElement | undefined)?.offsetLeft ?? 0;

  useEffect(() => {
    const ul = row.current!;
    const look = () => {
      const shown = Number(getComputedStyle(ul).getPropertyValue("--shown")) || 1;
      setEndless(n > shown);
      const step = ul.children.length > 1 ? (ul.children[1] as HTMLElement).offsetLeft - (ul.children[0] as HTMLElement).offsetLeft : ul.clientWidth;
      const first = (Math.round(ul.scrollLeft / step) % n) + 1;
      const last = ((first - 1 + Math.min(n, Math.max(1, Math.round(ul.clientWidth / step))) - 1) % n) + 1;
      setSeen((was) => (was.first === first && was.last === last ? was : { first, last }));
    };
    const size = new ResizeObserver(look);
    size.observe(ul);
    ul.addEventListener("scroll", look, { passive: true });
    return () => { size.disconnect(); ul.removeEventListener("scroll", look); };
  }, [n]);

  // One just written comes first: go there to see it.
  useEffect(() => { row.current!.scrollTo({ left: 0 }); }, [newest]);

  useEffect(() => {
    if (!endless || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const ul = row.current!;
    let pos = ul.scrollLeft, speed = DRIFT, lastY = scrollY, lastT = performance.now(), frame = 0;
    let over = false, focused = false, restUntil = 0, inView = false, going = false;

    const go = (on: boolean) => {
      if (on === going) return;
      going = on;
      // Snapping would pull it back to a card at every frame.
      ul.classList.toggle("gliding", on);
      if (on) { pos = ul.scrollLeft; speed = DRIFT; }
    };
    const tick = () => {
      frame = requestAnimationFrame(tick);
      const now = performance.now();
      // A long gap is a tab put away, not a jump to make.
      const dt = Math.min(0.1, (now - lastT) / 1000);
      const pageSpeed = dt > 0 ? (scrollY - lastY) / dt : 0;
      lastT = now;
      lastY = scrollY;
      go(inView && !over && !focused && now > restUntil);
      if (!going) return;
      const want = DRIFT + Math.max(-FASTEST, Math.min(FASTEST, pageSpeed * PULL));
      speed += (want - speed) * Math.min(1, dt * 7);
      const loop = round(ul);
      if (loop <= 0) return;
      pos = (((pos + speed * dt) % loop) + loop) % loop;
      ul.scrollLeft = pos;
    };

    const enter = (e: PointerEvent) => { if (e.pointerType === "mouse") over = true; };
    const leave = (e: PointerEvent) => { if (e.pointerType === "mouse") over = false; };
    const rest = () => { restUntil = performance.now() + REST; };
    const focus = () => { focused = ul.parentElement!.contains(document.activeElement); };
    const blur = () => setTimeout(focus);
    const view = new IntersectionObserver(([e]) => { inView = e.isIntersecting; });
    view.observe(ul);
    ul.addEventListener("pointerenter", enter);
    ul.addEventListener("pointerleave", leave);
    ul.addEventListener("pointerdown", rest);
    ul.addEventListener("touchmove", rest, { passive: true });
    ul.addEventListener("wheel", rest, { passive: true });
    ul.parentElement!.addEventListener("focusin", focus);
    ul.parentElement!.addEventListener("focusout", blur);
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      view.disconnect();
      ul.classList.remove("gliding");
      ul.removeEventListener("pointerenter", enter);
      ul.removeEventListener("pointerleave", leave);
      ul.removeEventListener("pointerdown", rest);
      ul.removeEventListener("touchmove", rest);
      ul.removeEventListener("wheel", rest);
      ul.parentElement!.removeEventListener("focusin", focus);
      ul.parentElement!.removeEventListener("focusout", blur);
    };
  }, [endless, n]);

  const turn = (way: 1 | -1) => {
    const ul = row.current!;
    if (endless) {
      // Go round: back past the first, or on past the last, with no end to stop at.
      const loop = round(ul);
      if (way < 0 && ul.scrollLeft < ul.clientWidth) ul.scrollTo({ left: ul.scrollLeft + loop, behavior: "instant" });
      if (way > 0 && ul.scrollLeft >= loop) ul.scrollTo({ left: ul.scrollLeft - loop, behavior: "instant" });
    }
    ul.scrollBy({ left: way * ul.clientWidth });
  };
  const { first, last } = seen;
  const card = (t: Testimonial, copy: boolean) => (
    <li key={copy ? `again-${t.id}` : t.id} className={sample ? "sample" : undefined} aria-hidden={copy || undefined} inert={copy || undefined}>
      <blockquote>{t.message}</blockquote><p><b>{t.name}</b>{t.about && <span>{t.about}</span>}</p>
    </li>
  );
  return (
    <div role="group" aria-roledescription="carousel" aria-label="Testimonials">
      <ul className="quotes" ref={row} tabIndex={0} aria-label="Testimonials, scrolls sideways">
        {said.map((t) => card(t, false))}
        {endless && said.map((t) => card(t, true))}
      </ul>
      {last > 0 && (endless || first > 1 || last < n) && (
        <div className="turn">
          <p aria-live="polite">{first === last ? first : `${first}–${last}`} of {n}</p>
          <button className="button" type="button" aria-label="Previous testimonials" disabled={!endless && first === 1} onClick={() => turn(-1)}><Icon name="left" /></button>
          <button className="button" type="button" aria-label="Next testimonials" disabled={!endless && last === n} onClick={() => turn(1)}><Icon name="right" /></button>
        </div>
      )}
    </div>
  );
}
