"use client";

import React from "react";
import {
  Box,
  Card,
  CardContent,
  CardHeader,
  Divider,
  Grid,
  Paper,
  Stack,
  Typography,
} from "@mui/material";
import { DEFAULT_LOCALE, LOCALE_META, type Locale } from "@/i18n/config";
import type { SiteConfig } from "@/lib/types";

interface SocialCardPreviewProps {
  cfg: SiteConfig;
  editLang: Locale;
  previewTitle: string;
  previewDesc: string;
}

export function SocialCardPreview({
  cfg,
  editLang,
  previewTitle,
  previewDesc,
}: SocialCardPreviewProps) {
  const useDynamicOg =
    editLang !== DEFAULT_LOCALE ||
    !cfg.og_image_url ||
    cfg.og_image_url === "/og-cover.png" ||
    cfg.og_image_url === "/api/og";

  const previewImg = useDynamicOg
    ? editLang === DEFAULT_LOCALE
      ? "/api/og"
      : `/api/og?lang=${encodeURIComponent(editLang)}`
    : cfg.og_image_url;

  const displayHost = (() => {
    try {
      return new URL(cfg.canonical_url).host;
    } catch {
      return "pilauncher.com";
    }
  })();

  return (
    <Card>
      <CardHeader
        title={`社交平台分享卡片实时预览 (${LOCALE_META[editLang].nativeName})`}
        subheader="链接分享至 X / Discord / Telegram / QQ & 微信时自动抓取对应语言的 Open Graph / Twitter Card (1200×630)"
      />
      <Divider />
      <CardContent>
        <Grid container spacing={3}>
          <Grid size={{ xs: 12, lg: 7 }}>
            <Typography
              variant="caption"
              sx={{ color: "text.secondary", display: "block", mb: 1 }}
            >
              X (Twitter) / Telegram 大图卡片 (`summary_large_image`)
            </Typography>
            <Paper
              variant="outlined"
              sx={{
                overflow: "hidden",
                borderRadius: 2,
                bgcolor: "#151821",
                borderColor: "divider",
              }}
            >
              <Box
                component="img"
                src={previewImg}
                alt="Social Share Card Preview"
                sx={{
                  width: "100%",
                  aspectRatio: "1200 / 630",
                  objectFit: "cover",
                  display: "block",
                  bgcolor: "#0d1224",
                }}
              />
              <Box sx={{ p: 1.75 }}>
                <Typography variant="caption" sx={{ color: "text.secondary" }}>
                  {displayHost}
                </Typography>
                <Typography variant="subtitle2" sx={{ fontWeight: 700, mt: 0.25 }} noWrap>
                  {previewTitle}
                </Typography>
                <Typography
                  variant="body2"
                  sx={{
                    color: "text.secondary",
                    mt: 0.5,
                    display: "-webkit-box",
                    WebkitLineClamp: 2,
                    WebkitBoxOrient: "vertical",
                    overflow: "hidden",
                  }}
                >
                  {previewDesc}
                </Typography>
              </Box>
            </Paper>
          </Grid>

          <Grid size={{ xs: 12, lg: 5 }}>
            <Stack spacing={2.5}>
              <Box>
                <Typography
                  variant="caption"
                  sx={{ color: "text.secondary", display: "block", mb: 1 }}
                >
                  Discord Embed 预览
                </Typography>
                <Paper
                  variant="outlined"
                  sx={{
                    p: 1.75,
                    bgcolor: "#2b2d31",
                    borderColor: "divider",
                    borderLeft: "4px solid #7345e5",
                    borderRadius: 1,
                  }}
                >
                  <Typography variant="caption" sx={{ color: "#b5bac1" }}>
                    {cfg.site_name}
                  </Typography>
                  <Typography
                    variant="subtitle2"
                    sx={{ color: "#00a8fc", fontWeight: 600, mt: 0.25 }}
                  >
                    {previewTitle}
                  </Typography>
                  <Typography
                    variant="caption"
                    sx={{
                      color: "#dbdee1",
                      display: "-webkit-box",
                      WebkitLineClamp: 2,
                      WebkitBoxOrient: "vertical",
                      overflow: "hidden",
                      mt: 0.5,
                      mb: 1.25,
                    }}
                  >
                    {previewDesc}
                  </Typography>
                  <Box
                    component="img"
                    src={previewImg}
                    alt="Discord Embed Preview"
                    sx={{
                      width: "100%",
                      aspectRatio: "1200 / 630",
                      objectFit: "cover",
                      borderRadius: 1,
                      display: "block",
                    }}
                  />
                </Paper>
              </Box>

              <Box>
                <Typography
                  variant="caption"
                  sx={{ color: "text.secondary", display: "block", mb: 1 }}
                >
                  QQ / 微信链接卡片预览
                </Typography>
                <Paper
                  variant="outlined"
                  sx={{
                    p: 1.5,
                    bgcolor: "background.paper",
                    borderColor: "divider",
                    borderRadius: 1.5,
                  }}
                >
                  <Typography variant="subtitle2" sx={{ fontWeight: 600 }} noWrap>
                    {previewTitle}
                  </Typography>
                  <Stack direction="row" spacing={1.5} sx={{ mt: 1, alignItems: "center" }}>
                    <Typography
                      variant="caption"
                      sx={{
                        color: "text.secondary",
                        flex: 1,
                        display: "-webkit-box",
                        WebkitLineClamp: 2,
                        WebkitBoxOrient: "vertical",
                        overflow: "hidden",
                      }}
                    >
                      {previewDesc}
                    </Typography>
                    <Box
                      component="img"
                      src={previewImg}
                      alt="WeChat/QQ Share Thumbnail"
                      sx={{
                        width: 56,
                        height: 56,
                        objectFit: "cover",
                        borderRadius: 1,
                        flexShrink: 0,
                      }}
                    />
                  </Stack>
                </Paper>
              </Box>
            </Stack>
          </Grid>
        </Grid>
      </CardContent>
    </Card>
  );
}
