import type { Metadata } from "next";
import { fetchPublicReleasesServer, fetchPublicSiteServer } from "@/lib/api";
import { DownloadCenter } from "@/components/public/DownloadCenter";

export const dynamic = "force-dynamic";

export async function generateMetadata(): Promise<Metadata> {
  const { site } = await fetchPublicSiteServer();
  return {
    title: `下载中心 — ${site.site_name}`,
    description: `下载最新版 ${site.site_name}（Windows、Linux、Steam Deck、macOS、Android），提供 SHA-256 校验与完整更新日志。`,
  };
}

export default async function DownloadPage() {
  const releases = await fetchPublicReleasesServer();
  return <DownloadCenter releases={releases} />;
}
