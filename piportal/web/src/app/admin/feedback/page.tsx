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
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Divider,
  Grid,
  IconButton,
  MenuItem,
  Paper,
  Rating,
  Snackbar,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import DownloadOutlinedIcon from "@mui/icons-material/DownloadOutlined";
import EditOutlinedIcon from "@mui/icons-material/EditOutlined";
import PlayArrowOutlinedIcon from "@mui/icons-material/PlayArrowOutlined";
import RefreshOutlinedIcon from "@mui/icons-material/RefreshOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { DonutShareChart } from "@/components/admin/AnalyticsCharts";
import { clientApi } from "@/lib/api";
import type {
  ComprehensiveAnalyticsDto,
  FeedbackItemDto,
  FeedbackListResponse,
} from "@/lib/types";

const CATEGORY_LABELS: Record<string, string> = {
  bug: "缺陷 Bug",
  feature: "功能建议",
  performance: "性能/卡顿",
  handheld: "掌机/手柄",
  other: "其他",
};

const STATUS_COLOR: Record<string, "error" | "warning" | "success" | "default"> = {
  open: "error",
  triaged: "warning",
  resolved: "success",
  closed: "default",
};

export default function AdminFeedbackPage() {
  const [listData, setListData] = useState<FeedbackListResponse | null>(null);
  const [analytics, setAnalytics] = useState<ComprehensiveAnalyticsDto | null>(null);
  const [statusFilter, setStatusFilter] = useState("all");
  const [categoryFilter, setCategoryFilter] = useState("all");
  const [osFilter, setOsFilter] = useState("all");
  const [keyword, setKeyword] = useState("");
  const [loading, setLoading] = useState(true);
  const [snack, setSnack] = useState({ open: false, msg: "" });

  // Edit / Detail dialog
  const [editing, setEditing] = useState<FeedbackItemDto | null>(null);
  const [editStatus, setEditStatus] = useState("open");
  const [editNote, setEditNote] = useState("");

  const load = async (
    st = statusFilter,
    cat = categoryFilter,
    os = osFilter,
    q = keyword
  ) => {
    setLoading(true);
    try {
      const qs = new URLSearchParams();
      if (st !== "all") qs.set("status", st);
      if (cat !== "all") qs.set("category", cat);
      if (os !== "all") qs.set("os", os);
      if (q.trim()) qs.set("q", q.trim());

      const [fb, ana] = await Promise.all([
        clientApi<FeedbackListResponse>(`/api/admin/feedback?${qs.toString()}`),
        clientApi<ComprehensiveAnalyticsDto>("/api/admin/analytics/summary?days=30"),
      ]);
      setListData(fb);
      setAnalytics(ana);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const openEditor = (item: FeedbackItemDto) => {
    setEditing(item);
    setEditStatus(item.status);
    setEditNote(item.admin_note || "");
  };

  const saveEdit = async () => {
    if (!editing) return;
    await clientApi(`/api/admin/feedback/${editing.id}`, {
      method: "PUT",
      body: JSON.stringify({
        status: editStatus,
        admin_note: editNote.trim() || null,
      }),
    });
    setEditing(null);
    setSnack({ open: true, msg: "反馈状态与处理备注已更新。" });
    await load();
  };

  const removeItem = async (id: string) => {
    if (!confirm("确认删除这条用户反馈？")) return;
    await clientApi(`/api/admin/feedback/${id}`, { method: "DELETE" });
    setSnack({ open: true, msg: "反馈记录已删除。" });
    await load();
  };

  const simulateFeedback = async () => {
    const samples = [
      {
        category: "handheld",
        title: "Steam Deck 焦点导航非常跟手",
        message: "在 1280x800 下手柄切换 Modrinth 列表非常流畅，建议在下载页也加一个快捷过滤键。",
        rating: 5,
        os: "linux",
        arch: "x64",
        device_form_factor: "steam_deck",
        is_steam_deck: true,
      },
      {
        category: "bug",
        title: "切换离线账号后皮肤缓存未立即刷新",
        message: "本地切换离线档案时预览仍显示上一角色头像，重新进入首页后恢复正常。",
        rating: 4,
        os: "windows",
        arch: "x64",
        device_form_factor: "desktop",
        is_steam_deck: false,
      },
      {
        category: "performance",
        title: "整合包批量下载并发占用较高",
        message: "弱网环境下 16 并发容易触发超时重试，希望自动根据丢包率回退并发数。",
        rating: 4,
        os: "macos",
        arch: "arm64",
        device_form_factor: "desktop",
        is_steam_deck: false,
      },
    ];
    const s = samples[Math.floor(Math.random() * samples.length)];
    await clientApi("/api/v1/feedback", {
      method: "POST",
      body: JSON.stringify({
        install_id: `sim-fb-${Math.random().toString(36).slice(2, 10)}`,
        ...s,
        app_version: "0.1.0-alpha.1",
        channel: "alpha",
        locale: "zh-CN",
        diagnostics_summary: "gpu=Vulkan; mem=16GB; java=21",
      }),
    });
    setSnack({ open: true, msg: `已模拟收集 1 条用户反馈（${s.title}）` });
    await load();
  };

  return (
    <AdminShell
      title="用户反馈收集与工单中心"
      subtitle="统一收集来自启动器客户端的缺陷报告、功能建议与满意度评分（自动脱敏敏感 Token）"
      actions={
        <>
          <Button
            variant="contained"
            color="warning"
            size="small"
            startIcon={<PlayArrowOutlinedIcon />}
            onClick={simulateFeedback}
          >
            模拟客户端反馈
          </Button>
          <Button
            component="a"
            href="/api/admin/feedback/export"
            variant="outlined"
            color="inherit"
            size="small"
            startIcon={<DownloadOutlinedIcon />}
          >
            导出 CSV
          </Button>
          <Button
            variant="outlined"
            color="inherit"
            size="small"
            startIcon={<RefreshOutlinedIcon />}
            onClick={() => load()}
            disabled={loading}
          >
            刷新
          </Button>
        </>
      }
    >
      <Stack spacing={3}>
        {/* Top Summary + Charts */}
        <Grid container spacing={2.5}>
          <Grid size={{ xs: 12, lg: 4 }}>
            <Stack spacing={2} sx={{ height: "100%" }}>
              <Card>
                <CardContent>
                  <Typography variant="caption" color="text.secondary">
                    累计收集用户反馈
                  </Typography>
                  <Typography variant="h4" sx={{ fontFamily: "monospace", fontWeight: 700, mt: 0.5 }}>
                    {listData?.total ?? 0}
                  </Typography>
                  <Typography variant="caption" color="error.light">
                    待处理（Open / Triaged）：{listData?.open_count ?? 0}
                  </Typography>
                </CardContent>
              </Card>
              <Card sx={{ flex: 1 }}>
                <CardContent>
                  <Typography variant="caption" color="text.secondary">
                    用户平均满意度评分
                  </Typography>
                  <Stack direction="row" spacing={1.5} sx={{ alignItems: "center", mt: 1 }}>
                    <Typography
                      variant="h4"
                      color="warning.main"
                      sx={{ fontFamily: "monospace", fontWeight: 700 }}
                    >
                      {listData?.average_rating ? listData.average_rating.toFixed(2) : "-"}
                    </Typography>
                    <Rating
                      value={listData?.average_rating ?? 0}
                      precision={0.5}
                      readOnly
                      size="small"
                    />
                  </Stack>
                  <Typography variant="caption" color="text.secondary" sx={{ mt: 1, display: "block" }}>
                    客户端上报端点：POST /api/v1/feedback
                  </Typography>
                </CardContent>
              </Card>
            </Stack>
          </Grid>

          <Grid size={{ xs: 12, md: 6, lg: 4 }}>
            <Card sx={{ height: "100%" }}>
              <CardHeader title="反馈类型分布" titleTypographyProps={{ variant: "subtitle2" }} />
              <Divider />
              <CardContent>
                <DonutShareChart
                  items={(analytics?.feedback_by_category || []).map((i) => ({
                    ...i,
                    label: CATEGORY_LABELS[i.label] || i.label,
                  }))}
                  height={200}
                  emptyText="暂无用户反馈数据"
                />
              </CardContent>
            </Card>
          </Grid>

          <Grid size={{ xs: 12, md: 6, lg: 4 }}>
            <Card sx={{ height: "100%" }}>
              <CardHeader title="反馈来源平台 (OS)" titleTypographyProps={{ variant: "subtitle2" }} />
              <Divider />
              <CardContent>
                <DonutShareChart
                  items={analytics?.feedback_by_os || []}
                  height={200}
                  emptyText="暂无平台分布数据"
                />
              </CardContent>
            </Card>
          </Grid>
        </Grid>

        {/* Filter Bar */}
        <Paper sx={{ p: 2 }}>
          <Grid container spacing={2} sx={{ alignItems: "center" }}>
            <Grid size={{ xs: 12, sm: 3 }}>
              <TextField
                select
                label="工单状态"
                size="small"
                value={statusFilter}
                onChange={(e) => {
                  setStatusFilter(e.target.value);
                  load(e.target.value, categoryFilter, osFilter, keyword);
                }}
                fullWidth
              >
                <MenuItem value="all">全部状态</MenuItem>
                <MenuItem value="open">open（待处理）</MenuItem>
                <MenuItem value="triaged">triaged（已跟进）</MenuItem>
                <MenuItem value="resolved">resolved（已解决）</MenuItem>
                <MenuItem value="closed">closed（已关闭）</MenuItem>
              </TextField>
            </Grid>
            <Grid size={{ xs: 12, sm: 3 }}>
              <TextField
                select
                label="反馈类型"
                size="small"
                value={categoryFilter}
                onChange={(e) => {
                  setCategoryFilter(e.target.value);
                  load(statusFilter, e.target.value, osFilter, keyword);
                }}
                fullWidth
              >
                <MenuItem value="all">全部分类</MenuItem>
                <MenuItem value="bug">缺陷 Bug</MenuItem>
                <MenuItem value="feature">功能建议</MenuItem>
                <MenuItem value="performance">性能/卡顿</MenuItem>
                <MenuItem value="handheld">掌机/手柄</MenuItem>
                <MenuItem value="other">其他</MenuItem>
              </TextField>
            </Grid>
            <Grid size={{ xs: 12, sm: 2 }}>
              <TextField
                select
                label="平台 OS"
                size="small"
                value={osFilter}
                onChange={(e) => {
                  setOsFilter(e.target.value);
                  load(statusFilter, categoryFilter, e.target.value, keyword);
                }}
                fullWidth
              >
                <MenuItem value="all">全部 OS</MenuItem>
                <MenuItem value="windows">Windows</MenuItem>
                <MenuItem value="linux">Linux / SteamOS</MenuItem>
                <MenuItem value="macos">macOS</MenuItem>
                <MenuItem value="android">Android</MenuItem>
              </TextField>
            </Grid>
            <Grid size={{ xs: 12, sm: 4 }}>
              <Stack direction="row" spacing={1}>
                <TextField
                  label="搜索标题或正文"
                  size="small"
                  value={keyword}
                  onChange={(e) => setKeyword(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") load(statusFilter, categoryFilter, osFilter, keyword);
                  }}
                  fullWidth
                />
                <Button
                  variant="contained"
                  size="small"
                  onClick={() => load(statusFilter, categoryFilter, osFilter, keyword)}
                >
                  查询
                </Button>
              </Stack>
            </Grid>
          </Grid>
        </Paper>

        {/* Feedback Table */}
        <Card>
          {loading && !listData ? (
            <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
              <CircularProgress />
            </Box>
          ) : !listData || listData.items.length === 0 ? (
            <CardContent sx={{ py: 6, textAlign: "center" }}>
              <Typography variant="body2" color="text.secondary">
                当前筛选条件下暂无用户反馈，可点击右上角「模拟客户端反馈」体验完整收集流程。
              </Typography>
            </CardContent>
          ) : (
            <TableContainer>
              <Table size="small">
                <TableHead>
                  <TableRow>
                    <TableCell>时间</TableCell>
                    <TableCell>状态</TableCell>
                    <TableCell>分类</TableCell>
                    <TableCell>标题与内容摘要</TableCell>
                    <TableCell>评分</TableCell>
                    <TableCell>客户端环境</TableCell>
                    <TableCell align="right">操作</TableCell>
                  </TableRow>
                </TableHead>
                <TableBody>
                  {listData.items.map((item) => (
                    <TableRow key={item.id} hover>
                      <TableCell sx={{ fontFamily: "monospace", color: "text.secondary", whiteSpace: "nowrap" }}>
                        {item.created_at.slice(0, 16).replace("T", " ")}
                      </TableCell>
                      <TableCell>
                        <Chip
                          size="small"
                          label={item.status}
                          color={STATUS_COLOR[item.status] || "default"}
                          variant="outlined"
                        />
                      </TableCell>
                      <TableCell>
                        <Chip
                          size="small"
                          label={CATEGORY_LABELS[item.category] || item.category}
                          variant="outlined"
                        />
                      </TableCell>
                      <TableCell sx={{ maxWidth: 360 }}>
                        <Typography variant="body2" sx={{ fontWeight: 600 }} noWrap>
                          {item.title}
                        </Typography>
                        <Typography variant="caption" color="text.secondary" noWrap sx={{ display: "block" }}>
                          {item.message}
                        </Typography>
                      </TableCell>
                      <TableCell>
                        {item.rating ? (
                          <Rating value={item.rating} readOnly size="small" />
                        ) : (
                          <Typography variant="caption" color="text.secondary">
                            -
                          </Typography>
                        )}
                      </TableCell>
                      <TableCell sx={{ whiteSpace: "nowrap" }}>
                        <Stack direction="row" spacing={0.5} sx={{ alignItems: "center" }}>
                          <Chip
                            size="small"
                            label={`${item.os || "?"} · ${item.app_version || "?"}`}
                            variant="outlined"
                          />
                          {item.is_steam_deck && (
                            <Chip size="small" label="Deck" color="secondary" />
                          )}
                        </Stack>
                      </TableCell>
                      <TableCell align="right" sx={{ whiteSpace: "nowrap" }}>
                        <Tooltip title="查看详情与处理">
                          <IconButton size="small" color="info" onClick={() => openEditor(item)}>
                            <EditOutlinedIcon fontSize="small" />
                          </IconButton>
                        </Tooltip>
                        <Tooltip title="删除">
                          <IconButton size="small" color="error" onClick={() => removeItem(item.id)}>
                            <DeleteOutlineOutlinedIcon fontSize="small" />
                          </IconButton>
                        </Tooltip>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </TableContainer>
          )}
        </Card>
      </Stack>

      {/* Feedback Detail & Triage Dialog */}
      <Dialog open={Boolean(editing)} onClose={() => setEditing(null)} maxWidth="sm" fullWidth>
        <DialogTitle>反馈工单详情与处理</DialogTitle>
        {editing && (
          <>
            <DialogContent dividers>
              <Stack spacing={2.5}>
                <Box>
                  <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                    {editing.title}
                  </Typography>
                  <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
                    {editing.os}/{editing.arch} · v{editing.app_version} · {editing.created_at.slice(0, 19).replace("T", " ")}
                  </Typography>
                </Box>
                <Paper sx={{ p: 2, bgcolor: "#11141c" }}>
                  <Typography variant="body2" sx={{ whiteSpace: "pre-wrap" }}>
                    {editing.message}
                  </Typography>
                </Paper>
                {editing.diagnostics_summary && (
                  <Paper sx={{ p: 1.5, bgcolor: "#0b0d12", fontFamily: "monospace", fontSize: 12 }}>
                    <Typography variant="caption" color="primary.light" sx={{ display: "block", mb: 0.5 }}>
                      脱敏环境诊断摘要
                    </Typography>
                    {editing.diagnostics_summary}
                  </Paper>
                )}
                <TextField
                  select
                  label="工单状态"
                  size="small"
                  value={editStatus}
                  onChange={(e) => setEditStatus(e.target.value)}
                  fullWidth
                >
                  <MenuItem value="open">open（待处理）</MenuItem>
                  <MenuItem value="triaged">triaged（已确认/排期）</MenuItem>
                  <MenuItem value="resolved">resolved（已修复）</MenuItem>
                  <MenuItem value="closed">closed（已关闭）</MenuItem>
                </TextField>
                <TextField
                  label="管理员处理备注"
                  multiline
                  rows={3}
                  value={editNote}
                  onChange={(e) => setEditNote(e.target.value)}
                  fullWidth
                />
              </Stack>
            </DialogContent>
            <DialogActions sx={{ px: 3, py: 2 }}>
              <Button onClick={() => setEditing(null)} color="inherit">
                取消
              </Button>
              <Button variant="contained" onClick={saveEdit}>
                保存处理结果
              </Button>
            </DialogActions>
          </>
        )}
      </Dialog>

      <Snackbar
        open={snack.open}
        autoHideDuration={3500}
        onClose={() => setSnack((s) => ({ ...s, open: false }))}
        anchorOrigin={{ vertical: "bottom", horizontal: "right" }}
      >
        <Alert
          severity="success"
          variant="filled"
          onClose={() => setSnack((s) => ({ ...s, open: false }))}
        >
          {snack.msg}
        </Alert>
      </Snackbar>
    </AdminShell>
  );
}
