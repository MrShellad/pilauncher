"use client";

import React, { useEffect, useRef, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  CardHeader,
  Checkbox,
  Chip,
  CircularProgress,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Divider,
  FormControlLabel,
  Grid,
  IconButton,
  MenuItem,
  Paper,
  Snackbar,
  Stack,
  Switch,
  Tab,
  Tabs,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import PodcastsOutlinedIcon from "@mui/icons-material/PodcastsOutlined";
import SendOutlinedIcon from "@mui/icons-material/SendOutlined";
import UnpublishedOutlinedIcon from "@mui/icons-material/UnpublishedOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { clientApi } from "@/lib/api";
import type { PushMessageDto } from "@/lib/types";

interface SseLog {
  ts: string;
  event: string;
  payload: string;
}

export default function AdminPushPage() {
  const [activeTab, setActiveTab] = useState<"messages" | "simulator">("messages");
  const [messages, setMessages] = useState<PushMessageDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  // Create Dialog
  const [open, setOpen] = useState(false);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [kind, setKind] = useState<"banner" | "modal" | "toast" | "update" | "survey">("banner");
  const [priority, setPriority] = useState<"low" | "normal" | "high" | "critical">("normal");
  const [actionLabel, setActionLabel] = useState("");
  const [actionUrl, setActionUrl] = useState("");
  const [dismissible, setDismissible] = useState(true);
  const [targetOs, setTargetOs] = useState("");
  const [targetVersionReq, setTargetVersionReq] = useState("");
  const [targetSteamDeck, setTargetSteamDeck] = useState("any");
  const [broadcastNow, setBroadcastNow] = useState(true);

  // Live SSE Client Simulator
  const [sseConnected, setSseConnected] = useState(false);
  const [simOs, setSimOs] = useState("linux");
  const [simDeck, setSimDeck] = useState(true);
  const [sseLogs, setSseLogs] = useState<SseLog[]>([]);
  const esRef = useRef<EventSource | null>(null);

  const load = async () => {
    setLoading(true);
    try {
      const list = await clientApi<PushMessageDto[]>("/api/admin/push");
      setMessages(list);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
    return () => {
      esRef.current?.close();
    };
  }, []);

  const toggleSseSimulator = () => {
    if (sseConnected) {
      esRef.current?.close();
      esRef.current = null;
      setSseConnected(false);
      return;
    }
    const qs = new URLSearchParams({
      install_id: "admin-sse-simulator",
      app_version: "0.1.0-alpha.1",
      channel: "alpha",
      os: simOs,
      arch: "x64",
      locale: "zh-CN",
      is_steam_deck: String(simDeck),
    });
    const es = new EventSource(`/api/v1/client/push/stream?${qs.toString()}`);
    const append = (event: string, payload: string) => {
      setSseLogs((prev) => [
        { ts: new Date().toLocaleTimeString(), event, payload },
        ...prev.slice(0, 19),
      ]);
    };
    es.addEventListener("connected", (ev) => {
      setSseConnected(true);
      append("connected", (ev as MessageEvent).data);
    });
    es.addEventListener("push_message", (ev) => {
      append("push_message", (ev as MessageEvent).data);
    });
    es.addEventListener("push_revoked", (ev) => {
      append("push_revoked", (ev as MessageEvent).data);
    });
    es.onerror = () => {
      append("error", "SSE 连接中断或重连中...");
    };
    esRef.current = es;
    setSseConnected(true);
  };

  const createPush = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await clientApi("/api/admin/push", {
        method: "POST",
        body: JSON.stringify({
          title,
          body,
          kind,
          priority,
          action_label: actionLabel || null,
          action_url: actionUrl || null,
          dismissible,
          status: "active",
          broadcast_immediately: broadcastNow,
          target_rules: {
            os: targetOs
              .split(",")
              .map((s) => s.trim())
              .filter(Boolean),
            arch: [],
            channels: [],
            locales: [],
            version_req: targetVersionReq.trim() || null,
            is_steam_deck:
              targetSteamDeck === "any" ? null : targetSteamDeck === "true",
          },
        }),
      });
      setOpen(false);
      setTitle("");
      setBody("");
      setActionLabel("");
      setActionUrl("");
      setSnack({
        open: true,
        msg: "推送消息已发布，符合定向条件的在线客户端将通过 SSE 实时接收。",
        severity: "success",
      });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "发布失败",
        severity: "error",
      });
    }
  };

  const broadcast = async (id: string) => {
    const res = await clientApi<{ delivered_to_live_streams: number }>(
      `/api/admin/push/${id}/broadcast`,
      { method: "POST" }
    );
    setSnack({
      open: true,
      msg: `已触发实时 SSE 广播（当前活跃订阅流：${res.delivered_to_live_streams}）`,
      severity: "success",
    });
    await load();
  };

  const revoke = async (id: string) => {
    await clientApi(`/api/admin/push/${id}/revoke`, { method: "POST" });
    setSnack({ open: true, msg: "已撤回消息并向在线客户端广播撤回指令。", severity: "success" });
    await load();
  };

  const remove = async (id: string) => {
    if (!confirm("确认永久删除该条推送消息？")) return;
    await clientApi(`/api/admin/push/${id}`, { method: "DELETE" });
    await load();
  };

  return (
    <AdminShell
      title="客户端消息 PUSH 中心"
      subtitle="支持按 OS / SemVer 版本 / Steam Deck 精准定向投放，结合 Pull Sync + SSE 实时秒级触达"
      actions={
        <Button
          variant="contained"
          size="small"
          startIcon={<AddOutlinedIcon />}
          onClick={() => setOpen(true)}
        >
          新建推送消息
        </Button>
      }
    >
      <Paper sx={{ px: 1 }}>
        <Tabs value={activeTab} onChange={(_, v: "messages" | "simulator") => setActiveTab(v)}>
          <Tab value="messages" label={`推送消息列表 (${messages.length})`} />
          <Tab
            value="simulator"
            label={`实时 SSE 客户端调试器 (${sseConnected ? "LIVE" : "OFF"})`}
          />
        </Tabs>
      </Paper>

      {activeTab === "simulator" ? (
        <Card>
          <CardHeader
            avatar={<PodcastsOutlinedIcon color={sseConnected ? "success" : "disabled"} />}
            title="实时 SSE 推送监听调试台"
            subheader="模拟一台在线 PiLauncher 连接 /api/v1/client/push/stream，切回列表点击「立即广播」即可实时验证送达与撤回"
            action={
              <Button
                variant={sseConnected ? "outlined" : "contained"}
                color={sseConnected ? "error" : "primary"}
                size="small"
                onClick={toggleSseSimulator}
              >
                {sseConnected ? "断开监听" : "连接实时 SSE"}
              </Button>
            }
          />
          <Divider />
          <CardContent>
            <Stack spacing={2.5}>
              <Grid container spacing={2} sx={{ alignItems: "center" }}>
                <Grid size={{ xs: 12, sm: 6 }}>
                  <TextField
                    select
                    label="模拟客户端操作系统 (OS)"
                    size="small"
                    value={simOs}
                    disabled={sseConnected}
                    onChange={(e) => setSimOs(e.target.value)}
                    fullWidth
                  >
                    <MenuItem value="linux">linux (SteamOS / Desktop)</MenuItem>
                    <MenuItem value="windows">windows</MenuItem>
                    <MenuItem value="macos">macos</MenuItem>
                    <MenuItem value="android">android</MenuItem>
                  </TextField>
                </Grid>
                <Grid size={{ xs: 12, sm: 6 }}>
                  <FormControlLabel
                    control={
                      <Checkbox
                        checked={simDeck}
                        disabled={sseConnected}
                        onChange={(e) => setSimDeck(e.target.checked)}
                      />
                    }
                    label="模拟 Steam Deck 设备标识 (is_steam_deck=true)"
                  />
                </Grid>
              </Grid>

              <Paper
                sx={{
                  p: 2,
                  minHeight: 220,
                  maxHeight: 320,
                  overflowY: "auto",
                  bgcolor: "#0b0d12",
                  fontFamily: "monospace",
                  fontSize: 12,
                }}
              >
                {sseLogs.length === 0 ? (
                  <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
                    点击右上角「连接实时 SSE」开始接收服务端实时推送事件...
                  </Typography>
                ) : (
                  <Stack spacing={1}>
                    {sseLogs.map((log, i) => (
                      <Box key={`${log.ts}-${i}`} sx={{ wordBreak: "break-all" }}>
                        <Box component="span" sx={{ color: "#6b7280" }}>
                          [{log.ts}]
                        </Box>{" "}
                        <Box component="span" sx={{ color: "#6cc349", fontWeight: 600 }}>
                          {log.event}
                        </Box>
                        : {log.payload}
                      </Box>
                    ))}
                  </Stack>
                )}
              </Paper>
            </Stack>
          </CardContent>
        </Card>
      ) : loading && messages.length === 0 ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : (
        <Stack spacing={2}>
          {messages.map((m) => (
            <Card key={m.id}>
              <CardHeader
                title={
                  <Stack direction="row" spacing={1} useFlexGap sx={{ alignItems: "center", flexWrap: "wrap" }}>
                    <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                      {m.title}
                    </Typography>
                    <Chip
                      size="small"
                      label={m.status}
                      color={m.status === "active" ? "success" : "error"}
                    />
                    <Chip size="small" label={m.kind} color="info" variant="outlined" />
                    <Chip
                      size="small"
                      label={m.priority}
                      color={
                        m.priority === "critical" || m.priority === "high"
                          ? "error"
                          : "default"
                      }
                      variant="outlined"
                    />
                  </Stack>
                }
                action={
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <Button
                      size="small"
                      variant="contained"
                      startIcon={<SendOutlinedIcon />}
                      onClick={() => broadcast(m.id)}
                    >
                      立即广播
                    </Button>
                    {m.status === "active" && (
                      <Button
                        size="small"
                        variant="outlined"
                        color="warning"
                        startIcon={<UnpublishedOutlinedIcon />}
                        onClick={() => revoke(m.id)}
                      >
                        撤回
                      </Button>
                    )}
                    <Tooltip title="删除推送消息">
                      <IconButton size="small" color="error" onClick={() => remove(m.id)}>
                        <DeleteOutlineOutlinedIcon fontSize="small" />
                      </IconButton>
                    </Tooltip>
                  </Stack>
                }
              />
              <Divider />
              <CardContent>
                <Typography variant="body2" sx={{ mb: 1.5 }}>
                  {m.body}
                </Typography>
                <Stack
                  direction="row"
                  spacing={2}
                  useFlexGap
                  sx={{ flexWrap: "wrap", fontFamily: "monospace", fontSize: 12, color: "text.secondary" }}
                >
                  <span>展示: {m.impressions}</span>
                  <span>点击: {m.clicks}</span>
                  <span>关闭: {m.dismissals}</span>
                  <span>
                    定向:{" "}
                    {m.target_rules.os.length > 0 ? `OS=${m.target_rules.os.join("/")}` : "全平台"}
                    {m.target_rules.version_req ? ` · Ver ${m.target_rules.version_req}` : ""}
                    {m.target_rules.is_steam_deck !== null &&
                    m.target_rules.is_steam_deck !== undefined
                      ? ` · SteamDeck=${m.target_rules.is_steam_deck}`
                      : ""}
                  </span>
                </Stack>
              </CardContent>
            </Card>
          ))}
        </Stack>
      )}

      {/* New Push Message Dialog */}
      <Dialog open={open} onClose={() => setOpen(false)} maxWidth="sm" fullWidth>
        <DialogTitle>新建客户端 PUSH 消息</DialogTitle>
        <Box component="form" onSubmit={createPush}>
          <DialogContent dividers>
            <Stack spacing={2.5}>
              <TextField
                label="推送标题"
                size="small"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                fullWidth
                required
              />
              <TextField
                label="推送内容"
                size="small"
                multiline
                rows={3}
                value={body}
                onChange={(e) => setBody(e.target.value)}
                fullWidth
                required
              />
              <Grid container spacing={2}>
                <Grid size={{ xs: 6 }}>
                  <TextField
                    select
                    label="展现形态"
                    size="small"
                    value={kind}
                    onChange={(e) => setKind(e.target.value as typeof kind)}
                    fullWidth
                  >
                    <MenuItem value="banner">banner（首页顶部横幅）</MenuItem>
                    <MenuItem value="toast">toast（轻量通知浮层）</MenuItem>
                    <MenuItem value="modal">modal（强弹窗公告）</MenuItem>
                    <MenuItem value="update">update（版本更新引导）</MenuItem>
                    <MenuItem value="survey">survey（硬件调查邀请）</MenuItem>
                  </TextField>
                </Grid>
                <Grid size={{ xs: 6 }}>
                  <TextField
                    select
                    label="优先级"
                    size="small"
                    value={priority}
                    onChange={(e) => setPriority(e.target.value as typeof priority)}
                    fullWidth
                  >
                    <MenuItem value="normal">normal</MenuItem>
                    <MenuItem value="high">high</MenuItem>
                    <MenuItem value="critical">critical</MenuItem>
                    <MenuItem value="low">low</MenuItem>
                  </TextField>
                </Grid>
              </Grid>
              <Grid container spacing={2}>
                <Grid size={{ xs: 6 }}>
                  <TextField
                    label="行动按钮文案（可选）"
                    size="small"
                    value={actionLabel}
                    onChange={(e) => setActionLabel(e.target.value)}
                    fullWidth
                  />
                </Grid>
                <Grid size={{ xs: 6 }}>
                  <TextField
                    label="跳转链接（可选）"
                    size="small"
                    value={actionUrl}
                    onChange={(e) => setActionUrl(e.target.value)}
                    fullWidth
                  />
                </Grid>
              </Grid>

              <Paper sx={{ p: 2, bgcolor: "#11141c" }}>
                <Typography variant="caption" color="primary.light" sx={{ fontWeight: 600, mb: 1.5, display: "block" }}>
                  定向投放规则（留空表示全员）
                </Typography>
                <Grid container spacing={2}>
                  <Grid size={{ xs: 6 }}>
                    <TextField
                      label="目标 OS（逗号分隔）"
                      size="small"
                      placeholder="windows,linux"
                      value={targetOs}
                      onChange={(e) => setTargetOs(e.target.value)}
                      fullWidth
                    />
                  </Grid>
                  <Grid size={{ xs: 6 }}>
                    <TextField
                      label="SemVer 版本范围"
                      size="small"
                      placeholder="<0.2.0"
                      value={targetVersionReq}
                      onChange={(e) => setTargetVersionReq(e.target.value)}
                      fullWidth
                    />
                  </Grid>
                  <Grid size={{ xs: 12 }}>
                    <TextField
                      select
                      label="Steam Deck 过滤"
                      size="small"
                      value={targetSteamDeck}
                      onChange={(e) => setTargetSteamDeck(e.target.value)}
                      fullWidth
                    >
                      <MenuItem value="any">不限设备形态</MenuItem>
                      <MenuItem value="true">仅 Steam Deck 设备</MenuItem>
                      <MenuItem value="false">排除 Steam Deck</MenuItem>
                    </TextField>
                  </Grid>
                </Grid>
              </Paper>

              <Stack>
                <FormControlLabel
                  control={
                    <Switch
                      checked={dismissible}
                      onChange={(e) => setDismissible(e.target.checked)}
                    />
                  }
                  label="允许用户在客户端关闭该消息"
                />
                <FormControlLabel
                  control={
                    <Switch
                      checked={broadcastNow}
                      onChange={(e) => setBroadcastNow(e.target.checked)}
                    />
                  }
                  label="创建后立即通过 SSE 向在线客户端广播"
                />
              </Stack>
            </Stack>
          </DialogContent>
          <DialogActions sx={{ px: 3, py: 2 }}>
            <Button onClick={() => setOpen(false)} color="inherit">
              取消
            </Button>
            <Button type="submit" variant="contained">
              发布推送
            </Button>
          </DialogActions>
        </Box>
      </Dialog>

      <Snackbar
        open={snack.open}
        autoHideDuration={3500}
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
