import type { Metadata } from "next";
import { fetchPublicReleasesServer, fetchPublicSiteServer } from "@/lib/api";
import { HomeShowcase } from "@/components/public/HomeShowcase";

export const dynamic = "force-dynamic";

export async function generateMetadata(): Promise<Metadata> {
  const { site } = await fetchPublicSiteServer();
  return {
    title: site.seo_title,
    description: site.seo_description,
    keywords: site.seo_keywords.split(",").map((s) => s.trim()).filter(Boolean),
    alternates: site.canonical_url ? { canonical: site.canonical_url } : undefined,
    openGraph: {
      title: site.seo_title,
      description: site.seo_description,
      images: site.og_image_url ? [site.og_image_url] : undefined,
      type: "website",
    },
    twitter: {
      card: "summary_large_image",
      title: site.seo_title,
      description: site.seo_description,
    },
  };
}

export default async function HomePage() {
  const [data, releases] = await Promise.all([
    fetchPublicSiteServer(),
    fetchPublicReleasesServer(),
  ]);
  const { site, latest_release } = data;

  const softwareJsonLd = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: site.site_name,
    applicationCategory: "GameApplication",
    operatingSystem: "Windows, Linux, macOS, Android",
    softwareVersion: latest_release?.version || "0.1.0-alpha.1",
    license: "https://www.gnu.org/licenses/gpl-3.0.en.html",
    description: site.seo_description,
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
      <HomeShowcase data={data} releases={releases} />
    </>
  );
}
