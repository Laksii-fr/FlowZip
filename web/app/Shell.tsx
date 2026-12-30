import Link from "next/link";
import { GUIDES } from "./guides";
import { Mark } from "./icons";
import { REPO } from "./release";

export const EXTENSION = `${REPO}/blob/master/extension/README.md`;

export const Nav = () => (
  <header className="nav">
    <div className="wrap">
      <Link className="brand" href="/"><Mark />FlowZip</Link>
      <nav aria-label="Page"><Link href="/#player">Player</Link><Link href="/#try">ZIPs</Link><Link href="/#what">What it does</Link><Link href="/#questions">Questions</Link><a href={REPO}>GitHub</a></nav>
      <Link className="button" href="/#download">Download</Link>
    </div>
  </header>
);

const compare = GUIDES.filter((g) => g.name.startsWith("FlowZip or"));
const LINKS: [string, [string, string][]][] = [
  ["FlowZip", [["Player", "/#player"], ["ZIPs", "/#try"], ["What it does", "/#what"], ["Questions", "/#questions"], ["Download", "/#download"]]],
  ["Guides", GUIDES.filter((g) => !compare.includes(g)).map((g) => [g.name, `/${g.slug}`])],
  ["Compare", compare.map((g) => [g.name, `/${g.slug}`])],
  ["Project", [["Patch notes", "/patch-notes"], ["GitHub", REPO], ["Releases", `${REPO}/releases`], ["Browser extension", EXTENSION], ["Report a problem", `${REPO}/issues`], ["Code signing policy", `${REPO}#code-signing-policy`], ["Credits", `${REPO}/blob/master/ATTRIBUTION.md`], ["Privacy", "/privacy"]]],
];

export const Foot = () => (
  <footer className="foot">
    <div className="wrap">
      <div className="foot-links">
        {LINKS.map(([name, links]) => (
          <nav key={name} aria-label={name}><h2>{name}</h2><ul>{links.map(([text, to]) => <li key={to}><Link href={to}>{text}</Link></li>)}</ul></nav>
        ))}
      </div>
      <div className="foot-end"><p>Free software under the GNU GPL 3, without any warranty.</p><p>Product names and logos belong to their owners, who don’t make or endorse FlowZip.</p></div>
    </div>
  </footer>
);
