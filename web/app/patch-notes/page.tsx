import type { Metadata } from "next";
import type { ReactNode } from "react";
import { type Notes, patchNotes } from "../changelog";
import { REPO } from "../release";
import { Foot, Top } from "../Shell";
import "./patch-notes.css";

export const metadata: Metadata = {
  title: "Patch notes",
  description: "What is new in each version of FlowZip, from the next one back to the first.",
  alternates: { canonical: "/patch-notes" },
};
export const revalidate = 300;

/** What the next version is to have besides what is done. */
const PLANNED = [
  ["Player", "continue where you stopped, playlists, an equalizer and picture settings"],
  ["Torrents", "a page with peers and trackers, file priorities and RSS"],
  ["Downloads", "a schedule, whole video playlists and links you copy"],
  ["Archives", "make 7z files, split large ones and change what is inside"],
];

/** The little Markdown the notes have. */
const said = (text: string): ReactNode[] => text.split(/(\*\*[^*]+\*\*|\*[^*]+\*|`[^`]+`|\[[^\]]+\]\([^)]+\))/).map((s, i) => {
  if (i % 2 === 0) return s;
  const link = /^\[(.+)\]\((.+)\)$/.exec(s);
  if (link) return <a key={i} href={link[2]}>{link[1]}</a>;
  if (s.startsWith("**")) return <b key={i}>{s.slice(2, -2)}</b>;
  return s.startsWith("`") ? <code key={i}>{s.slice(1, -1)}</code> : <i key={i}>{s.slice(1, -1)}</i>;
});

const day = (date: string) => new Date(date).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
const List = ({ lines }: Pick<Notes, "lines">) => <ul>{lines.map((l) => <li key={l}>{said(l)}</li>)}</ul>;

export default async function PatchNotes() {
  const { coming, released } = await patchNotes();
  return (
    <>
      <Top />
      <main className="wrap notes">
        <h1>Patch notes</h1>
        <p className="lead">What is new in FlowZip, version by version. The app tells you when there is a new one.</p>

        <section className="coming" id="next">
          <header><h2>Coming next</h2><p>Not released yet</p></header>
          <div>
            {coming.map((n) => <List key={n.version ?? "next"} lines={n.lines} />)}
            <h3>Still being built</h3>
            <p className="small">This is the plan, and it may change.</p>
            <ul>{PLANNED.map(([name, text]) => <li key={name}><b>{name}:</b> {text}</li>)}</ul>
          </div>
        </section>

        {released.map((n, i) => (
          <section key={n.version} id={`v${n.version}`}>
            <header>
              <h2><a href={`#v${n.version}`}>{n.version}</a></h2>
              {n.date && <p><time dateTime={n.date.slice(0, 10)}>{day(n.date)}</time></p>}
              {i === 0 && <p className="latest">Latest</p>}
            </header>
            <div><List lines={n.lines} /></div>
          </section>
        ))}
        <p className="small">Every version’s files are <a href={`${REPO}/releases`}>on GitHub</a>.</p>
      </main>
      <Foot />
    </>
  );
}
