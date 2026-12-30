"use client";

import { useState, useSyncExternalStore } from "react";
import { fileFor, FIRST_OPEN, type System } from "./systems";

type Link = readonly [name: string, end: string];
/** The first file of each is the one for most people. */
const SYSTEMS: { name: System; note: string; label: string; file: string; more: Link[] }[] = [
  { name: "Windows", note: "Windows 10 and 11", label: "Download the installer", file: "windows-x64-setup.exe", more: [["MSI", "windows-x64.msi"], ["Command line only", "cli-windows-x64.zip"]] },
  { name: "Mac", note: "Apple silicon and Intel", label: "Download the disk image", file: "macos-universal.dmg", more: [["Command line only", "cli-macos-universal.tar.gz"]] },
  { name: "Linux", note: "x64", label: "Download the AppImage", file: "linux-x64.AppImage", more: [["Debian, Ubuntu", "linux-x64.deb"], ["Fedora, openSUSE", "linux-x64.rpm"], ["Command line only", "cli-linux-x64.tar.gz"]] },
];
const ARM: Link[] = [["AppImage", "linux-arm64.AppImage"], ["Debian, Ubuntu", "linux-arm64.deb"], ["Fedora, openSUSE", "linux-arm64.rpm"], ["Command line only", "cli-linux-arm64.tar.gz"]];

const mb = (bytes?: number) => bytes && `${(bytes / 2 ** 20).toFixed(bytes < 10 * 2 ** 20 ? 1 : 0)} MB`;
const Links = ({ of, on = "" }: { of: Link[]; on?: string }) => of.map(([name, end]) => <a key={end} href={`/download/${end}`} aria-label={on ? `${name}, ${on}` : undefined}>{name}</a>);
const never = () => () => {};

/** Every download, for the visitor's own system first. */
export function Picker({ sizes }: { sizes: Record<string, number | undefined> }) {
  const here = useSyncExternalStore(never, () => fileFor(navigator.userAgent)?.system ?? "Windows", () => "Windows");
  const [picked, setPicked] = useState<System>();
  const { name, note, label, file, more } = SYSTEMS.find((s) => s.name === (picked ?? here))!;
  return (
    <>
      <div className="picker" role="group" aria-label="Your system">{SYSTEMS.map((s) => <button key={s.name} type="button" aria-pressed={s.name === name} onClick={() => setPicked(s.name)}>{s.name}</button>)}</div>
      <a className="button" href={`/download/${file}`}>{label}<span>{mb(sizes[file])}</span></a>
      <p className="first">For {note}. {FIRST_OPEN[name]}</p>
      <p className="others"><Links of={more} /></p>
      {name === "Linux" && <p className="others"><b>On ARM</b><Links of={ARM} on="Linux on ARM" /></p>}
    </>
  );
}
