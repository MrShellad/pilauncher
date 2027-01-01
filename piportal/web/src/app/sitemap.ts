import type { MetadataRoute } from "next";
import { fetchPublicSiteServer } from "@/lib/api";

export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  const { site } = await fetchPublicSiteServer();
  const base = (site.canonical_url || "http://pilauncher.com/").replace(/\/$/, "");
  const now = new Date();
  return [
    { url: `${base}/`, lastModified: now, changeFrequency: "daily", priority: 1.0 },
    { url: `${base}/download`, lastModified: now, changeFrequency: "daily", priority: 0.9 },
    { url: `${base}/changelog`, lastModified: now, changeFrequency: "daily", priority: 0.85 },
    { url: `${base}/ui-gallery`, lastModified: now, changeFrequency: "monthly", priority: 0.5 },
  ];
}
