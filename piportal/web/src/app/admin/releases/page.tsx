"use client";

import React, { useEffect, useMemo, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  CircularProgress,
  Paper,
  Snackbar,
  Stack,
  Tab,
  Tabs,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import BlockOutlinedIcon from "@mui/icons-material/BlockOutlined";
import ScheduleOutlinedIcon from "@mui/icons-material/ScheduleOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { ArtifactMirrorsDialog } from "@/components/admin/releases/ArtifactMirrorsDialog";
import { ReleaseCard } from "@/components/admin/releases/ReleaseCard";
import { ReleaseWorkbenchDialog } from "@/components/admin/releases/ReleaseWorkbenchDialog";
import { YankReleaseDialog } from "@/components/admin/releases/YankReleaseDialog";
import { clientApi } from "@/lib/api";
import type { ReleaseArtifactDto, ReleaseDto } from "@/lib/types";

export default function AdminReleasesPage() {
  const [releases, setReleases] = useState<ReleaseDto[]>([]);
  const [filterTab, setFilterTab] = useState("all");
  const [loading, setLoading] = useState(true);
  const [busyReleaseId, setBusyReleaseId] = useState<string | null>(null);
  const [snack, setSnack] = useState<{
    open: boolean;
    msg: string;
    severity: "success" | "error" | "info";
  }>({ open: false, msg: "", severity: "success" });

  const [workbenchOpen, setWorkbenchOpen] = useState(false);
  const [editingRelease, setEditingRelease] = useState<ReleaseDto | null>(null);
  const [yankTarget, setYankTarget] = useState<ReleaseDto | null>(null);
  const [mirrorTarget, setMirrorTarget] = useState<ReleaseArtifactDto | null>(null);

  const notify = (msg: string, severity: "success" | "error" | "info" = "success") => {
    setSnack({ open: true, msg, severity });
  };

  const load = async () => {
    setLoading(true);
    try {
      const list = await clientApi<ReleaseDto[]>("/api/admin/releases");
      setReleases(list);
    } catch (e) {
      notify(e instanceof Error ? e.message : "加载发布列表失败", "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
    const timer = window.setInterval(() => {
      clientApi<ReleaseDto[]>("/api/admin/releases").then(setReleases).catch(() => {});
    }, 30000);
    return () => window.clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const scheduledCount = useMemo(
    () => releases.filter((r) => r.status === "scheduled").length,
    [releases]
  );
  const yankedCount = useMemo(
    () => releases.filter((r) => r.status === "yanked").length,
    [releases]
  );

  const visibleReleases = useMemo(() => {
    if (filterTab === "all") return releases;
    if (filterTab === "scheduled") return releases.filter((r) => r.status === "scheduled");
    if (filterTab === "draft") return releases.filter((r) => r.status === "draft");
    if (filterTab === "yanked") return releases.filter((r) => r.status === "yanked");
    return releases.filter((r) => r.channel === filterTab && r.status === "published");
  }, [releases, filterTab]);

  const publishNow = async (rel: ReleaseDto) => {
    setBusyReleaseId(rel.id);
    try {
      await clientApi<ReleaseDto>(`/api/admin/releases/${rel.id}/publish-now`, { method: "POST" });
      notify(`版本 v${rel.version} 已立即发布上线。`);
      await load();
    } catch (err) {
      notify(err instanceof Error ? err.message : "立即发布失败", "error");
    } finally {
      setBusyReleaseId(null);
    }
  };

  const updateRolloutQuick = async (rel: ReleaseDto, pct: number) => {
    setBusyReleaseId(rel.id);
    try {
      await clientApi<ReleaseDto>(`/api/admin/releases/${rel.id}/rollout`, {
        method: "PUT",
        body: JSON.stringify({ rollout_percent: pct }),
      });
      notify(`版本 v${rel.version} 自动更新灰度比例已调整为 ${pct}%。`);
      await load();
    } catch (err) {
      notify(err instanceof Error ? err.message : "更新灰度失败", "error");
    } finally {
      setBusyReleaseId(null);
    }
  };

  const removeRelease = async (id: string) => {
    if (!window.confirm("确认永久删除该版本及其所有关联包体？")) return;
    try {
      await clientApi(`/api/admin/releases/${id}`, { method: "DELETE" });
      notify("版本已删除。");
      await load();
    } catch (err) {
      notify(err instanceof Error ? err.message : "删除失败", "error");
    }
  };

  const removeArtifact = async (art: ReleaseArtifactDto) => {
    if (!window.confirm(`确认删除包体 ${art.file_name}？`)) return;
    try {
      await clientApi(`/api/admin/artifacts/${art.id}`, { method: "DELETE" });
      notify("包体已删除。");
      await load();
    } catch (err) {
      notify(err instanceof Error ? err.message : "删除失败", "error");
    }
  };

  return (
    <AdminShell
      title="包体上传与发布管理"
      subtitle="一体化管理版本发布、定时上线调度、灰度放量、紧急撤回 (Yank) 与多镜像源下载分发"
      actions={
        <Button
          variant="contained"
          size="small"
          startIcon={<AddOutlinedIcon />}
          onClick={() => {
            setEditingRelease(null);
            setWorkbenchOpen(true);
          }}
        >
          发布新版本
        </Button>
      }
    >
      <Paper sx={{ px: 1 }}>
        <Tabs
          value={filterTab}
          onChange={(_, v: string) => setFilterTab(v)}
          variant="scrollable"
          scrollButtons="auto"
        >
          <Tab value="all" label={`全部版本 (${releases.length})`} />
          <Tab
            value="scheduled"
            icon={<ScheduleOutlinedIcon sx={{ fontSize: 16 }} />}
            iconPosition="start"
            label={`定时发布 (${scheduledCount})`}
          />
          <Tab
            value="stable"
            label={`Stable (${releases.filter((r) => r.channel === "stable" && r.status === "published").length})`}
          />
          <Tab
            value="beta"
            label={`Beta (${releases.filter((r) => r.channel === "beta" && r.status === "published").length})`}
          />
          <Tab
            value="alpha"
            label={`Alpha (${releases.filter((r) => r.channel === "alpha" && r.status === "published").length})`}
          />
          <Tab value="draft" label={`草稿 (${releases.filter((r) => r.status === "draft").length})`} />
          <Tab
            value="yanked"
            icon={<BlockOutlinedIcon sx={{ fontSize: 16 }} />}
            iconPosition="start"
            label={`已撤回 (${yankedCount})`}
          />
        </Tabs>
      </Paper>

      {loading && releases.length === 0 ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : visibleReleases.length === 0 ? (
        <Card>
          <CardContent sx={{ py: 6, textAlign: "center" }}>
            <Typography variant="body2" color="text.secondary">
              当前分类暂无版本记录，点击右上角「发布新版本」即可一站式创建版本并添加多平台包体。
            </Typography>
          </CardContent>
        </Card>
      ) : (
        <Stack spacing={2.5}>
          {visibleReleases.map((rel) => (
            <ReleaseCard
              key={rel.id}
              rel={rel}
              busy={busyReleaseId === rel.id}
              onPublishNow={publishNow}
              onOpenYank={setYankTarget}
              onOpenEdit={(target) => {
                setEditingRelease(target);
                setWorkbenchOpen(true);
              }}
              onDeleteRelease={removeRelease}
              onUpdateRollout={updateRolloutQuick}
              onOpenMirrors={setMirrorTarget}
              onDeleteArtifact={removeArtifact}
            />
          ))}
        </Stack>
      )}

      <ReleaseWorkbenchDialog
        open={workbenchOpen}
        initialRelease={editingRelease}
        onClose={() => setWorkbenchOpen(false)}
        onReload={load}
        onRemoveExistingArtifact={removeArtifact}
        onNotify={notify}
      />

      <YankReleaseDialog
        target={yankTarget}
        onClose={() => setYankTarget(null)}
        onSuccess={async (msg) => {
          notify(msg);
          await load();
        }}
        onError={(msg) => notify(msg, "error")}
      />

      <ArtifactMirrorsDialog
        target={mirrorTarget}
        onClose={() => setMirrorTarget(null)}
        onSaved={async (msg) => {
          notify(msg);
          await load();
        }}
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
