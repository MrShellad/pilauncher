"use client";

import React, { useState } from "react";
import { KineticCounter, MaskReveal, OreCard, OreProgressBar, OreTabs, OreTag } from "@ore-ui";
import type { DistributionItem, PublicStatsPayload } from "@/lib/types";
import { clientApi } from "@/lib/api";

function DistributionPanel({
  title,
  items,
  tone = "primary",
}: {
  title: string;
  items: DistributionItem[];
  tone?: "primary" | "info" | "realms" | "gold";
}) {
  return (
    <OreCard surface="raised" spotlight className="space-y-4">
      <h3 className="text-base text-white font-medium border-b-2 border-[#1e1e1f] pb-2.5">
        {title}
      </h3>
      {items.length === 0 ? (
        <div className="text-xs text-[#8c8d90] py-4">暂无硬件调查样本数据</div>
      ) : (
        <div className="space-y-3">
          {items.map((item) => (
            <OreProgressBar
              key={item.label}
              label={item.label}
              percent={item.percent}
              valueText={`${item.percent.toFixed(1)}% (${item.count})`}
              tone={tone}
            />
          ))}
        </div>
      )}
    </OreCard>
  );
}

export function PublicStatsView({ initial }: { initial: PublicStatsPayload }) {
  const [data, setData] = useState(initial);
  const [osTab, setOsTab] = useState("all");
  const [loading, setLoading] = useState(false);

  if (!data.public_enabled || !data.hardware || !data.telemetry) {
    return (
      <div className="max-w-4xl mx-auto px-4 py-16">
        <OreCard surface="panel" className="text-center py-12 space-y-2">
          <h1 className="text-2xl text-white">公开统计面板当前已关闭</h1>
          <p className="text-sm text-[#b1b2b5]">管理员可在后台「网站信息管理」中重新开启公开展示。</p>
        </OreCard>
      </div>
    );
  }

  const switchOs = async (nextOs: string) => {
    setOsTab(nextOs);
    setLoading(true);
    try {
      const qs = nextOs === "all" ? "" : `?os=${encodeURIComponent(nextOs)}`;
      const fresh = await clientApi<PublicStatsPayload>(`/api/public/stats${qs}`);
      setData(fresh);
    } finally {
      setLoading(false);
    }
  };

  const hw = data.hardware;
  const tel = data.telemetry;

  return (
    <div className="max-w-6xl mx-auto px-4 sm:px-6 py-10 space-y-8">
      <MaskReveal immediate>
        <div className="space-y-3">
          <OreTag tone="notice">HARDWARE & ENVIRONMENT SURVEY</OreTag>
          <h1 className="text-3xl sm:text-4xl font-bold text-white">
            社区硬件与启动器环境统计
          </h1>
          <p className="text-sm text-[#d0d1d4] max-w-3xl">
            参考 Steam Hardware Survey 透明原则：以下数据均来自用户主动确认授权的匿名硬件快照，不含任何账号或可追踪标识。
          </p>
        </div>
      </MaskReveal>

      <div className="grid grid-cols-2 lg:grid-cols-4 gap-4">
        <OreCard surface="panel">
          <div className="text-xs text-[#b1b2b5]">累计激活启动器</div>
          <div className="text-3xl font-mono text-[#a0e081] mt-1">
            <KineticCounter value={tel.total_activations} />
          </div>
        </OreCard>
        <OreCard surface="panel">
          <div className="text-xs text-[#b1b2b5]">月活跃设备 (MAU)</div>
          <div className="text-3xl font-mono text-[#8cb3ff] mt-1">
            <KineticCounter value={tel.mau} />
          </div>
        </OreCard>
        <OreCard surface="panel">
          <div className="text-xs text-[#b1b2b5]">硬件调查总样本</div>
          <div className="text-3xl font-mono text-[#ffe866] mt-1">
            <KineticCounter value={hw.total_submissions} />
          </div>
        </OreCard>
        <OreCard surface="panel">
          <div className="text-xs text-[#b1b2b5]">Steam Deck 激活数</div>
          <div className="text-3xl font-mono text-[#ac90f3] mt-1">
            <KineticCounter value={tel.steam_deck_count} />
          </div>
        </OreCard>
      </div>

      <div className="flex items-center justify-between flex-wrap gap-4">
        <div className="w-full max-w-2xl">
          <OreTabs
            equalWidth
            items={[
              { id: "all", label: "全部系统" },
              { id: "windows", label: "Windows" },
              { id: "linux", label: "Linux / SteamOS" },
              { id: "macos", label: "macOS" },
              { id: "android", label: "Android" },
            ]}
            activeId={osTab}
            onChange={switchOs}
          />
        </div>
        {loading && <span className="text-xs text-[#b1b2b5]">筛选刷新中...</span>}
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
        <DistributionPanel title="操作系统分布 (OS)" items={hw.os} tone="primary" />
        <DistributionPanel title="设备形态 (PC / Steam Deck / 掌机)" items={hw.form_factor} tone="realms" />
        <DistributionPanel title="物理内存档位 (RAM)" items={hw.ram_bucket} tone="info" />
        <DistributionPanel title="显卡厂商分布 (GPU Vendor)" items={hw.gpu_vendor} tone="gold" />
        <DistributionPanel title="显卡型号排行 (Top GPUs)" items={hw.gpu_model} tone="primary" />
        <DistributionPanel title="CPU 逻辑线程数" items={hw.cpu_cores} tone="info" />
        <DistributionPanel title="屏幕分辨率分布" items={hw.resolution} tone="realms" />
        <DistributionPanel title="手柄类型分布" items={hw.gamepad} tone="gold" />
        <DistributionPanel title="Java 主版本分布" items={hw.java_major} tone="primary" />
        <DistributionPanel title="常用加载器偏好" items={hw.preferred_loader} tone="info" />
      </div>
    </div>
  );
}
