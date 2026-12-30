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
  Grid,
  LinearProgress,
  Paper,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tooltip,
  Typography,
} from "@mui/material";
import RefreshOutlinedIcon from "@mui/icons-material/RefreshOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { clientApi } from "@/lib/api";
import type { AdminDashboardResponse, AuditLogItem } from "@/lib/types";

export default function AdminDashboardPage() {
  const [dash, setDash] = useState<AdminDashboardResponse | null>(null);
  const [logs, setLogs] = useState<AuditLogItem[]>([]);
  const [loading, setLoading] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      const [d, l] = await Promise.all([
        clientApi<AdminDashboardResponse>("/api/admin/dashboard"),
        clientApi<AuditLogItem[]>("/api/admin/audit-logs"),
      ]);
      setDash(d);
      setLogs(l);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const maxSeries = Math.max(
    1,
    ...(dash?.telemetry.daily_series.map((p) => Math.max(p.activations, p.dau)) || [1])
  );

  return (
    <AdminShell
      title="数据仪表盘"
      subtitle="实时概览启动器激活量、包体下载、硬件调查回收与在线 Push 客户端状态"
      actions={
        <Button
          variant="outlined"
          color="inherit"
          size="small"
          startIcon={<RefreshOutlinedIcon />}
          onClick={load}
          disabled={loading}
        >
          {loading ? "刷新中..." : "刷新数据"}
        </Button>
      }
    >
      {!dash ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : (
        <Stack spacing={3}>
          {/* 6 KPI Cards */}
          <Grid container spacing={2}>
            {[
              {
                label: "累计激活设备",
                value: dash.telemetry.total_activations.toLocaleString(),
                sub: `今日 +${dash.telemetry.today_activations}`,
                color: "#6cc349",
              },
              {
                label: "DAU / MAU",
                value: `${dash.telemetry.dau} / ${dash.telemetry.mau}`,
                sub: `WAU: ${dash.telemetry.wau}`,
                color: "#60a5fa",
              },
              {
                label: "总包体下载",
                value: dash.telemetry.total_downloads.toLocaleString(),
                sub: `已发布 ${dash.published_releases} 个版本`,
                color: "#fbbf24",
              },
              {
                label: "硬件调查样本",
                value: dash.total_hardware_submissions.toLocaleString(),
                sub: `活跃活动 ${dash.active_campaigns} 个`,
                color: "#a78bfa",
              },
              {
                label: "活跃 Push 消息",
                value: dash.active_push_messages.toLocaleString(),
                sub: "支持定向与随时撤回",
                color: "#f3f4f6",
              },
              {
                label: "在线 SSE 长连接",
                value: dash.connected_sse_clients.toLocaleString(),
                sub: "实时推送直连数",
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
                    <Typography variant="caption" color="text.secondary" sx={{ mt: 0.5, display: "block" }}>
                      {kpi.sub}
                    </Typography>
                  </CardContent>
                </Card>
              </Grid>
            ))}
          </Grid>

          {/* 14-day Trend + OS Distribution */}
          <Grid container spacing={2.5}>
            <Grid size={{ xs: 12, lg: 8 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader
                  title="近 14 天新增激活与日活趋势"
                  action={
                    <Stack direction="row" spacing={1.5} sx={{ alignItems: "center" }}>
                      <Chip
                        size="small"
                        label="新增激活"
                        sx={{ bgcolor: "rgba(82,165,53,0.18)", color: "#86efac" }}
                      />
                      <Chip
                        size="small"
                        label="DAU"
                        sx={{ bgcolor: "rgba(59,130,246,0.18)", color: "#93c5fd" }}
                      />
                    </Stack>
                  }
                />
                <CardContent>
                  <Paper
                    sx={{
                      p: 2.5,
                      height: 220,
                      bgcolor: "#0f1219",
                      display: "flex",
                      alignItems: "flex-end",
                      gap: 1,
                    }}
                  >
                    {dash.telemetry.daily_series.map((point) => (
                      <Tooltip
                        key={point.date}
                        title={`${point.date} · 新增激活: ${point.activations} · DAU: ${point.dau}`}
                        arrow
                      >
                        <Box
                          sx={{
                            flex: 1,
                            height: "100%",
                            display: "flex",
                            flexDirection: "column",
                            alignItems: "center",
                            justifyContent: "flex-end",
                            gap: 0.75,
                          }}
                        >
                          <Box
                            sx={{
                              flex: 1,
                              width: "100%",
                              display: "flex",
                              alignItems: "flex-end",
                              justifyContent: "center",
                              gap: 0.5,
                            }}
                          >
                            <Box
                              sx={{
                                width: 8,
                                borderRadius: "3px 3px 0 0",
                                bgcolor: "#52a535",
                                height: `${Math.max(4, (point.activations / maxSeries) * 100)}%`,
                                transition: "height 300ms ease",
                              }}
                            />
                            <Box
                              sx={{
                                width: 8,
                                borderRadius: "3px 3px 0 0",
                                bgcolor: "#3b82f6",
                                height: `${Math.max(4, (point.dau / maxSeries) * 100)}%`,
                                transition: "height 300ms ease",
                              }}
                            />
                          </Box>
                          <Typography variant="caption" color="text.secondary" sx={{ fontSize: 10 }}>
                            {point.date.slice(5)}
                          </Typography>
                        </Box>
                      </Tooltip>
                    ))}
                  </Paper>
                </CardContent>
              </Card>
            </Grid>

            <Grid size={{ xs: 12, lg: 4 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="激活操作系统分布" />
                <CardContent>
                  {dash.telemetry.os_distribution.length === 0 ? (
                    <Typography variant="body2" color="text.secondary" sx={{ py: 6, textAlign: "center" }}>
                      尚无激活设备，可前往「激活与活跃统计」页模拟客户端上报。
                    </Typography>
                  ) : (
                    <Stack spacing={2}>
                      {dash.telemetry.os_distribution.map((item) => (
                        <Box key={item.label}>
                          <Stack direction="row" sx={{ justifyContent: "space-between", mb: 0.75 }}>
                            <Typography variant="body2">{item.label}</Typography>
                            <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
                              {item.count} ({item.percent.toFixed(1)}%)
                            </Typography>
                          </Stack>
                          <LinearProgress
                            variant="determinate"
                            value={item.percent}
                            sx={{ height: 8, borderRadius: 1, bgcolor: "#262b36" }}
                          />
                        </Box>
                      ))}
                    </Stack>
                  )}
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
                  {logs.slice(0, 12).map((log) => (
                    <TableRow key={log.id} hover>
                      <TableCell sx={{ fontFamily: "monospace", color: "text.secondary", whiteSpace: "nowrap" }}>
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
