"use client";

import React from "react";
import { StaggerItem } from "../motion/primitives";
import { OreCard, OreTag, type OreTagTone } from "./OreSurface";

export interface OreTimelineEntry {
  id: string;
  date: string;
  version: string;
  title: string;
  channel?: string;
  tone?: OreTagTone;
  isLatest?: boolean;
  bullets: string[];
  meta?: string;
  action?: React.ReactNode;
}

export interface OreTimelineProps {
  entries: OreTimelineEntry[];
  emptyText?: string;
}

/**
 * Bedrock 1.27 OreUI Vertical Release Timeline:
 * - Left 4px pixel rail (`#313233` groove with `#1e1e1f` outline)
 * - 45-degree rotated pixel diamond node (`◆`) anchored per release
 * - Motion-Prompt stagger cascade entrance for every release card
 */
export function OreTimeline({
  entries,
  emptyText = "暂无更新日志记录",
}: OreTimelineProps) {
  if (entries.length === 0) {
    return (
      <OreCard surface="panel" className="text-center py-10 text-sm text-[#b1b2b5]">
        {emptyText}
      </OreCard>
    );
  }

  return (
    <div className="relative pl-8 sm:pl-10 space-y-6">
      {/* Vertical 4px OreUI Groove Rail */}
      <div
        aria-hidden="true"
        className="absolute top-3 bottom-3 left-[13px] sm:left-[15px] w-[6px]"
        style={{
          backgroundColor: "var(--ore-gray-80)",
          borderLeft: "2px solid var(--ore-gray-100)",
          borderRight: "2px solid var(--ore-gray-100)",
        }}
      />

      {entries.map((entry, idx) => {
        const nodeColor = entry.isLatest
          ? "var(--ore-green-40)"
          : entry.tone === "info"
            ? "var(--ore-blue-20)"
            : entry.tone === "realms"
              ? "var(--ore-purple-50)"
              : entry.tone === "notice"
                ? "var(--ore-gold-30)"
                : "var(--ore-gray-50)";

        return (
          <StaggerItem key={entry.id} index={idx} className="relative">
            {/* 45-degree Pixel Diamond Node */}
            <div
              aria-hidden="true"
              className="absolute -left-[27px] sm:-left-[33px] top-5 w-[18px] h-[18px] flex items-center justify-center"
              style={{
                transform: "rotate(45deg)",
                backgroundColor: nodeColor,
                border: "2px solid var(--ore-gray-100)",
                boxShadow: entry.isLatest
                  ? "0 0 12px rgba(108, 195, 73, 0.55), inset 2px 2px 0 rgba(255,255,255,0.35)"
                  : "inset 2px 2px 0 rgba(255,255,255,0.25)",
              }}
            >
              {entry.isLatest && <span className="block w-[6px] h-[6px] bg-white" />}
            </div>

            <OreCard
              surface="panel"
              spotlight
              header={
                <div className="flex flex-wrap items-center justify-between gap-2 w-full">
                  <div className="flex flex-wrap items-center gap-2 min-w-0">
                    <OreTag tone={entry.tone || (entry.isLatest ? "primary" : "neutral")}>
                      v{entry.version}
                    </OreTag>
                    {entry.channel && (
                      <OreTag tone="neutral">{entry.channel.toUpperCase()}</OreTag>
                    )}
                    {entry.isLatest && <OreTag tone="realms">LATEST</OreTag>}
                    <span className="text-sm sm:text-base font-medium text-white truncate">
                      {entry.title}
                    </span>
                  </div>
                  <time className="text-xs font-mono text-[#b1b2b5] shrink-0">
                    {entry.date}
                  </time>
                </div>
              }
            >
              <div className="space-y-4">
                {entry.bullets.length > 0 && (
                  <ul className="space-y-2 text-sm text-[#e6e8eb]">
                    {entry.bullets.map((line, lineIdx) => (
                      <li key={lineIdx} className="flex items-start gap-2.5 leading-relaxed">
                        <span
                          aria-hidden="true"
                          className="mt-2 w-[6px] h-[6px] shrink-0"
                          style={{
                            backgroundColor: entry.isLatest
                              ? "var(--ore-green-30)"
                              : "var(--ore-gray-40)",
                          }}
                        />
                        <span>{line}</span>
                      </li>
                    ))}
                  </ul>
                )}

                {(entry.meta || entry.action) && (
                  <div
                    className="pt-3 flex flex-wrap items-center justify-between gap-3"
                    style={{ borderTop: "2px solid var(--ore-gray-80)" }}
                  >
                    <span className="text-xs font-mono text-[#b1b2b5]">{entry.meta}</span>
                    {entry.action}
                  </div>
                )}
              </div>
            </OreCard>
          </StaggerItem>
        );
      })}
    </div>
  );
}
