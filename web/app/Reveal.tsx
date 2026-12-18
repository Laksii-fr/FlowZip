"use client";

import { useEffect } from "react";

/** Fades in what has `data-reveal` as it scrolls into view. Without JavaScript, or for those who asked
 * their system for less motion, all of it is simply there: the page is hidden only once this runs. */
export function Reveal() {
  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const root = document.documentElement;
    const seen = new IntersectionObserver(
      (all) => {
        for (const e of all) {
          if (!e.isIntersecting) continue;
          e.target.classList.add("in");
          seen.unobserve(e.target);
        }
      },
      { rootMargin: "0px 0px -8% 0px", threshold: 0.08 },
    );
    const watch = () => document.querySelectorAll("[data-reveal]:not(.in)").forEach((el) => seen.observe(el));
    root.classList.add("reveals");
    watch();
    return () => {
      seen.disconnect();
      root.classList.remove("reveals");
    };
  }, []);
  return null;
}
