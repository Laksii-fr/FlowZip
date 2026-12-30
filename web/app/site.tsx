import { REPO } from "./release";

const host = process.env.VERCEL_PROJECT_PRODUCTION_URL;
export const SITE = host ? `https://${host}` : "http://localhost:3000";

/** What search engines are told besides the page itself (schema.org). */
export const Data = ({ of }: { of: object }) => (
  <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify({ "@context": "https://schema.org", ...of }).replace(/</g, "\\u003c") }} />
);

export const questions = (all: readonly (readonly string[])[]) => ({
  "@type": "FAQPage",
  mainEntity: all.map(([q, a]) => ({ "@type": "Question", name: q, acceptedAnswer: { "@type": "Answer", text: a } })),
});

export const software = (version: string | null) => ({
  "@type": "SoftwareApplication",
  "@id": `${SITE}/#app`,
  name: "FlowZip",
  description: "A free, open source app that downloads files, videos and torrents, opens and makes archives (ZIP, RAR, 7z), and installs other programs.",
  applicationCategory: "UtilitiesApplication",
  operatingSystem: "Windows 10, Windows 11, macOS 11 or later, Linux",
  ...(version && { softwareVersion: version }),
  offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
  isAccessibleForFree: true,
  license: "https://www.gnu.org/licenses/gpl-3.0.html",
  url: SITE,
  downloadUrl: `${SITE}/#download`,
  image: `${SITE}/opengraph-image.png`,
  sameAs: [REPO],
  featureList: ["Download manager", "Opens ZIP, RAR, 7z and tar archives", "Creates ZIP and 7z files with AES-256 passwords", "Extracts ZIPs while they download", "Torrent client", "Plays videos and music, also while they download", "Scheduled downloads", "RSS and Atom feeds", "Downloads videos from web pages", "Installs and updates other apps", "Browser extension"],
});
