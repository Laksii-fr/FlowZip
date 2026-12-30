import type { MetadataRoute } from "next";
import { GUIDES } from "./guides";
import { SITE } from "./site";

export default function sitemap(): MetadataRoute.Sitemap {
  const built = new Date();
  return [
    { url: SITE, lastModified: built, priority: 1 },
    ...GUIDES.map((g) => ({ url: `${SITE}/${g.slug}`, lastModified: built, priority: 0.8 })),
    { url: `${SITE}/patch-notes`, lastModified: built, priority: 0.5 },
    { url: `${SITE}/privacy`, priority: 0.2 },
  ];
}
