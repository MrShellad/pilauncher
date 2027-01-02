"use client";

import React from "react";
import {
  Box,
  Chip,
  FormControlLabel,
  Grid,
  MenuItem,
  Paper,
  Slider,
  Stack,
  Switch,
  TextField,
  ToggleButton,
  ToggleButtonGroup,
  Typography,
} from "@mui/material";
import DraftsOutlinedIcon from "@mui/icons-material/DraftsOutlined";
import RocketLaunchOutlinedIcon from "@mui/icons-material/RocketLaunchOutlined";
import ScheduleOutlinedIcon from "@mui/icons-material/ScheduleOutlined";
import {
  DEFAULT_LOCALE,
  LOCALE_META,
  SUPPORTED_LOCALES,
  type Locale,
} from "@/i18n/config";
import type { ReleaseLocaleTranslation } from "@/lib/types";
import { toDatetimeLocalValue, type PublishMode } from "./helpers";

interface ReleaseMetadataSectionProps {
  version: string;
  setVersion: (v: string) => void;
  channel: "stable" | "beta" | "alpha";
  setChannel: (c: "stable" | "beta" | "alpha") => void;
  minSupported: string;
  setMinSupported: (v: string) => void;
  contentLang: Locale;
  setContentLang: (l: Locale) => void;
  title: string;
  setTitle: (v: string) => void;
  changelog: string;
  setChangelog: (v: string) => void;
  releaseTranslations: Record<string, ReleaseLocaleTranslation>;
  setReleaseTranslations: React.Dispatch<
    React.SetStateAction<Record<string, ReleaseLocaleTranslation>>
  >;
  publishMode: PublishMode;
  setPublishMode: (m: PublishMode) => void;
  scheduledLocal: string;
  setScheduledLocal: (v: string) => void;
  rolloutPercent: number;
  setRolloutPercent: (v: number) => void;
  isLatest: boolean;
  setIsLatest: (v: boolean) => void;
}

export function ReleaseMetadataSection({
  version,
  setVersion,
  channel,
  setChannel,
  minSupported,
  setMinSupported,
  contentLang,
  setContentLang,
  title,
  setTitle,
  changelog,
  setChangelog,
  releaseTranslations,
  setReleaseTranslations,
  publishMode,
  setPublishMode,
  scheduledLocal,
  setScheduledLocal,
  rolloutPercent,
  setRolloutPercent,
  isLatest,
  setIsLatest,
}: ReleaseMetadataSectionProps) {
  const applySchedulePreset = (targetDate: Date) => {
    setPublishMode("scheduled");
    setScheduledLocal(toDatetimeLocalValue(targetDate.toISOString()));
  };

  return (
    <Box>
      <Typography
        variant="subtitle2"
        sx={{ fontWeight: 600, mb: 1.5, color: "#6cc349", letterSpacing: 0.4 }}
      >
        1. 版本信息、多语言日志、定时发布与灰度放量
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

        <Stack direction="row" spacing={1} useFlexGap sx={{ alignItems: "center", flexWrap: "wrap" }}>
          <Typography variant="caption" color="text.secondary">
            文案语言：
          </Typography>
          {SUPPORTED_LOCALES.map((loc) => (
            <Chip
              key={loc}
              size="small"
              label={
                loc === DEFAULT_LOCALE
                  ? `${LOCALE_META[loc].nativeName} (默认)`
                  : LOCALE_META[loc].nativeName
              }
              color={contentLang === loc ? "primary" : "default"}
              variant={contentLang === loc ? "filled" : "outlined"}
              onClick={() => setContentLang(loc)}
            />
          ))}
        </Stack>

        <TextField
          label={`版本标题 (${LOCALE_META[contentLang].nativeName})`}
          placeholder={
            contentLang === DEFAULT_LOCALE
              ? "PiLauncher 0.2.0 跨平台更新"
              : `留空自动回退：${title || "默认中文标题"}`
          }
          size="small"
          value={contentLang === DEFAULT_LOCALE ? title : releaseTranslations[contentLang]?.title ?? ""}
          onChange={(e) => {
            const val = e.target.value;
            if (contentLang === DEFAULT_LOCALE) setTitle(val);
            else {
              setReleaseTranslations((prev) => ({
                ...prev,
                [contentLang]: { ...(prev[contentLang] || {}), title: val },
              }));
            }
          }}
          fullWidth
          required={contentLang === DEFAULT_LOCALE}
        />

        <TextField
          label={`更新日志 (${LOCALE_META[contentLang].nativeName} · 每行一条渲染为时间轴要点)`}
          placeholder={
            contentLang === DEFAULT_LOCALE ? "- 新增特性或修复说明" : "留空自动回退默认中文更新日志"
          }
          multiline
          rows={3}
          size="small"
          value={
            contentLang === DEFAULT_LOCALE
              ? changelog
              : releaseTranslations[contentLang]?.changelog_md ?? ""
          }
          onChange={(e) => {
            const val = e.target.value;
            if (contentLang === DEFAULT_LOCALE) setChangelog(val);
            else {
              setReleaseTranslations((prev) => ({
                ...prev,
                [contentLang]: { ...(prev[contentLang] || {}), changelog_md: val },
              }));
            }
          }}
          fullWidth
        />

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
                        onClick={() => applySchedulePreset(new Date(Date.now() + 3600000))}
                      />
                      <Chip
                        size="small"
                        variant="outlined"
                        label="3 小时后"
                        onClick={() => applySchedulePreset(new Date(Date.now() + 10800000))}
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
              </Box>
            )}

            <Box>
              <Stack direction="row" sx={{ justifyContent: "space-between", alignItems: "center" }}>
                <Typography variant="body2" sx={{ fontWeight: 500 }}>
                  客户端自动更新灰度比例
                </Typography>
                <Typography
                  variant="body2"
                  sx={{ fontFamily: "monospace", color: "#6cc349", fontWeight: 600 }}
                >
                  {rolloutPercent}%
                </Typography>
              </Stack>
              <Slider
                value={rolloutPercent}
                onChange={(_, v) => setRolloutPercent(Array.isArray(v) ? v[0] : v)}
                step={5}
                min={0}
                max={100}
                marks={[
                  { value: 0, label: "0%" },
                  { value: 25, label: "25%" },
                  { value: 50, label: "50%" },
                  { value: 100, label: "100%" },
                ]}
                size="small"
              />
            </Box>

            <FormControlLabel
              control={<Switch checked={isLatest} onChange={(e) => setIsLatest(e.target.checked)} />}
              label="上线后设为该渠道最新推荐版本（自动替换旧 LATEST 标记）"
            />
          </Stack>
        </Paper>
      </Stack>
    </Box>
  );
}
