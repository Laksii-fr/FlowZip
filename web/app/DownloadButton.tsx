"use client";

import { useSyncExternalStore } from "react";
import { Icon } from "./icons";
import { REPO, type Release } from "./release";

type System = { name: string; file: string };

/** The system this is seen on, when FlowZip runs there. */
function system(): System | null {
  const agent = navigator.userAgent;
  if (/Android|iPhone|iPad|Mobile/.test(agent)) return null;
  if (agent.includes("Windows")) return { name: "Windows", file: "windows-x64-setup.exe" };
  if (agent.includes("Mac")) return { name: "Mac", file: "macos-universal.dmg" };
  if (agent.includes("Linux")) return { name: "Linux", file: /aarch64|arm64/.test(agent) ? "linux-arm64.AppImage" : "linux-x64.AppImage" };
  return null;
}
let known: System | null | undefined;
const never = () => () => {};

export function DownloadButton({ files }: Pick<Release, "files">) {
  const here = useSyncExternalStore(never, () => (known === undefined ? (known = system()) : known), () => null);
  const file = here && files[here.file];
  return (
    <a className="button blue large" href={file ? file.url : here ? `${REPO}/releases/latest` : "#download"}>
      <Icon name="download" />
      {here ? `Download for ${here.name}` : "Download FlowZip"}
    </a>
  );
}
