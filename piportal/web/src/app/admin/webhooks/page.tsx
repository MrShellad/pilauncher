"use client";

import React, { useEffect, useState } from "react";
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
  FormGroup,
  IconButton,
  MenuItem,
  Paper,
  Snackbar,
  Stack,
  Switch,
  Tab,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tabs,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import EditOutlinedIcon from "@mui/icons-material/EditOutlined";
import SendOutlinedIcon from "@mui/icons-material/SendOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { clientApi } from "@/lib/api";
import type {
  WebhookDeliveryDto,
  WebhookEndpointDto,
  WebhookOverviewResponse,
} from "@/lib/types";

const PROVIDER_OPTIONS = [
  { value: "discord", label: "Discord Webhook" },
  { value: "feishu", label: "飞书机器人 (Feishu / Lark)" },
  { value: "dingtalk", label: "钉钉群机器人 (DingTalk)" },
  { value: "slack", label: "Slack Incoming Webhook" },
  { value: "generic", label: "自定义 JSON Webhook" },
];

const EVENT_OPTIONS = [
  { value: "release.published", label: "release.published — 新版本发布 / 定时自动上线" },
  { value: "release.yanked", label: "release.yanked — 版本紧急撤回 (Yank)" },
  { value: "crash.new", label: "crash.new — 捕获新崩溃指纹或启动器 Panic" },
  { value: "feedback.low_rating", label: "feedback.low_rating — 收到 Bug 或低分用户反馈" },
  { value: "security.alert", label: "security.alert — 轮换后台入口码或签发 CI Token" },
];

function formatDateTime(iso?: string | null): string {
  if (!iso) return "-";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

export default function AdminWebhooksPage() {
  const [overview, setOverview] = useState<WebhookOverviewResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [activeTab, setActiveTab] = useState<"endpoints" | "deliveries">("endpoints");
  const [testingId, setTestingId] = useState<string | null>(null);

  // Create / Edit Dialog
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editing, setEditing] = useState<WebhookEndpointDto | null>(null);
  const [name, setName] = useState("");
  const [provider, setProvider] = useState("discord");
  const [url, setUrl] = useState("");
  const [secret, setSecret] = useState("");
  const [events, setEvents] = useState<string[]>([
    "release.published",
    "release.yanked",
    "crash.new",
    "security.alert",
  ]);
  const [enabled, setEnabled] = useState(true);
  const [submitting, setSubmitting] = useState(false);

  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" | "info" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  const load = async () => {
    setLoading(true);
    try {
      const res = await clientApi<WebhookOverviewResponse>("/api/admin/webhooks");
      setOverview(res);
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "加载 Webhook 配置失败",
        severity: "error",
      });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const openCreate = () => {
    setEditing(null);
    setName("");
    setProvider("discord");
    setUrl("");
    setSecret("");
    setEvents(["release.published", "release.yanked", "crash.new", "security.alert"]);
    setEnabled(true);
    setDialogOpen(true);
  };

  const openEdit = (ep: WebhookEndpointDto) => {
    setEditing(ep);
    setName(ep.name);
    setProvider(ep.provider);
    setUrl(ep.url);
    setSecret("");
    setEvents(ep.events);
    setEnabled(ep.enabled);
    setDialogOpen(true);
  };

  const toggleEvent = (ev: string) => {
    setEvents((prev) => (prev.includes(ev) ? prev.filter((x) => x !== ev) : [...prev, ev]));
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (events.length === 0) {
      setSnack({ open: true, msg: "请至少订阅一个告警事件", severity: "error" });
      return;
    }
    setSubmitting(true);
    try {
      if (editing) {
        await clientApi(`/api/admin/webhooks/${editing.id}`, {
          method: "PUT",
          body: JSON.stringify({
            name,
            provider,
            url,
            secret: secret.trim() ? secret.trim() : undefined,
            events,
            enabled,
          }),
        });
        setSnack({ open: true, msg: `告警通道「${name}」已更新。`, severity: "success" });
      } else {
        await clientApi("/api/admin/webhooks", {
          method: "POST",
          body: JSON.stringify({
            name,
            provider,
            url,
            secret: secret.trim() || null,
            events,
            enabled,
          }),
        });
        setSnack({ open: true, msg: `告警通道「${name}」已创建。`, severity: "success" });
      }
      setDialogOpen(false);
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "保存失败",
        severity: "error",
      });
    } finally {
      setSubmitting(false);
    }
  };

  const toggleEnabled = async (ep: WebhookEndpointDto) => {
    try {
      await clientApi(`/api/admin/webhooks/${ep.id}`, {
        method: "PUT",
        body: JSON.stringify({
          name: ep.name,
          provider: ep.provider,
          url: ep.url,
          events: ep.events,
          enabled: !ep.enabled,
        }),
      });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "切换状态失败",
        severity: "error",
      });
    }
  };

  const handleTest = async (ep: WebhookEndpointDto) => {
    setTestingId(ep.id);
    try {
      const res = await clientApi<WebhookDeliveryDto>(`/api/admin/webhooks/${ep.id}/test`, {
        method: "POST",
      });
      setSnack({
        open: true,
        msg: res.success
          ? `测试推送成功（HTTP ${res.http_status} · ${res.latency_ms}ms）。`
          : `测试推送失败：${res.error_message || "未知错误"}`,
        severity: res.success ? "success" : "error",
      });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "测试失败",
        severity: "error",
      });
    } finally {
      setTestingId(null);
    }
  };

  const handleDelete = async (ep: WebhookEndpointDto) => {
    if (!confirm(`确认删除告警通道「${ep.name}」及其历史投递记录？`)) return;
    await clientApi(`/api/admin/webhooks/${ep.id}`, { method: "DELETE" });
    setSnack({ open: true, msg: "Webhook 通道已删除。", severity: "success" });
    await load();
  };

  return (
    <AdminShell
      title="Webhook 与运维告警通知"
      subtitle="对接 Discord、飞书、钉钉、Slack 与自定义 JSON Webhook，内置 SSRF 保护与 HMAC-SHA256 签名"
      actions={
        <Button
          variant="contained"
          size="small"
          startIcon={<AddOutlinedIcon />}
          onClick={openCreate}
        >
          新增告警通道
        </Button>
      }
    >
      <Paper sx={{ px: 1 }}>
        <Tabs value={activeTab} onChange={(_, v: "endpoints" | "deliveries") => setActiveTab(v)}>
          <Tab value="endpoints" label={`告警通道 (${overview?.endpoints.length ?? 0})`} />
          <Tab value="deliveries" label={`投递回执日志 (${overview?.deliveries.length ?? 0})`} />
        </Tabs>
      </Paper>

      {loading && !overview ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : activeTab === "endpoints" ? (
        overview && overview.endpoints.length === 0 ? (
          <Card>
            <CardContent sx={{ py: 6, textAlign: "center" }}>
              <Typography variant="body2" color="text.secondary">
                尚未配置任何运维告警通道，点击右上角「新增告警通道」接入 Discord / 飞书 / 钉钉 / Slack。
              </Typography>
            </CardContent>
          </Card>
        ) : (
          <Stack spacing={2}>
            {(overview?.endpoints || []).map((ep) => (
              <Card key={ep.id}>
                <CardHeader
                  title={
                    <Stack direction="row" spacing={1} useFlexGap sx={{ alignItems: "center", flexWrap: "wrap" }}>
                      <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                        {ep.name}
                      </Typography>
                      <Chip size="small" label={ep.provider.toUpperCase()} color="primary" variant="outlined" />
                      {ep.has_secret && <Chip size="small" label="HMAC 签名" color="secondary" variant="outlined" />}
                      {ep.last_status && (
                        <Chip
                          size="small"
                          label={`最近状态：${ep.last_status}`}
                          color={ep.last_status.startsWith("OK") ? "success" : "warning"}
                          variant="outlined"
                        />
                      )}
                    </Stack>
                  }
                  subheader={
                    <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace", wordBreak: "break-all" }}>
                      {ep.url}
                    </Typography>
                  }
                  action={
                    <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                      <Switch size="small" checked={ep.enabled} onChange={() => toggleEnabled(ep)} />
                      <Button
                        size="small"
                        variant="outlined"
                        color="info"
                        startIcon={<SendOutlinedIcon />}
                        disabled={testingId === ep.id}
                        onClick={() => handleTest(ep)}
                      >
                        {testingId === ep.id ? "发送中..." : "测试推送"}
                      </Button>
                      <Tooltip title="编辑通道">
                        <IconButton size="small" onClick={() => openEdit(ep)}>
                          <EditOutlinedIcon fontSize="small" />
                        </IconButton>
                      </Tooltip>
                      <Tooltip title="删除通道">
                        <IconButton size="small" color="error" onClick={() => handleDelete(ep)}>
                          <DeleteOutlineOutlinedIcon fontSize="small" />
                        </IconButton>
                      </Tooltip>
                    </Stack>
                  }
                />
                <Divider />
                <CardContent>
                  <Stack direction="row" spacing={0.75} useFlexGap sx={{ flexWrap: "wrap", alignItems: "center" }}>
                    <Typography variant="caption" color="text.secondary">
                      订阅事件：
                    </Typography>
                    {ep.events.map((ev) => (
                      <Chip key={ev} size="small" label={ev} variant="outlined" sx={{ fontFamily: "monospace" }} />
                    ))}
                  </Stack>
                </CardContent>
              </Card>
            ))}
          </Stack>
        )
      ) : (
        <Card>
          <CardHeader title="最近 50 次 Webhook 投递回执" />
          <Divider />
          <TableContainer>
            <Table size="small">
              <TableHead>
                <TableRow>
                  <TableCell>时间</TableCell>
                  <TableCell>通道名称</TableCell>
                  <TableCell>触发事件</TableCell>
                  <TableCell>结果 / 状态码</TableCell>
                  <TableCell>耗时</TableCell>
                  <TableCell>详情</TableCell>
                </TableRow>
              </TableHead>
              <TableBody>
                {(overview?.deliveries || []).map((d) => (
                  <TableRow key={d.id} hover>
                    <TableCell sx={{ fontFamily: "monospace", fontSize: 12, whiteSpace: "nowrap" }}>
                      {formatDateTime(d.created_at)}
                    </TableCell>
                    <TableCell>{d.webhook_name}</TableCell>
                    <TableCell>
                      <Chip size="small" label={d.event_type} variant="outlined" sx={{ fontFamily: "monospace" }} />
                    </TableCell>
                    <TableCell>
                      <Chip
                        size="small"
                        label={d.success ? `OK (${d.http_status ?? 200})` : d.http_status ? `HTTP ${d.http_status}` : "失败"}
                        color={d.success ? "success" : "error"}
                        variant="outlined"
                      />
                    </TableCell>
                    <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                      {d.latency_ms !== null && d.latency_ms !== undefined ? `${d.latency_ms} ms` : "-"}
                    </TableCell>
                    <TableCell>
                      <Typography variant="caption" color={d.success ? "text.secondary" : "error.main"}>
                        {d.error_message || "投递成功"}
                      </Typography>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </TableContainer>
        </Card>
      )}

      {/* Create / Edit Webhook Dialog */}
      <Dialog open={dialogOpen} onClose={() => setDialogOpen(false)} maxWidth="sm" fullWidth>
        <DialogTitle>{editing ? `编辑通道「${editing.name}」` : "新增 Webhook 告警通道"}</DialogTitle>
        <Box component="form" onSubmit={handleSave}>
          <DialogContent dividers>
            <Stack spacing={2.5}>
              <TextField
                label="通道名称"
                size="small"
                placeholder="例如：PiLauncher 运维告警群"
                value={name}
                onChange={(e) => setName(e.target.value)}
                fullWidth
                required
              />
              <TextField
                select
                label="平台格式"
                size="small"
                value={provider}
                onChange={(e) => setProvider(e.target.value)}
                fullWidth
              >
                {PROVIDER_OPTIONS.map((opt) => (
                  <MenuItem key={opt.value} value={opt.value}>
                    {opt.label}
                  </MenuItem>
                ))}
              </TextField>
              <TextField
                label="Webhook 接收地址 (HTTPS)"
                size="small"
                placeholder="https://discord.com/api/webhooks/..."
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                fullWidth
                required
              />
              <TextField
                label={editing ? "HMAC-SHA256 签名密钥（留空保持不变）" : "HMAC-SHA256 签名密钥（可选）"}
                size="small"
                placeholder="用于生成 X-PiPortal-Signature 请求头"
                value={secret}
                onChange={(e) => setSecret(e.target.value)}
                fullWidth
              />
              <Box>
                <Typography variant="subtitle2" sx={{ mb: 1, fontWeight: 600 }}>
                  订阅告警事件
                </Typography>
                <Paper variant="outlined" sx={{ p: 1.5 }}>
                  <FormGroup>
                    {EVENT_OPTIONS.map((ev) => (
                      <FormControlLabel
                        key={ev.value}
                        control={
                          <Checkbox
                            size="small"
                            checked={events.includes(ev.value)}
                            onChange={() => toggleEvent(ev.value)}
                          />
                        }
                        label={<Typography variant="body2">{ev.label}</Typography>}
                      />
                    ))}
                  </FormGroup>
                </Paper>
              </Box>
              <FormControlLabel
                control={<Switch checked={enabled} onChange={(e) => setEnabled(e.target.checked)} />}
                label="立即启用该告警通道"
              />
            </Stack>
          </DialogContent>
          <DialogActions sx={{ px: 3, py: 2 }}>
            <Button onClick={() => setDialogOpen(false)} color="inherit">
              取消
            </Button>
            <Button type="submit" variant="contained" disabled={submitting}>
              {submitting ? "保存中..." : "保存通道"}
            </Button>
          </DialogActions>
        </Box>
      </Dialog>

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
