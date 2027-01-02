"use client";

import React from "react";
import {
  Alert,
  Button,
  Card,
  CardContent,
  CardHeader,
  Chip,
  Divider,
  FormControlLabel,
  Grid,
  Stack,
  Switch,
  TextField,
} from "@mui/material";
import CloudUploadOutlinedIcon from "@mui/icons-material/CloudUploadOutlined";
import { DEFAULT_LOCALE, LOCALE_META, type Locale } from "@/i18n/config";
import type { SiteConfig } from "@/lib/types";
import { SocialCardPreview } from "./SocialCardPreview";

export type TranslatableTextKey =
  | "tagline"
  | "hero_title"
  | "hero_subtitle"
  | "announcement_text"
  | "seo_title"
  | "seo_description"
  | "seo_keywords";

interface SiteBrandSeoTabsProps {
  activeTab: "brand" | "seo";
  cfg: SiteConfig;
  setCfg: React.Dispatch<React.SetStateAction<SiteConfig | null>>;
  editLang: Locale;
  getTextField: (key: TranslatableTextKey) => string;
  setTextField: (key: TranslatableTextKey, value: string) => void;
  uploadingMedia: boolean;
  uploadImageDirect: (
    file: File,
    category: "screenshot" | "og_cover",
    onUploaded: (url: string) => void
  ) => void;
}

export function SiteBrandSeoTabs({
  activeTab,
  cfg,
  setCfg,
  editLang,
  getTextField,
  setTextField,
  uploadingMedia,
  uploadImageDirect,
}: SiteBrandSeoTabsProps) {
  if (activeTab === "brand") {
    return (
      <Stack spacing={3}>
        <Card>
          <CardHeader title={`品牌标识与首屏文案 (${LOCALE_META[editLang].nativeName})`} />
          <Divider />
          <CardContent>
            <Grid container spacing={2.5}>
              <Grid size={{ xs: 12, md: 6 }}>
                <TextField
                  label="站点品牌名称（全局通用）"
                  value={cfg.site_name}
                  onChange={(e) => setCfg({ ...cfg, site_name: e.target.value })}
                  fullWidth
                />
              </Grid>
              <Grid size={{ xs: 12, md: 6 }}>
                <TextField
                  label="开源协议标注（全局通用）"
                  value={cfg.license_name}
                  onChange={(e) => setCfg({ ...cfg, license_name: e.target.value })}
                  fullWidth
                />
              </Grid>
              <Grid size={{ xs: 12 }}>
                <TextField
                  label="品牌副标语 (Tagline)"
                  placeholder={editLang !== DEFAULT_LOCALE ? `默认回退：${cfg.tagline}` : undefined}
                  value={getTextField("tagline")}
                  onChange={(e) => setTextField("tagline", e.target.value)}
                  fullWidth
                />
              </Grid>
              <Grid size={{ xs: 12 }}>
                <TextField
                  label="首屏大标题 (H1)"
                  placeholder={
                    editLang !== DEFAULT_LOCALE ? `默认回退：${cfg.hero_title}` : undefined
                  }
                  value={getTextField("hero_title")}
                  onChange={(e) => setTextField("hero_title", e.target.value)}
                  fullWidth
                />
              </Grid>
              <Grid size={{ xs: 12 }}>
                <TextField
                  label="首屏简介"
                  placeholder={
                    editLang !== DEFAULT_LOCALE ? `默认回退：${cfg.hero_subtitle}` : undefined
                  }
                  value={getTextField("hero_subtitle")}
                  onChange={(e) => setTextField("hero_subtitle", e.target.value)}
                  multiline
                  rows={3}
                  fullWidth
                />
              </Grid>
            </Grid>
          </CardContent>
        </Card>

        <Card>
          <CardHeader
            title="官网顶部公告横幅"
            action={
              <Chip
                size="small"
                label={cfg.announcement_enabled ? "已开启" : "已关闭"}
                color={cfg.announcement_enabled ? "success" : "default"}
              />
            }
          />
          <Divider />
          <CardContent>
            <Stack spacing={2.5}>
              <FormControlLabel
                control={
                  <Switch
                    checked={cfg.announcement_enabled}
                    onChange={(e) => setCfg({ ...cfg, announcement_enabled: e.target.checked })}
                  />
                }
                label="在官网首页顶部展示公告横幅"
              />
              {cfg.announcement_enabled && (
                <Grid container spacing={2}>
                  <Grid size={{ xs: 12, md: 8 }}>
                    <TextField
                      label={`公告文案 (${LOCALE_META[editLang].nativeName})`}
                      placeholder={
                        editLang !== DEFAULT_LOCALE
                          ? `默认回退：${cfg.announcement_text}`
                          : undefined
                      }
                      value={getTextField("announcement_text")}
                      onChange={(e) => setTextField("announcement_text", e.target.value)}
                      fullWidth
                    />
                  </Grid>
                  <Grid size={{ xs: 12, md: 4 }}>
                    <TextField
                      label="跳转链接"
                      value={cfg.announcement_url}
                      onChange={(e) => setCfg({ ...cfg, announcement_url: e.target.value })}
                      fullWidth
                    />
                  </Grid>
                </Grid>
              )}
            </Stack>
          </CardContent>
        </Card>
      </Stack>
    );
  }

  return (
    <Stack spacing={3}>
      <Card>
        <CardHeader
          title={`搜索引擎优化 (${LOCALE_META[editLang].nativeName} · SEO / OpenGraph / Canonical)`}
        />
        <Divider />
        <CardContent>
          <Grid container spacing={2.5}>
            <Grid size={{ xs: 12, md: 6 }}>
              <TextField
                label="SEO Title"
                placeholder={editLang !== DEFAULT_LOCALE ? `默认回退：${cfg.seo_title}` : undefined}
                value={getTextField("seo_title")}
                onChange={(e) => setTextField("seo_title", e.target.value)}
                fullWidth
              />
            </Grid>
            <Grid size={{ xs: 12, md: 6 }}>
              <TextField
                label="Canonical 规范域名"
                helperText="同时用于动态生成多语言 sitemap.xml、hreflang 与 robots.txt"
                value={cfg.canonical_url}
                onChange={(e) => setCfg({ ...cfg, canonical_url: e.target.value })}
                fullWidth
              />
            </Grid>
            <Grid size={{ xs: 12, md: 6 }}>
              <TextField
                label="SEO Keywords（英文逗号分隔）"
                placeholder={
                  editLang !== DEFAULT_LOCALE ? `默认回退：${cfg.seo_keywords}` : undefined
                }
                value={getTextField("seo_keywords")}
                onChange={(e) => setTextField("seo_keywords", e.target.value)}
                fullWidth
              />
            </Grid>
            <Grid size={{ xs: 12, md: 6 }}>
              <Stack direction="row" spacing={1} sx={{ alignItems: "flex-start" }}>
                <TextField
                  label="OG 社交分享封面 URL"
                  helperText="留空或填 /api/og 将自动生成 1200×630 多语言动态分享卡片"
                  value={cfg.og_image_url}
                  onChange={(e) => setCfg({ ...cfg, og_image_url: e.target.value })}
                  fullWidth
                />
                <Button
                  variant="text"
                  size="small"
                  onClick={() => setCfg({ ...cfg, og_image_url: "/api/og" })}
                  sx={{ height: 56, whiteSpace: "nowrap", px: 1.5 }}
                >
                  动态卡片
                </Button>
                <Button
                  component="label"
                  variant="outlined"
                  size="small"
                  startIcon={<CloudUploadOutlinedIcon />}
                  disabled={uploadingMedia}
                  sx={{ height: 56, whiteSpace: "nowrap", px: 2 }}
                >
                  直传
                  <input
                    type="file"
                    accept="image/png,image/jpeg,image/webp,image/gif"
                    hidden
                    onChange={(e) => {
                      const file = e.target.files?.[0];
                      if (file) {
                        uploadImageDirect(file, "og_cover", (url) =>
                          setCfg((prev) => (prev ? { ...prev, og_image_url: url } : prev))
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
                label="SEO Meta Description"
                placeholder={
                  editLang !== DEFAULT_LOCALE ? `默认回退：${cfg.seo_description}` : undefined
                }
                value={getTextField("seo_description")}
                onChange={(e) => setTextField("seo_description", e.target.value)}
                multiline
                rows={3}
                fullWidth
              />
            </Grid>
          </Grid>
        </CardContent>
      </Card>

      <SocialCardPreview
        cfg={cfg}
        editLang={editLang}
        previewTitle={getTextField("seo_title") || cfg.seo_title || cfg.site_name}
        previewDesc={getTextField("seo_description") || cfg.seo_description || cfg.tagline}
      />

      <Card>
        <CardHeader title="硬件统计展示策略" />
        <Divider />
        <CardContent>
          <Alert severity="info">
            硬件调查数据仅限在隐藏管理后台「硬件调查统计」与「综合统计仪表盘」中查看，公开官网前端不展示任何硬件统计信息或入口。
          </Alert>
        </CardContent>
      </Card>
    </Stack>
  );
}
