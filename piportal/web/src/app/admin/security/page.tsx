"use client";

import React, { useEffect, useState } from "react";
import {
  Alert,
  Box,
  Button,
  CircularProgress,
  Paper,
  Snackbar,
  Tab,
  Tabs,
} from "@mui/material";
import DevicesOutlinedIcon from "@mui/icons-material/DevicesOutlined";
import KeyOutlinedIcon from "@mui/icons-material/KeyOutlined";
import PersonAddOutlinedIcon from "@mui/icons-material/PersonAddOutlined";
import ShieldOutlinedIcon from "@mui/icons-material/ShieldOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { useAdminContext } from "@/components/admin/AdminPersistentFrame";
import { SecurityAccessTab } from "@/components/admin/security/SecurityAccessTab";
import {
  ActiveSessionsTable,
  AdminUsersTable,
  CreateAdminUserDialog,
} from "@/components/admin/security/UsersAndSessionsTabs";
import { clientApi } from "@/lib/api";
import type { AdminSessionDto, AdminUserDto, EntryCodeInfoDto } from "@/lib/types";

export default function AdminSecurityPage() {
  const { me } = useAdminContext();
  const isOwner = me?.role === "owner";

  const [activeTab, setActiveTab] = useState<"security" | "users" | "sessions">("security");
  const [loading, setLoading] = useState(true);
  const [users, setUsers] = useState<AdminUserDto[]>([]);
  const [sessions, setSessions] = useState<AdminSessionDto[]>([]);
  const [entryInfo, setEntryInfo] = useState<EntryCodeInfoDto | null>(null);
  const [createOpen, setCreateOpen] = useState(false);
  const [snack, setSnack] = useState<{
    open: boolean;
    msg: string;
    severity: "success" | "error" | "info";
  }>({ open: false, msg: "", severity: "success" });

  const notify = (msg: string, severity: "success" | "error" | "info" = "success") => {
    setSnack({ open: true, msg, severity });
  };

  const load = async () => {
    setLoading(true);
    try {
      const [uList, sList] = await Promise.all([
        clientApi<AdminUserDto[]>("/api/admin/security/users"),
        clientApi<AdminSessionDto[]>("/api/admin/security/sessions"),
      ]);
      setUsers(uList);
      setSessions(sList);
      if (isOwner) {
        try {
          const info = await clientApi<EntryCodeInfoDto>("/api/admin/security/entry-code");
          setEntryInfo(info);
        } catch {
          setEntryInfo(null);
        }
      }
    } catch (e) {
      notify(e instanceof Error ? e.message : "加载安全配置失败", "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isOwner]);

  const handleRoleChange = async (userId: string, role: string) => {
    try {
      await clientApi(`/api/admin/security/users/${userId}/role`, {
        method: "PUT",
        body: JSON.stringify({ role }),
      });
      notify("管理员角色权限已更新。");
      await load();
    } catch (err) {
      notify(err instanceof Error ? err.message : "更新角色失败", "error");
    }
  };

  const handleDeleteUser = async (u: AdminUserDto) => {
    if (!window.confirm(`确认删除管理员「${u.username}」及其所有登录会话？`)) return;
    try {
      await clientApi(`/api/admin/security/users/${u.id}`, { method: "DELETE" });
      notify(`已删除管理员 ${u.username}。`);
      await load();
    } catch (err) {
      notify(err instanceof Error ? err.message : "删除失败", "error");
    }
  };

  const handleRevokeSession = async (id: string) => {
    try {
      await clientApi(`/api/admin/security/sessions/${id}`, { method: "DELETE" });
      notify("已强制下线该登录会话。");
      await load();
    } catch (err) {
      notify(err instanceof Error ? err.message : "下线会话失败", "error");
    }
  };

  const handleRevokeOthers = async () => {
    if (!window.confirm("确认强制下线除当前浏览器之外的所有其他活跃会话？")) return;
    try {
      const res = await clientApi<{ revoked_count: number }>(
        "/api/admin/security/sessions/revoke-others",
        { method: "POST" }
      );
      notify(`已下线其余 ${res.revoked_count} 个活跃会话。`);
      await load();
    } catch (err) {
      notify(err instanceof Error ? err.message : "操作失败", "error");
    }
  };

  return (
    <AdminShell
      title="账号安全与会话管理"
      subtitle="修改密码、管理多角色管理员、强制下线异常会话以及轮换隐藏后台随机入口码"
      actions={
        isOwner ? (
          <Button
            variant="contained"
            size="small"
            startIcon={<PersonAddOutlinedIcon />}
            onClick={() => setCreateOpen(true)}
          >
            新建管理员
          </Button>
        ) : undefined
      }
    >
      <Paper sx={{ px: 1 }}>
        <Tabs
          value={activeTab}
          onChange={(_, v: "security" | "users" | "sessions") => setActiveTab(v)}
        >
          <Tab
            value="security"
            icon={<KeyOutlinedIcon sx={{ fontSize: 17 }} />}
            iconPosition="start"
            label="密码与入口安全"
          />
          <Tab
            value="users"
            icon={<ShieldOutlinedIcon sx={{ fontSize: 17 }} />}
            iconPosition="start"
            label={`管理员账号 (${users.length})`}
          />
          <Tab
            value="sessions"
            icon={<DevicesOutlinedIcon sx={{ fontSize: 17 }} />}
            iconPosition="start"
            label={`活跃会话 (${sessions.length})`}
          />
        </Tabs>
      </Paper>

      {loading && users.length === 0 ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : activeTab === "security" ? (
        <SecurityAccessTab
          username={me?.username}
          role={me?.role}
          isOwner={isOwner}
          entryInfo={entryInfo}
          onReload={load}
          onNotify={notify}
        />
      ) : activeTab === "users" ? (
        <AdminUsersTable
          users={users}
          currentUserId={me?.id}
          isOwner={isOwner}
          onRoleChange={handleRoleChange}
          onDeleteUser={handleDeleteUser}
        />
      ) : (
        <ActiveSessionsTable
          sessions={sessions}
          onRevokeSession={handleRevokeSession}
          onRevokeOthers={handleRevokeOthers}
        />
      )}

      <CreateAdminUserDialog
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        onCreated={load}
        onNotify={notify}
      />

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
