"use client";

import React from "react";
import { ArrowLeft, CheckCircle2, Github, ShieldAlert, ShieldCheck } from "lucide-react";
import { OreButton, OreCard, OreDivider, OreTag } from "@ore-ui";
import { DEFAULT_LOCALE, localizePath, type Locale } from "@/i18n/config";
import { getPrivacyContent } from "@/i18n/privacy";

export function PrivacyPolicyView({
  siteName,
  githubUrl,
  licenseName,
  locale = DEFAULT_LOCALE,
}: {
  siteName: string;
  githubUrl: string;
  licenseName: string;
  locale?: Locale;
}) {
  const content = getPrivacyContent(locale);
  const homeHref = localizePath("/", locale);

  return (
    <div className="max-w-5xl mx-auto px-4 sm:px-6 py-8 sm:py-12 space-y-8 sm:space-y-10">
      {/* Header */}
      <div className="space-y-4">
        <div className="flex flex-wrap items-center gap-2">
          <OreTag tone="primary">PRIVACY FIRST</OreTag>
          <OreTag tone="neutral">{licenseName}</OreTag>
          <OreTag tone="info">
            {content.effectiveLabel}: {content.effectiveDate}
          </OreTag>
        </div>

        <h1 className="text-2xl sm:text-4xl font-semibold text-white tracking-tight">
          {content.pageTitle}
        </h1>

        <p className="text-sm sm:text-base text-[#e6e8eb] leading-relaxed max-w-3xl">
          {content.lead}
        </p>
      </div>

      {/* 4 Core Privacy Guarantee Pillars */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        {content.pillars.map((pillar) => (
          <OreCard key={pillar.label} surface="panel" className="space-y-1.5">
            <div className="text-xs text-[#b1b2b5]">{pillar.label}</div>
            <div className="text-base font-semibold text-[#a0e081]">{pillar.value}</div>
          </OreCard>
        ))}
      </div>

      {/* Never Collect Highlight Box */}
      <OreCard
        surface="panel"
        header={
          <>
            <div className="flex items-center gap-2">
              <ShieldAlert className="w-4 h-4 text-[#f46d6d] shrink-0" />
              <span>{content.neverCollectTitle}</span>
            </div>
            <OreTag tone="danger">ZERO LEAK</OreTag>
          </>
        }
      >
        <ul className="space-y-2.5 text-sm text-[#e6e8eb] leading-relaxed">
          {content.neverCollectItems.map((item) => (
            <li key={item} className="flex items-start gap-2.5">
              <CheckCircle2 className="w-4 h-4 text-[#6cc349] shrink-0 mt-0.5" />
              <span>{item}</span>
            </li>
          ))}
        </ul>
      </OreCard>

      {/* Detailed Sections */}
      <div className="space-y-5">
        {content.sections.map((sec, idx) => (
          <OreCard
            key={sec.id}
            surface="panel"
            header={
              <>
                <div className="flex items-center gap-2">
                  <ShieldCheck className="w-4 h-4 text-[#6cc349] shrink-0" />
                  <span>{sec.title}</span>
                </div>
                <OreTag tone={idx % 2 === 0 ? "primary" : "realms"}>{sec.tag}</OreTag>
              </>
            }
            className="space-y-3"
          >
            <p className="text-sm text-[#d0d1d4] leading-relaxed">{sec.summary}</p>
            <div className="ore-surface-sunken p-4">
              <ul className="space-y-2 text-sm text-[#e6e8eb] leading-relaxed list-disc pl-5">
                {sec.bullets.map((b) => (
                  <li key={b}>{b}</li>
                ))}
              </ul>
            </div>
          </OreCard>
        ))}
      </div>

      <OreDivider />

      {/* Contact & Audit Footer Card */}
      <OreCard surface="raised" className="space-y-4">
        <div className="space-y-2">
          <h2 className="text-lg sm:text-xl font-semibold text-white">{content.contactTitle}</h2>
          <p className="text-sm text-[#d0d1d4] leading-relaxed">{content.contactBody}</p>
        </div>

        <div className="flex flex-col sm:flex-row gap-3 pt-1">
          <OreButton
            href={githubUrl}
            target="_blank"
            rel="noreferrer"
            variant="primary"
            size="md"
          >
            <Github className="w-4 h-4 shrink-0" />
            {content.githubIssueBtn}
          </OreButton>
          <OreButton href={homeHref} variant="secondary" size="md">
            <ArrowLeft className="w-4 h-4 shrink-0" />
            {content.backHomeBtn} ({siteName})
          </OreButton>
        </div>
      </OreCard>
    </div>
  );
}
