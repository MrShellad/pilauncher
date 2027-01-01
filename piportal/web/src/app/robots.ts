import type { MetadataRoute } from "next";
import { fetchPublicSiteServer } from "@/lib/api";

export default async function robots(): Promise<MetadataRoute.Robots> {
  const { site } = await fetchPublicSiteServer();
  const base = (site.canonical_url || "http://pilauncher.com/").replace(/\/$/, "");
  return {
    rules: [
      {
        userAgent: "*",
        allow: ["/", "/download", "/changelog", "/stats", "/ui-gallery"],
      },
    ],
    sitemap: `${base}/sitemap.xml`,
  };
}
