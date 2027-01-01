"use client";

import React, { useEffect, useMemo, useState } from "react";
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
  FormControlLabel,
  Grid,
  IconButton,
  LinearProgress,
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
  ToggleButton,
  ToggleButtonGroup,
  Tooltip,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import CloudUploadOutlinedIcon from "@mui/icons-material/CloudUploadOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import DownloadOutlinedIcon from "@mui/icons-material/DownloadOutlined";
import EditOutlinedIcon from "@mui/icons-material/EditOutlined";
import LinkOutlinedIcon from "@mui/icons-material/LinkOutlined";
import RocketLaunchOutlinedIcon from "@mui/icons-material/RocketLaunchOutlined";
import ScheduleOutlinedIcon from "@mui/icons-material/ScheduleOutlined";
import DraftsOutlinedIcon from "@mui/icons-material/DraftsOutlined";
import CheckCircleOutlineOutlinedIcon from "@mui/icons-material/CheckCircleOutlineOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import {
  PLATFORM_OPTIONS,
  PlatformIcon,
  getPlatformMeta,
  normalizePlatform,
  type PlatformKey,
} from "@/components/PlatformIcon";
import { clientApi, formatBytes } from "@/lib/api";
import type { ReleaseArtifactDto, ReleaseDto } from "@/lib/types";

type PublishMode = "published" | "scheduled" | "draft";

interface StagedArtifact {
  localId: string;
  mode: "upload" | "external_url";
  os: PlatformKey;
  arch: "x64" | "arm64" | "universal";
  packageFormat: string;
  isRecommended: boolean;
  file?: File;
  fileName: string;
  externalUrl: string;
  fileSize: number;
  sha256: string;
}

const ARCH_OPTIONS: Array<{ value: "x64" | "arm64" | "universal"; label: string }> = [
  { value: "x64", label: "x64 (amd64)" },
  { value: "arm64", label: "arm64 (aarch64)" },
  { value: "universal", label: "universal" },
];

function toDatetimeLocalValue(iso?: string | null): string {
  const date = iso ? new Date(iso) : new Date(Date.now() + 60 * 60 * 1000);
  if (Number.isNaN(date.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(
    date.getHours()
  )}:${pad(date.getMinutes())}`;
}

function formatLocalDateTime(iso?: string | null): string {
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

function formatCountdown(iso?: string | null): string {
  if (!iso) return "";
  const diffMs = new Date(iso).getTime() - Date.now();
  if (diffMs <= 0) return "已到点，即将自动上线";
  const mins = Math.round(diffMs / 60000);
  if (mins < 60) return `${mins} 分钟后上线`;
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  if (hours < 24) return remMins > 0 ? `${hours} 小时 ${remMins} 分钟后上线` : `${hours} 小时后上线`;
  const days = Math.floor(hours / 24);
  const remHours = hours % 24;
  return remHours > 0 ? `${days} 天 ${remHours} 小时后上线` : `${days} 天后上线`;
}

function inferFromFileName(name: string): {
  os: PlatformKey;
  arch: "x64" | "arm64" | "universal";
  packageFormat: string;
} {
  const lower = name.toLowerCase();

  let os: PlatformKey = "universal";
  let packageFormat = "zip";

  if (lower.endsWith(".exe")) {
    os = "windows";
    packageFormat = "exe";
  } else if (lower.endsWith(".msi")) {
    os = "windows";
    packageFormat = "msi";
  } else if (lower.endsWith(".msix")) {
    os = "windows";
    packageFormat = "msix";
  } else if (lower.endsWith(".dmg")) {
    os = "macos";
    packageFormat = "dmg";
  } else if (lower.endsWith(".pkg")) {
    os = "macos";
    packageFormat = "pkg";
  } else if (lower.endsWith(".apk")) {
    os = "android";
    packageFormat = "apk";
  } else if (lower.endsWith(".aab")) {
    os = "android";
    packageFormat = "aab";
  } else if (lower.endsWith(".appimage")) {
    os = lower.includes("deck") || lower.includes("steamos") ? "steam_deck" : "linux";
    packageFormat = "AppImage";
  } else if (lower.endsWith(".flatpak")) {
    os = lower.includes("deck") || lower.includes("steamos") ? "steam_deck" : "linux";
    packageFormat = "flatpak";
  } else if (lower.endsWith(".deb")) {
    os = "linux";
    packageFormat = "deb";
  } else if (lower.endsWith(".rpm")) {
    os = "linux";
    packageFormat = "rpm";
  } else if (lower.endsWith(".tar.gz") || lower.endsWith(".tgz")) {
    packageFormat = "tar.gz";
    if (lower.includes("mac") || lower.includes("darwin")) os = "macos";
    else if (lower.includes("deck") || lower.includes("steamos")) os = "steam_deck";
    else if (lower.includes("linux")) os = "linux";
  } else if (lower.endsWith(".zip")) {
    packageFormat = "zip";
    if (lower.includes("win")) os = "windows";
    else if (lower.includes("mac") || lower.includes("darwin") || lower.includes("osx")) os = "macos";
    else if (lower.includes("deck") || lower.includes("steamos")) os = "steam_deck";
    else if (lower.includes("linux")) os = "linux";
    else if (lower.includes("android")) os = "android";
  } else {
    const ext = name.includes(".") ? name.split(".").pop() || "bin" : "bin";
    packageFormat = ext;
    if (lower.includes("win")) os = "windows";
    else if (lower.includes("mac") || lower.includes("darwin")) os = "macos";
    else if (lower.includes("deck")) os = "steam_deck";
    else if (lower.includes("linux")) os = "linux";
    else if (lower.includes("android")) os = "android";
  }

  let arch: "x64" | "arm64" | "universal" = getPlatformMeta(os).defaultArch;
  if (lower.includes("universal")) arch = "universal";
  else if (lower.includes("arm64") || lower.includes("aarch64") || lower.includes("apple-silicon")) {
    arch = "arm64";
  } else if (lower.includes("x64") || lower.includes("amd64") || lower.includes("x86_64") || lower.includes("win64")) {
    arch = "x64";
  }

  return { os, arch, packageFormat };
}

function makeLocalId(): string {
  return `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export default function AdminReleasesPage() {
  const [releases, setReleases] = useState<ReleaseDto[]>([]);
  const [filterTab, setFilterTab] = useState("all");
  const [loading, setLoading] = useState(true);
  const [busyReleaseId, setBusyReleaseId] = useState<string | null>(null);
  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" | "info" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  // Unified Release + Artifacts Workbench Dialog
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editingRelease, setEditingRelease] = useState<ReleaseDto | null>(null);
  const [version, setVersion] = useState("");
  const [channel, setChannel] = useState<"stable" | "beta" | "alpha">("stable");
  const [publishMode, setPublishMode] = useState<PublishMode>("published");
  const [scheduledLocal, setScheduledLocal] = useState("");
  const [title, setTitle] = useState("");
  const [changelog, setChangelog] = useState("");
  const [minSupported, setMinSupported] = useState("");
  const [isLatest, setIsLatest] = useState(true);

  // Staged artifact queue + inline composer
  const [stagedArtifacts, setStagedArtifacts] = useState<StagedArtifact[]>([]);
  const [composerMode, setComposerMode] = useState<"upload" | "external_url">("upload");
  const [linkOs, setLinkOs] = useState<PlatformKey>("windows");
  const [linkArch, setLinkArch] = useState<"x64" | "arm64" | "universal">("x64");
  const [linkFormat, setLinkFormat] = useState("exe");
  const [linkUrl, setLinkUrl] = useState("");
  const [linkName, setLinkName] = useState("");
  const [linkSize, setLinkSize] = useState("");
  const [linkSha, setLinkSha] = useState("");
  const [linkRec, setLinkRec] = useState(true);
  const [dragActive, setDragActive] = useState(false);

  // Unified submit progress
  const [submitting, setSubmitting] = useState(false);
  const [progressText, setProgressText] = useState("");
  const [progressPct, setProgressPct] = useState(0);

  const load = async () => {
    setLoading(true);
    try {
      const list = await clientApi<ReleaseDto[]>("/api/admin/releases");
      setReleases(list);
      setEditingRelease((prev) => (prev ? list.find((r) => r.id === prev.id) || prev : null));
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "加载版本失败",
        severity: "error",
      });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const scheduledCount = useMemo(
    () => releases.filter((r) => r.status === "scheduled").length,
    [releases]
  );

  const visibleReleases = useMemo(() => {
    if (filterTab === "all") return releases;
    if (filterTab === "scheduled") return releases.filter((r) => r.status === "scheduled");
    if (filterTab === "draft") return releases.filter((r) => r.status === "draft");
    return releases.filter((r) => r.channel === filterTab && r.status === "published");
  }, [releases, filterTab]);

  const resetLinkComposer = () => {
    setLinkOs("windows");
    setLinkArch("x64");
    setLinkFormat("exe");
    setLinkUrl("");
    setLinkName("");
    setLinkSize("");
    setLinkSha("");
    setLinkRec(true);
  };

  const openCreateDialog = () => {
    setEditingRelease(null);
    setVersion("");
    setChannel("stable");
    setPublishMode("published");
    setScheduledLocal(toDatetimeLocalValue());
    setTitle("");
    setChangelog("");
    setMinSupported("");
    setIsLatest(true);
    setStagedArtifacts([]);
    setComposerMode("upload");
    resetLinkComposer();
    setProgressText("");
    setProgressPct(0);
    setDialogOpen(true);
  };

  const openEditDialog = (rel: ReleaseDto) => {
    setEditingRelease(rel);
    setVersion(rel.version);
    setChannel(rel.channel);
    setPublishMode(
      rel.status === "scheduled"
        ? "scheduled"
        : rel.status === "draft"
          ? "draft"
          : "published"
    );
    setScheduledLocal(toDatetimeLocalValue(rel.scheduled_publish_at));
    setTitle(rel.title);
    setChangelog(rel.changelog_md);
    setMinSupported(rel.min_supported_version || "");
    setIsLatest(rel.is_latest);
    setStagedArtifacts([]);
    setComposerMode("upload");
    resetLinkComposer();
    setProgressText("");
    setProgressPct(0);
    setDialogOpen(true);
  };

  const applySchedulePreset = (targetDate: Date) => {
    setPublishMode("scheduled");
    setScheduledLocal(toDatetimeLocalValue(targetDate.toISOString()));
  };

  const stageFiles = (fileList: FileList | File[]) => {
    const files = Array.from(fileList);
    if (files.length === 0) return;

    const added: StagedArtifact[] = files.map((file) => {
      const guessed = inferFromFileName(file.name);
      return {
        localId: makeLocalId(),
        mode: "upload",
        os: guessed.os,
        arch: guessed.arch,
        packageFormat: guessed.packageFormat,
        isRecommended: true,
        file,
        fileName: file.name,
        externalUrl: "",
        fileSize: file.size,
        sha256: "",
      };
    });

    setStagedArtifacts((prev) => [...prev, ...added]);
    setSnack({
      open: true,
      msg: `已将 ${added.length} 个安装包加入待提交队列，并自动识别对应平台与格式。`,
      severity: "info",
    });
  };

  const handleLinkOsChange = (nextOs: PlatformKey) => {
    setLinkOs(nextOs);
    const meta = getPlatformMeta(nextOs);
    setLinkArch(meta.defaultArch);
    setLinkFormat(meta.defaultFormat);
  };

  const stageExternalLink = (): StagedArtifact | null => {
    const trimmedUrl = linkUrl.trim();
    if (!trimmedUrl) {
      setSnack({ open: true, msg: "请输入外部下载直链 URL", severity: "error" });
      return null;
    }
    const inferredName =
      linkName.trim() ||
      trimmedUrl.split("/").filter(Boolean).pop()?.split("?")[0] ||
      `PiLauncher-${version || "release"}-${linkOs}-${linkArch}.${linkFormat}`;

    const item: StagedArtifact = {
      localId: makeLocalId(),
      mode: "external_url",
      os: linkOs,
      arch: linkArch,
      packageFormat: linkFormat.trim() || getPlatformMeta(linkOs).defaultFormat,
      isRecommended: linkRec,
      fileName: inferredName,
      externalUrl: trimmedUrl,
      fileSize: Number(linkSize) || 0,
      sha256: linkSha.trim(),
    };
    setStagedArtifacts((prev) => [...prev, item]);
    setLinkUrl("");
    setLinkName("");
    setLinkSize("");
    setLinkSha("");
    return item;
  };

  const updateStagedItem = (localId: string, patch: Partial<StagedArtifact>) => {
    setStagedArtifacts((prev) =>
      prev.map((item) => {
        if (item.localId !== localId) return item;
        const next = { ...item, ...patch };
        if (patch.os && patch.os !== item.os) {
          const meta = getPlatformMeta(patch.os);
          next.arch = meta.defaultArch;
          next.packageFormat = meta.defaultFormat;
        }
        return next;
      })
    );
  };

  const removeStagedItem = (localId: string) => {
    setStagedArtifacts((prev) => prev.filter((item) => item.localId !== localId));
  };

  const handleUnifiedSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!version.trim() || !title.trim()) {
      setSnack({ open: true, msg: "版本号与版本标题不能为空", severity: "error" });
      return;
    }

    let scheduledIso: string | null = null;
    if (publishMode === "scheduled") {
      if (!scheduledLocal) {
        setSnack({ open: true, msg: "请选择定时发布时间", severity: "error" });
        return;
      }
      const parsed = new Date(scheduledLocal);
      if (Number.isNaN(parsed.getTime())) {
        setSnack({ open: true, msg: "定时发布时间格式无效", severity: "error" });
        return;
      }
      scheduledIso = parsed.toISOString();
    }

    // If user typed an external URL in the inline composer without clicking "加入队列", include it automatically.
    const pendingQueue: StagedArtifact[] = [...stagedArtifacts];
    if (composerMode === "external_url" && linkUrl.trim()) {
      const autoName =
        linkName.trim() ||
        linkUrl.trim().split("/").filter(Boolean).pop()?.split("?")[0] ||
        `PiLauncher-${version.trim()}-${linkOs}-${linkArch}.${linkFormat}`;
      pendingQueue.push({
        localId: makeLocalId(),
        mode: "external_url",
        os: linkOs,
        arch: linkArch,
        packageFormat: linkFormat.trim() || getPlatformMeta(linkOs).defaultFormat,
        isRecommended: linkRec,
        fileName: autoName,
        externalUrl: linkUrl.trim(),
        fileSize: Number(linkSize) || 0,
        sha256: linkSha.trim(),
      });
      setLinkUrl("");
      setLinkName("");
      setLinkSize("");
      setLinkSha("");
    }

    setSubmitting(true);
    const totalSteps = 1 + pendingQueue.length;
    setProgressPct(Math.round((0.5 / totalSteps) * 100));
    setProgressText(
      editingRelease
        ? `正在保存版本 v${version.trim()} 元数据与发布计划...`
        : `正在创建版本 v${version.trim()}...`
    );

    let savedRelease: ReleaseDto;
    try {
      const payload = {
        version: version.trim(),
        channel,
        status: publishMode,
        title: title.trim(),
        changelog_md: changelog,
        min_supported_version: minSupported.trim() ? minSupported.trim() : null,
        is_latest: isLatest,
        scheduled_publish_at: scheduledIso,
      };

      if (editingRelease) {
        savedRelease = await clientApi<ReleaseDto>(`/api/admin/releases/${editingRelease.id}`, {
          method: "PUT",
          body: JSON.stringify(payload),
        });
      } else {
        savedRelease = await clientApi<ReleaseDto>("/api/admin/releases", {
          method: "POST",
          body: JSON.stringify(payload),
        });
      }
      setEditingRelease(savedRelease);
      setProgressPct(Math.round((1 / totalSteps) * 100));
    } catch (err) {
      setSubmitting(false);
      setProgressText("");
      setProgressPct(0);
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "保存版本失败",
        severity: "error",
      });
      return;
    }

    // Upload or link all staged artifacts sequentially so progress is transparent
    const failedItems: StagedArtifact[] = [];
    let successCount = 0;

    for (let i = 0; i < pendingQueue.length; i += 1) {
      const item = pendingQueue[i];
      setProgressText(
        `正在处理包体 (${i + 1}/${pendingQueue.length})：${item.fileName}`
      );
      try {
        if (item.mode === "upload") {
          if (!item.file) throw new Error("文件句柄丢失，请重新选择文件");
          const fd = new FormData();
          fd.append("os", item.os);
          fd.append("arch", item.arch);
          fd.append("package_format", item.packageFormat);
          fd.append("is_recommended", String(item.isRecommended));
          fd.append("file", item.file);
          await clientApi(`/api/admin/releases/${savedRelease.id}/artifacts/upload`, {
            method: "POST",
            body: fd,
          });
        } else {
          await clientApi(`/api/admin/releases/${savedRelease.id}/artifacts/link`, {
            method: "POST",
            body: JSON.stringify({
              os: item.os,
              arch: item.arch,
              package_format: item.packageFormat,
              file_name: item.fileName,
              external_url: item.externalUrl,
              file_size: item.fileSize,
              sha256: item.sha256,
              is_recommended: item.isRecommended,
            }),
          });
        }
        successCount += 1;
      } catch {
        failedItems.push(item);
      }
      setProgressPct(Math.round(((1 + i + 1) / totalSteps) * 100));
    }

    await load();
    setSubmitting(false);

    if (failedItems.length > 0) {
      setStagedArtifacts(failedItems);
      setProgressText(`版本已保存，但有 ${failedItems.length} 个包体处理失败，可直接重试提交。`);
      setSnack({
        open: true,
        msg: `版本已保存，${successCount} 个包体成功，${failedItems.length} 个失败（已保留在队列中）。`,
        severity: "error",
      });
      return;
    }

    setStagedArtifacts([]);
    setDialogOpen(false);
    setProgressText("");
    setProgressPct(0);

    const statusHint =
      savedRelease.status === "scheduled"
        ? `将于 ${formatLocalDateTime(savedRelease.scheduled_publish_at)} 自动上线`
        : savedRelease.status === "draft"
          ? "已保存为草稿"
          : "已公开上线至下载中心与时间轴";

    setSnack({
      open: true,
      msg:
        successCount > 0
          ? `版本 v${savedRelease.version} ${statusHint}，并同步提交 ${successCount} 个平台包体。`
          : `版本 v${savedRelease.version} ${statusHint}。`,
      severity: "success",
    });
  };

  const publishNow = async (rel: ReleaseDto) => {
    setBusyReleaseId(rel.id);
    try {
      await clientApi<ReleaseDto>(`/api/admin/releases/${rel.id}/publish-now`, {
        method: "POST",
      });
      setSnack({
        open: true,
        msg: `版本 v${rel.version} 已立即发布并同步至官网与自动更新源。`,
        severity: "success",
      });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "立即发布失败",
        severity: "error",
      });
    } finally {
      setBusyReleaseId(null);
    }
  };

  const removeRelease = async (id: string) => {
    if (!confirm("确认删除该发布版本及其所有托管包体？")) return;
    try {
      await clientApi(`/api/admin/releases/${id}`, { method: "DELETE" });
      setSnack({ open: true, msg: "发布版本已删除。", severity: "success" });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "删除失败",
        severity: "error",
      });
    }
  };

  const removeArtifact = async (art: ReleaseArtifactDto) => {
    if (!confirm(`确认移除包体「${art.file_name}」？`)) return;
    try {
      await clientApi(`/api/admin/artifacts/${art.id}`, { method: "DELETE" });
      setSnack({ open: true, msg: "包体已移除。", severity: "success" });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "移除包体失败",
        severity: "error",
      });
    }
  };

  const pendingArtifactCount =
    stagedArtifacts.length + (composerMode === "external_url" && linkUrl.trim() ? 1 : 0);

  const submitButtonLabel = useMemo(() => {
    if (submitting) return "提交处理中...";
    const base = editingRelease
      ? "保存版本配置"
      : publishMode === "scheduled"
        ? "创建定时发布"
        : publishMode === "draft"
          ? "保存为草稿"
          : "立即发布版本";
    if (pendingArtifactCount > 0) {
      return `${base}并提交 ${pendingArtifactCount} 个包体`;
    }
    return base;
  }, [submitting, editingRelease, publishMode, pendingArtifactCount]);

  return (
    <AdminShell
      title="包体上传与发布管理"
      subtitle="一体化管理版本发布、定时上线调度、多平台包体托管与客户端自动更新源"
      actions={
        <Button
          variant="contained"
          size="small"
          startIcon={<AddOutlinedIcon />}
          onClick={openCreateDialog}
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
          <Tab
            value="draft"
            label={`草稿 (${releases.filter((r) => r.status === "draft").length})`}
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
          {visibleReleases.map((rel) => {
            const uniquePlatforms = Array.from(
              new Set(rel.artifacts.map((a) => normalizePlatform(a.os)))
            );

            return (
              <Card key={rel.id}>
                <CardHeader
                  title={
                    <Stack
                      direction="row"
                      spacing={1}
                      useFlexGap
                      sx={{ alignItems: "center", flexWrap: "wrap" }}
                    >
                      <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                        {rel.title}
                      </Typography>
                      <Chip label={`v${rel.version}`} size="small" color="primary" />
                      <Chip label={rel.channel.toUpperCase()} size="small" variant="outlined" />

                      {rel.status === "published" && (
                        <Chip
                          icon={<CheckCircleOutlineOutlinedIcon sx={{ fontSize: 15 }} />}
                          label="已发布"
                          size="small"
                          color="success"
                          variant="outlined"
                        />
                      )}
                      {rel.status === "scheduled" && (
                        <Tooltip
                          title={`计划上线时间：${formatLocalDateTime(rel.scheduled_publish_at)}`}
                        >
                          <Chip
                            icon={<ScheduleOutlinedIcon sx={{ fontSize: 15 }} />}
                            label={`定时发布 · ${formatLocalDateTime(rel.scheduled_publish_at)}`}
                            size="small"
                            color="info"
                          />
                        </Tooltip>
                      )}
                      {rel.status === "draft" && (
                        <Chip
                          icon={<DraftsOutlinedIcon sx={{ fontSize: 15 }} />}
                          label="草稿"
                          size="small"
                          color="warning"
                          variant="outlined"
                        />
                      )}
                      {rel.status === "yanked" && (
                        <Chip label="已撤回" size="small" color="error" variant="outlined" />
                      )}

                      {rel.is_latest && <Chip label="LATEST" size="small" color="secondary" />}
                    </Stack>
                  }
                  subheader={
                    <Stack
                      direction="row"
                      spacing={2}
                      useFlexGap
                      sx={{ alignItems: "center", flexWrap: "wrap", mt: 0.75 }}
                    >
                      <Typography
                        variant="caption"
                        color="text.secondary"
                        sx={{ fontFamily: "monospace" }}
                      >
                        更新源：/api/v1/releases/latest?channel={rel.channel}
                      </Typography>
                      {rel.status === "scheduled" && rel.scheduled_publish_at && (
                        <Typography variant="caption" sx={{ color: "#38bdf8", fontWeight: 500 }}>
                          {formatCountdown(rel.scheduled_publish_at)}
                        </Typography>
                      )}
                      {uniquePlatforms.length > 0 && (
                        <Stack direction="row" spacing={0.75} sx={{ alignItems: "center" }}>
                          <Typography variant="caption" color="text.secondary">
                            覆盖平台：
                          </Typography>
                          {uniquePlatforms.map((platform) => {
                            const meta = getPlatformMeta(platform);
                            return (
                              <Tooltip key={platform} title={meta.label}>
                                <Box
                                  sx={{
                                    display: "inline-flex",
                                    alignItems: "center",
                                    justifyContent: "center",
                                    width: 24,
                                    height: 24,
                                    borderRadius: 1,
                                    bgcolor: "rgba(255,255,255,0.05)",
                                    border: "1px solid rgba(255,255,255,0.1)",
                                  }}
                                >
                                  <PlatformIcon os={platform} size={14} />
                                </Box>
                              </Tooltip>
                            );
                          })}
                        </Stack>
                      )}
                    </Stack>
                  }
                  action={
                    <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                      {(rel.status === "scheduled" || rel.status === "draft") && (
                        <Button
                          size="small"
                          variant="contained"
                          color="success"
                          startIcon={<RocketLaunchOutlinedIcon />}
                          disabled={busyReleaseId === rel.id}
                          onClick={() => publishNow(rel)}
                        >
                          立即发布
                        </Button>
                      )}
                      <Button
                        size="small"
                        variant="outlined"
                        startIcon={<EditOutlinedIcon />}
                        onClick={() => openEditDialog(rel)}
                      >
                        编辑 / 管理包体
                      </Button>
                      <Tooltip title="删除此版本">
                        <IconButton size="small" color="error" onClick={() => removeRelease(rel.id)}>
                          <DeleteOutlineOutlinedIcon fontSize="small" />
                        </IconButton>
                      </Tooltip>
                    </Stack>
                  }
                />
                <Divider />
                {rel.artifacts.length === 0 ? (
                  <CardContent>
                    <Typography variant="body2" color="text.secondary">
                      暂无关联包体，点击右上角「编辑 / 管理包体」即可为各平台上传安装包或绑定下载外链。
                    </Typography>
                  </CardContent>
                ) : (
                  <TableContainer>
                    <Table size="small">
                      <TableHead>
                        <TableRow>
                          <TableCell>目标平台</TableCell>
                          <TableCell>架构 / 格式</TableCell>
                          <TableCell>文件名</TableCell>
                          <TableCell>托管模式</TableCell>
                          <TableCell>大小</TableCell>
                          <TableCell>下载量</TableCell>
                          <TableCell>SHA-256</TableCell>
                          <TableCell align="right">操作</TableCell>
                        </TableRow>
                      </TableHead>
                      <TableBody>
                        {rel.artifacts.map((art) => {
                          const pMeta = getPlatformMeta(art.os);
                          return (
                            <TableRow key={art.id} hover>
                              <TableCell sx={{ whiteSpace: "nowrap" }}>
                                <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                                  <Box
                                    sx={{
                                      display: "inline-flex",
                                      alignItems: "center",
                                      justifyContent: "center",
                                      width: 28,
                                      height: 28,
                                      borderRadius: 1,
                                      bgcolor: "rgba(255,255,255,0.05)",
                                      border: "1px solid rgba(255,255,255,0.08)",
                                    }}
                                  >
                                    <PlatformIcon os={art.os} size={17} />
                                  </Box>
                                  <Box>
                                    <Typography variant="body2" sx={{ fontWeight: 500, lineHeight: 1.2 }}>
                                      {pMeta.shortLabel}
                                    </Typography>
                                    {art.is_recommended && (
                                      <Typography variant="caption" sx={{ color: "#6cc349" }}>
                                        推荐包体
                                      </Typography>
                                    )}
                                  </Box>
                                </Stack>
                              </TableCell>
                              <TableCell sx={{ whiteSpace: "nowrap" }}>
                                <Chip
                                  size="small"
                                  variant="outlined"
                                  label={`${art.arch} · ${art.package_format}`}
                                />
                              </TableCell>
                              <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                                {art.file_name}
                              </TableCell>
                              <TableCell>
                                <Chip
                                  size="small"
                                  label={art.source_type === "upload" ? "站内直传" : "外部链接"}
                                  color={art.source_type === "upload" ? "success" : "info"}
                                  variant="outlined"
                                />
                              </TableCell>
                              <TableCell sx={{ whiteSpace: "nowrap" }}>
                                {formatBytes(art.file_size)}
                              </TableCell>
                              <TableCell sx={{ fontFamily: "monospace", color: "#6cc349" }}>
                                {art.download_count.toLocaleString()}
                              </TableCell>
                              <TableCell sx={{ fontFamily: "monospace", fontSize: 11, maxWidth: 140 }}>
                                <Tooltip title={art.sha256 || "未提供"}>
                                  <Typography variant="inherit" noWrap color="text.secondary">
                                    {art.sha256 || "-"}
                                  </Typography>
                                </Tooltip>
                              </TableCell>
                              <TableCell align="right" sx={{ whiteSpace: "nowrap" }}>
                                <Tooltip title="测试下载">
                                  <IconButton
                                    component="a"
                                    href={`/dl/${art.id}`}
                                    target="_blank"
                                    rel="noreferrer"
                                    size="small"
                                    color="info"
                                  >
                                    <DownloadOutlinedIcon fontSize="small" />
                                  </IconButton>
                                </Tooltip>
                                <Tooltip title="移除包体">
                                  <IconButton
                                    size="small"
                                    color="error"
                                    onClick={() => removeArtifact(art)}
                                  >
                                    <DeleteOutlineOutlinedIcon fontSize="small" />
                                  </IconButton>
                                </Tooltip>
                              </TableCell>
                            </TableRow>
                          );
                        })}
                      </TableBody>
                    </Table>
                  </TableContainer>
                )}
              </Card>
            );
          })}
        </Stack>
      )}

      {/* Unified Release + Schedule + Multi-Platform Artifacts Dialog */}
      <Dialog
        open={dialogOpen}
        onClose={() => {
          if (!submitting) setDialogOpen(false);
        }}
        maxWidth="md"
        fullWidth
      >
        <DialogTitle>
          <Stack direction="row" spacing={1.5} sx={{ alignItems: "center", justifyContent: "space-between" }}>
            <Box>
              <Typography variant="h6" sx={{ fontWeight: 600 }}>
                {editingRelease ? `编辑版本 v${editingRelease.version} 与包体` : "发布新版本与多平台包体"}
              </Typography>
              <Typography variant="caption" color="text.secondary">
                版本元数据、定时上线计划与各平台安装包在同一流程中一次性完成提交
              </Typography>
            </Box>
            {stagedArtifacts.length > 0 && (
              <Chip
                color="primary"
                size="small"
                label={`待提交包体：${stagedArtifacts.length}`}
              />
            )}
          </Stack>
        </DialogTitle>

        <Box component="form" onSubmit={handleUnifiedSubmit}>
          <DialogContent dividers>
            <Stack spacing={3}>
              {/* Section 1: Release Metadata & Schedule */}
              <Box>
                <Typography
                  variant="subtitle2"
                  sx={{ fontWeight: 600, mb: 1.5, color: "#6cc349", letterSpacing: 0.4 }}
                >
                  1. 版本信息与发布计划
                </Typography>

                <Stack spacing={2}>
                  <Grid container spacing={2}>
                    <Grid size={{ xs: 12, sm: 4 }}>
                      <TextField
                        label="版本号 (SemVer)"
                        placeholder="0.2.0"
                        size="small"
                        value={version}
                        onChange={(e) => setVersion(e.target.value)}
                        fullWidth
                        required
                      />
                    </Grid>
                    <Grid size={{ xs: 12, sm: 4 }}>
                      <TextField
                        select
                        label="发布渠道"
                        size="small"
                        value={channel}
                        onChange={(e) => setChannel(e.target.value as "stable" | "beta" | "alpha")}
                        fullWidth
                      >
                        <MenuItem value="stable">Stable（正式版）</MenuItem>
                        <MenuItem value="beta">Beta（公测版）</MenuItem>
                        <MenuItem value="alpha">Alpha（预览版）</MenuItem>
                      </TextField>
                    </Grid>
                    <Grid size={{ xs: 12, sm: 4 }}>
                      <TextField
                        label="最低兼容版本（可选）"
                        placeholder="0.1.0"
                        size="small"
                        value={minSupported}
                        onChange={(e) => setMinSupported(e.target.value)}
                        fullWidth
                      />
                    </Grid>
                  </Grid>

                  <TextField
                    label="版本标题"
                    placeholder="PiLauncher 0.2.0 跨平台更新"
                    size="small"
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    fullWidth
                    required
                  />

                  <TextField
                    label="更新日志（每行一条，将渲染为官网时间轴要点）"
                    multiline
                    rows={3}
                    size="small"
                    value={changelog}
                    onChange={(e) => setChangelog(e.target.value)}
                    fullWidth
                  />

                  {/* Publish Strategy */}
                  <Paper variant="outlined" sx={{ p: 2, bgcolor: "rgba(255,255,255,0.02)" }}>
                    <Stack spacing={2}>
                      <Stack
                        direction={{ xs: "column", sm: "row" }}
                        spacing={2}
                        sx={{ alignItems: { sm: "center" }, justifyContent: "space-between" }}
                      >
                        <Box>
                          <Typography variant="body2" sx={{ fontWeight: 600 }}>
                            发布方式
                          </Typography>
                          <Typography variant="caption" color="text.secondary">
                            支持立即公开、指定时间自动上线，或先存为草稿准备包体
                          </Typography>
                        </Box>

                        <ToggleButtonGroup
                          size="small"
                          exclusive
                          value={publishMode}
                          onChange={(_, val: PublishMode | null) => {
                            if (val) {
                              setPublishMode(val);
                              if (val === "scheduled" && !scheduledLocal) {
                                setScheduledLocal(toDatetimeLocalValue());
                              }
                            }
                          }}
                        >
                          <ToggleButton value="published">
                            <RocketLaunchOutlinedIcon sx={{ fontSize: 16, mr: 0.75 }} />
                            立即发布
                          </ToggleButton>
                          <ToggleButton value="scheduled">
                            <ScheduleOutlinedIcon sx={{ fontSize: 16, mr: 0.75 }} />
                            定时发布
                          </ToggleButton>
                          <ToggleButton value="draft">
                            <DraftsOutlinedIcon sx={{ fontSize: 16, mr: 0.75 }} />
                            存为草稿
                          </ToggleButton>
                        </ToggleButtonGroup>
                      </Stack>

                      {publishMode === "scheduled" && (
                        <Box
                          sx={{
                            p: 1.5,
                            borderRadius: 1,
                            bgcolor: "rgba(56, 189, 248, 0.08)",
                            border: "1px solid rgba(56, 189, 248, 0.28)",
                          }}
                        >
                          <Stack spacing={1.5}>
                            <Grid container spacing={2} sx={{ alignItems: "center" }}>
                              <Grid size={{ xs: 12, sm: 6 }}>
                                <TextField
                                  type="datetime-local"
                                  label="计划上线时间（本地时区，自动转 UTC 调度）"
                                  size="small"
                                  value={scheduledLocal}
                                  onChange={(e) => setScheduledLocal(e.target.value)}
                                  fullWidth
                                  required
                                  slotProps={{ inputLabel: { shrink: true } }}
                                />
                              </Grid>
                              <Grid size={{ xs: 12, sm: 6 }}>
                                <Stack direction="row" spacing={0.75} useFlexGap sx={{ flexWrap: "wrap" }}>
                                  <Chip
                                    size="small"
                                    variant="outlined"
                                    label="1 小时后"
                                    onClick={() =>
                                      applySchedulePreset(new Date(Date.now() + 60 * 60 * 1000))
                                    }
                                  />
                                  <Chip
                                    size="small"
                                    variant="outlined"
                                    label="3 小时后"
                                    onClick={() =>
                                      applySchedulePreset(new Date(Date.now() + 3 * 60 * 60 * 1000))
                                    }
                                  />
                                  <Chip
                                    size="small"
                                    variant="outlined"
                                    label="今晚 20:00"
                                    onClick={() => {
                                      const d = new Date();
                                      d.setHours(20, 0, 0, 0);
                                      if (d.getTime() <= Date.now()) d.setDate(d.getDate() + 1);
                                      applySchedulePreset(d);
                                    }}
                                  />
                                  <Chip
                                    size="small"
                                    variant="outlined"
                                    label="明日 09:00"
                                    onClick={() => {
                                      const d = new Date();
                                      d.setDate(d.getDate() + 1);
                                      d.setHours(9, 0, 0, 0);
                                      applySchedulePreset(d);
                                    }}
                                  />
                                </Stack>
                              </Grid>
                            </Grid>
                            <Typography variant="caption" color="text.secondary">
                              后台调度器每 15 秒自动巡检，到点后无需人工干预，自动公开至下载中心、时间轴与客户端更新源。
                            </Typography>
                          </Stack>
                        </Box>
                      )}

                      <FormControlLabel
                        control={
                          <Switch checked={isLatest} onChange={(e) => setIsLatest(e.target.checked)} />
                        }
                        label="上线后设为该渠道最新推荐版本（自动替换旧 LATEST 标记）"
                      />
                    </Stack>
                  </Paper>
                </Stack>
              </Box>

              <Divider />

              {/* Section 2: Unified Multi-Platform Artifacts */}
              <Box>
                <Stack
                  direction="row"
                  spacing={1}
                  sx={{ alignItems: "center", justifyContent: "space-between", mb: 1.5 }}
                >
                  <Typography
                    variant="subtitle2"
                    sx={{ fontWeight: 600, color: "#6cc349", letterSpacing: 0.4 }}
                  >
                    2. 多平台包体配置（随版本一并上传 / 绑定）
                  </Typography>
                  <Typography variant="caption" color="text.secondary">
                    支持一次拖入多个平台包体，自动识别平台 SVG 与格式
                  </Typography>
                </Stack>

                {/* Existing artifacts when editing */}
                {editingRelease && editingRelease.artifacts.length > 0 && (
                  <Paper variant="outlined" sx={{ mb: 2, p: 1.5 }}>
                    <Typography variant="caption" color="text.secondary" sx={{ display: "block", mb: 1 }}>
                      当前版本已关联包体（{editingRelease.artifacts.length}）
                    </Typography>
                    <Stack spacing={1}>
                      {editingRelease.artifacts.map((art) => {
                        const meta = getPlatformMeta(art.os);
                        return (
                          <Stack
                            key={art.id}
                            direction="row"
                            spacing={1.5}
                            sx={{
                              alignItems: "center",
                              justifyContent: "space-between",
                              px: 1.25,
                              py: 0.75,
                              borderRadius: 1,
                              bgcolor: "rgba(255,255,255,0.03)",
                            }}
                          >
                            <Stack direction="row" spacing={1.25} sx={{ alignItems: "center", minWidth: 0 }}>
                              <PlatformIcon os={art.os} size={18} />
                              <Typography variant="body2" sx={{ fontWeight: 500, whiteSpace: "nowrap" }}>
                                {meta.shortLabel}
                              </Typography>
                              <Chip size="small" variant="outlined" label={`${art.arch} · ${art.package_format}`} />
                              <Typography
                                variant="caption"
                                color="text.secondary"
                                noWrap
                                sx={{ fontFamily: "monospace" }}
                              >
                                {art.file_name}
                              </Typography>
                            </Stack>
                            <Stack direction="row" spacing={1} sx={{ alignItems: "center", flexShrink: 0 }}>
                              <Typography variant="caption" color="text.secondary">
                                {formatBytes(art.file_size)}
                              </Typography>
                              <IconButton
                                size="small"
                                color="error"
                                onClick={() => removeArtifact(art)}
                              >
                                <DeleteOutlineOutlinedIcon fontSize="small" />
                              </IconButton>
                            </Stack>
                          </Stack>
                        );
                      })}
                    </Stack>
                  </Paper>
                )}

                {/* Artifact Composer Tabs */}
                <Paper variant="outlined" sx={{ overflow: "hidden" }}>
                  <Tabs
                    value={composerMode}
                    onChange={(_, v: "upload" | "external_url") => setComposerMode(v)}
                    variant="fullWidth"
                    sx={{ borderBottom: "1px solid rgba(255,255,255,0.08)" }}
                  >
                    <Tab
                      value="upload"
                      icon={<CloudUploadOutlinedIcon sx={{ fontSize: 17 }} />}
                      iconPosition="start"
                      label="本地批量上传包体"
                    />
                    <Tab
                      value="external_url"
                      icon={<LinkOutlinedIcon sx={{ fontSize: 17 }} />}
                      iconPosition="start"
                      label="添加外部下载链接"
                    />
                  </Tabs>

                  <Box sx={{ p: 2 }}>
                    {composerMode === "upload" ? (
                      <Paper
                        component="label"
                        onDragOver={(ev) => {
                          ev.preventDefault();
                          setDragActive(true);
                        }}
                        onDragLeave={() => setDragActive(false)}
                        onDrop={(ev) => {
                          ev.preventDefault();
                          setDragActive(false);
                          if (ev.dataTransfer.files?.length) {
                            stageFiles(ev.dataTransfer.files);
                          }
                        }}
                        sx={{
                          p: 3,
                          textAlign: "center",
                          cursor: "pointer",
                          borderStyle: "dashed",
                          borderWidth: 1.5,
                          borderColor: dragActive ? "#6cc349" : "rgba(255,255,255,0.2)",
                          bgcolor: dragActive ? "rgba(108, 195, 73, 0.08)" : "#11141c",
                          display: "block",
                          transition: "border-color 150ms ease, background-color 150ms ease",
                        }}
                      >
                        <CloudUploadOutlinedIcon color="primary" sx={{ fontSize: 34, mb: 0.75 }} />
                        <Typography variant="body2" sx={{ fontWeight: 500 }}>
                          点击选择或直接拖拽一个或多个平台安装包到此处
                        </Typography>
                        <Typography variant="caption" color="text.secondary" sx={{ display: "block", mt: 0.5 }}>
                          自动按扩展名识别 Windows (.exe/.msi)、Linux (.AppImage/.deb/.rpm)、macOS (.dmg)、Android (.apk) 与 Steam Deck (.flatpak)，并计算 SHA-256
                        </Typography>
                        <Stack
                          direction="row"
                          spacing={1.5}
                          sx={{ justifyContent: "center", alignItems: "center", mt: 1.5 }}
                        >
                          {PLATFORM_OPTIONS.slice(0, 5).map((opt) => (
                            <Stack
                              key={opt.value}
                              direction="row"
                              spacing={0.5}
                              sx={{ alignItems: "center", opacity: 0.85 }}
                            >
                              <PlatformIcon os={opt.value} size={15} />
                              <Typography variant="caption" color="text.secondary">
                                {opt.shortLabel}
                              </Typography>
                            </Stack>
                          ))}
                        </Stack>
                        <input
                          type="file"
                          multiple
                          hidden
                          onChange={(e) => {
                            if (e.target.files?.length) {
                              stageFiles(e.target.files);
                              e.target.value = "";
                            }
                          }}
                        />
                      </Paper>
                    ) : (
                      <Stack spacing={2}>
                        <Grid container spacing={2}>
                          <Grid size={{ xs: 12, sm: 4 }}>
                            <TextField
                              select
                              label="目标平台"
                              size="small"
                              value={linkOs}
                              onChange={(e) => handleLinkOsChange(e.target.value as PlatformKey)}
                              fullWidth
                            >
                              {PLATFORM_OPTIONS.map((opt) => (
                                <MenuItem key={opt.value} value={opt.value}>
                                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                                    <PlatformIcon os={opt.value} size={17} />
                                    <span>{opt.label}</span>
                                  </Stack>
                                </MenuItem>
                              ))}
                            </TextField>
                          </Grid>
                          <Grid size={{ xs: 6, sm: 4 }}>
                            <TextField
                              select
                              label="CPU 架构"
                              size="small"
                              value={linkArch}
                              onChange={(e) =>
                                setLinkArch(e.target.value as "x64" | "arm64" | "universal")
                              }
                              fullWidth
                            >
                              {ARCH_OPTIONS.map((opt) => (
                                <MenuItem key={opt.value} value={opt.value}>
                                  {opt.label}
                                </MenuItem>
                              ))}
                            </TextField>
                          </Grid>
                          <Grid size={{ xs: 6, sm: 4 }}>
                            <TextField
                              label="包体格式"
                              size="small"
                              value={linkFormat}
                              onChange={(e) => setLinkFormat(e.target.value)}
                              fullWidth
                            />
                          </Grid>
                        </Grid>

                        <Stack direction="row" spacing={0.75} useFlexGap sx={{ flexWrap: "wrap", alignItems: "center" }}>
                          <Typography variant="caption" color="text.secondary">
                            常用格式：
                          </Typography>
                          {getPlatformMeta(linkOs).formatSuggestions.map((fmt) => (
                            <Chip
                              key={fmt}
                              size="small"
                              label={fmt}
                              variant={linkFormat === fmt ? "filled" : "outlined"}
                              color={linkFormat === fmt ? "primary" : "default"}
                              onClick={() => setLinkFormat(fmt)}
                            />
                          ))}
                        </Stack>

                        <TextField
                          label="外部下载直链 URL"
                          size="small"
                          placeholder="https://github.com/MrShellad/pilauncher/releases/download/v0.2.0/PiLauncher.exe"
                          value={linkUrl}
                          onChange={(e) => setLinkUrl(e.target.value)}
                          fullWidth
                        />

                        <Grid container spacing={2}>
                          <Grid size={{ xs: 12, sm: 5 }}>
                            <TextField
                              label="展示文件名（留空自动从 URL 提取）"
                              size="small"
                              placeholder={`PiLauncher-${version || "0.2.0"}-${linkOs}-${linkArch}.${linkFormat}`}
                              value={linkName}
                              onChange={(e) => setLinkName(e.target.value)}
                              fullWidth
                            />
                          </Grid>
                          <Grid size={{ xs: 6, sm: 3 }}>
                            <TextField
                              label="体积（字节，可选）"
                              size="small"
                              type="number"
                              value={linkSize}
                              onChange={(e) => setLinkSize(e.target.value)}
                              fullWidth
                            />
                          </Grid>
                          <Grid size={{ xs: 6, sm: 4 }}>
                            <TextField
                              label="SHA-256（可选）"
                              size="small"
                              value={linkSha}
                              onChange={(e) => setLinkSha(e.target.value)}
                              fullWidth
                            />
                          </Grid>
                        </Grid>

                        <Stack
                          direction="row"
                          spacing={2}
                          sx={{ alignItems: "center", justifyContent: "space-between" }}
                        >
                          <FormControlLabel
                            control={
                              <Switch
                                size="small"
                                checked={linkRec}
                                onChange={(e) => setLinkRec(e.target.checked)}
                              />
                            }
                            label="标记为该平台推荐包体"
                          />
                          <Button
                            type="button"
                            variant="outlined"
                            size="small"
                            startIcon={<AddOutlinedIcon />}
                            onClick={stageExternalLink}
                          >
                            加入待提交队列
                          </Button>
                        </Stack>
                      </Stack>
                    )}
                  </Box>
                </Paper>

                {/* Staged Artifact Queue */}
                {stagedArtifacts.length > 0 && (
                  <Box sx={{ mt: 2 }}>
                    <Typography variant="caption" color="text.secondary" sx={{ display: "block", mb: 1 }}>
                      待提交包体队列（{stagedArtifacts.length} 个，点击底部按钮时将随版本一并上传/绑定）
                    </Typography>
                    <Stack spacing={1.25}>
                      {stagedArtifacts.map((item) => (
                        <Paper
                          key={item.localId}
                          variant="outlined"
                          sx={{ p: 1.5, bgcolor: "rgba(108, 195, 73, 0.04)" }}
                        >
                          <Grid container spacing={1.5} sx={{ alignItems: "center" }}>
                            <Grid size={{ xs: 12, sm: 3.5 }}>
                              <TextField
                                select
                                size="small"
                                label="平台"
                                value={item.os}
                                onChange={(e) =>
                                  updateStagedItem(item.localId, {
                                    os: e.target.value as PlatformKey,
                                  })
                                }
                                fullWidth
                              >
                                {PLATFORM_OPTIONS.map((opt) => (
                                  <MenuItem key={opt.value} value={opt.value}>
                                    <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                                      <PlatformIcon os={opt.value} size={16} />
                                      <span>{opt.shortLabel}</span>
                                    </Stack>
                                  </MenuItem>
                                ))}
                              </TextField>
                            </Grid>
                            <Grid size={{ xs: 6, sm: 2.5 }}>
                              <TextField
                                select
                                size="small"
                                label="架构"
                                value={item.arch}
                                onChange={(e) =>
                                  updateStagedItem(item.localId, {
                                    arch: e.target.value as "x64" | "arm64" | "universal",
                                  })
                                }
                                fullWidth
                              >
                                {ARCH_OPTIONS.map((opt) => (
                                  <MenuItem key={opt.value} value={opt.value}>
                                    {opt.value}
                                  </MenuItem>
                                ))}
                              </TextField>
                            </Grid>
                            <Grid size={{ xs: 6, sm: 2 }}>
                              <TextField
                                size="small"
                                label="格式"
                                value={item.packageFormat}
                                onChange={(e) =>
                                  updateStagedItem(item.localId, {
                                    packageFormat: e.target.value,
                                  })
                                }
                                fullWidth
                              />
                            </Grid>
                            <Grid size={{ xs: 10, sm: 3 }}>
                              <Stack spacing={0.25} sx={{ minWidth: 0 }}>
                                <Typography
                                  variant="body2"
                                  noWrap
                                  sx={{ fontFamily: "monospace", fontSize: 12 }}
                                >
                                  {item.fileName}
                                </Typography>
                                <Stack direction="row" spacing={0.75} sx={{ alignItems: "center" }}>
                                  <Chip
                                    size="small"
                                    label={item.mode === "upload" ? "本地上传" : "外链"}
                                    color={item.mode === "upload" ? "success" : "info"}
                                    variant="outlined"
                                    sx={{ height: 20, fontSize: 11 }}
                                  />
                                  <Typography variant="caption" color="text.secondary">
                                    {item.fileSize > 0 ? formatBytes(item.fileSize) : "大小未知"}
                                  </Typography>
                                </Stack>
                              </Stack>
                            </Grid>
                            <Grid size={{ xs: 2, sm: 1 }} sx={{ textAlign: "right" }}>
                              <Tooltip title="从队列移除">
                                <IconButton
                                  size="small"
                                  color="error"
                                  onClick={() => removeStagedItem(item.localId)}
                                >
                                  <DeleteOutlineOutlinedIcon fontSize="small" />
                                </IconButton>
                              </Tooltip>
                            </Grid>
                          </Grid>
                        </Paper>
                      ))}
                    </Stack>
                  </Box>
                )}
              </Box>

              {/* Progress Bar */}
              {(submitting || progressText) && (
                <Box sx={{ pt: 1 }}>
                  <Stack
                    direction="row"
                    spacing={1}
                    sx={{ justifyContent: "space-between", mb: 0.75 }}
                  >
                    <Typography variant="caption" color="text.secondary">
                      {progressText}
                    </Typography>
                    <Typography variant="caption" sx={{ fontFamily: "monospace", color: "#6cc349" }}>
                      {progressPct}%
                    </Typography>
                  </Stack>
                  <LinearProgress variant="determinate" value={progressPct} />
                </Box>
              )}
            </Stack>
          </DialogContent>

          <DialogActions sx={{ px: 3, py: 2 }}>
            <Button onClick={() => setDialogOpen(false)} color="inherit" disabled={submitting}>
              取消
            </Button>
            <Button
              type="submit"
              variant="contained"
              disabled={submitting}
              startIcon={
                publishMode === "scheduled" ? (
                  <ScheduleOutlinedIcon />
                ) : (
                  <RocketLaunchOutlinedIcon />
                )
              }
            >
              {submitButtonLabel}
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
