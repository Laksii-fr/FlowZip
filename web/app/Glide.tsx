"use client";

import Lenis from "lenis";
import { useEffect } from "react";

/** Lets the page glide to a stop after the wheel, and to what a link on it leads to. Touch scrolls as it
 * always does, lists that scroll by themselves keep the wheel, and nothing glides for those who asked
 * their system for less motion. */
export function Glide() {
  useEffect(() => {
    const lenis = new Lenis({ autoRaf: true, anchors: true, allowNestedScroll: true, stopInertiaOnNavigate: true, respectReducedMotion: true });
    return () => lenis.destroy();
  }, []);
  return null;
}
