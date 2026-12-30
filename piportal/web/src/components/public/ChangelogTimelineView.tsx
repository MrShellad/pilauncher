"use client";

import React, { useMemo, useState } from "react";
import { Download } from "lucide-react";
import { MaskReveal, OreButton, OreTabs, OreTag, OreTimeline } from "@ore-ui";
import type { ReleaseDto } from "@/lib/types";
import { releaseToTimelineEntry } from "@/lib/timeline";

export function ChangelogTimelineView({ releases }: { releases: ReleaseDto[] }) {
  const [channel, setChannel] = useState("all");

  const filtered = useMemo(() => {
    return releases.filter((r) => (channel === "all" ? true : r.channel === channel));
  }, [releases, channel]);

  const entries = useMemo(
    () =>
      filtered.map((rel) =>
        releaseToTimelineEntry(
          rel,
          rel.artifacts.length > 0 ? (
            <OreButton href="/download" size="sm" variant={rel.is_latest ? "primary" : "secondary"}>
              <Download className="w-3.5 h-3.5" />
              下载 v{rel.version}
            </OreButton>
          ) : undefined
        )
      ),
    [filtered]
  );

  return (
    <div className="max-w-5xl mx-auto px-4 sm:px-6 py-10 space-y-8">
      <MaskReveal immediate>
        <div className="space-y-3">
          <OreTag tone="primary">CHANGELOG TIMELINE</OreTag>
          <h1 className="text-3xl sm:text-4xl font-semibold text-white">
            版本演进与更新日志时间轴
          </h1>
          <p className="text-sm text-[#d0d1d4] max-w-2xl">
            与管理后台「包体上传与发布」实时联动，按时间顺序记录每一次正式版、测试版与 Alpha 里程碑迭代。
          </p>
        </div>
      </MaskReveal>

      <div className="max-w-xl">
        <OreTabs
          variant="segmented"
          equalWidth
          activeId={channel}
          onChange={setChannel}
          items={[
            { id: "all", label: "全部版本", badge: releases.length },
            { id: "stable", label: "Stable" },
            { id: "beta", label: "Beta" },
            { id: "alpha", label: "Alpha" },
          ]}
        />
      </div>

      <OreTimeline
        entries={entries}
        emptyText="当前渠道暂无已发布的更新日志，可在管理面板发布版本后自动同步显示。"
      />
    </div>
  );
}
