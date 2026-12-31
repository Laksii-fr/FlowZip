import type { Metadata } from "next";
import { latestRelease } from "../release";
import { Foot, Nav } from "../Shell";
import { Getting } from "./Getting";
import "./get.css";

export const metadata: Metadata = {
  title: "Your download",
  description: "FlowZip is on its way to your computer. How to open it, and what to try first.",
  alternates: { canonical: "/get" },
  robots: { index: false },
};

/** Where the download buttons lead: it starts the file named in the address (?file=macos-universal.dmg) and says how
 * to open it. The file itself comes from /download. */
export default async function Get() {
  const { version, files } = await latestRelease();
  return (
    <div className="get-page">
      <Nav />
      <Getting version={version} sizes={Object.fromEntries(Object.entries(files).map(([end, f]) => [end, f.size]))} />
      <Foot />
    </div>
  );
}
