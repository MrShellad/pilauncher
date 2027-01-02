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
  MenuItem,
  Snackbar,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  TextField,
  Typography,
} from "@mui/material";
import RefreshOutlinedIcon from "@mui/icons-material/RefreshOutlined";
import SearchOutlinedIcon from "@mui/icons-material/SearchOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { clientApi } from "@/lib/api";
import type { AuditLogItem, AuditLogListResponse } from "@/lib/types";

const ACTION_OPTIONS = [
  { value: "", label: "全部动作" },
  { value: "login", label: "管理员登录 (login)" },
  { value: "logout", label: "管理员登出 (logout)" },
  { value: "change_password", label: "修改密码 (change_password)" },
  { value: "rotate_entry_code", label: "轮换入口码 (rotate_entry_code)" },
  { value: "create_admin_user", label: "新建管理员 (create_admin_user)" },
  { value: "create_api_key", label: "签发 CI Token (create_api_key)" },
  { value: "revoke_api_key", label: "吊销 CI Token (revoke_api_key)" },
  { value: "create_release", label: "创建版本 (create_release)" },
  { value: "publish_release_now", label: "立即发布 (publish_release_now)" },
  { value: "update_rollout", label: "灰度放量 (update_rollout)" },
  { value: "yank_release", label: "紧急撤回 (yank_release)" },
  { value: "upload_artifact", label: "上传包体 (upload_artifact)" },
  { value: "update_artifact_mirrors", label: "更新镜像源 (update_artifact_mirrors)" },
  { value: "broadcast_push", label: "广播推送 (broadcast_push)" },
  { value: "update_site_config", label: "修改官网配置 (update_site_config)" },
];

const TARGET_OPTIONS = [
  { value: "", label: "全部资源类型" },
  { value: "release", label: "发布版本 (release)" },
  { value: "release_artifact", label: "安装包体 (release_artifact)" },
  { value: "api_key", label: "CI Token (api_key)" },
  { value: "admin_user", label: "管理员账号 (admin_user)" },
  { value: "admin_session", label: "登录会话 (admin_session)" },
  { value: "security", label: "入口安全 (security)" },
  { value: "push_message", label: "客户端推送 (push_message)" },
  { value: "site_settings", label: "官网配置 (site_settings)" },
  { value: "user_feedback", label: "用户反馈 (user_feedback)" },
];

function actionChipColor(action: string): "error" | "warning" | "success" | "info" | "default" {
  if (
    action.includes("yank") ||
    action.includes("delete") ||
    action.includes("revoke")
  ) {
    return "error";
  }
  if (
    action.includes("rotate") ||
    action.includes("password") ||
    action.includes("role") ||
    action.includes("rollout")
  ) {
    return "warning";
  }
  if (
    action.includes("publish") ||
    action.includes("create") ||
    action.includes("upload") ||
    action.includes("broadcast")
  ) {
    return "success";
  }
  if (action.includes("update")) return "info";
  return "default";
}

function formatDateTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

export default function AdminAuditPage() {
  const [items, setItems] = useState<AuditLogItem[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [actionFilter, setActionFilter] = useState("");
  const [targetFilter, setTargetFilter] = useState("");
  const [keyword, setKeyword] = useState("");
  const [snack, setSnack] = useState({ open: false, msg: "" });

  const load = async (act = actionFilter, tgt = targetFilter, kw = keyword) => {
    setLoading(true);
    try {
      const qs = new URLSearchParams();
      if (act) qs.set("action", act);
      if (tgt) qs.set("target_type", tgt);
      if (kw.trim()) qs.set("q", kw.trim());
      qs.set("limit", "200");
      const res = await clientApi<AuditLogListResponse>(`/api/admin/audit-logs?${qs.toString()}`);
      setItems(res.items);
      setTotal(res.total);
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "加载审计日志失败",
      });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <AdminShell
      title="操作审计日志"
      subtitle="全量记录管理员与 CI/CD Token 的发版、撤回、镜像变更、会话注销与安全配置操作"
      actions={
        <Button
          size="small"
          variant="outlined"
          color="inherit"
          startIcon={<RefreshOutlinedIcon />}
          onClick={() => load()}
        >
          刷新日志
        </Button>
      }
    >
      <Card>
        <CardContent>
          <Grid container spacing={2} sx={{ alignItems: "center" }}>
            <Grid size={{ xs: 12, md: 4 }}>
              <TextField
                size="small"
                label="关键字检索（操作人 / 详情 / ID）"
                value={keyword}
                onChange={(e) => setKeyword(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") load(actionFilter, targetFilter, keyword);
                }}
                fullWidth
              />
            </Grid>
            <Grid size={{ xs: 12, sm: 6, md: 3 }}>
              <TextField
                select
                size="small"
                label="动作类型"
                value={actionFilter}
                onChange={(e) => {
                  setActionFilter(e.target.value);
                  load(e.target.value, targetFilter, keyword);
                }}
                fullWidth
              >
                {ACTION_OPTIONS.map((opt) => (
                  <MenuItem key={opt.value} value={opt.value}>
                    {opt.label}
                  </MenuItem>
                ))}
              </TextField>
            </Grid>
            <Grid size={{ xs: 12, sm: 6, md: 3 }}>
              <TextField
                select
                size="small"
                label="资源类型"
                value={targetFilter}
                onChange={(e) => {
                  setTargetFilter(e.target.value);
                  load(actionFilter, e.target.value, keyword);
                }}
                fullWidth
              >
                {TARGET_OPTIONS.map((opt) => (
                  <MenuItem key={opt.value} value={opt.value}>
                    {opt.label}
                  </MenuItem>
                ))}
              </TextField>
            </Grid>
            <Grid size={{ xs: 12, md: 2 }}>
              <Button
                variant="contained"
                fullWidth
                startIcon={<SearchOutlinedIcon />}
                onClick={() => load(actionFilter, targetFilter, keyword)}
              >
                筛选
              </Button>
            </Grid>
          </Grid>
        </CardContent>
      </Card>

      <Card>
        <CardHeader
          title={`审计流水（命中 ${total} 条，当前展示 ${items.length} 条）`}
          subheader="CI/CD 自动化操作会以 ci:<token名称> 标识操作主体"
        />
        <Divider />
        {loading && items.length === 0 ? (
          <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
            <CircularProgress />
          </Box>
        ) : items.length === 0 ? (
          <CardContent sx={{ py: 6, textAlign: "center" }}>
            <Typography variant="body2" color="text.secondary">
              当前筛选条件下暂无审计日志记录。
            </Typography>
          </CardContent>
        ) : (
          <TableContainer>
            <Table size="small">
              <TableHead>
                <TableRow>
                  <TableCell>时间</TableCell>
                  <TableCell>操作主体</TableCell>
                  <TableCell>动作</TableCell>
                  <TableCell>资源类型</TableCell>
                  <TableCell>操作详情</TableCell>
                </TableRow>
              </TableHead>
              <TableBody>
                {items.map((item) => (
                  <TableRow key={item.id} hover>
                    <TableCell sx={{ fontFamily: "monospace", fontSize: 12, whiteSpace: "nowrap" }}>
                      {formatDateTime(item.created_at)}
                    </TableCell>
                    <TableCell sx={{ whiteSpace: "nowrap" }}>
                      <Chip
                        size="small"
                        label={item.actor_username}
                        color={item.actor_username.startsWith("ci:") ? "secondary" : "default"}
                        variant="outlined"
                        sx={{ fontFamily: "monospace" }}
                      />
                    </TableCell>
                    <TableCell sx={{ whiteSpace: "nowrap" }}>
                      <Chip
                        size="small"
                        label={item.action}
                        color={actionChipColor(item.action)}
                        variant="outlined"
                        sx={{ fontFamily: "monospace" }}
                      />
                    </TableCell>
                    <TableCell sx={{ fontFamily: "monospace", fontSize: 12, whiteSpace: "nowrap" }}>
                      {item.target_type}
                    </TableCell>
                    <TableCell>
                      <Typography variant="body2">{item.detail}</Typography>
                      <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
                        ID: {item.target_id}
                      </Typography>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </TableContainer>
        )}
      </Card>

      <Snackbar
        open={snack.open}
        autoHideDuration={4000}
        onClose={() => setSnack({ open: false, msg: "" })}
        anchorOrigin={{ vertical: "bottom", horizontal: "right" }}
      >
        <Alert severity="error" variant="filled" onClose={() => setSnack({ open: false, msg: "" })}>
          {snack.msg}
        </Alert>
      </Snackbar>
    </AdminShell>
  );
}
