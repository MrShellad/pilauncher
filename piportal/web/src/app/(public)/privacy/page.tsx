import type { Metadata } from "next";
import { fetchPublicSiteServer } from "@/lib/api";
import { buildSocialMetadata } from "@/lib/seo";
import { getRequestLocale } from "@/i18n/server";
import { getPrivacyContent } from "@/i18n/privacy";
import { PrivacyPolicyView } from "@/components/public/PrivacyPolicyView";

export const dynamic = "force-dynamic";

export async function generateMetadata(): Promise<Metadata> {
  const locale = await getRequestLocale();
  const content = getPrivacyContent(locale);
  const { site, latest_release } = await fetchPublicSiteServer(locale);
  return buildSocialMetadata({
    site,
    latestRelease: latest_release,
    page: "privacy",
    path: "/privacy",
    locale,
    title: content.metaTitle(site.site_name),
    description: content.metaDescription(site.site_name),
  });
}

export default async function PrivacyPage() {
  const locale = await getRequestLocale();
  const { site } = await fetchPublicSiteServer(locale);
  return (
    <PrivacyPolicyView
      siteName={site.site_name}
      githubUrl={site.github_url}
      licenseName={site.license_name}
      locale={locale}
    />
  );
}
