import type { Metadata } from "next";
import type { ReactNode } from "react";
import { type Notes, patchNotes } from "../changelog";
import { type Area, COMING } from "../coming";
import { REPO } from "../release";
import { Foot, Nav } from "../Shell";
import "./patch-notes.css";

export const metadata: Metadata = {
  title: "Patch notes",
  description: "What is new in each version of FlowZip, from the next one back to the first.",
  alternates: { canonical: "/patch-notes" },
};
export const revalidate = 300;

/** The little Markdown the notes have. */
const said = (text: string): ReactNode[] => text.split(/(\*\*[^*]+\*\*|\*[^*]+\*|`[^`]+`|\[[^\]]+\]\([^)]+\))/).map((s, i) => {
  if (i % 2 === 0) return s;
  const link = /^\[(.+)\]\((.+)\)$/.exec(s);
  if (link) return <a key={i} href={link[2]}>{link[1]}</a>;
  if (s.startsWith("**")) return <b key={i}>{s.slice(2, -2)}</b>;
  return s.startsWith("`") ? <code key={i}>{s.slice(1, -1)}</code> : <i key={i}>{s.slice(1, -1)}</i>;
});

const day = (date: string) => new Date(date).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
/** A note's first sentence says what it is about, and stands out. */
const List = ({ lines }: Pick<Notes, "lines">) => (
  <ul>{lines.map((l) => {
    const end = l.search(/[.:;] /) + 1 || l.length;
    return <li key={l}><span className="first">{said(l.slice(0, end))}</span>{said(l.slice(end))}</li>;
  })}</ul>
);

const Areas = ({ areas }: { areas: Area[] }) => areas.map(({ name, features }) => (
  <div className="area" key={name}>
    <h4>{name}</h4>
    <dl>{features.map(([what, text]) => <div key={what}><dt>{what}</dt><dd>{text}</dd></div>)}</dl>
  </div>
));

/** The next version, until it is out. */
const Next = () => (
  <section className="next" id="next" aria-labelledby="next-name">
    <div className="wrap">
      <header>
        <p className="tag">Coming next, not released yet</p>
        <h2 id="next-name"><span className="number">{COMING.version.replace(/\.0$/, "")}</span> <span className="headline">{COMING.headline}</span></h2>
        <p className="summary">{COMING.summary}</p>
      </header>
      <div className="part"><h3>Done</h3><p>Finished, and in the next version.</p></div>
      <Areas areas={COMING.done} />
    </div>
    {COMING.building.length > 0 && (
      <div className="building">
        <div className="wrap">
          <div className="part"><h3>Still being built</h3><p>This is the plan. Some of it may change or come later.</p></div>
          <Areas areas={COMING.building} />
        </div>
      </div>
    )}
  </section>
);

export default async function PatchNotes() {
  const { coming, released } = await patchNotes();
  const isOut = released.some((n) => n.version!.localeCompare(COMING.version, "en", { numeric: true }) >= 0);
  return (
    <>
      <Nav />
      <main className="notes">
        <div className="wrap head-of-notes">
          <h1>Patch notes</h1>
          <p className="lead">What is new in FlowZip, version by version. The app tells you when there is a new one.</p>
        </div>

        {!isOut && <Next />}

        <div className="wrap versions">
          {isOut && coming.length > 0 && (
            <section id="next">
              <header><h2>Coming next</h2><p>Not released yet</p></header>
              <div>{coming.map((n) => <List key={n.version ?? "next"} lines={n.lines} />)}</div>
            </section>
          )}
          <div className="released">
            <h2>Released</h2>
            <nav aria-label="Versions">{released.map((n) => <a key={n.version} href={`#v${n.version}`}>{n.version}</a>)}</nav>
          </div>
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
        </div>
      </main>
      <Foot />
    </>
  );
}
