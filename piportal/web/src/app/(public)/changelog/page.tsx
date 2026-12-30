import type { Metadata } from "next";
import { fetchPublicReleasesServer, fetchPublicSiteServer } from "@/lib/api";
import { ChangelogTimelineView } from "@/components/public/ChangelogTimelineView";

export const dynamic = "force-dynamic";

export async function generateMetadata(): Promise<Metadata> {
  const { site } = await fetchPublicSiteServer();
  return {
    title: `更新日志时间轴 — ${site.site_name}`,
    description: `查看 ${site.site_name} 完整版本发布时间轴、更新内容与各平台下载包体。`,
  };
}

export default async function ChangelogPage() {
  const releases = await fetchPublicReleasesServer();
  return <ChangelogTimelineView releases={releases} />;
}
