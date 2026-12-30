import type { MetadataRoute } from "next";
import { fetchPublicSiteServer } from "@/lib/api";

export default async function robots(): Promise<MetadataRoute.Robots> {
  const { site } = await fetchPublicSiteServer();
  const base = (site.canonical_url || "https://pilauncher.example.org").replace(/\/$/, "");
  return {
    rules: [
      {
        userAgent: "*",
        allow: ["/", "/download", "/changelog", "/stats", "/ui-gallery"],
        disallow: ["/admin", "/api/admin"],
      },
    ],
    sitemap: `${base}/sitemap.xml`,
  };
}
