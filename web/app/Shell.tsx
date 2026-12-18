import Link from "next/link";
import { DownloadButton } from "./DownloadButton";
import { GUIDES } from "./guides";
import { Mark } from "./icons";
import { REPO } from "./release";

/** The upper edge of every page but the first, which has its own. */
export const Top = () => (
  <header className="top">
    <div className="wrap">
      <Link className="brand" href="/"><Mark />FlowZip</Link>
      <nav aria-label="Page"><Link href="/#try">Try it</Link><Link href="/#apps">Apps</Link><Link href="/#questions">Questions</Link><a href={REPO}>GitHub</a></nav>
      <DownloadButton short />
    </div>
  </header>
);

export const Foot = () => (
  <footer className="foot">
    <div className="wrap">
      <nav aria-label="Guides"><h2>Guides</h2><ul>{GUIDES.map((g) => <li key={g.slug}><Link href={`/${g.slug}`}>{g.name}</Link></li>)}</ul></nav>
      <nav aria-label="More">
        <h2>FlowZip</h2>
        <ul>
          <li><a href={`${REPO}/releases`}>Releases</a></li>
          <li><a href={`${REPO}/blob/master/extension/README.md`}>Browser extension</a></li>
          <li><a href={`${REPO}/issues`}>Report a problem</a></li>
          <li><Link href="/privacy">Privacy</Link></li>
          <li><a href={`${REPO}#code-signing-policy`}>Code signing policy</a></li>
          <li><a href={`${REPO}/blob/master/ATTRIBUTION.md`}>Credits</a></li>
        </ul>
      </nav>
      <div><Link className="brand" href="/"><Mark />FlowZip</Link><p>Free software under the GNU GPL 3, without any warranty. Product names and logos belong to their owners, who don’t make or endorse FlowZip.</p></div>
    </div>
  </footer>
);
