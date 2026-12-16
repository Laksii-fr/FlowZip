import type { MetadataRoute } from "next";
import { SITE } from "./site";

// /download only leads to files on GitHub.
export default function robots(): MetadataRoute.Robots {
  return { rules: { userAgent: "*", allow: "/", disallow: "/download/" }, sitemap: `${SITE}/sitemap.xml`, host: SITE };
}
