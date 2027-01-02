"use client";

import React, { useEffect, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Chip,
  CircularProgress,
  Paper,
  Snackbar,
  Stack,
  Tab,
  Tabs,
  Typography,
} from "@mui/material";
import SaveOutlinedIcon from "@mui/icons-material/SaveOutlined";
import TranslateOutlinedIcon from "@mui/icons-material/TranslateOutlined";
import UndoOutlinedIcon from "@mui/icons-material/UndoOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import {
  SiteBrandSeoTabs,
  type TranslatableTextKey,
} from "@/components/admin/site/SiteBrandSeoTabs";
import { SiteCollectionsTabs } from "@/components/admin/site/SiteCollectionsTabs";
import {
  DEFAULT_LOCALE,
  LOCALE_META,
  SUPPORTED_LOCALES,
  type Locale,
} from "@/i18n/config";
import { clientApi } from "@/lib/api";
import type { MediaAssetDto, SiteConfig, SiteLocaleTranslation } from "@/lib/types";

type SiteTab = "brand" | "seo" | "features" | "screenshots" | "faq" | "links";

export default function AdminSitePage() {
  const [cfg, setCfg] = useState<SiteConfig | null>(null);
  const [savedSnapshot, setSavedSnapshot] = useState<string>("");
  const [activeTab, setActiveTab] = useState<SiteTab>("brand");
  const [editLang, setEditLang] = useState<Locale>(DEFAULT_LOCALE);
  const [saving, setSaving] = useState(false);
  const [uploadingMedia, setUploadingMedia] = useState(false);
  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  const uploadImageDirect = async (
    file: File,
    category: "screenshot" | "og_cover",
    onUploaded: (url: string) => void
  ) => {
    setUploadingMedia(true);
    try {
      const fd = new FormData();
      fd.append("category", category);
      fd.append("title", file.name);
      fd.append("file", file);
      const asset = await clientApi<MediaAssetDto>("/api/admin/media/upload", {
        method: "POST",
        body: fd,
      });
      onUploaded(asset.public_url);
      setSnack({
        open: true,
        msg: `图片已直传至媒体库（${asset.public_url}），别忘了点击右上角「保存配置」。`,
        severity: "success",
      });
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "图片上传失败",
        severity: "error",
      });
    } finally {
      setUploadingMedia(false);
    }
  };

  useEffect(() => {
    clientApi<SiteConfig>("/api/admin/site")
      .then((data) => {
        setCfg(data);
        setSavedSnapshot(JSON.stringify(data));
      })
      .catch((e) =>
        setSnack({
          open: true,
          msg: e instanceof Error ? e.message : "加载站点配置失败",
          severity: "error",
        })
      );
  }, []);

  const isDirty = cfg ? JSON.stringify(cfg) !== savedSnapshot : false;

  const save = async () => {
    if (!cfg) return;
    setSaving(true);
    try {
      const updated = await clientApi<SiteConfig>("/api/admin/site", {
        method: "PUT",
        body: JSON.stringify(cfg),
      });
      setCfg(updated);
      setSavedSnapshot(JSON.stringify(updated));
      setSnack({ open: true, msg: "网站基础信息与 SEO 配置已保存并同步至官网。", severity: "success" });
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "保存失败",
        severity: "error",
      });
    } finally {
      setSaving(false);
    }
  };

  const resetChanges = () => {
    if (!savedSnapshot) return;
    setCfg(JSON.parse(savedSnapshot) as SiteConfig);
    setSnack({ open: true, msg: "已撤销未保存的更改。", severity: "success" });
  };

  const getTextField = (key: TranslatableTextKey): string => {
    if (!cfg) return "";
    if (editLang === DEFAULT_LOCALE) return cfg[key];
    return cfg.translations?.[editLang]?.[key] ?? "";
  };

  const setTextField = (key: TranslatableTextKey, value: string) => {
    setCfg((prev) => {
      if (!prev) return prev;
      if (editLang === DEFAULT_LOCALE) {
        return { ...prev, [key]: value };
      }
      const nextTranslations: Record<string, SiteLocaleTranslation> = {
        ...(prev.translations || {}),
        [editLang]: {
          ...(prev.translations?.[editLang] || {}),
          [key]: value,
        },
      };
      return { ...prev, translations: nextTranslations };
    });
  };

  return (
    <AdminShell
      title="网站与 SEO 内容管理"
      subtitle="按 6 大业务分类清晰管理官网首屏、SEO 元信息、特性卡片、实机截图、FAQ 与页脚导航"
      actions={
        <>
          {isDirty && <Chip label="有未保存更改" color="warning" size="small" />}
          <Button
            variant="outlined"
            color="inherit"
            size="small"
            startIcon={<UndoOutlinedIcon />}
            disabled={!isDirty || saving}
            onClick={resetChanges}
          >
            撤销修改
          </Button>
          <Button
            variant="contained"
            size="small"
            startIcon={<SaveOutlinedIcon />}
            disabled={!cfg || saving}
            onClick={save}
          >
            {saving ? "保存中..." : "保存配置"}
          </Button>
        </>
      }
    >
      {!cfg ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : (
        <Stack spacing={3}>
          <Paper sx={{ p: 1.5 }}>
            <Stack
              direction={{ xs: "column", md: "row" }}
              spacing={1.5}
              sx={{ alignItems: { md: "center" }, justifyContent: "space-between" }}
            >
              <Stack
                direction="row"
                spacing={1}
                sx={{ alignItems: "center", flexWrap: "wrap" }}
                useFlexGap
              >
                <TranslateOutlinedIcon fontSize="small" color="primary" />
                <Typography variant="body2" sx={{ fontWeight: 600 }}>
                  编辑语言：
                </Typography>
                {SUPPORTED_LOCALES.map((loc) => (
                  <Chip
                    key={loc}
                    size="small"
                    label={
                      loc === DEFAULT_LOCALE
                        ? `${LOCALE_META[loc].nativeName} (默认 /)`
                        : `${LOCALE_META[loc].nativeName} (/${loc})`
                    }
                    color={editLang === loc ? "primary" : "default"}
                    variant={editLang === loc ? "filled" : "outlined"}
                    onClick={() => setEditLang(loc)}
                  />
                ))}
              </Stack>
              {editLang !== DEFAULT_LOCALE && (
                <Typography variant="caption" color="text.secondary">
                  留空字段自动回退至内置翻译或默认简体中文
                </Typography>
              )}
            </Stack>
          </Paper>

          <Paper sx={{ px: 1 }}>
            <Tabs
              value={activeTab}
              onChange={(_, val: SiteTab) => setActiveTab(val)}
              variant="scrollable"
              scrollButtons="auto"
            >
              <Tab value="brand" label="品牌与首屏" />
              <Tab value="seo" label="SEO 配置" />
              <Tab value="features" label={`核心特性 (${cfg.features.length})`} />
              <Tab value="screenshots" label={`实机截图 (${cfg.screenshots.length})`} />
              <Tab value="faq" label={`常见问答 (${cfg.faqs.length})`} />
              <Tab value="links" label={`社区与外链 (${cfg.footer_links.length})`} />
            </Tabs>
          </Paper>

          {(activeTab === "brand" || activeTab === "seo") && (
            <SiteBrandSeoTabs
              activeTab={activeTab}
              cfg={cfg}
              setCfg={setCfg}
              editLang={editLang}
              getTextField={getTextField}
              setTextField={setTextField}
              uploadingMedia={uploadingMedia}
              uploadImageDirect={uploadImageDirect}
            />
          )}

          {(activeTab === "features" ||
            activeTab === "screenshots" ||
            activeTab === "faq" ||
            activeTab === "links") && (
            <SiteCollectionsTabs
              activeTab={activeTab}
              cfg={cfg}
              setCfg={setCfg}
              uploadingMedia={uploadingMedia}
              uploadImageDirect={uploadImageDirect}
            />
          )}
        </Stack>
      )}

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
