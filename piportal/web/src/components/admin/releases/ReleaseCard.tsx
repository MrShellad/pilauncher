"use client";

import React from "react";
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  CardHeader,
  Chip,
  Divider,
  IconButton,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tooltip,
  Typography,
} from "@mui/material";
import BlockOutlinedIcon from "@mui/icons-material/BlockOutlined";
import CheckCircleOutlineOutlinedIcon from "@mui/icons-material/CheckCircleOutlineOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import DownloadOutlinedIcon from "@mui/icons-material/DownloadOutlined";
import DraftsOutlinedIcon from "@mui/icons-material/DraftsOutlined";
import EditOutlinedIcon from "@mui/icons-material/EditOutlined";
import HubOutlinedIcon from "@mui/icons-material/HubOutlined";
import RocketLaunchOutlinedIcon from "@mui/icons-material/RocketLaunchOutlined";
import ScheduleOutlinedIcon from "@mui/icons-material/ScheduleOutlined";
import { PlatformIcon, getPlatformMeta, normalizePlatform } from "@/components/PlatformIcon";
import { formatBytes } from "@/lib/api";
import type { ReleaseArtifactDto, ReleaseDto } from "@/lib/types";
import { ROLLOUT_PRESETS, formatCountdown, formatLocalDateTime } from "./helpers";

interface ReleaseCardProps {
  rel: ReleaseDto;
  busy: boolean;
  onPublishNow: (rel: ReleaseDto) => void;
  onOpenYank: (rel: ReleaseDto) => void;
  onOpenEdit: (rel: ReleaseDto) => void;
  onDeleteRelease: (id: string) => void;
  onUpdateRollout: (rel: ReleaseDto, pct: number) => void;
  onOpenMirrors: (art: ReleaseArtifactDto) => void;
  onDeleteArtifact: (art: ReleaseArtifactDto) => void;
}

export function ReleaseCard({
  rel,
  busy,
  onPublishNow,
  onOpenYank,
  onOpenEdit,
  onDeleteRelease,
  onUpdateRollout,
  onOpenMirrors,
  onDeleteArtifact,
}: ReleaseCardProps) {
  const uniquePlatforms = Array.from(new Set(rel.artifacts.map((a) => normalizePlatform(a.os))));

  return (
    <Card sx={rel.status === "yanked" ? { borderColor: "rgba(239, 68, 68, 0.45)" } : undefined}>
      <CardHeader
        title={
          <Stack direction="row" spacing={1} useFlexGap sx={{ alignItems: "center", flexWrap: "wrap" }}>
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
            {rel.status === "published" && rel.rollout_percent < 100 && (
              <Chip
                size="small"
                color="warning"
                label={
                  rel.rollout_percent === 0
                    ? "自动更新暂停 (0%)"
                    : `灰度放量 ${rel.rollout_percent}%`
                }
              />
            )}
            {rel.status === "scheduled" && (
              <Tooltip title={`计划上线时间：${formatLocalDateTime(rel.scheduled_publish_at)}`}>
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
              <Chip
                icon={<BlockOutlinedIcon sx={{ fontSize: 15 }} />}
                label="已紧急撤回"
                size="small"
                color="error"
              />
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
            <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
              更新源：/api/v1/releases/latest?channel={rel.channel}&amp;install_id=&lt;id&gt;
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
          <Stack direction="row" spacing={1} useFlexGap sx={{ alignItems: "center", flexWrap: "wrap" }}>
            {(rel.status === "scheduled" || rel.status === "draft" || rel.status === "yanked") && (
              <Button
                size="small"
                variant="contained"
                color="success"
                startIcon={<RocketLaunchOutlinedIcon />}
                disabled={busy}
                onClick={() => onPublishNow(rel)}
              >
                {rel.status === "yanked" ? "恢复发布" : "立即发布"}
              </Button>
            )}
            {rel.status === "published" && (
              <Button
                size="small"
                variant="outlined"
                color="error"
                startIcon={<BlockOutlinedIcon />}
                disabled={busy}
                onClick={() => onOpenYank(rel)}
              >
                紧急撤回
              </Button>
            )}
            <Button
              size="small"
              variant="outlined"
              startIcon={<EditOutlinedIcon />}
              onClick={() => onOpenEdit(rel)}
            >
              编辑 / 管理包体
            </Button>
            <Tooltip title="永久删除此版本">
              <IconButton size="small" color="error" onClick={() => onDeleteRelease(rel.id)}>
                <DeleteOutlineOutlinedIcon fontSize="small" />
              </IconButton>
            </Tooltip>
          </Stack>
        }
      />

      {rel.status === "yanked" && (
        <Box sx={{ px: 2, pb: 1.5 }}>
          <Alert severity="error" variant="outlined">
            该版本已撤回（不对外公开，所有下载链接已即时阻断）。撤回原因：
            {rel.yank_reason || "管理员执行紧急撤回"}
          </Alert>
        </Box>
      )}

      {rel.status === "published" && (
        <Box
          sx={{
            px: 2,
            py: 1.25,
            bgcolor: "rgba(255,255,255,0.02)",
            borderTop: "1px solid #262b36",
          }}
        >
          <Stack
            direction={{ xs: "column", sm: "row" }}
            spacing={1.5}
            sx={{ alignItems: { sm: "center" }, justifyContent: "space-between" }}
          >
            <Typography variant="caption" color="text.secondary">
              客户端自动更新灰度比例（按 <code>install_id</code> 稳定分桶）：
              <Box
                component="span"
                sx={{ color: "#a0e081", fontFamily: "monospace", ml: 0.75, fontWeight: 600 }}
              >
                {rel.rollout_percent}%
              </Box>
            </Typography>
            <Stack direction="row" spacing={0.75} useFlexGap sx={{ flexWrap: "wrap" }}>
              {ROLLOUT_PRESETS.map((pct) => (
                <Chip
                  key={pct}
                  size="small"
                  label={pct === 0 ? "暂停 (0%)" : pct === 100 ? "全量 (100%)" : `${pct}%`}
                  color={rel.rollout_percent === pct ? "primary" : "default"}
                  variant={rel.rollout_percent === pct ? "filled" : "outlined"}
                  disabled={busy}
                  onClick={() => onUpdateRollout(rel, pct)}
                />
              ))}
            </Stack>
          </Stack>
        </Box>
      )}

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
                <TableCell>分发与镜像源</TableCell>
                <TableCell>大小</TableCell>
                <TableCell>下载量</TableCell>
                <TableCell>SHA-256</TableCell>
                <TableCell align="right">操作</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {rel.artifacts.map((art) => {
                const pMeta = getPlatformMeta(art.os);
                const enabledMirrors = (art.mirrors || []).filter((m) => m.enabled).length;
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
                      <Chip size="small" variant="outlined" label={`${art.arch} · ${art.package_format}`} />
                    </TableCell>
                    <TableCell sx={{ fontFamily: "monospace", fontSize: 12 }}>
                      {art.file_name}
                    </TableCell>
                    <TableCell sx={{ whiteSpace: "nowrap" }}>
                      <Stack direction="row" spacing={0.75} sx={{ alignItems: "center" }}>
                        <Chip
                          size="small"
                          label={art.source_type === "upload" ? "站内直传" : "外部链接"}
                          color={art.source_type === "upload" ? "success" : "info"}
                          variant="outlined"
                        />
                        <Chip
                          size="small"
                          icon={<HubOutlinedIcon sx={{ fontSize: 14 }} />}
                          label={enabledMirrors > 0 ? `+${enabledMirrors} 镜像` : "配置镜像"}
                          color={enabledMirrors > 0 ? "secondary" : "default"}
                          variant="outlined"
                          onClick={() => onOpenMirrors(art)}
                        />
                      </Stack>
                    </TableCell>
                    <TableCell sx={{ whiteSpace: "nowrap" }}>{formatBytes(art.file_size)}</TableCell>
                    <TableCell sx={{ fontFamily: "monospace", color: "#6cc349" }}>
                      {art.download_count.toLocaleString()}
                    </TableCell>
                    <TableCell sx={{ fontFamily: "monospace", fontSize: 11, maxWidth: 130 }}>
                      <Tooltip title={art.sha256 || "未提供"}>
                        <Typography variant="inherit" noWrap color="text.secondary">
                          {art.sha256 || "-"}
                        </Typography>
                      </Tooltip>
                    </TableCell>
                    <TableCell align="right" sx={{ whiteSpace: "nowrap" }}>
                      <Tooltip title="测试主源下载">
                        <IconButton component="a" href={`/dl/${art.id}`} target="_blank" size="small">
                          <DownloadOutlinedIcon fontSize="small" />
                        </IconButton>
                      </Tooltip>
                      <Tooltip title="删除包体">
                        <IconButton size="small" color="error" onClick={() => onDeleteArtifact(art)}>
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
}
