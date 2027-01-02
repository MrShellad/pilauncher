import type { Metadata } from "next";
import { headers } from "next/headers";
import { fetchPublicReleasesServer, fetchPublicSiteServer } from "@/lib/api";
import { detectOsFromUserAgent } from "@/lib/platform";
import { buildSocialMetadata, resolveShareImagePath, resolveSiteOrigin } from "@/lib/seo";
import { getRequestLocale } from "@/i18n/server";
import { HomeShowcase } from "@/components/public/HomeShowcase";

export const dynamic = "force-dynamic";

export async function generateMetadata(): Promise<Metadata> {
  const locale = await getRequestLocale();
  const { site, latest_release } = await fetchPublicSiteServer(locale);
  return buildSocialMetadata({
    site,
    latestRelease: latest_release,
    page: "home",
    path: "/",
    locale,
  });
}

export default async function HomePage() {
  const locale = await getRequestLocale();
  const [data, releases, reqHeaders] = await Promise.all([
    fetchPublicSiteServer(locale),
    fetchPublicReleasesServer(locale),
    headers(),
  ]);
  const initialOs = detectOsFromUserAgent(reqHeaders.get("user-agent"));
  const { site, latest_release } = data;
  const origin = await resolveSiteOrigin(site.canonical_url);
  const shareImageUrl = new URL(
    resolveShareImagePath(site, "home", latest_release?.version, locale),
    origin
  ).toString();

  const softwareJsonLd = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: site.site_name,
    applicationCategory: "GameApplication",
    operatingSystem: "Windows, Linux, macOS, Android",
    softwareVersion: latest_release?.version || "0.1.0-alpha.1",
    license: "https://www.gnu.org/licenses/gpl-3.0.en.html",
    description: site.seo_description,
    image: shareImageUrl,
    inLanguage: locale,
    offers: {
      "@type": "Offer",
      price: "0",
      priceCurrency: "USD",
    },
  };

  const faqJsonLd =
    site.faqs.length > 0
      ? {
          "@context": "https://schema.org",
          "@type": "FAQPage",
          inLanguage: locale,
          mainEntity: site.faqs.map((f) => ({
            "@type": "Question",
            name: f.question,
            acceptedAnswer: {
              "@type": "Answer",
              text: f.answer,
            },
          })),
        }
      : null;

  return (
    <>
      <meta itemProp="name" content={site.seo_title || site.site_name} />
      <meta itemProp="description" content={site.seo_description || site.tagline} />
      <meta itemProp="image" content={shareImageUrl} />
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(softwareJsonLd) }}
      />
      {faqJsonLd && (
        <script
          type="application/ld+json"
          dangerouslySetInnerHTML={{ __html: JSON.stringify(faqJsonLd) }}
        />
      )}
      <HomeShowcase data={data} releases={releases} initialOs={initialOs} locale={locale} />
    </>
  );
}
