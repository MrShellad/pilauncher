"use client";

import React, { useState } from "react";
import {
  Box,
  Button,
  Chip,
  FormControlLabel,
  Grid,
  IconButton,
  MenuItem,
  Paper,
  Stack,
  Switch,
  Tab,
  Tabs,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import CloudUploadOutlinedIcon from "@mui/icons-material/CloudUploadOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import LinkOutlinedIcon from "@mui/icons-material/LinkOutlined";
import {
  PLATFORM_OPTIONS,
  PlatformIcon,
  getPlatformMeta,
  type PlatformKey,
} from "@/components/PlatformIcon";
import { formatBytes } from "@/lib/api";
import type { ReleaseArtifactDto, ReleaseDto } from "@/lib/types";
import { ARCH_OPTIONS, type StagedArtifact } from "./helpers";

interface ArtifactComposerSectionProps {
  version: string;
  editingRelease: ReleaseDto | null;
  stagedArtifacts: StagedArtifact[];
  composerMode: "upload" | "external_url";
  setComposerMode: (mode: "upload" | "external_url") => void;
  linkOs: PlatformKey;
  linkArch: "x64" | "arm64" | "universal";
  setLinkArch: (arch: "x64" | "arm64" | "universal") => void;
  linkFormat: string;
  setLinkFormat: (fmt: string) => void;
  linkUrl: string;
  setLinkUrl: (url: string) => void;
  linkName: string;
  setLinkName: (name: string) => void;
  linkSize: string;
  setLinkSize: (size: string) => void;
  linkSha: string;
  setLinkSha: (sha: string) => void;
  linkRec: boolean;
  setLinkRec: (rec: boolean) => void;
  onLinkOsChange: (os: PlatformKey) => void;
  onStageFiles: (files: FileList | File[]) => void;
  onStageExternalLink: () => void;
  onUpdateStagedItem: (localId: string, patch: Partial<StagedArtifact>) => void;
  onRemoveStagedItem: (localId: string) => void;
  onRemoveExistingArtifact: (art: ReleaseArtifactDto) => void;
}

export function ArtifactComposerSection({
  version,
  editingRelease,
  stagedArtifacts,
  composerMode,
  setComposerMode,
  linkOs,
  linkArch,
  setLinkArch,
  linkFormat,
  setLinkFormat,
  linkUrl,
  setLinkUrl,
  linkName,
  setLinkName,
  linkSize,
  setLinkSize,
  linkSha,
  setLinkSha,
  linkRec,
  setLinkRec,
  onLinkOsChange,
  onStageFiles,
  onStageExternalLink,
  onUpdateStagedItem,
  onRemoveStagedItem,
  onRemoveExistingArtifact,
}: ArtifactComposerSectionProps) {
  const [dragActive, setDragActive] = useState(false);

  return (
    <Box>
      <Stack
        direction="row"
        spacing={1}
        sx={{ alignItems: "center", justifyContent: "space-between", mb: 1.5 }}
      >
        <Typography variant="subtitle2" sx={{ fontWeight: 600, color: "#6cc349", letterSpacing: 0.4 }}>
          2. 多平台包体配置（随版本一并上传 / 绑定）
        </Typography>
        <Typography variant="caption" color="text.secondary">
          支持一次拖入多个平台包体，自动识别平台 SVG 与格式
        </Typography>
      </Stack>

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
                      onClick={() => onRemoveExistingArtifact(art)}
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
                  onStageFiles(ev.dataTransfer.files);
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
                自动按扩展名识别 Windows / Linux / macOS / Android / Steam Deck 并计算 SHA-256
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
                    onStageFiles(e.target.files);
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
                    onChange={(e) => onLinkOsChange(e.target.value as PlatformKey)}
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
                    onChange={(e) => setLinkArch(e.target.value as "x64" | "arm64" | "universal")}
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

              <Stack
                direction="row"
                spacing={0.75}
                useFlexGap
                sx={{ flexWrap: "wrap", alignItems: "center" }}
              >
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
                placeholder="https://github.com/org/PiLauncher/releases/download/v0.2.0/PiLauncher.exe"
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
                  onClick={onStageExternalLink}
                >
                  加入待提交队列
                </Button>
              </Stack>
            </Stack>
          )}
        </Box>
      </Paper>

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
                        onUpdateStagedItem(item.localId, { os: e.target.value as PlatformKey })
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
                        onUpdateStagedItem(item.localId, {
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
                        onUpdateStagedItem(item.localId, { packageFormat: e.target.value })
                      }
                      fullWidth
                    />
                  </Grid>
                  <Grid size={{ xs: 10, sm: 3 }}>
                    <Stack spacing={0.25} sx={{ minWidth: 0 }}>
                      <Typography variant="body2" noWrap sx={{ fontFamily: "monospace", fontSize: 12 }}>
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
                        onClick={() => onRemoveStagedItem(item.localId)}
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
  );
}
