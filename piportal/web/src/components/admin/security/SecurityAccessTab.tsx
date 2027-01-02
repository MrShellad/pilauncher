"use client";

import React, { useState } from "react";
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  CardHeader,
  Divider,
  FormControlLabel,
  Grid,
  IconButton,
  Paper,
  Stack,
  Switch,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import AutorenewOutlinedIcon from "@mui/icons-material/AutorenewOutlined";
import ContentCopyOutlinedIcon from "@mui/icons-material/ContentCopyOutlined";
import { clientApi } from "@/lib/api";
import type { EntryCodeInfoDto } from "@/lib/types";

interface SecurityAccessTabProps {
  username?: string;
  role?: string;
  isOwner: boolean;
  entryInfo: EntryCodeInfoDto | null;
  onReload: () => Promise<void>;
  onNotify: (msg: string, severity: "success" | "error" | "info") => void;
}

export function SecurityAccessTab({
  username,
  role,
  isOwner,
  entryInfo,
  onReload,
  onNotify,
}: SecurityAccessTabProps) {
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [revokeOthersOnPwd, setRevokeOthersOnPwd] = useState(true);
  const [pwdSaving, setPwdSaving] = useState(false);
  const [rotating, setRotating] = useState(false);

  const handleChangePassword = async (e: React.FormEvent) => {
    e.preventDefault();
    if (newPassword.length < 8) {
      onNotify("新密码至少需要 8 位字符", "error");
      return;
    }
    if (newPassword !== confirmPassword) {
      onNotify("两次输入的新密码不一致", "error");
      return;
    }
    setPwdSaving(true);
    try {
      await clientApi("/api/admin/security/password", {
        method: "PUT",
        body: JSON.stringify({
          current_password: currentPassword,
          new_password: newPassword,
          revoke_other_sessions: revokeOthersOnPwd,
        }),
      });
      setCurrentPassword("");
      setNewPassword("");
      setConfirmPassword("");
      onNotify("管理员密码已更新。", "success");
      await onReload();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "修改密码失败", "error");
    } finally {
      setPwdSaving(false);
    }
  };

  const handleRotateEntryCode = async () => {
    if (
      !window.confirm(
        "轮换随机入口码后，旧的后台 URL 将立即失效（返回 404），浏览器将自动跳转到新的随机入口地址。确认继续？"
      )
    ) {
      return;
    }
    setRotating(true);
    try {
      const res = await clientApi<{ code: string; entry_path: string; full_url: string }>(
        "/api/admin/security/rotate-entry-code",
        { method: "POST" }
      );
      try {
        await navigator.clipboard.writeText(res.full_url);
      } catch {
        // ignore clipboard failure
      }
      onNotify(`入口码已轮换，新地址已复制：${res.entry_path}，正在跳转...`, "success");
      window.setTimeout(() => {
        window.location.href = `${res.entry_path}/security`;
      }, 900);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "轮换入口码失败", "error");
      setRotating(false);
    }
  };

  const copyText = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      onNotify(`已复制${label}。`, "info");
    } catch {
      onNotify("浏览器未允许剪贴板访问", "error");
    }
  };

  return (
    <Grid container spacing={3}>
      <Grid size={{ xs: 12, lg: 6 }}>
        <Card>
          <CardHeader
            title="修改当前管理员密码"
            subheader={`当前账号：@${username || "-"} (${role || "owner"})`}
          />
          <Divider />
          <CardContent>
            <Box component="form" onSubmit={handleChangePassword}>
              <Stack spacing={2.5}>
                <TextField
                  label="当前密码"
                  type="password"
                  size="small"
                  value={currentPassword}
                  onChange={(e) => setCurrentPassword(e.target.value)}
                  fullWidth
                  required
                />
                <TextField
                  label="新密码（至少 8 位）"
                  type="password"
                  size="small"
                  value={newPassword}
                  onChange={(e) => setNewPassword(e.target.value)}
                  fullWidth
                  required
                />
                <TextField
                  label="确认新密码"
                  type="password"
                  size="small"
                  value={confirmPassword}
                  onChange={(e) => setConfirmPassword(e.target.value)}
                  fullWidth
                  required
                />
                <FormControlLabel
                  control={
                    <Switch
                      checked={revokeOthersOnPwd}
                      onChange={(e) => setRevokeOthersOnPwd(e.target.checked)}
                    />
                  }
                  label="改密后自动注销本账号在其他设备上的会话"
                />
                <Box>
                  <Button type="submit" variant="contained" disabled={pwdSaving}>
                    {pwdSaving ? "更新中..." : "保存新密码"}
                  </Button>
                </Box>
              </Stack>
            </Box>
          </CardContent>
        </Card>
      </Grid>

      <Grid size={{ xs: 12, lg: 6 }}>
        <Card sx={{ height: "100%" }}>
          <CardHeader
            title="隐藏管理入口随机码"
            subheader="公开访问 /admin 固定返回 404，仅通过随机路径可进入后台"
          />
          <Divider />
          <CardContent>
            {!isOwner ? (
              <Alert severity="info">
                仅 <code>owner</code> 角色可查看或轮换隐藏管理入口随机码。
              </Alert>
            ) : !entryInfo ? (
              <Alert severity="warning">无法获取入口码信息。</Alert>
            ) : (
              <Stack spacing={2.5}>
                <Paper variant="outlined" sx={{ p: 2, bgcolor: "#11141c" }}>
                  <Typography
                    variant="caption"
                    color="text.secondary"
                    sx={{ display: "block", mb: 0.75 }}
                  >
                    当前生效的管理入口地址
                  </Typography>
                  <Stack
                    direction="row"
                    spacing={1}
                    sx={{ alignItems: "center", justifyContent: "space-between" }}
                  >
                    <Typography
                      variant="body2"
                      sx={{ fontFamily: "monospace", wordBreak: "break-all", color: "#a0e081" }}
                    >
                      {entryInfo.full_url}
                    </Typography>
                    <Tooltip title="复制完整后台入口 URL">
                      <IconButton
                        size="small"
                        onClick={() => copyText(entryInfo.full_url, "隐藏后台入口地址")}
                      >
                        <ContentCopyOutlinedIcon fontSize="small" />
                      </IconButton>
                    </Tooltip>
                  </Stack>
                </Paper>

                {entryInfo.env_locked ? (
                  <Alert severity="warning">
                    当前由环境变量 <code>PIPORTAL_ADMIN_ENTRY_CODE</code>{" "}
                    锁定，无法在线轮换；请修改部署环境变量后重启服务。
                  </Alert>
                ) : (
                  <Alert severity="info">
                    支持在线零停机轮换 24 位加密随机码并原子落盘，旧入口链接会立即失效。
                  </Alert>
                )}

                <Box>
                  <Button
                    variant="outlined"
                    color="warning"
                    startIcon={<AutorenewOutlinedIcon />}
                    disabled={rotating || entryInfo.env_locked}
                    onClick={handleRotateEntryCode}
                  >
                    {rotating ? "轮换中..." : "立即轮换随机入口码"}
                  </Button>
                </Box>
              </Stack>
            )}
          </CardContent>
        </Card>
      </Grid>
    </Grid>
  );
}
