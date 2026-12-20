"use client";
import { lazy, Suspense, useEffect, useState } from "react";

// three.js is large: only those with a mouse ever load it.
const BlobCursor = lazy(() => import("./bits/BlobCursor"));

/**
 * A green blob in place of the pointer, over every page. Only with a mouse: a finger has no pointer to replace.
 * The ordinary pointer comes back over an open dialog, which sits above everything, the blob included.
 */
export function Cursor() {
  const [mouse, setMouse] = useState(false);
  useEffect(() => {
    const fine = matchMedia("(hover: hover) and (pointer: fine)");
    // The pointer goes only once the blob is there to take its place.
    const look = () => { if (fine.matches) import("./bits/BlobCursor").then(() => setMouse(fine.matches)); else setMouse(false); };
    look();
    fine.addEventListener("change", look);
    return () => fine.removeEventListener("change", look);
  }, []);
  useEffect(() => {
    document.documentElement.classList.toggle("blob-on", mouse);
    return () => document.documentElement.classList.remove("blob-on");
  }, [mouse]);
  if (!mouse) return null;
  return (
    <div className="blob-layer" aria-hidden="true">
      <Suspense fallback={null}>
        <BlobCursor material="chrome" color="#8ccaa5" size={32} hideCursor={false} />
      </Suspense>
    </div>
  );
}
