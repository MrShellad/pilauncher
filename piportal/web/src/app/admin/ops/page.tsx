"use client";

import React, { useEffect, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  CardHeader,
  Chip,
  CircularProgress,
  Divider,
  Grid,
  Paper,
  Snackbar,
  Stack,
  Typography,
} from "@mui/material";
import CachedOutlinedIcon from "@mui/icons-material/CachedOutlined";
import CleaningServicesOutlinedIcon from "@mui/icons-material/CleaningServicesOutlined";
import DownloadOutlinedIcon from "@mui/icons-material/DownloadOutlined";
import RefreshOutlinedIcon from "@mui/icons-material/RefreshOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { useAdminContext } from "@/components/admin/AdminPersistentFrame";
import { clientApi, formatBytes } from "@/lib/api";
import type { OpsStatusResponse, OrphanCleanupResponse } from "@/lib/types";

function formatUptime(sec: number): string {
  const days = Math.floor(sec / 86400);
  const hours = Math.floor((sec % 86400) / 3600);
  const mins = Math.floor((sec % 3600) / 60);
  if (days > 0) return `${days} 天 ${hours} 小时`;
  if (hours > 0) return `${hours} 小时 ${mins} 分钟`;
  return `${mins} 分钟 ${sec % 60} 秒`;
}

export default function AdminOpsPage() {
  const { me } = useAdminContext();
  const isOwner = me?.role === "owner";

  const [status, setStatus] = useState<OpsStatusResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [clearingCache, setClearingCache] = useState(false);
  const [cleaningOrphans, setCleaningOrphans] = useState(false);
  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" | "info" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  const load = async () => {
    setLoading(true);
    try {
      const res = await clientApi<OpsStatusResponse>("/api/admin/ops/status");
      setStatus(res);
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "加载系统状态失败",
        severity: "error",
      });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const clearCache = async () => {
    setClearingCache(true);
    try {
      await clientApi("/api/admin/ops/cache/clear", { method: "POST" });
      setSnack({ open: true, msg: "内存 TTL 缓存已清空，所有公开与分析接口将立即刷新。", severity: "success" });
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "清理缓存失败",
        severity: "error",
      });
    } finally {
      setClearingCache(false);
    }
  };

  const cleanupOrphans = async () => {
    if (!confirm("确认扫描并永久删除上传目录中未被任何包体或媒体素材引用的孤儿文件？")) return;
    setCleaningOrphans(true);
    try {
      const res = await clientApi<OrphanCleanupResponse>("/api/admin/ops/cleanup-orphans", {
        method: "POST",
      });
      setSnack({
        open: true,
        msg: `已清理 ${res.removed_files} 个孤儿文件，释放 ${formatBytes(res.freed_bytes)} 磁盘空间。`,
        severity: "success",
      });
      await load();
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "清理失败",
        severity: "error",
      });
    } finally {
      setCleaningOrphans(false);
    }
  };

  return (
    <AdminShell
      title="系统运维与备份工具"
      subtitle="监控 SQLite 存储与上传目录占用、在线导出一致性数据库备份、清理孤儿文件与刷新内存缓存"
      actions={
        <Button
          size="small"
          variant="outlined"
          color="inherit"
          startIcon={<RefreshOutlinedIcon />}
          onClick={load}
        >
          刷新状态
        </Button>
      }
    >
      {loading && !status ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : status ? (
        <Stack spacing={3}>
          {/* Top Health KPIs */}
          <Grid container spacing={2}>
            <Grid size={{ xs: 6, md: 3 }}>
              <Card>
                <CardContent>
                  <Typography variant="caption" color="text.secondary">
                    服务端连续运行
                  </Typography>
                  <Typography variant="h6" sx={{ fontFamily: "monospace", fontWeight: 700, color: "#6cc349", mt: 0.5 }}>
                    {formatUptime(status.uptime_seconds)}
                  </Typography>
                  <Typography variant="caption" color="text.secondary">
                    PiPortal Server v{status.server_version}
                  </Typography>
                </CardContent>
              </Card>
            </Grid>
            <Grid size={{ xs: 6, md: 3 }}>
              <Card>
                <CardContent>
                  <Typography variant="caption" color="text.secondary">
                    SQLite 数据库（含 WAL）
                  </Typography>
                  <Typography variant="h6" sx={{ fontFamily: "monospace", fontWeight: 700, color: "#38bdf8", mt: 0.5 }}>
                    {formatBytes(status.db_size_bytes)}
                  </Typography>
                  <Typography variant="caption" color="text.secondary">
                    WAL 高并发模式运行中
                  </Typography>
                </CardContent>
              </Card>
            </Grid>
            <Grid size={{ xs: 6, md: 3 }}>
              <Card>
                <CardContent>
                  <Typography variant="caption" color="text.secondary">
                    上传存储占用（包体 + 媒体）
                  </Typography>
                  <Typography variant="h6" sx={{ fontFamily: "monospace", fontWeight: 700, color: "#f59e0b", mt: 0.5 }}>
                    {formatBytes(status.uploads_size_bytes)}
                  </Typography>
                  <Typography variant="caption" color="text.secondary">
                    共 {status.uploads_file_count} 个磁盘文件
                  </Typography>
                </CardContent>
              </Card>
            </Grid>
            <Grid size={{ xs: 6, md: 3 }}>
              <Card>
                <CardContent>
                  <Typography variant="caption" color="text.secondary">
                    实时在线 SSE 客户端
                  </Typography>
                  <Typography variant="h6" sx={{ fontFamily: "monospace", fontWeight: 700, color: "#a855f7", mt: 0.5 }}>
                    {status.connected_sse_clients}
                  </Typography>
                  <Typography variant="caption" color="text.secondary">
                    孤儿冗余文件：{status.orphan_file_count} 个 ({formatBytes(status.orphan_bytes)})
                  </Typography>
                </CardContent>
              </Card>
            </Grid>
          </Grid>

          {/* Maintenance Action Cards */}
          <Grid container spacing={2.5}>
            <Grid size={{ xs: 12, lg: 4 }}>
              <Card sx={{ height: "100%", display: "flex", flexDirection: "column" }}>
                <CardHeader
                  title="SQLite 一致性快照备份"
                  subheader="底层执行 WAL 安全的 VACUUM INTO，不阻塞线上读写"
                />
                <Divider />
                <CardContent sx={{ flex: 1 }}>
                  <Stack spacing={1.5}>
                    <Typography variant="body2" color="text.secondary">
                      推荐下载「脱敏备份」：自动剔除快照中的活跃会话 Token 与 API Key 哈希，适合归档与跨环境迁移。
                    </Typography>
                    {!isOwner && (
                      <Alert severity="info">仅 owner 角色允许导出数据库快照。</Alert>
                    )}
                    <Stack spacing={1} sx={{ pt: 1 }}>
                      <Button
                        component="a"
                        href="/api/admin/ops/backup/sqlite?sanitized=true"
                        variant="contained"
                        startIcon={<DownloadOutlinedIcon />}
                        disabled={!isOwner}
                        fullWidth
                      >
                        下载脱敏数据库备份 (.db)
                      </Button>
                      <Button
                        component="a"
                        href="/api/admin/ops/backup/sqlite?sanitized=false"
                        variant="outlined"
                        color="inherit"
                        startIcon={<DownloadOutlinedIcon />}
                        disabled={!isOwner}
                        fullWidth
                      >
                        下载完整数据库快照 (.db)
                      </Button>
                    </Stack>
                  </Stack>
                </CardContent>
              </Card>
            </Grid>

            <Grid size={{ xs: 12, lg: 4 }}>
              <Card sx={{ height: "100%", display: "flex", flexDirection: "column" }}>
                <CardHeader
                  title="孤儿上传文件扫描与清理"
                  subheader="比对磁盘目录与包体/媒体表，安全回收未引用残留"
                />
                <Divider />
                <CardContent sx={{ flex: 1 }}>
                  <Stack spacing={2}>
                    <Paper variant="outlined" sx={{ p: 2, bgcolor: "#11141c" }}>
                      <Stack direction="row" sx={{ justifyContent: "space-between", alignItems: "center" }}>
                        <Typography variant="body2">当前检测到孤儿文件</Typography>
                        <Chip
                          size="small"
                          color={status.orphan_file_count > 0 ? "warning" : "success"}
                          label={`${status.orphan_file_count} 个 · ${formatBytes(status.orphan_bytes)}`}
                        />
                      </Stack>
                    </Paper>
                    <Typography variant="body2" color="text.secondary">
                      上传中断残留的临时 `.part` 文件或历史未清理的孤立二进制文件可通过此操作一键安全回收。
                    </Typography>
                    <Button
                      variant="outlined"
                      color="warning"
                      startIcon={<CleaningServicesOutlinedIcon />}
                      disabled={!isOwner || cleaningOrphans || status.orphan_file_count === 0}
                      onClick={cleanupOrphans}
                      fullWidth
                    >
                      {cleaningOrphans ? "清理中..." : "立即清理孤儿文件"}
                    </Button>
                  </Stack>
                </CardContent>
              </Card>
            </Grid>

            <Grid size={{ xs: 12, lg: 4 }}>
              <Card sx={{ height: "100%", display: "flex", flexDirection: "column" }}>
                <CardHeader
                  title="内存 TTL 缓存控制"
                  subheader="管理官网聚合与统计分析接口的高速内存缓存"
                />
                <Divider />
                <CardContent sx={{ flex: 1 }}>
                  <Stack spacing={2}>
                    <Typography variant="body2" color="text.secondary">
                      PiPortal 默认对高频只读接口（`/api/public/site`、`/api/public/releases`、`/api/admin/analytics/summary`）启用 15 秒内存缓存以降低 SQLite 负载。修改外部配置后可手动强制刷新。
                    </Typography>
                    <Button
                      variant="outlined"
                      color="info"
                      startIcon={<CachedOutlinedIcon />}
                      disabled={clearingCache}
                      onClick={clearCache}
                      fullWidth
                    >
                      {clearingCache ? "刷新中..." : "清空全部内存缓存"}
                    </Button>
                  </Stack>
                </CardContent>
              </Card>
            </Grid>
          </Grid>

          {/* Database Table Inventory */}
          <Card>
            <CardHeader title="核心数据表记录概览" />
            <Divider />
            <CardContent>
              <Grid container spacing={1.5}>
                {[
                  ["发布版本 (releases)", status.table_counts.releases],
                  ["下载包体 (artifacts)", status.table_counts.artifacts],
                  ["媒体素材 (media_assets)", status.table_counts.media_assets],
                  ["客户端激活 (installations)", status.table_counts.installations],
                  ["硬件调查 (hardware)", status.table_counts.hardware_submissions],
                  ["用户反馈 (feedbacks)", status.table_counts.feedbacks],
                  ["崩溃日志 (crash_reports)", status.table_counts.crash_reports],
                  ["推送消息 (push_messages)", status.table_counts.push_messages],
                  ["审计日志 (audit_logs)", status.table_counts.audit_logs],
                  ["活跃会话 (sessions)", status.table_counts.active_sessions],
                  ["有效 CI Token (api_keys)", status.table_counts.api_keys],
                  ["启用 Webhook (webhooks)", status.table_counts.webhooks],
                ].map(([label, count]) => (
                  <Grid key={label as string} size={{ xs: 6, sm: 4, md: 3 }}>
                    <Paper variant="outlined" sx={{ p: 1.5, bgcolor: "rgba(255,255,255,0.02)" }}>
                      <Typography variant="caption" color="text.secondary" sx={{ display: "block" }}>
                        {label}
                      </Typography>
                      <Typography variant="h6" sx={{ fontFamily: "monospace", fontWeight: 700, mt: 0.25 }}>
                        {(count as number).toLocaleString()}
                      </Typography>
                    </Paper>
                  </Grid>
                ))}
              </Grid>
            </CardContent>
          </Card>
        </Stack>
      ) : null}

      <Snackbar
        open={snack.open}
        autoHideDuration={4000}
        onClose={() => setSnack((s) => ({ ...s, open: false }))}
        anchorOrigin={{ vertical: "bottom", horizontal: "right" }}
      >
        <Alert
          severity={snack.severity}
          variant="filled"
          onClose={() => setSnack((s) => ({ ...s, open: false }))}
        >
          {snack.msg}
        </Alert>
      </Snackbar>
    </AdminShell>
  );
}
