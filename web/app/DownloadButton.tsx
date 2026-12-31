"use client";

import { useSyncExternalStore } from "react";
import { fileFor, here } from "./systems";

const never = () => () => {};

/** Leads to the page that downloads the installer for this system; on a phone that page says what to do instead. */
export function DownloadButton() {
  const system = useSyncExternalStore(never, here, () => null), known = system && system !== "none";
  return <a className="button" href={known ? `/get?file=${fileFor(navigator.userAgent)!.file}` : "/get"}>{known ? `Download for ${system}` : "Download FlowZip"}</a>;
}
