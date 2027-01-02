"use client";

import React from "react";
import {
  Box,
  Button,
  Card,
  CardContent,
  CardHeader,
  Divider,
  Grid,
  IconButton,
  Stack,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import ArrowDownwardOutlinedIcon from "@mui/icons-material/ArrowDownwardOutlined";
import ArrowUpwardOutlinedIcon from "@mui/icons-material/ArrowUpwardOutlined";
import CloudUploadOutlinedIcon from "@mui/icons-material/CloudUploadOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import type { SiteConfig } from "@/lib/types";
import { SiteFaqLinksTabs } from "./SiteFaqLinksTabs";

function moveItem<T>(list: T[], from: number, to: number): T[] {
  if (to < 0 || to >= list.length) return list;
  const copy = [...list];
  const [moved] = copy.splice(from, 1);
  copy.splice(to, 0, moved);
  return copy;
}

interface SiteCollectionsTabsProps {
  activeTab: "features" | "screenshots" | "faq" | "links";
  cfg: SiteConfig;
  setCfg: React.Dispatch<React.SetStateAction<SiteConfig | null>>;
  uploadingMedia: boolean;
  uploadImageDirect: (
    file: File,
    category: "screenshot" | "og_cover",
    onUploaded: (url: string) => void
  ) => void;
}

export function SiteCollectionsTabs({
  activeTab,
  cfg,
  setCfg,
  uploadingMedia,
  uploadImageDirect,
}: SiteCollectionsTabsProps) {
  if (activeTab === "features") {
    return (
      <Stack spacing={2.5}>
        <Stack direction="row" sx={{ justifyContent: "space-between", alignItems: "center" }}>
          <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
            首页核心特性卡片（共 {cfg.features.length} 项）
          </Typography>
          <Button
            variant="contained"
            size="small"
            startIcon={<AddOutlinedIcon />}
            onClick={() =>
              setCfg({
                ...cfg,
                features: [
                  ...cfg.features,
                  {
                    id: `feat-${Date.now()}`,
                    tag: "FEATURE",
                    title: "新特性标题",
                    description: "描述这项特性的核心价值",
                  },
                ],
              })
            }
          >
            添加特性
          </Button>
        </Stack>

        {cfg.features.map((f, idx) => (
          <Card key={f.id}>
            <CardHeader
              title={`特性 #${idx + 1} · ${f.title || "未命名"}`}
              slotProps={{ title: { variant: "subtitle2" } }}
              action={
                <Stack direction="row" spacing={0.5}>
                  <Tooltip title="上移">
                    <span>
                      <IconButton
                        size="small"
                        disabled={idx === 0}
                        onClick={() =>
                          setCfg({ ...cfg, features: moveItem(cfg.features, idx, idx - 1) })
                        }
                      >
                        <ArrowUpwardOutlinedIcon fontSize="small" />
                      </IconButton>
                    </span>
                  </Tooltip>
                  <Tooltip title="下移">
                    <span>
                      <IconButton
                        size="small"
                        disabled={idx === cfg.features.length - 1}
                        onClick={() =>
                          setCfg({ ...cfg, features: moveItem(cfg.features, idx, idx + 1) })
                        }
                      >
                        <ArrowDownwardOutlinedIcon fontSize="small" />
                      </IconButton>
                    </span>
                  </Tooltip>
                  <Tooltip title="删除">
                    <IconButton
                      size="small"
                      color="error"
                      onClick={() =>
                        setCfg({
                          ...cfg,
                          features: cfg.features.filter((_, i) => i !== idx),
                        })
                      }
                    >
                      <DeleteOutlineOutlinedIcon fontSize="small" />
                    </IconButton>
                  </Tooltip>
                </Stack>
              }
            />
            <Divider />
            <CardContent>
              <Grid container spacing={2}>
                <Grid size={{ xs: 12, sm: 4 }}>
                  <TextField
                    label="角标标签"
                    size="small"
                    value={f.tag}
                    onChange={(e) => {
                      const next = [...cfg.features];
                      next[idx] = { ...f, tag: e.target.value };
                      setCfg({ ...cfg, features: next });
                    }}
                    fullWidth
                  />
                </Grid>
                <Grid size={{ xs: 12, sm: 8 }}>
                  <TextField
                    label="特性标题"
                    size="small"
                    value={f.title}
                    onChange={(e) => {
                      const next = [...cfg.features];
                      next[idx] = { ...f, title: e.target.value };
                      setCfg({ ...cfg, features: next });
                    }}
                    fullWidth
                  />
                </Grid>
                <Grid size={{ xs: 12 }}>
                  <TextField
                    label="详细说明"
                    size="small"
                    multiline
                    rows={2}
                    value={f.description}
                    onChange={(e) => {
                      const next = [...cfg.features];
                      next[idx] = { ...f, description: e.target.value };
                      setCfg({ ...cfg, features: next });
                    }}
                    fullWidth
                  />
                </Grid>
              </Grid>
            </CardContent>
          </Card>
        ))}
      </Stack>
    );
  }

  if (activeTab === "screenshots") {
    return (
      <Stack spacing={2.5}>
        <Stack direction="row" sx={{ justifyContent: "space-between", alignItems: "center" }}>
          <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
            首页实机预览截图（共 {cfg.screenshots.length} 张）
          </Typography>
          <Button
            variant="contained"
            size="small"
            startIcon={<AddOutlinedIcon />}
            onClick={() =>
              setCfg({
                ...cfg,
                screenshots: [
                  ...cfg.screenshots,
                  {
                    title: "新界面截图",
                    caption: "截图说明文字",
                    image_url: "/previews/001.png",
                  },
                ],
              })
            }
          >
            添加截图
          </Button>
        </Stack>

        {cfg.screenshots.map((shot, idx) => (
          <Card key={`${idx}-${shot.image_url}`}>
            <CardHeader
              title={`预览 #${idx + 1} · ${shot.title || "未命名"}`}
              slotProps={{ title: { variant: "subtitle2" } }}
              action={
                <Stack direction="row" spacing={0.5}>
                  <Tooltip title="上移">
                    <span>
                      <IconButton
                        size="small"
                        disabled={idx === 0}
                        onClick={() =>
                          setCfg({
                            ...cfg,
                            screenshots: moveItem(cfg.screenshots, idx, idx - 1),
                          })
                        }
                      >
                        <ArrowUpwardOutlinedIcon fontSize="small" />
                      </IconButton>
                    </span>
                  </Tooltip>
                  <Tooltip title="下移">
                    <span>
                      <IconButton
                        size="small"
                        disabled={idx === cfg.screenshots.length - 1}
                        onClick={() =>
                          setCfg({
                            ...cfg,
                            screenshots: moveItem(cfg.screenshots, idx, idx + 1),
                          })
                        }
                      >
                        <ArrowDownwardOutlinedIcon fontSize="small" />
                      </IconButton>
                    </span>
                  </Tooltip>
                  <Tooltip title="删除">
                    <IconButton
                      size="small"
                      color="error"
                      onClick={() =>
                        setCfg({
                          ...cfg,
                          screenshots: cfg.screenshots.filter((_, i) => i !== idx),
                        })
                      }
                    >
                      <DeleteOutlineOutlinedIcon fontSize="small" />
                    </IconButton>
                  </Tooltip>
                </Stack>
              }
            />
            <Divider />
            <CardContent>
              <Grid container spacing={2.5} sx={{ alignItems: "center" }}>
                <Grid size={{ xs: 12, md: 4 }}>
                  <Box
                    component="img"
                    src={shot.image_url}
                    alt={shot.title}
                    sx={{
                      width: "100%",
                      aspectRatio: "16 / 9",
                      objectFit: "cover",
                      borderRadius: 1,
                      border: "1px solid #262b36",
                      display: "block",
                    }}
                  />
                </Grid>
                <Grid size={{ xs: 12, md: 8 }}>
                  <Grid container spacing={2}>
                    <Grid size={{ xs: 12, sm: 6 }}>
                      <TextField
                        label="Tab 标题"
                        size="small"
                        value={shot.title}
                        onChange={(e) => {
                          const next = [...cfg.screenshots];
                          next[idx] = { ...shot, title: e.target.value };
                          setCfg({ ...cfg, screenshots: next });
                        }}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12, sm: 6 }}>
                      <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                        <TextField
                          label="图片路径 / URL"
                          size="small"
                          value={shot.image_url}
                          onChange={(e) => {
                            const next = [...cfg.screenshots];
                            next[idx] = { ...shot, image_url: e.target.value };
                            setCfg({ ...cfg, screenshots: next });
                          }}
                          fullWidth
                        />
                        <Button
                          component="label"
                          variant="outlined"
                          size="small"
                          startIcon={<CloudUploadOutlinedIcon />}
                          disabled={uploadingMedia}
                          sx={{ height: 40, whiteSpace: "nowrap", px: 1.5 }}
                        >
                          直传
                          <input
                            type="file"
                            accept="image/png,image/jpeg,image/webp,image/gif"
                            hidden
                            onChange={(e) => {
                              const file = e.target.files?.[0];
                              if (file) {
                                uploadImageDirect(file, "screenshot", (url) =>
                                  setCfg((prev) => {
                                    if (!prev) return prev;
                                    const next = [...prev.screenshots];
                                    if (next[idx]) {
                                      next[idx] = { ...next[idx], image_url: url };
                                    }
                                    return { ...prev, screenshots: next };
                                  })
                                );
                                e.target.value = "";
                              }
                            }}
                          />
                        </Button>
                      </Stack>
                    </Grid>
                    <Grid size={{ xs: 12 }}>
                      <TextField
                        label="底栏说明文案"
                        size="small"
                        value={shot.caption}
                        onChange={(e) => {
                          const next = [...cfg.screenshots];
                          next[idx] = { ...shot, caption: e.target.value };
                          setCfg({ ...cfg, screenshots: next });
                        }}
                        fullWidth
                      />
                    </Grid>
                  </Grid>
                </Grid>
              </Grid>
            </CardContent>
          </Card>
        ))}
      </Stack>
    );
  }

  if (activeTab === "faq" || activeTab === "links") {
    return <SiteFaqLinksTabs activeTab={activeTab} cfg={cfg} setCfg={setCfg} />;
  }

  return null;
}
