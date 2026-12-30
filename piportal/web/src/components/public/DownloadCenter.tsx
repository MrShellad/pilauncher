"use client";

import React, { useMemo, useState } from "react";
import { Check, Copy, Download, ExternalLink, HardDrive } from "lucide-react";
import { MaskReveal, OreButton, OreCard, OreTabs, OreTag, StaggerItem } from "@ore-ui";
import type { ReleaseDto } from "@/lib/types";
import { formatBytes } from "@/lib/api";

const OS_TABS = [
  { id: "all", label: "全部平台" },
  { id: "windows", label: "Windows" },
  { id: "linux", label: "Linux / SteamOS" },
  { id: "macos", label: "macOS" },
  { id: "android", label: "Android" },
];

export function DownloadCenter({ releases }: { releases: ReleaseDto[] }) {
  const [osFilter, setOsFilter] = useState("all");
  const [channelFilter, setChannelFilter] = useState("all");
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const filtered = useMemo(() => {
    return releases.filter((r) =>
      channelFilter === "all" ? true : r.channel === channelFilter
    );
  }, [releases, channelFilter]);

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
    <div className="max-w-6xl mx-auto px-4 sm:px-6 py-10 space-y-8">
      <MaskReveal immediate>
        <div className="space-y-3">
          <OreTag tone="primary">DOWNLOADS</OreTag>
          <h1 className="text-3xl sm:text-4xl font-bold text-white">下载中心与版本归档</h1>
          <p className="text-sm text-[#d0d1d4] max-w-2xl">
            支持官方直传托管包体与外部镜像链接双模式，所有下载均附带 SHA-256 校验值与平台架构标识。
          </p>
        </div>
      </MaskReveal>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 items-end">
        <div className="lg:col-span-7">
          <OreTabs items={OS_TABS} activeId={osFilter} onChange={setOsFilter} equalWidth />
        </div>
        <div className="lg:col-span-5">
          <OreTabs
            variant="segmented"
            equalWidth
            items={[
              { id: "all", label: "全部渠道" },
              { id: "stable", label: "Stable" },
              { id: "beta", label: "Beta" },
              { id: "alpha", label: "Alpha" },
            ]}
            activeId={channelFilter}
            onChange={setChannelFilter}
          />
        </div>
      </div>

      {filtered.length === 0 ? (
        <OreCard surface="raised" className="text-center py-12 text-[#b1b2b5]">
          当前筛选条件下暂无已发布的版本。
        </OreCard>
      ) : (
        <div className="space-y-6">
          {filtered.map((rel, idx) => {
            const artifacts = rel.artifacts.filter((a) =>
              osFilter === "all" ? true : a.os.toLowerCase() === osFilter
            );
            return (
              <StaggerItem key={rel.id} index={idx}>
                <OreCard surface="panel" className="space-y-5">
                  <div className="flex flex-wrap items-start justify-between gap-4 border-b-2 border-[#1e1e1f] pb-4">
                    <div className="space-y-1.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <h2 className="text-xl text-white font-semibold">{rel.title}</h2>
                        <OreTag tone={rel.channel === "stable" ? "primary" : rel.channel === "beta" ? "info" : "notice"}>
                          v{rel.version} · {rel.channel}
                        </OreTag>
                        {rel.is_latest && <OreTag tone="realms">LATEST</OreTag>}
                      </div>
                      <div className="text-xs text-[#b1b2b5] font-mono">
                        发布时间：{(rel.published_at || rel.created_at).slice(0, 10)}
                      </div>
                    </div>
                  </div>

                  {rel.changelog_md && (
                    <div className="ore-surface-sunken p-4 text-sm text-[#d0d1d4] whitespace-pre-line leading-relaxed">
                      {rel.changelog_md}
                    </div>
                  )}

                  {artifacts.length === 0 ? (
                    <div className="text-xs text-[#b1b2b5]">该版本暂无匹配当前 OS 筛选的包体。</div>
                  ) : (
                    <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                      {artifacts.map((art) => (
                        <OreCard
                          key={art.id}
                          surface="raised"
                          spotlight
                          className="flex flex-col justify-between gap-4"
                        >
                          <div className="space-y-2">
                            <div className="flex items-center justify-between gap-2">
                              <div className="flex items-center gap-2">
                                <OreTag tone="neutral">
                                  {art.os} / {art.arch}
                                </OreTag>
                                <OreTag tone="info">{art.package_format}</OreTag>
                              </div>
                              <span className="text-xs text-[#b1b2b5] flex items-center gap-1">
                                {art.source_type === "upload" ? (
                                  <>
                                    <HardDrive className="w-3.5 h-3.5" /> 站内托管
                                  </>
                                ) : (
                                  <>
                                    <ExternalLink className="w-3.5 h-3.5" /> 外部链接
                                  </>
                                )}
                              </span>
                            </div>

                            <div className="text-sm text-white font-mono break-all">
                              {art.file_name}
                            </div>

                            <div className="flex items-center justify-between text-xs text-[#b1b2b5]">
                              <span>体积：{formatBytes(art.file_size)}</span>
                              <span>下载次数：{art.download_count.toLocaleString()}</span>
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

                          <OreButton
                            href={`/dl/${art.id}`}
                            fullWidth
                            variant={art.is_recommended ? "primary" : "neutral"}
                          >
                            <Download className="w-4 h-4" />
                            下载此包体
                          </OreButton>
                        </OreCard>
                      ))}
                    </div>
                  )}
                </OreCard>
              </StaggerItem>
            );
          })}
        </div>
      )}
    </div>
  );
}
