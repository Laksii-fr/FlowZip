"use client";

import { useEffect, useState, useSyncExternalStore } from "react";
import { Icon } from "./icons";
import { fileFor, FIRST_OPEN, type System } from "./systems";

// An iPad says it is a Mac, but Macs have no touch screen.
const here = () => (navigator.maxTouchPoints > 1 && navigator.userAgent.includes("Macintosh") ? "none" : fileFor(navigator.userAgent)?.system ?? "none");
const never = () => () => {};

/** Downloads the installer for this system. Elsewhere, such as on a phone, it leads to all of them. */
export function DownloadButton({ short }: { short?: boolean }) {
  const system = useSyncExternalStore(never, here, () => null);
  return (
    <a className={short ? "button go" : "button go large"} href={system === "none" ? "#download" : "/download"}>
      <Icon name="download" />
      {short ? "Download" : system && system !== "none" ? `Download for ${system}` : "Download FlowZip"}
    </a>
  );
}

/** Says that a download began, and what to do with it, whichever link on the page it came from. */
export function DownloadNote() {
  const [system, setSystem] = useState<System | null>(null);
  useEffect(() => {
    const clicked = (e: MouseEvent) => {
      const path = (e.target as Element).closest?.("a")?.getAttribute("href");
      if (!path?.startsWith("/download") || path.includes("/cli-")) return;
      const found = path.includes("windows") ? "Windows" : path.includes("macos") ? "Mac" : path.includes("linux") ? "Linux" : here();
      if (found !== "none") setSystem(found);
    };
    document.addEventListener("click", clicked);
    return () => document.removeEventListener("click", clicked);
  }, []);
  return (
    <div role="status">
      {system && (
        <div className="note">
          <div>
            <h2>Your download is starting</h2>
            <p>{FIRST_OPEN[system]}</p>
          </div>
          <button onClick={() => setSystem(null)} aria-label="Close"><Icon name="close" /></button>
        </div>
      )}
    </div>
  );
}
