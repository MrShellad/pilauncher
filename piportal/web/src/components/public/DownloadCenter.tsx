"use client";

import React, { useMemo, useState } from "react";
import { Check, Copy, Download, ExternalLink, FileCode2, HardDrive, Terminal } from "lucide-react";
import { OreButton, OreCard, OreTabs, OreTag } from "@ore-ui";
import { PlatformIcon, getPlatformMeta, normalizePlatform } from "@/components/PlatformIcon";
import type { ReleaseDto } from "@/lib/types";
import { formatBytes } from "@/lib/api";
import { DEFAULT_LOCALE, type Locale } from "@/i18n/config";
import { getMessages } from "@/i18n/messages";

export function DownloadCenter({
  releases,
  locale = DEFAULT_LOCALE,
}: {
  releases: ReleaseDto[];
  locale?: Locale;
}) {
  const messages = getMessages(locale);
  const [osFilter, setOsFilter] = useState("all");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [copiedFlatpakCmd, setCopiedFlatpakCmd] = useState(false);

  const flatpakInstallCommand =
    "flatpak remote-add --user --if-not-exists pilauncher https://flatpak.pilauncher.com/pilauncher.flatpakrepo && flatpak install --user -y pilauncher com.pilauncher.PiLauncher";

  const copyFlatpakCmd = async () => {
    try {
      await navigator.clipboard.writeText(flatpakInstallCommand);
      setCopiedFlatpakCmd(true);
      setTimeout(() => setCopiedFlatpakCmd(false), 1800);
    } catch {
      // Clipboard may be unavailable in non-HTTPS contexts
    }
  };

  const osTabs = useMemo(
    () => [
      {
        id: "all",
        label: messages.download.allPlatformsTab,
        icon: <PlatformIcon os="universal" size={16} colored={false} />,
      },
      {
        id: "windows",
        label: "Windows",
        icon: <PlatformIcon os="windows" size={16} colored={false} />,
      },
      {
        id: "linux",
        label: "Linux / SteamOS",
        icon: <PlatformIcon os="linux" size={16} colored={false} />,
      },
      {
        id: "steam_deck",
        label: "Steam Deck",
        icon: <PlatformIcon os="steam_deck" size={16} colored={false} />,
      },
      {
        id: "macos",
        label: "macOS",
        icon: <PlatformIcon os="macos" size={16} colored={false} />,
      },
      {
        id: "android",
        label: "Android",
        icon: <PlatformIcon os="android" size={16} colored={false} />,
      },
    ],
    [messages.download.allPlatformsTab]
  );

  const copySha = async (id: string, sha: string) => {
    try {
      await navigator.clipboard.writeText(sha);
      setCopiedId(id);
      setTimeout(() => setCopiedId(null), 1800);
    } catch {
      // Clipboard may be unavailable in non-HTTPS contexts
    }
  };

  return (
    <div className="max-w-6xl mx-auto px-4 sm:px-6 py-6 sm:py-10 space-y-6 sm:space-y-8">
      <h1 className="text-2xl sm:text-4xl font-bold text-white">{messages.download.pageTitle}</h1>

      {/* White/Light Bedrock Segmented Control: 2x3 on mobile, 3x2 on tablet, 6x1 on desktop */}
      <OreTabs
        variant="segmented"
        items={osTabs}
        activeId={osFilter}
        onChange={setOsFilter}
        gridClassName="grid-cols-2 sm:grid-cols-3 lg:grid-cols-6"
      />

      {/* Self-Hosted Flatpak Custom Repository Config (.flatpakrepo) */}
      {(osFilter === "all" || osFilter === "linux" || osFilter === "steam_deck") && (
        <OreCard
          surface="panel"
          header={
            <>
              <div className="flex items-center gap-2 min-w-0">
                <PlatformIcon os="steam_deck" size={16} />
                <PlatformIcon os="linux" size={16} />
                <span className="truncate">{messages.download.flatpakRepoTitle}</span>
              </div>
              <OreTag tone="realms">FLATPAK REPO</OreTag>
            </>
          }
          className="space-y-4"
        >
          <p className="text-sm text-[#d0d1d4] leading-relaxed">
            {messages.download.flatpakRepoDesc}
          </p>

          <div className="ore-surface-sunken px-3.5 py-2.5 flex items-center gap-2.5 overflow-x-auto">
            <Terminal className="w-4 h-4 text-[#a0e081] shrink-0" />
            <code className="text-xs text-[#e6e8eb] font-mono whitespace-nowrap">
              {flatpakInstallCommand}
            </code>
          </div>

          <div className="flex flex-col sm:flex-row gap-3">
            <OreButton
              href="/pilauncher.flatpakrepo"
              variant="realms"
              size="md"
              className="sm:min-w-[230px]"
            >
              <FileCode2 className="w-4 h-4 shrink-0" />
              {messages.download.flatpakRepoDownload}
            </OreButton>
            <OreButton
              type="button"
              variant="secondary"
              size="md"
              onClick={copyFlatpakCmd}
              className="sm:min-w-[190px]"
            >
              {copiedFlatpakCmd ? (
                <Check className="w-4 h-4 shrink-0 text-[#2a641c]" />
              ) : (
                <Copy className="w-4 h-4 shrink-0" />
              )}
              {copiedFlatpakCmd
                ? messages.download.flatpakRepoCopied
                : messages.download.flatpakRepoCopyCmd}
            </OreButton>
          </div>
        </OreCard>
      )}

      {releases.length === 0 ? (
        <OreCard surface="raised" className="text-center py-12 text-[#b1b2b5]">
          {messages.download.emptyReleases}
        </OreCard>
      ) : (
        <div className="space-y-6">
          {releases.map((rel) => {
            const artifacts = rel.artifacts.filter((a) => {
              if (osFilter === "all") return true;
              const norm = normalizePlatform(a.os);
              if (osFilter === "steam_deck") {
                return (
                  norm === "steam_deck" ||
                  (norm === "linux" && a.package_format.toLowerCase().includes("flatpak"))
                );
              }
              if (osFilter === "linux") return norm === "linux" || norm === "steam_deck";
              return norm === osFilter;
            });
            return (
              <OreCard key={rel.id} surface="panel" className="space-y-5">
                <div className="flex flex-wrap items-start justify-between gap-4 border-b-2 border-[#1e1e1f] pb-4">
                  <div className="space-y-1.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <h2 className="text-xl text-white font-semibold">{rel.title}</h2>
                      <OreTag
                        tone={
                          rel.channel === "stable"
                            ? "primary"
                            : rel.channel === "beta"
                              ? "info"
                              : "notice"
                        }
                      >
                        v{rel.version} · {rel.channel}
                      </OreTag>
                      {rel.is_latest && <OreTag tone="realms">LATEST</OreTag>}
                    </div>
                    <div className="text-xs text-[#b1b2b5] font-mono">
                      {messages.download.publishedAt((rel.published_at || rel.created_at).slice(0, 10))}
                    </div>
                  </div>
                </div>

                {rel.changelog_md && (
                  <div className="ore-surface-sunken p-4 text-sm text-[#d0d1d4] whitespace-pre-line leading-relaxed">
                    {rel.changelog_md}
                  </div>
                )}

                {artifacts.length === 0 ? (
                  <div className="text-xs text-[#b1b2b5]">
                    {messages.download.noMatchingArtifacts}
                  </div>
                ) : (
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                    {artifacts.map((art) => (
                      <OreCard
                        key={art.id}
                        surface="raised"
                        className="flex flex-col justify-between gap-4"
                      >
                        <div className="space-y-2">
                          <div className="flex items-center justify-between gap-2">
                            <div className="flex items-center gap-2">
                              <span
                                className="inline-flex items-center justify-center w-7 h-7 bg-[#1e1e1f] border-2 border-[#313233] shrink-0"
                                title={getPlatformMeta(art.os).label}
                              >
                                <PlatformIcon os={art.os} size={16} />
                              </span>
                              <OreTag tone="neutral">
                                {getPlatformMeta(art.os).shortLabel} / {art.arch}
                              </OreTag>
                              <OreTag tone="info">{art.package_format}</OreTag>
                            </div>
                            <span className="text-xs text-[#b1b2b5] flex items-center gap-1">
                              {art.source_type === "upload" ? (
                                <>
                                  <HardDrive className="w-3.5 h-3.5" />{" "}
                                  {messages.download.hostedSource}
                                </>
                              ) : (
                                <>
                                  <ExternalLink className="w-3.5 h-3.5" />{" "}
                                  {messages.download.externalSource}
                                </>
                              )}
                            </span>
                          </div>

                          <div className="text-sm text-white font-mono break-all">
                            {art.file_name}
                          </div>

                          <div className="flex items-center justify-between text-xs text-[#b1b2b5]">
                            <span>
                              {messages.download.fileSize}:{" "}
                              {formatBytes(art.file_size, messages.download.unknownSize)}
                            </span>
                            <span>
                              {messages.download.downloadCount}:{" "}
                              {art.download_count.toLocaleString(locale)}
                            </span>
                          </div>

                          {art.sha256 && (
                            <div className="flex items-center gap-2 pt-1">
                              <code className="text-[11px] bg-[#1e1e1f] px-2 py-1 text-[#b1b2b5] truncate flex-1">
                                SHA256: {art.sha256}
                              </code>
                              <button
                                type="button"
                                onClick={() => copySha(art.id, art.sha256)}
                                className="ore-focus-ring px-2 py-1 text-xs bg-[#242425] border-2 border-[#1e1e1f] text-[#d0d1d4] hover:text-white cursor-pointer"
                              >
                                {copiedId === art.id ? (
                                  <Check className="w-3.5 h-3.5 text-[#6cc349]" />
                                ) : (
                                  <Copy className="w-3.5 h-3.5" />
                                )}
                              </button>
                            </div>
                          )}
                        </div>

                        <div className="space-y-2">
                          <OreButton
                            href={`/dl/${art.id}`}
                            fullWidth
                            variant={art.is_recommended ? "primary" : "neutral"}
                          >
                            <Download className="w-4 h-4" />
                            {messages.download.downloadArtifact}
                          </OreButton>
                          {art.mirrors.filter((m) => m.enabled).length > 0 && (
                            <div className="flex flex-wrap gap-2 pt-0.5">
                              {art.mirrors
                                .filter((m) => m.enabled)
                                .map((mirror) => (
                                  <OreButton
                                    key={mirror.id}
                                    href={`/dl/${art.id}?mirror=${encodeURIComponent(mirror.id)}`}
                                    size="sm"
                                    variant="secondary"
                                    className="flex-1 min-w-[120px]"
                                  >
                                    <ExternalLink className="w-3.5 h-3.5 shrink-0" />
                                    <span className="truncate">{mirror.label}</span>
                                  </OreButton>
                                ))}
                            </div>
                          )}
                        </div>
                      </OreCard>
                    ))}
                  </div>
                )}
              </OreCard>
            );
          })}
        </div>
      )}
    </div>
  );
}
