import type { Metadata } from "next";
import { fetchPublicReleasesServer, fetchPublicSiteServer } from "@/lib/api";
import { buildSocialMetadata } from "@/lib/seo";
import { getRequestLocale } from "@/i18n/server";
import { getMessages } from "@/i18n/messages";
import { ChangelogTimelineView } from "@/components/public/ChangelogTimelineView";

export const dynamic = "force-dynamic";

export async function generateMetadata(): Promise<Metadata> {
  const locale = await getRequestLocale();
  const messages = getMessages(locale);
  const { site, latest_release } = await fetchPublicSiteServer(locale);
  return buildSocialMetadata({
    site,
    latestRelease: latest_release,
    page: "changelog",
    path: "/changelog",
    locale,
    title: messages.changelog.metaTitle(site.site_name),
    description: messages.changelog.metaDescription(site.site_name),
  });
}

export default async function ChangelogPage() {
  const locale = await getRequestLocale();
  const releases = await fetchPublicReleasesServer(locale);
  return <ChangelogTimelineView releases={releases} locale={locale} />;
}
