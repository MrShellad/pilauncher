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
import BlockOutlinedIcon from "@mui/icons-material/BlockOutlined";
import ContentCopyOutlinedIcon from "@mui/icons-material/ContentCopyOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import VpnKeyOutlinedIcon from "@mui/icons-material/VpnKeyOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { useAdminContext } from "@/components/admin/AdminPersistentFrame";
import { clientApi } from "@/lib/api";
import type { ApiKeyDto, CreatedApiKeyResponse } from "@/lib/types";

const SCOPE_OPTIONS = [
  {
    value: "releases:read",
    label: "releases:read",
    desc: "读取版本列表与镜像探活",
  },
  {
    value: "releases:write",
    label: "releases:write",
    desc: "创建/编辑草稿与定时发布版本",
  },
  {
    value: "artifacts:upload",
    label: "artifacts:upload",
    desc: "上传多平台二进制包体、绑定外链与镜像源",
  },
  {
    value: "releases:publish",
    label: "releases:publish",
    desc: "立即发布版本、调整灰度比例与紧急撤回 (Yank)",
  },
];

function formatDateTime(iso?: string | null): string {
  if (!iso) return "-";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

const GITHUB_ACTIONS_SNIPPET = `# .github/workflows/release-to-piportal.yml
- name: Create Draft Release & Upload Artifacts to PiPortal
  env:
    PIPORTAL_URL: https://portal.example.org
    PIPORTAL_CI_TOKEN: \${{ secrets.PIPORTAL_CI_TOKEN }}
  run: |
    REL_ID=$(curl -sf -X POST "$PIPORTAL_URL/api/admin/releases" \\
      -H "X-Api-Key: $PIPORTAL_CI_TOKEN" \\
      -H "Content-Type: application/json" \\
      -d '{
        "version": "0.2.0",
        "channel": "stable",
        "status": "draft",
        "title": "PiLauncher 0.2.0",
        "changelog_md": "- 自动构建版本",
        "is_latest": true,
        "rollout_percent": 100
      }' | jq -r '.id')

    curl -sf -X POST "$PIPORTAL_URL/api/admin/releases/$REL_ID/artifacts/upload" \\
      -H "X-Api-Key: $PIPORTAL_CI_TOKEN" \\
      -F "os=windows" -F "arch=x64" -F "package_format=exe" -F "is_recommended=true" \\
      -F "file=@dist/PiLauncher-0.2.0-win64.exe"`;

const CURL_SNIPPET = `# 1. 使用受限 CI Token 创建定时发布版本（支持 X-Api-Key 或 Authorization: Bearer）
curl -X POST "http://127.0.0.1:4100/api/admin/releases" \\
  -H "X-Api-Key: pip_ci_YOUR_TOKEN_HERE" \\
  -H "Content-Type: application/json" \\
  -d '{"version":"0.2.0","channel":"stable","status":"draft","title":"PiLauncher 0.2.0","changelog_md":"- 修复若干问题","is_latest":true}'

# 2. 上传包体并自动计算 SHA-256
curl -X POST "http://127.0.0.1:4100/api/admin/releases/<RELEASE_ID>/artifacts/upload" \\
  -H "X-Api-Key: pip_ci_YOUR_TOKEN_HERE" \\
  -F "os=linux" -F "arch=x64" -F "package_format=AppImage" -F "is_recommended=true" \\
  -F "file=@PiLauncher-0.2.0-x64.AppImage"`;

export default function AdminApiKeysPage() {
  const { me } = useAdminContext();
  const isOwner = me?.role === "owner";

  const [keys, setKeys] = useState<ApiKeyDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [snippetTab, setSnippetTab] = useState<"gha" | "curl">("gha");

  // Create Token dialog
  const [createOpen, setCreateOpen] = useState(false);
  const [name, setName] = useState("");
  const [selectedScopes, setSelectedScopes] = useState<string[]>([
    "releases:read",
    "releases:write",
    "artifacts:upload",
  ]);
  const [expiresInDays, setExpiresInDays] = useState("90");
  const [submitting, setSubmitting] = useState(false);

  // One-time reveal dialog
  const [revealed, setRevealed] = useState<CreatedApiKeyResponse | null>(null);
  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" | "info" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  const load = async () => {
    setLoading(true);
    try {
      const list = await clientApi<ApiKeyDto[]>("/api/admin/api-keys");
      setKeys(list);
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "加载 API Keys 失败",
        severity: "error",
      });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const toggleScope = (scope: string) => {
    setSelectedScopes((prev) =>
      prev.includes(scope) ? prev.filter((s) => s !== scope) : [...prev, scope]
    );
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (selectedScopes.length === 0) {
      setSnack({ open: true, msg: "请至少勾选一个权限作用域", severity: "error" });
      return;
    }
    setSubmitting(true);
    try {
      const days = Number(expiresInDays);
      const res = await clientApi<CreatedApiKeyResponse>("/api/admin/api-keys", {
        method: "POST",
        body: JSON.stringify({
          name,
          scopes: selectedScopes,
          expires_in_days: days > 0 ? days : null,
        }),
      });
      setCreateOpen(false);
      setName("");
      setRevealed(res);
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "签发 Token 失败",
        severity: "error",
      });
    } finally {
      setSubmitting(false);
    }
  };

  const handleRevoke = async (k: ApiKeyDto) => {
    if (!confirm(`确认立即吊销 Token「${k.name}」(${k.key_prefix})？吊销后 CI 流水线将立刻失去访问权限。`)) {
      return;
    }
    try {
      await clientApi(`/api/admin/api-keys/${k.id}/revoke`, { method: "POST" });
      setSnack({ open: true, msg: `Token「${k.name}」已吊销。`, severity: "success" });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "吊销失败",
        severity: "error",
      });
    }
  };

  const handleDelete = async (k: ApiKeyDto) => {
    if (!confirm(`确认永久删除记录「${k.name}」？`)) return;
    try {
      await clientApi(`/api/admin/api-keys/${k.id}`, { method: "DELETE" });
      setSnack({ open: true, msg: "Token 记录已删除。", severity: "success" });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "删除失败",
        severity: "error",
      });
    }
  };

  const copyText = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setSnack({ open: true, msg: `已复制${label}。`, severity: "info" });
    } catch {
      setSnack({ open: true, msg: "剪贴板复制失败", severity: "error" });
    }
  };

  return (
    <AdminShell
      title="CI/CD 自动发版 Token（API Keys）"
      subtitle="签发作用域受限的自动化发版凭据，数据库仅存 SHA-256 哈希，支持随时吊销与最小权限隔离"
      actions={
        isOwner ? (
          <Button
            variant="contained"
            size="small"
            startIcon={<AddOutlinedIcon />}
            onClick={() => setCreateOpen(true)}
          >
            签发新 Token
          </Button>
        ) : undefined
      }
    >
      <Alert severity="info">
        CI/CD Token 仅能访问已勾选的发版作用域（无法调用账号安全、用户管理、Push 或系统配置接口），推荐在 GitHub Actions 中默认仅授予{" "}
        <code>releases:write</code> + <code>artifacts:upload</code> 上传为草稿后由人工审核发布。
      </Alert>

      <Card>
        <CardHeader
          title={`已签发凭据 (${keys.length})`}
          subheader="明文仅在签发当次展示，后续仅显示前缀以便识别"
        />
        <Divider />
        {loading && keys.length === 0 ? (
          <Box sx={{ py: 8, display: "flex", justifyContent: "center" }}>
            <CircularProgress />
          </Box>
        ) : keys.length === 0 ? (
          <CardContent sx={{ py: 6, textAlign: "center" }}>
            <Typography variant="body2" color="text.secondary">
              尚未签发 CI/CD 发版 Token，点击右上角「签发新 Token」即可生成。
            </Typography>
          </CardContent>
        ) : (
          <TableContainer>
            <Table size="small">
              <TableHead>
                <TableRow>
                  <TableCell>名称 / 前缀</TableCell>
                  <TableCell>权限作用域</TableCell>
                  <TableCell>状态</TableCell>
                  <TableCell>最近使用</TableCell>
                  <TableCell>过期时间</TableCell>
                  <TableCell>签发人</TableCell>
                  <TableCell align="right">操作</TableCell>
                </TableRow>
              </TableHead>
              <TableBody>
                {keys.map((k) => {
                  const expired = Boolean(k.expires_at && new Date(k.expires_at) <= new Date());
                  return (
                    <TableRow key={k.id} hover>
                      <TableCell>
                        <Typography variant="body2" sx={{ fontWeight: 600 }}>
                          {k.name}
                        </Typography>
                        <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
                          {k.key_prefix}
                        </Typography>
                      </TableCell>
                      <TableCell>
                        <Stack direction="row" spacing={0.5} useFlexGap sx={{ flexWrap: "wrap" }}>
                          {k.scopes.map((s) => (
                            <Chip key={s} size="small" label={s} variant="outlined" />
                          ))}
                        </Stack>
                      </TableCell>
                      <TableCell>
                        {k.revoked ? (
                          <Chip size="small" label="已吊销" color="error" variant="outlined" />
                        ) : expired ? (
                          <Chip size="small" label="已过期" color="warning" variant="outlined" />
                        ) : (
                          <Chip size="small" label="有效" color="success" variant="outlined" />
                        )}
                      </TableCell>
                      <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                        {formatDateTime(k.last_used_at)}
                      </TableCell>
                      <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                        {k.expires_at ? formatDateTime(k.expires_at) : "永不过期"}
                      </TableCell>
                      <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                        @{k.created_by}
                      </TableCell>
                      <TableCell align="right" sx={{ whiteSpace: "nowrap" }}>
                        {isOwner && !k.revoked && (
                          <Tooltip title="立即吊销">
                            <IconButton size="small" color="warning" onClick={() => handleRevoke(k)}>
                              <BlockOutlinedIcon fontSize="small" />
                            </IconButton>
                          </Tooltip>
                        )}
                        {isOwner && (
                          <Tooltip title="删除记录">
                            <IconButton size="small" color="error" onClick={() => handleDelete(k)}>
                              <DeleteOutlineOutlinedIcon fontSize="small" />
                            </IconButton>
                          </Tooltip>
                        )}
                      </TableCell>
                    </TableRow>
                  );
                })}
              </TableBody>
            </Table>
          </TableContainer>
        )}
      </Card>

      {/* CI/CD Integration Guide */}
      <Card>
        <CardHeader
          title="自动化接入示例（GitHub Actions / cURL）"
          action={
            <Button
              size="small"
              variant="outlined"
              startIcon={<ContentCopyOutlinedIcon />}
              onClick={() =>
                copyText(
                  snippetTab === "gha" ? GITHUB_ACTIONS_SNIPPET : CURL_SNIPPET,
                  "接入示例脚本"
                )
              }
            >
              复制脚本
            </Button>
          }
        />
        <Divider />
        <Tabs
          value={snippetTab}
          onChange={(_, v: "gha" | "curl") => setSnippetTab(v)}
          sx={{ px: 2, borderBottom: "1px solid #262b36" }}
        >
          <Tab value="gha" label="GitHub Actions Workflow" />
          <Tab value="curl" label="cURL 命令行示例" />
        </Tabs>
        <CardContent>
          <Paper
            variant="outlined"
            sx={{
              p: 2,
              bgcolor: "#0d1017",
              overflowX: "auto",
            }}
          >
            <Typography
              component="pre"
              variant="caption"
              sx={{
                fontFamily: "monospace",
                color: "#d0d7de",
                m: 0,
                whiteSpace: "pre",
                lineHeight: 1.65,
              }}
            >
              {snippetTab === "gha" ? GITHUB_ACTIONS_SNIPPET : CURL_SNIPPET}
            </Typography>
          </Paper>
        </CardContent>
      </Card>

      {/* Create Token Dialog */}
      <Dialog open={createOpen} onClose={() => setCreateOpen(false)} maxWidth="sm" fullWidth>
        <DialogTitle>签发 CI/CD 发版 Token</DialogTitle>
        <Box component="form" onSubmit={handleCreate}>
          <DialogContent dividers>
            <Stack spacing={2.5}>
              <TextField
                label="Token 名称"
                size="small"
                placeholder="例如：GitHub Actions 正式发版流水线"
                value={name}
                onChange={(e) => setName(e.target.value)}
                fullWidth
                required
              />

              <TextField
                select
                label="有效期"
                size="small"
                value={expiresInDays}
                onChange={(e) => setExpiresInDays(e.target.value)}
                fullWidth
              >
                <MenuItem value="30">30 天</MenuItem>
                <MenuItem value="90">90 天（推荐）</MenuItem>
                <MenuItem value="180">180 天</MenuItem>
                <MenuItem value="365">365 天</MenuItem>
                <MenuItem value="0">永不过期（需手动吊销）</MenuItem>
              </TextField>

              <Box>
                <Typography variant="subtitle2" sx={{ mb: 1, fontWeight: 600 }}>
                  最小权限作用域
                </Typography>
                <Paper variant="outlined" sx={{ p: 1.5 }}>
                  <FormGroup>
                    {SCOPE_OPTIONS.map((opt) => (
                      <FormControlLabel
                        key={opt.value}
                        control={
                          <Checkbox
                            size="small"
                            checked={selectedScopes.includes(opt.value)}
                            onChange={() => toggleScope(opt.value)}
                          />
                        }
                        label={
                          <Box>
                            <Typography variant="body2" sx={{ fontFamily: "monospace", fontWeight: 600 }}>
                              {opt.label}
                            </Typography>
                            <Typography variant="caption" color="text.secondary">
                              {opt.desc}
                            </Typography>
                          </Box>
                        }
                        sx={{ alignItems: "flex-start", my: 0.5 }}
                      />
                    ))}
                  </FormGroup>
                </Paper>
              </Box>
            </Stack>
          </DialogContent>
          <DialogActions sx={{ px: 3, py: 2 }}>
            <Button onClick={() => setCreateOpen(false)} color="inherit">
              取消
            </Button>
            <Button
              type="submit"
              variant="contained"
              startIcon={<VpnKeyOutlinedIcon />}
              disabled={submitting}
            >
              {submitting ? "生成中..." : "立即签发"}
            </Button>
          </DialogActions>
        </Box>
      </Dialog>

      {/* One-time Plaintext Reveal Dialog */}
      <Dialog open={Boolean(revealed)} onClose={() => setRevealed(null)} maxWidth="sm" fullWidth>
        <DialogTitle>Token 签发成功（仅显示一次）</DialogTitle>
        <DialogContent dividers>
          <Stack spacing={2}>
            <Alert severity="warning">
              请立即复制并妥善保存到 GitHub Secrets（如 <code>PIPORTAL_CI_TOKEN</code>）。关闭此窗口后系统不会再次显示明文。
            </Alert>
            <Paper variant="outlined" sx={{ p: 2, bgcolor: "#0d1017" }}>
              <Stack direction="row" spacing={1} sx={{ alignItems: "center", justifyContent: "space-between" }}>
                <Typography
                  variant="body2"
                  sx={{ fontFamily: "monospace", wordBreak: "break-all", color: "#6cc349" }}
                >
                  {revealed?.plaintext_token}
                </Typography>
                <IconButton
                  size="small"
                  color="primary"
                  onClick={() =>
                    revealed && copyText(revealed.plaintext_token, "CI/CD 明文 Token")
                  }
                >
                  <ContentCopyOutlinedIcon fontSize="small" />
                </IconButton>
              </Stack>
            </Paper>
          </Stack>
        </DialogContent>
        <DialogActions sx={{ px: 3, py: 2 }}>
          <Button
            variant="contained"
            onClick={() => {
              if (revealed) copyText(revealed.plaintext_token, "CI/CD 明文 Token");
              setRevealed(null);
            }}
          >
            复制并关闭
          </Button>
        </DialogActions>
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
