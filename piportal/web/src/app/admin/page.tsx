"use client";

import React, { useEffect, useState } from "react";
import {
  Box,
  Button,
  Card,
  CardContent,
  CardHeader,
  Chip,
  CircularProgress,
  Divider,
  Grid,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  ToggleButton,
  ToggleButtonGroup,
  Typography,
} from "@mui/material";
import RefreshOutlinedIcon from "@mui/icons-material/RefreshOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import {
  DonutShareChart,
  MultiMetricAreaChart,
  ReleaseDownloadsBarChart,
} from "@/components/admin/AnalyticsCharts";
import { clientApi } from "@/lib/api";
import type {
  AdminDashboardResponse,
  AuditLogItem,
  ComprehensiveAnalyticsDto,
} from "@/lib/types";

export default function AdminDashboardPage() {
  const [days, setDays] = useState<number>(14);
  const [dash, setDash] = useState<AdminDashboardResponse | null>(null);
  const [analytics, setAnalytics] = useState<ComprehensiveAnalyticsDto | null>(null);
  const [logs, setLogs] = useState<AuditLogItem[]>([]);
  const [loading, setLoading] = useState(true);

  const load = async (windowDays = days) => {
    setLoading(true);
    try {
      const [d, a, l] = await Promise.all([
        clientApi<AdminDashboardResponse>("/api/admin/dashboard"),
        clientApi<ComprehensiveAnalyticsDto>(`/api/admin/analytics/summary?days=${windowDays}`),
        clientApi<AuditLogItem[]>("/api/admin/audit-logs"),
      ]);
      setDash(d);
      setAnalytics(a);
      setLogs(l);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load(days);
  }, []);

  const handleDaysChange = (_: React.MouseEvent<HTMLElement>, next: number | null) => {
    if (!next) return;
    setDays(next);
    load(next);
  };

  return (
    <AdminShell
      title="综合统计仪表盘"
      subtitle="全局洞察各平台包体下载、启动器激活转化、硬件调查回收、用户反馈与在线 Push 状态"
      actions={
        <>
          <ToggleButtonGroup
            size="small"
            exclusive
            value={days}
            onChange={handleDaysChange}
          >
            <ToggleButton value={7}>7 天</ToggleButton>
            <ToggleButton value={14}>14 天</ToggleButton>
            <ToggleButton value={30}>30 天</ToggleButton>
            <ToggleButton value={90}>90 天</ToggleButton>
          </ToggleButtonGroup>
          <Button
            variant="outlined"
            color="inherit"
            size="small"
            startIcon={<RefreshOutlinedIcon />}
            onClick={() => load(days)}
            disabled={loading}
          >
            刷新
          </Button>
        </>
      }
    >
      {!dash || !analytics ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : (
        <Stack spacing={3}>
          {/* 6 KPI Cards */}
          <Grid container spacing={2}>
            {[
              {
                label: "累计包体下载",
                value: analytics.total_downloads.toLocaleString(),
                sub: `近 ${analytics.window_days} 天 +${analytics.window_downloads}`,
                color: "#fbbf24",
              },
              {
                label: "累计激活设备",
                value: analytics.total_activations.toLocaleString(),
                sub: `今日 +${analytics.today_activations} · 转化率 ${analytics.activation_conversion_percent}%`,
                color: "#6cc349",
              },
              {
                label: "DAU / MAU",
                value: `${analytics.dau} / ${analytics.mau}`,
                sub: `WAU: ${analytics.wau} · Deck: ${analytics.steam_deck_count}`,
                color: "#60a5fa",
              },
              {
                label: "硬件调查样本",
                value: analytics.total_hardware_submissions.toLocaleString(),
                sub: `活跃调研活动 ${dash.active_campaigns} 个`,
                color: "#22d3ee",
              },
              {
                label: "用户反馈总数",
                value: analytics.total_feedbacks.toLocaleString(),
                sub: `待处理 ${analytics.open_feedbacks} · 均分 ${analytics.average_rating ?? "-"}`,
                color: "#c084fc",
              },
              {
                label: "在线 SSE 推送流",
                value: dash.connected_sse_clients.toLocaleString(),
                sub: `活跃推送消息 ${dash.active_push_messages} 条`,
                color: "#34d399",
              },
            ].map((kpi) => (
              <Grid key={kpi.label} size={{ xs: 6, md: 4, lg: 2 }}>
                <Card sx={{ height: "100%" }}>
                  <CardContent sx={{ p: 2.25, "&:last-child": { pb: 2.25 } }}>
                    <Typography variant="caption" color="text.secondary">
                      {kpi.label}
                    </Typography>
                    <Typography
                      variant="h5"
                      sx={{ fontFamily: "monospace", color: kpi.color, mt: 0.75, fontWeight: 700 }}
                    >
                      {kpi.value}
                    </Typography>
                    <Typography
                      variant="caption"
                      color="text.secondary"
                      sx={{ mt: 0.5, display: "block" }}
                    >
                      {kpi.sub}
                    </Typography>
                  </CardContent>
                </Card>
              </Grid>
            ))}
          </Grid>

          {/* Main Trend Chart + Platform Downloads Donut */}
          <Grid container spacing={2.5}>
            <Grid size={{ xs: 12, lg: 8 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader
                  title={`近 ${analytics.window_days} 天下载 / 激活 / 日活联合趋势`}
                  subheader="后端 SQLite 预聚合 + 15s 内存 TTL 缓存加速查询"
                />
                <Divider />
                <CardContent>
                  <MultiMetricAreaChart
                    data={analytics.timeline}
                    height={300}
                    series={["downloads", "activations", "dau"]}
                  />
                </CardContent>
              </Card>
            </Grid>

            <Grid size={{ xs: 12, lg: 4 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="各平台包体下载占比" />
                <Divider />
                <CardContent>
                  <DonutShareChart
                    items={analytics.downloads_by_os}
                    height={210}
                    emptyText="暂无平台下载记录"
                  />
                </CardContent>
              </Card>
            </Grid>
          </Grid>

          {/* Secondary Row: Version Downloads Bar + Activation OS Donut + Feedback Category Donut */}
          <Grid container spacing={2.5}>
            <Grid size={{ xs: 12, lg: 6 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="各版本累计下载量排行" />
                <Divider />
                <CardContent>
                  <ReleaseDownloadsBarChart items={analytics.downloads_by_release} height={240} />
                </CardContent>
              </Card>
            </Grid>
            <Grid size={{ xs: 12, md: 6, lg: 3 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="激活平台分布" />
                <Divider />
                <CardContent>
                  <DonutShareChart
                    items={analytics.activations_by_os}
                    height={190}
                    emptyText="暂无激活记录"
                  />
                </CardContent>
              </Card>
            </Grid>
            <Grid size={{ xs: 12, md: 6, lg: 3 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="用户反馈分类占比" />
                <Divider />
                <CardContent>
                  <DonutShareChart
                    items={analytics.feedback_by_category}
                    height={190}
                    emptyText="暂无反馈记录"
                  />
                </CardContent>
              </Card>
            </Grid>
          </Grid>

          {/* Audit Logs Table */}
          <Card>
            <CardHeader title="最近管理操作审计日志" />
            <TableContainer>
              <Table size="small">
                <TableHead>
                  <TableRow>
                    <TableCell>时间</TableCell>
                    <TableCell>操作者</TableCell>
                    <TableCell>动作</TableCell>
                    <TableCell>操作详情</TableCell>
                  </TableRow>
                </TableHead>
                <TableBody>
                  {logs.slice(0, 10).map((log) => (
                    <TableRow key={log.id} hover>
                      <TableCell
                        sx={{ fontFamily: "monospace", color: "text.secondary", whiteSpace: "nowrap" }}
                      >
                        {log.created_at.slice(0, 19).replace("T", " ")}
                      </TableCell>
                      <TableCell sx={{ fontWeight: 500 }}>{log.actor_username}</TableCell>
                      <TableCell>
                        <Chip label={log.action} size="small" variant="outlined" />
                      </TableCell>
                      <TableCell>{log.detail}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </TableContainer>
          </Card>
        </Stack>
      )}
    </AdminShell>
  );
}
