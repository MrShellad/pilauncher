import type { ReleaseDto } from "./types";
import type { OreTimelineEntry, OreTagTone } from "@ore-ui";

export function parseChangelogBullets(markdown: string): string[] {
  return markdown
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => line.replace(/^[-*•]\s+/, ""));
}

export function channelToTone(channel: string): OreTagTone {
  switch (channel) {
    case "stable":
      return "primary";
    case "beta":
      return "info";
    case "alpha":
      return "notice";
    default:
      return "neutral";
  }
}

export function releaseToTimelineEntry(
  rel: ReleaseDto,
  action?: React.ReactNode
): OreTimelineEntry {
  const totalDownloads = rel.artifacts.reduce((acc, a) => acc + (a.download_count || 0), 0);
  const platforms = Array.from(new Set(rel.artifacts.map((a) => a.os.toUpperCase()))).join(" / ");
  const meta =
    rel.artifacts.length > 0
      ? `包含 ${rel.artifacts.length} 个平台包体 (${platforms}) · 累计下载 ${totalDownloads.toLocaleString()}`
      : "里程碑记录（无独立二进制包体）";

  return {
    id: rel.id,
    date: (rel.published_at || rel.created_at).slice(0, 10),
    version: rel.version,
    title: rel.title,
    channel: rel.channel,
    tone: channelToTone(rel.channel),
    isLatest: rel.is_latest,
    bullets: parseChangelogBullets(rel.changelog_md),
    meta,
    action,
  };
}
