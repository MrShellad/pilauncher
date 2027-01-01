"use client";

import React, { memo } from "react";
import { Box, Stack, Typography } from "@mui/material";
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  Cell,
  Legend,
  Pie,
  PieChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type {
  AnalyticsTimelinePoint,
  DistributionItem,
  ReleaseDownloadStat,
} from "@/lib/types";

export const CHART_PALETTE = [
  "#52a535",
  "#3b82f6",
  "#a855f7",
  "#f59e0b",
  "#06b6d4",
  "#ef4444",
  "#10b981",
  "#ec4899",
];

const TOOLTIP_STYLE: React.CSSProperties = {
  backgroundColor: "#14171f",
  border: "1px solid #2e3445",
  borderRadius: 8,
  color: "#f3f4f6",
  fontSize: 12,
};

export const MultiMetricAreaChart = memo(function MultiMetricAreaChart({
  data,
  height = 290,
  series = ["downloads", "activations", "dau"],
}: {
  data: AnalyticsTimelinePoint[];
  height?: number;
  series?: Array<"downloads" | "activations" | "dau" | "feedbacks" | "hardware_submissions">;
}) {
  const formatted = data.map((d) => ({ ...d, shortDate: d.date.slice(5) }));

  const meta: Record<
    "downloads" | "activations" | "dau" | "feedbacks" | "hardware_submissions",
    { name: string; color: string }
  > = {
    downloads: { name: "包体下载", color: "#f59e0b" },
    activations: { name: "新增激活", color: "#52a535" },
    dau: { name: "日活 (DAU)", color: "#3b82f6" },
    feedbacks: { name: "用户反馈", color: "#a855f7" },
    hardware_submissions: { name: "硬件调查", color: "#06b6d4" },
  };

  return (
    <Box sx={{ width: "100%", height }}>
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={formatted} margin={{ top: 10, right: 16, left: -12, bottom: 0 }}>
          <defs>
            {series.map((key) => (
              <linearGradient key={key} id={`grad-${key}`} x1="0" y1="0" x2="0" y2="1">
                <stop offset="5%" stopColor={meta[key].color} stopOpacity={0.34} />
                <stop offset="95%" stopColor={meta[key].color} stopOpacity={0.02} />
              </linearGradient>
            ))}
          </defs>
          <CartesianGrid strokeDasharray="3 3" stroke="#232836" vertical={false} />
          <XAxis dataKey="shortDate" stroke="#6b7280" tick={{ fontSize: 11 }} />
          <YAxis allowDecimals={false} stroke="#6b7280" tick={{ fontSize: 11 }} />
          <Tooltip contentStyle={TOOLTIP_STYLE} />
          <Legend wrapperStyle={{ fontSize: 12, paddingTop: 8 }} />
          {series.map((key) => (
            <Area
              key={key}
              type="monotone"
              dataKey={key}
              name={meta[key].name}
              stroke={meta[key].color}
              strokeWidth={2}
              fill={`url(#grad-${key})`}
              isAnimationActive={false}
            />
          ))}
        </AreaChart>
      </ResponsiveContainer>
    </Box>
  );
});

export const DonutShareChart = memo(function DonutShareChart({
  items,
  height = 240,
  emptyText = "暂无统计数据",
}: {
  items: DistributionItem[];
  height?: number;
  emptyText?: string;
}) {
  if (!items || items.length === 0) {
    return (
      <Box
        sx={{
          height,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Typography variant="body2" color="text.secondary">
          {emptyText}
        </Typography>
      </Box>
    );
  }

  return (
    <Box sx={{ width: "100%" }}>
      <Box sx={{ width: "100%", height }}>
        <ResponsiveContainer width="100%" height="100%">
          <PieChart>
            <Pie
              data={items}
              dataKey="count"
              nameKey="label"
              cx="50%"
              cy="50%"
              innerRadius={52}
              outerRadius={82}
              paddingAngle={2}
              isAnimationActive={false}
            >
              {items.map((item, idx) => (
                <Cell key={item.label} fill={CHART_PALETTE[idx % CHART_PALETTE.length]} />
              ))}
            </Pie>
            <Tooltip
              contentStyle={TOOLTIP_STYLE}
              formatter={(value, name) => [`${value}`, `${name}`]}
            />
          </PieChart>
        </ResponsiveContainer>
      </Box>
      <Stack spacing={0.75} sx={{ mt: 1 }}>
        {items.slice(0, 6).map((item, idx) => (
          <Stack
            key={item.label}
            direction="row"
            sx={{ alignItems: "center", justifyContent: "space-between", fontSize: 12 }}
          >
            <Stack direction="row" spacing={1} sx={{ alignItems: "center", minWidth: 0 }}>
              <Box
                sx={{
                  width: 10,
                  height: 10,
                  borderRadius: "2px",
                  flexShrink: 0,
                  bgcolor: CHART_PALETTE[idx % CHART_PALETTE.length],
                }}
              />
              <Typography variant="caption" noWrap>
                {item.label}
              </Typography>
            </Stack>
            <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
              {item.count} ({item.percent.toFixed(1)}%)
            </Typography>
          </Stack>
        ))}
      </Stack>
    </Box>
  );
});

export const HorizontalBarRankChart = memo(function HorizontalBarRankChart({
  items,
  color = "#52a535",
  height = 240,
  emptyText = "暂无分布数据",
}: {
  items: DistributionItem[];
  color?: string;
  height?: number;
  emptyText?: string;
}) {
  if (!items || items.length === 0) {
    return (
      <Box sx={{ height, display: "flex", alignItems: "center", justifyContent: "center" }}>
        <Typography variant="body2" color="text.secondary">
          {emptyText}
        </Typography>
      </Box>
    );
  }

  const sliced = items.slice(0, 8);
  return (
    <Box sx={{ width: "100%", height: Math.max(height, sliced.length * 32 + 24) }}>
      <ResponsiveContainer width="100%" height="100%">
        <BarChart
          data={sliced}
          layout="vertical"
          margin={{ top: 4, right: 20, left: 8, bottom: 4 }}
        >
          <CartesianGrid strokeDasharray="3 3" stroke="#232836" horizontal={false} />
          <XAxis type="number" allowDecimals={false} stroke="#6b7280" tick={{ fontSize: 11 }} />
          <YAxis
            type="category"
            dataKey="label"
            width={126}
            stroke="#9ca3af"
            tick={{ fontSize: 11 }}
          />
          <Tooltip
            contentStyle={TOOLTIP_STYLE}
            formatter={(val, _name, item) => [
              `${val} (${(item.payload as DistributionItem).percent.toFixed(1)}%)`,
              "数量",
            ]}
          />
          <Bar dataKey="count" fill={color} radius={[0, 4, 4, 0]} maxBarSize={20} isAnimationActive={false} />
        </BarChart>
      </ResponsiveContainer>
    </Box>
  );
});

export const ReleaseDownloadsBarChart = memo(function ReleaseDownloadsBarChart({
  items,
  height = 240,
}: {
  items: ReleaseDownloadStat[];
  height?: number;
}) {
  if (!items || items.length === 0) {
    return (
      <Box sx={{ height, display: "flex", alignItems: "center", justifyContent: "center" }}>
        <Typography variant="body2" color="text.secondary">
          暂无版本下载数据
        </Typography>
      </Box>
    );
  }

  return (
    <Box sx={{ width: "100%", height }}>
      <ResponsiveContainer width="100%" height="100%">
        <BarChart data={items} margin={{ top: 8, right: 16, left: -12, bottom: 4 }}>
          <CartesianGrid strokeDasharray="3 3" stroke="#232836" vertical={false} />
          <XAxis dataKey="version" stroke="#9ca3af" tick={{ fontSize: 11 }} />
          <YAxis allowDecimals={false} stroke="#6b7280" tick={{ fontSize: 11 }} />
          <Tooltip contentStyle={TOOLTIP_STYLE} />
          <Bar
            dataKey="downloads"
            name="累计下载次数"
            fill="#3b82f6"
            radius={[4, 4, 0, 0]}
            maxBarSize={36}
            isAnimationActive={false}
          />
        </BarChart>
      </ResponsiveContainer>
    </Box>
  );
});
