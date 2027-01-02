import type { MetadataRoute } from "next";
import { fetchPublicSiteServer } from "@/lib/api";
import { DEFAULT_LOCALE, SUPPORTED_LOCALES, localizePath } from "@/i18n/config";

export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  const { site } = await fetchPublicSiteServer(DEFAULT_LOCALE);
  const base = (site.canonical_url || "http://pilauncher.com/").replace(/\/$/, "");
  const now = new Date();

  const routes: Array<{
    path: string;
    changeFrequency: MetadataRoute.Sitemap[number]["changeFrequency"];
    priority: number;
  }> = [
    { path: "/", changeFrequency: "daily", priority: 1.0 },
    { path: "/download", changeFrequency: "daily", priority: 0.9 },
    { path: "/changelog", changeFrequency: "daily", priority: 0.85 },
    { path: "/privacy", changeFrequency: "monthly", priority: 0.6 },
    { path: "/ui-gallery", changeFrequency: "monthly", priority: 0.5 },
  ];

  return routes.flatMap((route) => {
    const languages: Record<string, string> = {};
    for (const loc of SUPPORTED_LOCALES) {
      languages[loc] = `${base}${localizePath(route.path, loc)}`;
    }
    return SUPPORTED_LOCALES.map((loc) => ({
      url: `${base}${localizePath(route.path, loc)}`,
      lastModified: now,
      changeFrequency: route.changeFrequency,
      priority: loc === DEFAULT_LOCALE ? route.priority : Number((route.priority * 0.9).toFixed(2)),
      alternates: { languages },
    }));
  });
}
