import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { DownloadButton, DownloadNote } from "../DownloadButton";
import { GUIDES } from "../guides";
import { latestRelease } from "../release";
import { Foot, Top } from "../Shell";
import { Data, questions, SITE, software } from "../site";
import "./guide.css";

type Props = { params: Promise<{ guide: string }> };

export const dynamicParams = false;
export const generateStaticParams = () => GUIDES.map((g) => ({ guide: g.slug }));
const find = async (props: Props) => { const { guide } = await props.params; return GUIDES.find((g) => g.slug === guide); };

export async function generateMetadata(props: Props): Promise<Metadata> {
  const g = await find(props);
  if (!g) return {};
  const { title, description } = g, url = `/${g.slug}`;
  return { title, description, alternates: { canonical: url }, openGraph: { title, description, url, siteName: "FlowZip", type: "article", images: "/opengraph-image.png" } };
}

export default async function Page(props: Props) {
  const g = await find(props);
  if (!g) notFound();
  const { version } = await latestRelease(), url = `${SITE}/${g.slug}`;
  return (
    <>
      <Top />
      <main className="wrap guide">
        <Data of={{ "@graph": [
          { "@type": "WebPage", "@id": url, url, name: g.title, description: g.description, inLanguage: "en", about: { "@id": `${SITE}/#app` } },
          { "@type": "BreadcrumbList", itemListElement: [{ "@type": "ListItem", position: 1, name: "FlowZip", item: SITE }, { "@type": "ListItem", position: 2, name: g.name, item: url }] },
          software(version),
          questions(g.asked),
        ] }} />
        <p className="crumb"><Link href="/">FlowZip</Link> / {g.name}</p>
        <h1>{g.h1}</h1>
        <p className="lead">{g.lead}</p>
        <div className="actions"><DownloadButton /><Link className="button large" href="/#try">Try it here first</Link></div>
        {g.parts.map((part) => (
          <section key={part.h}>
            <h2>{part.h}</h2>
            {part.table && (
              <div className="scroll" tabIndex={0} role="region" aria-label={part.h}>
                <table>
                  <thead><tr>{part.table.head.map((h, i) => (i ? <th key={h} scope="col">{h}</th> : <td key="first" />))}</tr></thead>
                  <tbody>{part.table.rows.map(([name, ...cells]) => <tr key={name}><th scope="row">{name}</th>{cells.map((c, i) => <td key={i}>{c}</td>)}</tr>)}</tbody>
                </table>
              </div>
            )}
            {part.steps && <ol>{part.steps.map((s) => <li key={s}>{s}</li>)}</ol>}
            {part.list && <dl>{part.list.map(([name, text]) => <div key={name}><dt>{name}</dt><dd>{text}</dd></div>)}</dl>}
            {part.p?.map((p) => <p key={p}>{p}</p>)}
          </section>
        ))}
        <section className="asked"><h2>Questions</h2>{g.asked.map(([q, a]) => <div key={q}><h3>{q}</h3><p>{a}</p></div>)}</section>
        <section className="others"><h2>More guides</h2><ul>{GUIDES.filter((o) => o !== g).map((o) => <li key={o.slug}><Link href={`/${o.slug}`}>{o.name}</Link></li>)}</ul></section>
      </main>
      <Foot />
      <DownloadNote />
    </>
  );
}
