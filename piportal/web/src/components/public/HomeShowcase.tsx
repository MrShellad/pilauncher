"use client";

import React, { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  Cpu,
  Download,
  Gamepad2,
  Github,
  History,
  Monitor,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import {
  KineticCounter,
  OreAccordion,
  OreButton,
  OreCalloutBanner,
  OreCard,
  OreDivider,
  OreKeycap,
  OreTabs,
  OreTag,
  OreTimeline,
} from "@ore-ui";
import type { PublicSitePayload, ReleaseArtifactDto, ReleaseDto } from "@/lib/types";
import { PlatformIcon } from "@/components/PlatformIcon";
import { formatBytes } from "@/lib/api";
import { releaseToTimelineEntry } from "@/lib/timeline";

function detectClientOs(): string {
  if (typeof navigator === "undefined") return "windows";
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("iphone") || ua.includes("ipad") || ua.includes("ipod")) return "ios";
  if (ua.includes("android")) return "android";
  if (ua.includes("mac os") || ua.includes("macintosh")) return "macos";
  if (ua.includes("linux") || ua.includes("steamos")) return "linux";
  return "windows";
}

function osLabel(os: string): string {
  switch (os.toLowerCase()) {
    case "windows":
      return "Windows";
    case "linux":
      return "Linux";
    case "macos":
      return "macOS";
    case "android":
      return "Android";
    default:
      return os;
  }
}

export function HomeShowcase({
  data,
  releases,
}: {
  data: PublicSitePayload;
  releases: ReleaseDto[];
}) {
  const { site, latest_release, summary } = data;
  const [detectedOs, setDetectedOs] = useState("windows");
  const [activeShot, setActiveShot] = useState(0);

  useEffect(() => {
    setDetectedOs(detectClientOs());
  }, []);

  const recommendedArtifact: ReleaseArtifactDto | null = useMemo(() => {
    if (detectedOs === "ios") return null;
    if (!latest_release || latest_release.artifacts.length === 0) return null;
    return (
      latest_release.artifacts.find((a) => a.os.toLowerCase() === detectedOs) ||
      latest_release.artifacts.find((a) => a.is_recommended) ||
      latest_release.artifacts[0]
    );
  }, [latest_release, detectedOs]);

  const timelineEntries = useMemo(
    () =>
      releases.slice(0, 5).map((rel) =>
        releaseToTimelineEntry(
          rel,
          rel.artifacts.length > 0 ? (
            <OreButton
              href="/download"
              size="sm"
              variant={rel.is_latest ? "primary" : "secondary"}
              className="min-w-[132px]"
            >
              <Download className="w-3.5 h-3.5" />
              获取 v{rel.version}
            </OreButton>
          ) : undefined
        )
      ),
    [releases]
  );

  const shots = site.screenshots.length > 0 ? site.screenshots : [];

  return (
    <div className="space-y-12 sm:space-y-16">
      {/* Hero Stage + Project Hero Logo floating seamlessly over global fixed parallax wallpaper */}
      <section className="relative">
        <div className="relative max-w-6xl mx-auto px-4 sm:px-6 pt-5 sm:pt-7 pb-8 sm:pb-10 space-y-7 sm:space-y-9">
          {site.announcement_enabled && site.announcement_text && (
            <OreCalloutBanner
              tone="success"
              title="最新公告"
              action={
                site.announcement_url ? (
                  <OreButton
                    href={site.announcement_url}
                    size="sm"
                    variant="secondary"
                    className="min-w-[104px]"
                  >
                    查看详情
                  </OreButton>
                ) : null
              }
            >
              {site.announcement_text}
            </OreCalloutBanner>
          )}

          {/* Centered Editorial Hero with Project 3D Voxel Hero Logo */}
          <div className="max-w-3xl mx-auto text-center space-y-5 pt-2">
            {/* Project Hero Logo */}
            <div className="flex justify-center pb-1">
              <img
                src="/brand/hero-logo.png"
                alt={`${site.site_name} Hero Logo`}
                className="w-[min(540px,88vw)] h-auto object-contain select-none"
                style={{
                  filter: "drop-shadow(0 8px 18px rgba(0, 0, 0, 0.65))",
                }}
              />
            </div>

            <div className="inline-flex flex-wrap items-center justify-center gap-2">
              <OreTag tone="primary">
                {latest_release ? `v${latest_release.version}` : "Alpha"}
              </OreTag>
              <OreTag tone="neutral">{site.license_name}</OreTag>
              <OreTag tone="realms">Steam Deck · 手柄原生闭环</OreTag>
            </div>

            <h1
              className="text-2xl sm:text-4xl font-semibold tracking-tight text-white leading-[1.22]"
              style={{ textShadow: "0 2px 10px rgba(0,0,0,0.6)" }}
            >
              {site.hero_title}
            </h1>

            <p
              className="text-sm sm:text-base text-[#e6e8eb] leading-relaxed max-w-2xl mx-auto"
              style={{ textShadow: "0 1px 6px rgba(0,0,0,0.65)" }}
            >
              {site.hero_subtitle}
            </p>

            {/* Strictly Equal-Width 3-Column OreUI CTA Grid */}
            <div>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 max-w-2xl mx-auto pt-2">
                {recommendedArtifact ? (
                  <OreButton
                    href={`/dl/${recommendedArtifact.id}`}
                    size="lg"
                    variant="primary"
                    fullWidth
                  >
                    <Download className="w-4 h-4 shrink-0" />
                    下载 {osLabel(recommendedArtifact.os)} 版
                  </OreButton>
                ) : (
                  <OreButton href="/download" size="lg" variant="primary" fullWidth>
                    <Download className="w-4 h-4 shrink-0" />
                    前往下载中心
                  </OreButton>
                )}
                <OreButton href="/download" size="lg" variant="secondary" fullWidth>
                  全部平台包体
                  <ArrowRight className="w-4 h-4 shrink-0" />
                </OreButton>
                <OreButton
                  href={site.github_url}
                  target="_blank"
                  rel="noreferrer"
                  size="lg"
                  variant="neutral"
                  fullWidth
                >
                  <Github className="w-4 h-4 shrink-0" />
                  GitHub 源码
                </OreButton>
              </div>
              {recommendedArtifact ? (
                <div
                  className="mt-2.5 text-xs text-[#d0d1d4] font-mono"
                  style={{ textShadow: "0 1px 4px rgba(0,0,0,0.8)" }}
                >
                  当前推荐：{osLabel(recommendedArtifact.os)} {recommendedArtifact.arch} ·{" "}
                  {formatBytes(recommendedArtifact.file_size)} · SHA-256 校验就绪
                </div>
              ) : detectedOs === "ios" ? (
                <div
                  className="mt-2.5 text-xs text-[#d0d1d4]"
                  style={{ textShadow: "0 1px 4px rgba(0,0,0,0.8)" }}
                >
                  当前支持 Windows、Linux / Steam Deck、macOS 与 Android 平台
                </div>
              ) : null}
            </div>
          </div>

          {/* Unified Dark OreUI Preview Stage */}
          {shots.length > 0 && (
            <div className="max-w-5xl mx-auto">
              <OreTabs
                variant="bedrock"
                gridClassName="grid-cols-1 md:grid-cols-3"
                activeId={String(activeShot)}
                onChange={(id) => setActiveShot(Number(id))}
                items={shots.map((s, idx) => ({
                  id: String(idx),
                  label: s.title,
                }))}
              />

              <div
                className="ore-surface-panel overflow-hidden"
                style={{ marginTop: "-2px" }}
              >
                <div
                  className="px-4 py-2.5 flex items-center justify-between gap-4 text-xs"
                  style={{
                    backgroundColor: "var(--ore-gray-80)",
                    borderBottom: "2px solid var(--ore-gray-100)",
                  }}
                >
                  <div className="flex items-center gap-2 text-[#e6e8eb]">
                    <Monitor className="w-4 h-4 text-[#6cc349] shrink-0" />
                    <span>{shots[activeShot]?.title}</span>
                  </div>
                  <div className="hidden sm:flex items-center gap-2 text-[#b1b2b5]">
                    <OreKeycap>LB</OreKeycap>
                    <OreKeycap>RB</OreKeycap>
                    <span>切换界面预览</span>
                  </div>
                </div>

                <div className="relative bg-[#1a1b1d]">
                  <img
                    key={shots[activeShot]?.image_url}
                    src={shots[activeShot]?.image_url}
                    alt={shots[activeShot]?.title}
                    className="w-full aspect-[16/10] object-cover block ore-panel-reveal"
                  />
                </div>

                <div
                  className="px-5 py-3 flex flex-wrap items-center justify-between gap-3 text-sm"
                  style={{
                    backgroundColor: "var(--ore-gray-80)",
                    borderTop: "2px solid var(--ore-gray-100)",
                  }}
                >
                  <span className="text-[#e6e8eb]">{shots[activeShot]?.caption}</span>
                  <div className="flex flex-wrap items-center gap-3 text-xs text-[#d0d1d4]">
                    <span className="inline-flex items-center gap-1.5">
                      <PlatformIcon os="windows" size={14} /> Windows
                    </span>
                    <span className="inline-flex items-center gap-1.5">
                      <PlatformIcon os="linux" size={14} /> Linux
                    </span>
                    <span className="inline-flex items-center gap-1.5">
                      <PlatformIcon os="steam_deck" size={14} /> Steam Deck
                    </span>
                    <span className="inline-flex items-center gap-1.5">
                      <PlatformIcon os="macos" size={14} /> macOS
                    </span>
                    <span className="inline-flex items-center gap-1.5">
                      <PlatformIcon os="android" size={14} /> Android
                    </span>
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>
      </section>

      {/* Equal-Width 3-Column Live Telemetry Strip */}
      <section className="max-w-6xl mx-auto px-4 sm:px-6">
        <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
          <OreCard surface="panel">
            <div className="text-xs text-[#d0d1d4]">累计激活启动器</div>
            <div className="text-3xl font-mono text-[#a0e081] mt-1">
              <KineticCounter value={summary.total_activations} durationMs={550} />
            </div>
          </OreCard>
          <OreCard surface="panel">
            <div className="text-xs text-[#d0d1d4]">官网累计下载</div>
            <div className="text-3xl font-mono text-[#8cb3ff] mt-1">
              <KineticCounter value={summary.total_downloads} durationMs={550} />
            </div>
          </OreCard>
          <OreCard surface="panel" className="flex items-center justify-between">
            <div>
              <div className="text-xs text-[#d0d1d4]">当前最新发布版本</div>
              <div className="text-2xl sm:text-3xl font-mono text-[#ffe866] mt-1 truncate">
                {latest_release ? `v${latest_release.version}` : "Alpha"}
              </div>
            </div>
            {latest_release && (
              <OreTag tone="notice">{latest_release.channel.toUpperCase()}</OreTag>
            )}
          </OreCard>
        </div>
      </section>

      {/* Core Features Grid */}
      <section className="max-w-6xl mx-auto px-4 sm:px-6 space-y-6">
        <h2 className="text-2xl sm:text-3xl font-semibold text-white">
          核心特性与跨平台能力
        </h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          {site.features.map((feat, idx) => {
            const Icon = [Cpu, Gamepad2, Sparkles, ShieldCheck][idx % 4];
            return (
              <OreCard
                key={feat.id}
                surface="panel"
                header={
                  <>
                    <div className="flex items-center gap-2">
                      <Icon className="w-4 h-4 text-[#6cc349]" />
                      <span>{feat.title}</span>
                    </div>
                    <OreTag tone={idx % 2 === 0 ? "primary" : "info"}>{feat.tag}</OreTag>
                  </>
                }
                className="h-full"
              >
                <p className="text-sm text-[#e6e8eb] leading-relaxed">{feat.description}</p>
              </OreCard>
            );
          })}
        </div>
      </section>

      {/* Release Changelog Timeline Section */}
      <section className="max-w-6xl mx-auto px-4 sm:px-6 space-y-6">
        <OreDivider />
        <div className="flex flex-wrap items-center justify-between gap-4">
          <h2 className="text-2xl sm:text-3xl font-semibold text-white">
            更新日志时间轴
          </h2>
          <OreButton href="/changelog" size="md" variant="secondary" className="min-w-[168px]">
            <History className="w-4 h-4" />
            查看完整时间轴
          </OreButton>
        </div>

        <OreTimeline entries={timelineEntries} />
      </section>

      {/* FAQ Accordion */}
      {site.faqs.length > 0 && (
        <section className="max-w-6xl mx-auto px-4 sm:px-6 space-y-6">
          <OreDivider />
          <h2 className="text-2xl sm:text-3xl font-semibold text-white">常见问题</h2>
          <OreAccordion items={site.faqs} />
        </section>
      )}
    </div>
  );
}
