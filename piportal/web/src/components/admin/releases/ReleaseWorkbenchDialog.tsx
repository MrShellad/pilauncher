"use client";

import React, { useEffect, useMemo, useState } from "react";
import {
  Box,
  Button,
  Chip,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Divider,
  LinearProgress,
  Stack,
  Typography,
} from "@mui/material";
import RocketLaunchOutlinedIcon from "@mui/icons-material/RocketLaunchOutlined";
import ScheduleOutlinedIcon from "@mui/icons-material/ScheduleOutlined";
import { getPlatformMeta, type PlatformKey } from "@/components/PlatformIcon";
import { DEFAULT_LOCALE, type Locale } from "@/i18n/config";
import { clientApi } from "@/lib/api";
import type { ReleaseArtifactDto, ReleaseDto, ReleaseLocaleTranslation } from "@/lib/types";
import { ArtifactComposerSection } from "./ArtifactComposerSection";
import { ReleaseMetadataSection } from "./ReleaseMetadataSection";
import {
  inferFromFileName,
  makeLocalId,
  toDatetimeLocalValue,
  type PublishMode,
  type StagedArtifact,
} from "./helpers";

interface ReleaseWorkbenchDialogProps {
  open: boolean;
  initialRelease: ReleaseDto | null;
  onClose: () => void;
  onReload: () => Promise<void>;
  onRemoveExistingArtifact: (art: ReleaseArtifactDto) => Promise<void>;
  onNotify: (msg: string, severity: "success" | "error" | "info") => void;
}

export function ReleaseWorkbenchDialog({
  open,
  initialRelease,
  onClose,
  onReload,
  onRemoveExistingArtifact,
  onNotify,
}: ReleaseWorkbenchDialogProps) {
  const [editingRelease, setEditingRelease] = useState<ReleaseDto | null>(null);
  const [version, setVersion] = useState("");
  const [channel, setChannel] = useState<"stable" | "beta" | "alpha">("stable");
  const [publishMode, setPublishMode] = useState<PublishMode>("published");
  const [scheduledLocal, setScheduledLocal] = useState("");
  const [title, setTitle] = useState("");
  const [changelog, setChangelog] = useState("");
  const [contentLang, setContentLang] = useState<Locale>(DEFAULT_LOCALE);
  const [releaseTranslations, setReleaseTranslations] = useState<
    Record<string, ReleaseLocaleTranslation>
  >({});
  const [minSupported, setMinSupported] = useState("");
  const [rolloutPercent, setRolloutPercent] = useState<number>(100);
  const [isLatest, setIsLatest] = useState(true);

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

  const [submitting, setSubmitting] = useState(false);
  const [progressText, setProgressText] = useState("");
  const [progressPct, setProgressPct] = useState(0);

  useEffect(() => {
    if (!open) return;
    setEditingRelease(initialRelease);
    if (initialRelease) {
      setVersion(initialRelease.version);
      setChannel(initialRelease.channel);
      setPublishMode(
        initialRelease.status === "scheduled"
          ? "scheduled"
          : initialRelease.status === "draft"
            ? "draft"
            : "published"
      );
      setScheduledLocal(toDatetimeLocalValue(initialRelease.scheduled_publish_at));
      setTitle(initialRelease.title);
      setChangelog(initialRelease.changelog_md);
      setReleaseTranslations(initialRelease.translations ? { ...initialRelease.translations } : {});
      setMinSupported(initialRelease.min_supported_version || "");
      setRolloutPercent(initialRelease.rollout_percent ?? 100);
      setIsLatest(initialRelease.is_latest);
    } else {
      setVersion("");
      setChannel("stable");
      setPublishMode("published");
      setScheduledLocal(toDatetimeLocalValue());
      setTitle("");
      setChangelog("");
      setReleaseTranslations({});
      setMinSupported("");
      setRolloutPercent(100);
      setIsLatest(true);
    }
    setContentLang(DEFAULT_LOCALE);
    setStagedArtifacts([]);
    setComposerMode("upload");
    setLinkOs("windows");
    setLinkArch("x64");
    setLinkFormat("exe");
    setLinkUrl("");
    setLinkName("");
    setLinkSize("");
    setLinkSha("");
    setLinkRec(true);
    setProgressText("");
    setProgressPct(0);
  }, [open, initialRelease]);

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
  };

  const handleLinkOsChange = (nextOs: PlatformKey) => {
    setLinkOs(nextOs);
    const meta = getPlatformMeta(nextOs);
    setLinkArch(meta.defaultArch);
    setLinkFormat(meta.defaultFormat);
  };

  const stageExternalLink = () => {
    const trimmedUrl = linkUrl.trim();
    if (!trimmedUrl) {
      onNotify("请先填写外部下载直链 URL", "error");
      return;
    }
    const inferredName =
      linkName.trim() ||
      trimmedUrl.split("/").pop()?.split("?")[0] ||
      `PiLauncher-${version || "release"}-${linkOs}-${linkArch}.${linkFormat}`;
    setStagedArtifacts((prev) => [
      ...prev,
      {
        localId: makeLocalId(),
        mode: "external_url",
        os: linkOs,
        arch: linkArch,
        packageFormat: linkFormat.trim() || "bin",
        isRecommended: linkRec,
        fileName: inferredName,
        externalUrl: trimmedUrl,
        fileSize: Number(linkSize) || 0,
        sha256: linkSha.trim(),
      },
    ]);
    setLinkUrl("");
    setLinkName("");
    setLinkSize("");
    setLinkSha("");
  };

  const updateStagedItem = (localId: string, patch: Partial<StagedArtifact>) => {
    setStagedArtifacts((prev) =>
      prev.map((item) => {
        if (item.localId !== localId) return item;
        const next = { ...item, ...patch };
        if (patch.os && patch.os !== item.os) {
          const meta = getPlatformMeta(patch.os);
          if (!patch.arch) next.arch = meta.defaultArch;
          if (!patch.packageFormat) next.packageFormat = meta.defaultFormat;
        }
        return next;
      })
    );
  };

  const pendingArtifactCount =
    stagedArtifacts.length + (composerMode === "external_url" && linkUrl.trim() ? 1 : 0);

  const submitButtonLabel = useMemo(() => {
    if (submitting) return "提交中...";
    const base = editingRelease
      ? publishMode === "scheduled"
        ? "保存定时发布设置"
        : "保存版本修改"
      : publishMode === "scheduled"
        ? "创建并定时发布"
        : publishMode === "draft"
          ? "保存为草稿"
          : "立即发布版本";
    return pendingArtifactCount > 0 ? `${base}并提交 ${pendingArtifactCount} 个包体` : base;
  }, [submitting, editingRelease, publishMode, pendingArtifactCount]);

  const handleUnifiedSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!version.trim() || !title.trim()) {
      onNotify("版本号与版本标题不能为空", "error");
      return;
    }

    let scheduledIso: string | null = null;
    if (publishMode === "scheduled") {
      if (!scheduledLocal) {
        onNotify("请选择定时发布的上线时间", "error");
        return;
      }
      const parsed = new Date(scheduledLocal);
      if (Number.isNaN(parsed.getTime())) {
        onNotify("定时发布时间格式无效", "error");
        return;
      }
      scheduledIso = parsed.toISOString();
    }

    const pendingQueue: StagedArtifact[] = [...stagedArtifacts];
    if (composerMode === "external_url" && linkUrl.trim()) {
      const autoName =
        linkName.trim() ||
        linkUrl.trim().split("/").pop()?.split("?")[0] ||
        `PiLauncher-${version.trim()}-${linkOs}-${linkArch}.${linkFormat}`;
      pendingQueue.push({
        localId: makeLocalId(),
        mode: "external_url",
        os: linkOs,
        arch: linkArch,
        packageFormat: linkFormat.trim() || "bin",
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
        ? `正在保存版本 v${version.trim()} 元数据与灰度策略...`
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
        rollout_percent: rolloutPercent,
        scheduled_publish_at: scheduledIso,
        translations: releaseTranslations,
      };
      savedRelease = editingRelease
        ? await clientApi<ReleaseDto>(`/api/admin/releases/${editingRelease.id}`, {
            method: "PUT",
            body: JSON.stringify(payload),
          })
        : await clientApi<ReleaseDto>("/api/admin/releases", {
            method: "POST",
            body: JSON.stringify(payload),
          });
      setEditingRelease(savedRelease);
      setProgressPct(Math.round((1 / totalSteps) * 100));
    } catch (err) {
      setSubmitting(false);
      setProgressText("");
      setProgressPct(0);
      onNotify(err instanceof Error ? err.message : "保存版本失败", "error");
      return;
    }

    const failedItems: StagedArtifact[] = [];
    let successCount = 0;

    for (let i = 0; i < pendingQueue.length; i += 1) {
      const item = pendingQueue[i];
      setProgressText(`正在处理包体 (${i + 1}/${pendingQueue.length})：${item.fileName}`);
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

    await onReload();
    setSubmitting(false);

    if (failedItems.length > 0) {
      setStagedArtifacts(failedItems);
      setProgressText(`版本已保存，但有 ${failedItems.length} 个包体处理失败，可直接重试提交。`);
      onNotify(
        `版本已保存，${successCount} 个包体成功，${failedItems.length} 个失败（已保留在队列中）。`,
        "error"
      );
      return;
    }

    const statusHint =
      savedRelease.status === "scheduled"
        ? `已安排于 ${scheduledLocal.replace("T", " ")} 自动发布`
        : savedRelease.status === "draft"
          ? "已保存为草稿"
          : `已上线（灰度 ${savedRelease.rollout_percent}%）`;
    onNotify(
      successCount > 0
        ? `版本 v${savedRelease.version} ${statusHint}，并完成 ${successCount} 个包体提交。`
        : `版本 v${savedRelease.version} ${statusHint}。`,
      "success"
    );
    setStagedArtifacts([]);
    setProgressText("");
    setProgressPct(0);
    onClose();
  };

  return (
    <Dialog
      open={open}
      onClose={() => {
        if (!submitting) onClose();
      }}
      maxWidth="md"
      fullWidth
    >
      <DialogTitle>
        <Stack direction="row" spacing={1.5} sx={{ alignItems: "center", justifyContent: "space-between" }}>
          <Typography variant="h6" sx={{ fontWeight: 600 }}>
            {editingRelease ? `编辑版本 v${editingRelease.version} 与包体` : "发布新版本并添加包体"}
          </Typography>
          <Chip
            size="small"
            color={publishMode === "scheduled" ? "info" : publishMode === "draft" ? "warning" : "success"}
            label={
              publishMode === "scheduled"
                ? "定时发布模式"
                : publishMode === "draft"
                  ? "草稿模式"
                  : "立即发布模式"
            }
          />
        </Stack>
      </DialogTitle>

      <Box component="form" onSubmit={handleUnifiedSubmit}>
        <DialogContent dividers>
          <Stack spacing={3}>
            <ReleaseMetadataSection
              version={version}
              setVersion={setVersion}
              channel={channel}
              setChannel={setChannel}
              minSupported={minSupported}
              setMinSupported={setMinSupported}
              contentLang={contentLang}
              setContentLang={setContentLang}
              title={title}
              setTitle={setTitle}
              changelog={changelog}
              setChangelog={setChangelog}
              releaseTranslations={releaseTranslations}
              setReleaseTranslations={setReleaseTranslations}
              publishMode={publishMode}
              setPublishMode={setPublishMode}
              scheduledLocal={scheduledLocal}
              setScheduledLocal={setScheduledLocal}
              rolloutPercent={rolloutPercent}
              setRolloutPercent={setRolloutPercent}
              isLatest={isLatest}
              setIsLatest={setIsLatest}
            />

            <Divider />

            <ArtifactComposerSection
              version={version}
              editingRelease={editingRelease}
              stagedArtifacts={stagedArtifacts}
              composerMode={composerMode}
              setComposerMode={setComposerMode}
              linkOs={linkOs}
              linkArch={linkArch}
              setLinkArch={setLinkArch}
              linkFormat={linkFormat}
              setLinkFormat={setLinkFormat}
              linkUrl={linkUrl}
              setLinkUrl={setLinkUrl}
              linkName={linkName}
              setLinkName={setLinkName}
              linkSize={linkSize}
              setLinkSize={setLinkSize}
              linkSha={linkSha}
              setLinkSha={setLinkSha}
              linkRec={linkRec}
              setLinkRec={setLinkRec}
              onLinkOsChange={handleLinkOsChange}
              onStageFiles={stageFiles}
              onStageExternalLink={stageExternalLink}
              onUpdateStagedItem={updateStagedItem}
              onRemoveStagedItem={(id) => setStagedArtifacts((prev) => prev.filter((x) => x.localId !== id))}
              onRemoveExistingArtifact={async (art) => {
                await onRemoveExistingArtifact(art);
                setEditingRelease((prev) =>
                  prev ? { ...prev, artifacts: prev.artifacts.filter((x) => x.id !== art.id) } : prev
                );
              }}
            />

            {(submitting || progressText) && (
              <Box sx={{ pt: 1 }}>
                <Stack direction="row" spacing={1} sx={{ justifyContent: "space-between", mb: 0.75 }}>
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
          <Button onClick={onClose} color="inherit" disabled={submitting}>
            取消
          </Button>
          <Button
            type="submit"
            variant="contained"
            disabled={submitting}
            startIcon={
              publishMode === "scheduled" ? <ScheduleOutlinedIcon /> : <RocketLaunchOutlinedIcon />
            }
          >
            {submitButtonLabel}
          </Button>
        </DialogActions>
      </Box>
    </Dialog>
  );
}
