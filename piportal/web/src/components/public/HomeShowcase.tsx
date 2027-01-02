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
import { detectClientOs, type DetectedClientOs } from "@/lib/platform";
import { releaseToTimelineEntry } from "@/lib/timeline";
import { DEFAULT_LOCALE, localizePath, type Locale } from "@/i18n/config";
import { getMessages } from "@/i18n/messages";

function osLabel(os: string): string {
  switch (os.toLowerCase()) {
    case "windows":
      return "Windows";
    case "steam_deck":
      return "Steam Deck";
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

function formatIsoDate(iso?: string | null): string | null {
  if (!iso || iso.length < 10) return null;
  return iso.slice(0, 10);
}

export function HomeShowcase({
  data,
  releases,
  initialOs = "windows",
  locale = DEFAULT_LOCALE,
}: {
  data: PublicSitePayload;
  releases: ReleaseDto[];
  initialOs?: DetectedClientOs;
  locale?: Locale;
}) {
  const { site, latest_release, summary } = data;
  const messages = getMessages(locale);
  const [detectedOs, setDetectedOs] = useState<DetectedClientOs>(initialOs);
  const [activeShot, setActiveShot] = useState(0);

  useEffect(() => {
    setDetectedOs(detectClientOs());
  }, []);

  const recommendedArtifact: ReleaseArtifactDto | null = useMemo(() => {
    if (detectedOs === "ios") return null;
    if (!latest_release || latest_release.artifacts.length === 0) return null;
    if (detectedOs === "steam_deck") {
      return (
        latest_release.artifacts.find((a) => a.os.toLowerCase() === "steam_deck") ||
        latest_release.artifacts.find((a) => a.os.toLowerCase() === "linux") ||
        latest_release.artifacts.find((a) => a.is_recommended) ||
        latest_release.artifacts[0]
      );
    }
    return (
      latest_release.artifacts.find((a) => a.os.toLowerCase() === detectedOs) ||
      latest_release.artifacts.find((a) => a.is_recommended) ||
      latest_release.artifacts[0]
    );
  }, [latest_release, detectedOs]);

  const heroPlatformOs = useMemo(() => {
    if (!recommendedArtifact) return detectedOs === "ios" ? "universal" : detectedOs;
    if (detectedOs === "steam_deck" && recommendedArtifact.os.toLowerCase() === "linux") {
      return "steam_deck";
    }
    return recommendedArtifact.os;
  }, [recommendedArtifact, detectedOs]);

  const lastUpdatedDate = useMemo(() => {
    const candidates = [
      recommendedArtifact?.created_at,
      latest_release?.published_at,
      latest_release?.created_at,
    ].filter((value): value is string => Boolean(value));
    if (candidates.length === 0) return null;
    candidates.sort((a, b) => b.localeCompare(a));
    return formatIsoDate(candidates[0]);
  }, [recommendedArtifact, latest_release]);

  const downloadHref = localizePath("/download", locale);
  const changelogHref = localizePath("/changelog", locale);
  const announcementHref = site.announcement_url
    ? localizePath(site.announcement_url, locale)
    : "";

  const timelineEntries = useMemo(
    () =>
      releases.slice(0, 5).map((rel) =>
        releaseToTimelineEntry(
          rel,
          rel.artifacts.length > 0 ? (
            <OreButton
              href={downloadHref}
              size="sm"
              variant={rel.is_latest ? "primary" : "secondary"}
              className="min-w-[132px]"
            >
              <Download className="w-3.5 h-3.5" />
              {messages.home.getVersion(rel.version)}
            </OreButton>
          ) : undefined,
          locale
        )
      ),
    [releases, downloadHref, locale, messages]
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
              title={messages.home.latestAnnouncement}
              action={
                announcementHref ? (
                  <OreButton
                    href={announcementHref}
                    size="sm"
                    variant="secondary"
                    className="min-w-[104px]"
                  >
                    {messages.home.viewDetails}
                  </OreButton>
                ) : null
              }
            >
              {site.announcement_text}
            </OreCalloutBanner>
          )}

          {/* Centered Editorial Hero with Project 3D Voxel Hero Logo */}
          <div className="max-w-3xl mx-auto text-center space-y-5">
            {/* Project Hero Logo with generous vertical breathing room */}
            <div className="flex justify-center pt-8 pb-5 sm:pt-12 sm:pb-8">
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
              <OreTag tone="realms">{messages.home.steamDeckTag}</OreTag>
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

            {/* Standalone Purple Hero Download CTA + Last Updated Date + Secondary Row */}
            <div className="max-w-lg mx-auto pt-2 space-y-4">
              <div className="space-y-2.5">
                {recommendedArtifact ? (
                  <OreButton
                    href={`/dl/${recommendedArtifact.id}`}
                    size="hero"
                    variant="realms"
                    fullWidth
                  >
                    <PlatformIcon os={heroPlatformOs} size={22} colored={false} />
                    {messages.home.downloadForOs(osLabel(heroPlatformOs))}
                  </OreButton>
                ) : (
                  <OreButton href={downloadHref} size="hero" variant="realms" fullWidth>
                    <PlatformIcon
                      os={detectedOs === "ios" ? "universal" : detectedOs}
                      size={22}
                      colored={false}
                    />
                    {messages.home.goToDownloads}
                  </OreButton>
                )}

                <div
                  className="flex flex-wrap items-center justify-center gap-x-2 gap-y-1 text-xs text-[#e6e8eb] font-mono"
                  style={{ textShadow: "0 1px 4px rgba(0,0,0,0.85)" }}
                >
                  {recommendedArtifact ? (
                    <>
                      <span>
                        {osLabel(heroPlatformOs)} {recommendedArtifact.arch} ·{" "}
                        {formatBytes(recommendedArtifact.file_size, messages.download.unknownSize)}
                      </span>
                      {lastUpdatedDate && (
                        <>
                          <span aria-hidden="true" className="text-[#8c8d90]">
                            ·
                          </span>
                          <span>{messages.home.lastUpdated(lastUpdatedDate)}</span>
                        </>
                      )}
                      {(heroPlatformOs === "linux" || heroPlatformOs === "steam_deck") && (
                        <>
                          <span aria-hidden="true" className="text-[#8c8d90]">
                            ·
                          </span>
                          <a
                            href="/pilauncher.flatpakrepo"
                            className="text-[#ac90f3] hover:text-white underline underline-offset-4 transition-colors"
                          >
                            {messages.download.flatpakRepoDownload}
                          </a>
                        </>
                      )}
                    </>
                  ) : (
                    <>
                      <span>
                        {detectedOs === "ios"
                          ? messages.home.supportedPlatformsIos
                          : messages.home.supportedPlatformsFallback}
                      </span>
                      {lastUpdatedDate && (
                        <>
                          <span aria-hidden="true" className="text-[#8c8d90]">
                            ·
                          </span>
                          <span>{messages.home.lastUpdated(lastUpdatedDate)}</span>
                        </>
                      )}
                      {(heroPlatformOs === "linux" || heroPlatformOs === "steam_deck") && (
                        <>
                          <span aria-hidden="true" className="text-[#8c8d90]">
                            ·
                          </span>
                          <a
                            href="/pilauncher.flatpakrepo"
                            className="text-[#ac90f3] hover:text-white underline underline-offset-4 transition-colors"
                          >
                            {messages.download.flatpakRepoDownload}
                          </a>
                        </>
                      )}
                    </>
                  )}
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <OreButton href={downloadHref} size="lg" variant="secondary" fullWidth>
                  {messages.home.allPlatforms}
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
                  {messages.home.githubSource}
                </OreButton>
              </div>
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
                    <span>{messages.home.switchPreviewHint}</span>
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
            <div className="text-xs text-[#d0d1d4]">{messages.home.totalActivations}</div>
            <div className="text-3xl font-mono text-[#a0e081] mt-1">
              <KineticCounter value={summary.total_activations} durationMs={550} />
            </div>
          </OreCard>
          <OreCard surface="panel">
            <div className="text-xs text-[#d0d1d4]">{messages.home.totalDownloads}</div>
            <div className="text-3xl font-mono text-[#8cb3ff] mt-1">
              <KineticCounter value={summary.total_downloads} durationMs={550} />
            </div>
          </OreCard>
          <OreCard surface="panel" className="flex items-center justify-between">
            <div>
              <div className="text-xs text-[#d0d1d4]">{messages.home.latestRelease}</div>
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
          {messages.home.coreFeaturesTitle}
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
            {messages.home.changelogSectionTitle}
          </h2>
          <OreButton href={changelogHref} size="md" variant="secondary" className="min-w-[168px]">
            <History className="w-4 h-4" />
            {messages.home.viewFullTimeline}
          </OreButton>
        </div>

        <OreTimeline entries={timelineEntries} />
      </section>

      {/* FAQ Accordion */}
      {site.faqs.length > 0 && (
        <section className="max-w-6xl mx-auto px-4 sm:px-6 space-y-6">
          <OreDivider />
          <h2 className="text-2xl sm:text-3xl font-semibold text-white">
            {messages.home.faqSectionTitle}
          </h2>
          <OreAccordion items={site.faqs} />
        </section>
      )}
    </div>
  );
}
