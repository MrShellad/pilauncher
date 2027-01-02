import type { Metadata } from "next";
import { headers } from "next/headers";
import {
  DEFAULT_LOCALE,
  LOCALE_META,
  SUPPORTED_LOCALES,
  localizePath,
  type Locale,
} from "@/i18n/config";
import type { ReleaseDto, SiteConfig } from "./types";

export type SocialPageKey = "home" | "download" | "changelog" | "privacy";

function parseSafeOrigin(raw?: string | null): URL | null {
  if (!raw) return null;
  try {
    const parsed = new URL(raw.trim());
    if (parsed.protocol === "http:" || parsed.protocol === "https:") {
      return new URL(parsed.origin);
    }
  } catch {
    return null;
  }
  return null;
}

/**
 * Resolves the canonical origin used for absolute Open Graph / Twitter Card / hreflang URLs.
 */
export async function resolveSiteOrigin(canonicalUrl?: string | null): Promise<URL> {
  const fromCanonical = parseSafeOrigin(canonicalUrl);
  if (fromCanonical && !fromCanonical.hostname.endsWith(".example.org")) {
    return fromCanonical;
  }

  try {
    const h = await headers();
    const host = h.get("x-forwarded-host") || h.get("host");
    const proto = h.get("x-forwarded-proto") || "http";
    if (host) {
      const fromReq = parseSafeOrigin(`${proto}://${host}`);
      if (fromReq) return fromReq;
    }
  } catch {
    // Fallback when called outside request context
  }

  return fromCanonical || new URL("http://localhost:3000");
}

/**
 * Resolves the effective social share image path:
 * - Uses custom admin-configured OG image for default home when explicitly set.
 * - Otherwise serves the dynamic 1200x630 branded OreUI share card at `/api/og`.
 */
export function resolveShareImagePath(
  site: SiteConfig,
  page: SocialPageKey,
  version?: string | null,
  locale: Locale = DEFAULT_LOCALE
): string {
  const raw = (site.og_image_url || "").trim();
  const isCustomUploaded =
    raw.length > 0 &&
    raw !== "/og-cover.png" &&
    raw !== "/api/og" &&
    !raw.startsWith("/api/og?");

  if (isCustomUploaded && page === "home" && locale === DEFAULT_LOCALE) {
    return raw;
  }

  const params = new URLSearchParams();
  if (page !== "home") params.set("page", page);
  if (locale !== DEFAULT_LOCALE) params.set("lang", locale);
  if (version) params.set("v", version);
  const qs = params.toString();
  return qs ? `/api/og?${qs}` : "/api/og";
}

export async function buildSocialMetadata({
  site,
  latestRelease,
  page,
  path,
  locale = DEFAULT_LOCALE,
  title,
  description,
}: {
  site: SiteConfig;
  latestRelease?: ReleaseDto | null;
  page: SocialPageKey;
  path: string;
  locale?: Locale;
  title?: string;
  description?: string;
}): Promise<Metadata> {
  const origin = await resolveSiteOrigin(site.canonical_url);
  const resolvedTitle = title || site.seo_title || site.site_name;
  const resolvedDescription = description || site.seo_description || site.tagline;
  const shareImagePath = resolveShareImagePath(site, page, latestRelease?.version, locale);
  const absoluteImageUrl = new URL(shareImagePath, origin).toString();
  const localizedPagePath = localizePath(path, locale);
  const canonicalPageUrl = new URL(localizedPagePath, origin).toString();
  const imageAlt = resolvedTitle.includes(site.site_name)
    ? resolvedTitle
    : `${site.site_name} — ${resolvedTitle}`;

  const languages: Record<string, string> = {};
  for (const loc of SUPPORTED_LOCALES) {
    languages[loc] = new URL(localizePath(path, loc), origin).toString();
  }
  languages["x-default"] = new URL(localizePath(path, DEFAULT_LOCALE), origin).toString();

  const alternateLocale = SUPPORTED_LOCALES.filter((l) => l !== locale).map(
    (l) => LOCALE_META[l].ogLocale
  );

  return {
    metadataBase: origin,
    title: resolvedTitle,
    description: resolvedDescription,
    keywords: site.seo_keywords
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean),
    alternates: {
      canonical: canonicalPageUrl,
      languages,
    },
    openGraph: {
      type: "website",
      locale: LOCALE_META[locale].ogLocale,
      alternateLocale,
      siteName: site.site_name,
      url: canonicalPageUrl,
      title: resolvedTitle,
      description: resolvedDescription,
      images: [
        {
          url: absoluteImageUrl,
          width: 1200,
          height: 630,
          alt: imageAlt,
          type: "image/png",
        },
      ],
    },
    twitter: {
      card: "summary_large_image",
      title: resolvedTitle,
      description: resolvedDescription,
      images: [absoluteImageUrl],
    },
  };
}
