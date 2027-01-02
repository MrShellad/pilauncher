"use client";

import React, { useMemo, useState } from "react";
import { Download } from "lucide-react";
import { OreButton, OreTabs, OreTimeline } from "@ore-ui";
import type { ReleaseDto } from "@/lib/types";
import { releaseToTimelineEntry } from "@/lib/timeline";
import { DEFAULT_LOCALE, localizePath, type Locale } from "@/i18n/config";
import { getMessages } from "@/i18n/messages";

export function ChangelogTimelineView({
  releases,
  locale = DEFAULT_LOCALE,
}: {
  releases: ReleaseDto[];
  locale?: Locale;
}) {
  const messages = getMessages(locale);
  const [channel, setChannel] = useState("all");
  const downloadHref = localizePath("/download", locale);

  const filtered = useMemo(() => {
    return releases.filter((r) => (channel === "all" ? true : r.channel === channel));
  }, [releases, channel]);

  const entries = useMemo(
    () =>
      filtered.map((rel) =>
        releaseToTimelineEntry(
          rel,
          rel.artifacts.length > 0 ? (
            <OreButton
              href={downloadHref}
              size="sm"
              variant={rel.is_latest ? "primary" : "secondary"}
            >
              <Download className="w-3.5 h-3.5" />
              {messages.changelog.downloadVersion(rel.version)}
            </OreButton>
          ) : undefined,
          locale
        )
      ),
    [filtered, downloadHref, locale, messages]
  );

  return (
    <div className="max-w-5xl mx-auto px-4 sm:px-6 py-6 sm:py-10 space-y-6 sm:space-y-8">
      <h1 className="text-2xl sm:text-4xl font-semibold text-white">
        {messages.changelog.pageTitle}
      </h1>

      <div className="max-w-xl">
        <OreTabs
          variant="segmented"
          gridClassName="grid-cols-2 sm:grid-cols-4"
          activeId={channel}
          onChange={setChannel}
          items={[
            { id: "all", label: messages.changelog.allChannels, badge: releases.length },
            { id: "stable", label: "Stable" },
            { id: "beta", label: "Beta" },
            { id: "alpha", label: "Alpha" },
          ]}
        />
      </div>

      <OreTimeline entries={entries} emptyText={messages.changelog.emptyText} />
    </div>
  );
}
