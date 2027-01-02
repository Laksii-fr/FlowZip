import type { Metadata } from "next";
import { Foot, Nav } from "../Shell";
import { Goodbye } from "./Goodbye";
import "./goodbye.css";
import { isWhy } from "./why";

export const metadata: Metadata = {
  title: "Goodbye",
  description: "Tell us why you uninstalled FlowZip.",
  alternates: { canonical: "/goodbye" },
  robots: { index: false },
};

/** Where FlowZip's uninstaller leads whoever wants to say why: /goodbye?version=0.15.0&why=bug. */
export default async function Page({ searchParams }: { searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const { why, version } = await searchParams;
  return (
    <>
      <Nav />
      <main className="wrap goodbye-page"><Goodbye why={isWhy(why) ? why : undefined} version={typeof version === "string" && /^\d+\.\d+\.\d+$/.test(version) ? version : undefined} /></main>
      <Foot />
    </>
  );
}
