import type { ReleaseDto } from "./types";
import type { OreTimelineEntry, OreTagTone } from "@ore-ui";
import type { Locale } from "@/i18n/config";
import { getMessages } from "@/i18n/messages";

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
  action?: React.ReactNode,
  locale: Locale = "zh-CN"
): OreTimelineEntry {
  const messages = getMessages(locale);
  const totalDownloads = rel.artifacts.reduce((acc, a) => acc + (a.download_count || 0), 0);
  const platforms = Array.from(new Set(rel.artifacts.map((a) => a.os.toUpperCase()))).join(" / ");
  const meta =
    rel.artifacts.length > 0
      ? messages.changelog.timelineMeta(
          rel.artifacts.length,
          platforms,
          totalDownloads.toLocaleString(locale)
        )
      : messages.changelog.timelineMilestoneOnly;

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
