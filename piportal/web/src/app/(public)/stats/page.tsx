import type { Metadata } from "next";
import { fetchPublicSiteServer, fetchPublicStatsServer } from "@/lib/api";
import { PublicStatsView } from "@/components/public/PublicStatsView";

export const dynamic = "force-dynamic";

export async function generateMetadata(): Promise<Metadata> {
  const { site } = await fetchPublicSiteServer();
  return {
    title: `社区硬件与环境统计 — ${site.site_name}`,
    description: `查看 ${site.site_name} 匿名硬件调查统计：操作系统、显卡、内存、分辨率、Steam Deck 占比与 Java 版本分布。`,
  };
}

export default async function StatsPage() {
  const initial = await fetchPublicStatsServer();
  return <PublicStatsView initial={initial} />;
}
