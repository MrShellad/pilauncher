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
  MaskReveal,
  OreAccordion,
  OreButton,
  OreCalloutBanner,
  OreCard,
  OreDivider,
  OreKeycap,
  OreParallaxBackdrop,
  OreTabs,
  OreTag,
  OreTimeline,
  PerspectiveStage,
  StaggerItem,
} from "@ore-ui";
import type { PublicSitePayload, ReleaseArtifactDto, ReleaseDto } from "@/lib/types";
import { formatBytes } from "@/lib/api";
import { releaseToTimelineEntry } from "@/lib/timeline";

function detectClientOs(): string {
  if (typeof navigator === "undefined") return "windows";
  const ua = navigator.userAgent.toLowerCase();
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
    <div className="space-y-16">
      {/* 5-Layer Interactive Voxel Parallax Hero Stage + Project Hero Logo */}
      <section className="relative overflow-hidden border-b-2 border-[#1e1e1f]">
        {/* Real 5-Layer Parallax Wallpaper (layer_1_sky -> layer_5_frame) */}
        <OreParallaxBackdrop className="absolute inset-0 z-0" />

        {/* Balanced Vignette + Bottom Seamless Fade so Hero Logo & text pop while aurora/cabin stay vivid */}
        <div
          aria-hidden="true"
          className="absolute inset-0 z-10 pointer-events-none"
          style={{
            background:
              "radial-gradient(ellipse 80% 55% at 50% 24%, rgba(15,18,28,0.44) 0%, rgba(18,20,26,0.74) 72%, rgba(26,27,29,0.92) 100%)",
          }}
        />
        <div
          aria-hidden="true"
          className="absolute inset-x-0 bottom-0 h-44 z-10 pointer-events-none"
          style={{
            background:
              "linear-gradient(180deg, rgba(26,27,29,0) 0%, rgba(26,27,29,0.85) 68%, rgba(26,27,29,1) 100%)",
          }}
        />

        <div className="relative z-20 max-w-6xl mx-auto px-4 sm:px-6 pt-7 pb-14 space-y-9">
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
            <MaskReveal immediate>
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
            </MaskReveal>

            <MaskReveal immediate variant="wipe-right" delayMs={60}>
              <div className="inline-flex flex-wrap items-center justify-center gap-2">
                <OreTag tone="primary">
                  {latest_release ? `v${latest_release.version}` : "Alpha"}
                </OreTag>
                <OreTag tone="neutral">{site.license_name}</OreTag>
                <OreTag tone="realms">Steam Deck · 手柄原生闭环</OreTag>
              </div>
            </MaskReveal>

            <MaskReveal immediate delayMs={110}>
              <h1
                className="text-2xl sm:text-4xl font-semibold tracking-tight text-white leading-[1.22]"
                style={{ textShadow: "0 2px 10px rgba(0,0,0,0.6)" }}
              >
                {site.hero_title}
              </h1>
            </MaskReveal>

            <MaskReveal immediate delayMs={160}>
              <p
                className="text-sm sm:text-base text-[#e6e8eb] leading-relaxed max-w-2xl mx-auto"
                style={{ textShadow: "0 1px 6px rgba(0,0,0,0.65)" }}
              >
                {site.hero_subtitle}
              </p>
            </MaskReveal>

            {/* Strictly Equal-Width 3-Column OreUI CTA Grid */}
            <MaskReveal immediate delayMs={210}>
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
              {recommendedArtifact && (
                <div
                  className="mt-2.5 text-xs text-[#d0d1d4] font-mono"
                  style={{ textShadow: "0 1px 4px rgba(0,0,0,0.8)" }}
                >
                  当前推荐：{osLabel(recommendedArtifact.os)} {recommendedArtifact.arch} ·{" "}
                  {formatBytes(recommendedArtifact.file_size)} · SHA-256 校验就绪
                </div>
              )}
            </MaskReveal>
          </div>

          {/* Unified Dark OreUI Preview Stage */}
          {shots.length > 0 && (
            <PerspectiveStage className="max-w-5xl mx-auto">
              <OreTabs
                variant="bedrock"
                equalWidth
                activeId={String(activeShot)}
                onChange={(id) => setActiveShot(Number(id))}
                items={shots.map((s, idx) => ({
                  id: String(idx),
                  label: s.title,
                }))}
              />

              <div
                className="ore-surface-panel mp-sheen overflow-hidden"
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
                    className="w-full aspect-[16/10] object-cover block mp-stagger-item"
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
                  <div className="flex items-center gap-2 text-xs text-[#b1b2b5] font-mono">
                    <span>Windows</span>
                    <span>·</span>
                    <span>Linux / SteamOS</span>
                    <span>·</span>
                    <span>macOS</span>
                    <span>·</span>
                    <span>Android</span>
                  </div>
                </div>
              </div>
            </PerspectiveStage>
          )}
        </div>
      </section>

      {/* Equal-Width 3-Column Live Telemetry Strip */}
      <section className="max-w-6xl mx-auto px-4 sm:px-6">
        <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
          <StaggerItem index={0}>
            <OreCard surface="panel" spotlight className="flex items-center justify-between">
              <div>
                <div className="text-xs text-[#d0d1d4]">累计激活启动器</div>
                <div className="text-3xl font-mono text-[#a0e081] mt-1">
                  <KineticCounter value={summary.total_activations} />
                </div>
              </div>
              <OreTag tone="primary">LIVE</OreTag>
            </OreCard>
          </StaggerItem>
          <StaggerItem index={1}>
            <OreCard surface="panel" spotlight className="flex items-center justify-between">
              <div>
                <div className="text-xs text-[#d0d1d4]">官网累计下载</div>
                <div className="text-3xl font-mono text-[#8cb3ff] mt-1">
                  <KineticCounter value={summary.total_downloads} />
                </div>
              </div>
              <OreTag tone="info">SHA-256</OreTag>
            </OreCard>
          </StaggerItem>
          <StaggerItem index={2}>
            <OreCard surface="panel" spotlight className="flex items-center justify-between">
              <div>
                <div className="text-xs text-[#d0d1d4]">匿名硬件调查样本</div>
                <div className="text-3xl font-mono text-[#ffe866] mt-1">
                  <KineticCounter value={summary.hardware_samples} />
                </div>
              </div>
              <OreTag tone="notice">OPT-IN</OreTag>
            </OreCard>
          </StaggerItem>
        </div>
      </section>

      {/* Core Features Grid */}
      <section className="max-w-6xl mx-auto px-4 sm:px-6 space-y-6">
        <MaskReveal>
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div>
              <OreTag tone="info">ARCHITECTURE</OreTag>
              <h2 className="text-2xl sm:text-3xl font-semibold text-white mt-2">
                核心特性与跨平台能力
              </h2>
            </div>
            <p className="text-sm text-[#b1b2b5] max-w-md">
              针对桌面键鼠、Steam Deck 掌机、大屏电视与移动端横屏深度打磨，拒绝臃肿与隐私黑盒。
            </p>
          </div>
        </MaskReveal>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          {site.features.map((feat, idx) => {
            const Icon = [Cpu, Gamepad2, Sparkles, ShieldCheck][idx % 4];
            return (
              <StaggerItem key={feat.id} index={idx}>
                <OreCard
                  surface="panel"
                  spotlight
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
              </StaggerItem>
            );
          })}
        </div>
      </section>

      {/* Release Changelog Timeline Section */}
      <section className="max-w-6xl mx-auto px-4 sm:px-6 space-y-6">
        <OreDivider />
        <MaskReveal>
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div>
              <OreTag tone="primary">CHANGELOG TIMELINE</OreTag>
              <h2 className="text-2xl sm:text-3xl font-semibold text-white mt-2">
                更新日志时间轴
              </h2>
            </div>
            <OreButton href="/changelog" size="md" variant="secondary" className="min-w-[168px]">
              <History className="w-4 h-4" />
              查看完整时间轴
            </OreButton>
          </div>
        </MaskReveal>

        <OreTimeline entries={timelineEntries} />
      </section>

      {/* Public Steam-style Hardware Survey Banner */}
      {site.show_public_stats && (
        <section className="max-w-6xl mx-auto px-4 sm:px-6">
          <MaskReveal>
            <OreCard
              surface="panel"
              spotlight
              className="flex flex-col md:flex-row items-start md:items-center justify-between gap-6"
            >
              <div className="space-y-2 max-w-2xl">
                <OreTag tone="notice">COMMUNITY HARDWARE SURVEY</OreTag>
                <h2 className="text-2xl font-semibold text-white">
                  透明公开的玩家硬件与掌机统计看板
                </h2>
                <p className="text-sm text-[#e6e8eb] leading-relaxed">
                  类似 Steam 硬件调查：完全匿名、明文预览、用户主动授权后回收。查看社区 GPU、内存、分辨率、Steam Deck 与 Java 运行环境真实分布。
                </p>
              </div>
              <OreButton href="/stats" size="lg" variant="gold" className="min-w-[180px]">
                查看公开统计
                <ArrowRight className="w-4 h-4" />
              </OreButton>
            </OreCard>
          </MaskReveal>
        </section>
      )}

      {/* FAQ Accordion */}
      {site.faqs.length > 0 && (
        <section className="max-w-6xl mx-auto px-4 sm:px-6 space-y-6">
          <OreDivider />
          <MaskReveal>
            <OreTag tone="neutral">FAQ</OreTag>
            <h2 className="text-2xl sm:text-3xl font-semibold text-white mt-2">常见问题</h2>
          </MaskReveal>
          <OreAccordion items={site.faqs} />
        </section>
      )}
    </div>
  );
}
