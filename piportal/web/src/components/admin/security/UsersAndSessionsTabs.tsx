"use client";

import React, { useState } from "react";
import {
  Box,
  Button,
  Card,
  CardHeader,
  Chip,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Divider,
  IconButton,
  MenuItem,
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
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import LogoutOutlinedIcon from "@mui/icons-material/LogoutOutlined";
import { clientApi } from "@/lib/api";
import type { AdminSessionDto, AdminUserDto } from "@/lib/types";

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

function summarizeUa(ua?: string | null): string {
  if (!ua) return "API / 未知客户端";
  if (ua.includes("Edg/")) return "Microsoft Edge";
  if (ua.includes("Chrome/")) return "Chrome / Chromium";
  if (ua.includes("Firefox/")) return "Firefox";
  if (ua.includes("Safari/")) return "Safari";
  return ua.length > 48 ? `${ua.slice(0, 48)}...` : ua;
}

interface AdminUsersTableProps {
  users: AdminUserDto[];
  currentUserId?: string;
  isOwner: boolean;
  onRoleChange: (userId: string, role: string) => void;
  onDeleteUser: (user: AdminUserDto) => void;
}

export function AdminUsersTable({
  users,
  currentUserId,
  isOwner,
  onRoleChange,
  onDeleteUser,
}: AdminUsersTableProps) {
  return (
    <Card>
      <CardHeader
        title="管理员账号与角色权限"
        subheader="owner（全权限 + 安全/Token 管理）· maintainer（发版/Push/CMS/反馈）· viewer（只读巡检）"
      />
      <Divider />
      <TableContainer>
        <Table size="small">
          <TableHead>
            <TableRow>
              <TableCell>用户名</TableCell>
              <TableCell>角色权限</TableCell>
              <TableCell>活跃会话数</TableCell>
              <TableCell>创建时间</TableCell>
              <TableCell align="right">操作</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {users.map((u) => (
              <TableRow key={u.id} hover>
                <TableCell>
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <Typography variant="body2" sx={{ fontWeight: 600, fontFamily: "monospace" }}>
                      @{u.username}
                    </Typography>
                    {u.id === currentUserId && <Chip size="small" label="当前账号" color="primary" />}
                  </Stack>
                </TableCell>
                <TableCell sx={{ width: 200 }}>
                  {isOwner ? (
                    <TextField
                      select
                      size="small"
                      value={u.role}
                      onChange={(e) => onRoleChange(u.id, e.target.value)}
                      fullWidth
                    >
                      <MenuItem value="owner">owner</MenuItem>
                      <MenuItem value="maintainer">maintainer</MenuItem>
                      <MenuItem value="viewer">viewer</MenuItem>
                    </TextField>
                  ) : (
                    <Chip size="small" label={u.role} variant="outlined" />
                  )}
                </TableCell>
                <TableCell sx={{ fontFamily: "monospace" }}>{u.active_sessions}</TableCell>
                <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                  {formatDateTime(u.created_at)}
                </TableCell>
                <TableCell align="right">
                  {isOwner && u.id !== currentUserId && (
                    <Tooltip title="删除管理员">
                      <IconButton size="small" color="error" onClick={() => onDeleteUser(u)}>
                        <DeleteOutlineOutlinedIcon fontSize="small" />
                      </IconButton>
                    </Tooltip>
                  )}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>
    </Card>
  );
}

interface ActiveSessionsTableProps {
  sessions: AdminSessionDto[];
  onRevokeSession: (id: string) => void;
  onRevokeOthers: () => void;
}

export function ActiveSessionsTable({
  sessions,
  onRevokeSession,
  onRevokeOthers,
}: ActiveSessionsTableProps) {
  return (
    <Card>
      <CardHeader
        title="活跃登录会话"
        subheader="可随时强制下线可疑设备或一键清理其余会话"
        action={
          <Button
            size="small"
            variant="outlined"
            color="warning"
            startIcon={<LogoutOutlinedIcon />}
            disabled={sessions.filter((s) => !s.is_current).length === 0}
            onClick={onRevokeOthers}
          >
            下线其他所有会话
          </Button>
        }
      />
      <Divider />
      <TableContainer>
        <Table size="small">
          <TableHead>
            <TableRow>
              <TableCell>账号</TableCell>
              <TableCell>客户端 / 浏览器</TableCell>
              <TableCell>登录时间</TableCell>
              <TableCell>最近活跃</TableCell>
              <TableCell>到期时间</TableCell>
              <TableCell align="right">操作</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {sessions.map((s) => (
              <TableRow key={s.id} hover>
                <TableCell>
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <Typography variant="body2" sx={{ fontFamily: "monospace", fontWeight: 600 }}>
                      @{s.username}
                    </Typography>
                    <Chip size="small" label={s.role} variant="outlined" />
                    {s.is_current && <Chip size="small" label="当前会话" color="success" />}
                  </Stack>
                </TableCell>
                <TableCell>
                  <Tooltip title={s.user_agent || "无 User-Agent"}>
                    <Typography variant="body2" color="text.secondary" noWrap sx={{ maxWidth: 260 }}>
                      {summarizeUa(s.user_agent)}
                    </Typography>
                  </Tooltip>
                </TableCell>
                <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                  {formatDateTime(s.created_at)}
                </TableCell>
                <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                  {formatDateTime(s.last_seen_at || s.created_at)}
                </TableCell>
                <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                  {formatDateTime(s.expires_at)}
                </TableCell>
                <TableCell align="right">
                  {!s.is_current && (
                    <Button
                      size="small"
                      color="error"
                      variant="outlined"
                      onClick={() => onRevokeSession(s.id)}
                    >
                      强制下线
                    </Button>
                  )}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>
    </Card>
  );
}

interface CreateAdminUserDialogProps {
  open: boolean;
  onClose: () => void;
  onCreated: () => Promise<void>;
  onNotify: (msg: string, severity: "success" | "error" | "info") => void;
}

export function CreateAdminUserDialog({
  open,
  onClose,
  onCreated,
  onNotify,
}: CreateAdminUserDialogProps) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState<"owner" | "maintainer" | "viewer">("maintainer");
  const [creating, setCreating] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setCreating(true);
    try {
      await clientApi("/api/admin/security/users", {
        method: "POST",
        body: JSON.stringify({ username, password, role }),
      });
      setUsername("");
      setPassword("");
      setRole("maintainer");
      onNotify("新管理员账号已创建。", "success");
      onClose();
      await onCreated();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "创建管理员失败", "error");
    } finally {
      setCreating(false);
    }
  };

  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>新建管理员账号</DialogTitle>
      <Box component="form" onSubmit={handleSubmit}>
        <DialogContent dividers>
          <Stack spacing={2.5}>
            <TextField
              label="用户名"
              size="small"
              placeholder="ops-maintainer"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              fullWidth
              required
            />
            <TextField
              label="初始密码（至少 8 位）"
              type="password"
              size="small"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              fullWidth
              required
            />
            <TextField
              select
              label="角色权限"
              size="small"
              value={role}
              onChange={(e) => setRole(e.target.value as "owner" | "maintainer" | "viewer")}
              fullWidth
            >
              <MenuItem value="owner">owner — 最高管理员（含安全与 Token 管理）</MenuItem>
              <MenuItem value="maintainer">maintainer — 运营维护（发版、Push、CMS、反馈）</MenuItem>
              <MenuItem value="viewer">viewer — 只读巡检（仅查看统计与日志）</MenuItem>
            </TextField>
          </Stack>
        </DialogContent>
        <DialogActions sx={{ px: 3, py: 2 }}>
          <Button onClick={onClose} color="inherit">
            取消
          </Button>
          <Button type="submit" variant="contained" startIcon={<AddOutlinedIcon />} disabled={creating}>
            {creating ? "创建中..." : "创建账号"}
          </Button>
        </DialogActions>
      </Box>
    </Dialog>
  );
}
