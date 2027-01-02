"use client";

import React, { useEffect, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Card,
  CardActions,
  CardContent,
  CardMedia,
  Chip,
  CircularProgress,
  Grid,
  IconButton,
  MenuItem,
  Paper,
  Snackbar,
  Stack,
  Tab,
  Tabs,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import CloudUploadOutlinedIcon from "@mui/icons-material/CloudUploadOutlined";
import ContentCopyOutlinedIcon from "@mui/icons-material/ContentCopyOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import OpenInNewOutlinedIcon from "@mui/icons-material/OpenInNewOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { clientApi, formatBytes } from "@/lib/api";
import type { MediaAssetDto } from "@/lib/types";

const CATEGORY_LABELS: Record<string, string> = {
  screenshot: "实机截图",
  og_cover: "OG 分享封面",
  banner: "公告配图",
  other: "其他素材",
};

export default function AdminMediaPage() {
  const [assets, setAssets] = useState<MediaAssetDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [catTab, setCatTab] = useState("all");
  const [uploadCategory, setUploadCategory] = useState("screenshot");
  const [uploadTitle, setUploadTitle] = useState("");
  const [uploading, setUploading] = useState(false);
  const [dragActive, setDragActive] = useState(false);
  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" | "info" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  const load = async (category = catTab) => {
    setLoading(true);
    try {
      const qs = category === "all" ? "" : `?category=${encodeURIComponent(category)}`;
      const list = await clientApi<MediaAssetDto[]>(`/api/admin/media${qs}`);
      setAssets(list);
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "加载媒体素材失败",
        severity: "error",
      });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const uploadFiles = async (fileList: FileList | File[]) => {
    const files = Array.from(fileList);
    if (files.length === 0) return;
    setUploading(true);
    let okCount = 0;
    let lastErr = "";
    for (const file of files) {
      try {
        const fd = new FormData();
        fd.append("category", uploadCategory);
        fd.append("title", files.length === 1 && uploadTitle.trim() ? uploadTitle.trim() : file.name);
        fd.append("file", file);
        await clientApi<MediaAssetDto>("/api/admin/media/upload", {
          method: "POST",
          body: fd,
        });
        okCount += 1;
      } catch (e) {
        lastErr = e instanceof Error ? e.message : "上传失败";
      }
    }
    setUploading(false);
    setUploadTitle("");
    if (okCount > 0) {
      setSnack({
        open: true,
        msg: lastErr
          ? `成功上传 ${okCount} 张图片，部分失败：${lastErr}`
          : `已成功上传 ${okCount} 张图片素材。`,
        severity: lastErr ? "error" : "success",
      });
      await load();
    } else if (lastErr) {
      setSnack({ open: true, msg: lastErr, severity: "error" });
    }
  };

  const copyUrl = async (url: string) => {
    try {
      await navigator.clipboard.writeText(url);
      setSnack({ open: true, msg: `已复制素材路径：${url}`, severity: "info" });
    } catch {
      setSnack({ open: true, msg: "复制失败", severity: "error" });
    }
  };

  const removeAsset = async (asset: MediaAssetDto) => {
    if (!confirm(`确认删除素材「${asset.title}」？若官网正在引用此路径将失效。`)) return;
    try {
      await clientApi(`/api/admin/media/${asset.id}`, { method: "DELETE" });
      setSnack({ open: true, msg: "素材已删除。", severity: "success" });
      await load();
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "删除失败",
        severity: "error",
      });
    }
  };

  return (
    <AdminShell
      title="官网媒体素材库（图片直传）"
      subtitle="直传 PNG / JPEG / WebP / GIF（服务端魔数校验 + 永久强缓存），一键复制到官网截图与 OG 封面"
    >
      {/* Upload Dropzone Card */}
      <Card>
        <CardContent>
          <Stack spacing={2}>
            <Grid container spacing={2} sx={{ alignItems: "center" }}>
              <Grid size={{ xs: 12, sm: 4 }}>
                <TextField
                  select
                  size="small"
                  label="上传分类"
                  value={uploadCategory}
                  onChange={(e) => setUploadCategory(e.target.value)}
                  fullWidth
                >
                  {Object.entries(CATEGORY_LABELS).map(([k, v]) => (
                    <MenuItem key={k} value={k}>
                      {v}
                    </MenuItem>
                  ))}
                </TextField>
              </Grid>
              <Grid size={{ xs: 12, sm: 8 }}>
                <TextField
                  size="small"
                  label="素材标题（可选，批量上传时默认取文件名）"
                  placeholder="例如：Steam Deck 1280×800 首页实机截图"
                  value={uploadTitle}
                  onChange={(e) => setUploadTitle(e.target.value)}
                  fullWidth
                />
              </Grid>
            </Grid>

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
                if (ev.dataTransfer.files?.length) uploadFiles(ev.dataTransfer.files);
              }}
              sx={{
                p: 3.5,
                textAlign: "center",
                cursor: uploading ? "wait" : "pointer",
                borderStyle: "dashed",
                borderWidth: 1.5,
                borderColor: dragActive ? "#6cc349" : "rgba(255,255,255,0.2)",
                bgcolor: dragActive ? "rgba(108, 195, 73, 0.08)" : "#11141c",
                display: "block",
              }}
            >
              <CloudUploadOutlinedIcon color="primary" sx={{ fontSize: 36, mb: 0.75 }} />
              <Typography variant="body2" sx={{ fontWeight: 500 }}>
                {uploading ? "正在校验并上传图片..." : "点击选择或拖拽一张/多张图片到此处直接上传"}
              </Typography>
              <Typography variant="caption" color="text.secondary" sx={{ display: "block", mt: 0.5 }}>
                单张上限 15 MB，自动校验 PNG / JPEG / WebP / GIF 真实文件头，上传后即时生成 /media/&lt;id&gt; 永久缓存链接
              </Typography>
              <input
                type="file"
                accept="image/png,image/jpeg,image/webp,image/gif"
                multiple
                hidden
                disabled={uploading}
                onChange={(e) => {
                  if (e.target.files?.length) {
                    uploadFiles(e.target.files);
                    e.target.value = "";
                  }
                }}
              />
            </Paper>
          </Stack>
        </CardContent>
      </Card>

      <Paper sx={{ px: 1 }}>
        <Tabs
          value={catTab}
          onChange={(_, v: string) => {
            setCatTab(v);
            load(v);
          }}
          variant="scrollable"
          scrollButtons="auto"
        >
          <Tab value="all" label="全部素材" />
          <Tab value="screenshot" label="实机截图" />
          <Tab value="og_cover" label="OG 分享封面" />
          <Tab value="banner" label="公告配图" />
          <Tab value="other" label="其他素材" />
        </Tabs>
      </Paper>

      {loading && assets.length === 0 ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : assets.length === 0 ? (
        <Card>
          <CardContent sx={{ py: 6, textAlign: "center" }}>
            <Typography variant="body2" color="text.secondary">
              当前分类暂无媒体图片，拖入图片即可立即上传并在「网站与 SEO 管理」中引用。
            </Typography>
          </CardContent>
        </Card>
      ) : (
        <Grid container spacing={2.5}>
          {assets.map((asset) => (
            <Grid key={asset.id} size={{ xs: 12, sm: 6, md: 4, lg: 3 }}>
              <Card sx={{ height: "100%", display: "flex", flexDirection: "column" }}>
                <CardMedia
                  component="img"
                  image={asset.public_url}
                  alt={asset.title}
                  sx={{ height: 168, objectFit: "cover", bgcolor: "#0d1017" }}
                />
                <CardContent sx={{ flex: 1, pb: 1 }}>
                  <Stack direction="row" spacing={0.75} sx={{ alignItems: "center", justifyContent: "space-between", mb: 0.75 }}>
                    <Chip
                      size="small"
                      label={CATEGORY_LABELS[asset.category] || asset.category}
                      variant="outlined"
                    />
                    <Typography variant="caption" color="text.secondary">
                      {formatBytes(asset.file_size)}
                    </Typography>
                  </Stack>
                  <Typography variant="body2" noWrap sx={{ fontWeight: 600 }}>
                    {asset.title}
                  </Typography>
                  <Typography
                    variant="caption"
                    color="text.secondary"
                    noWrap
                    sx={{ display: "block", fontFamily: "monospace", mt: 0.25 }}
                  >
                    {asset.public_url}
                  </Typography>
                </CardContent>
                <CardActions sx={{ justifyContent: "space-between", px: 1.5, pt: 0 }}>
                  <Button
                    size="small"
                    startIcon={<ContentCopyOutlinedIcon />}
                    onClick={() => copyUrl(asset.public_url)}
                  >
                    复制路径
                  </Button>
                  <Stack direction="row" spacing={0.5}>
                    <Tooltip title="新窗口预览原图">
                      <IconButton
                        component="a"
                        href={asset.public_url}
                        target="_blank"
                        rel="noreferrer"
                        size="small"
                      >
                        <OpenInNewOutlinedIcon fontSize="small" />
                      </IconButton>
                    </Tooltip>
                    <Tooltip title="删除素材">
                      <IconButton size="small" color="error" onClick={() => removeAsset(asset)}>
                        <DeleteOutlineOutlinedIcon fontSize="small" />
                      </IconButton>
                    </Tooltip>
                  </Stack>
                </CardActions>
              </Card>
            </Grid>
          ))}
        </Grid>
      )}

      <Snackbar
        open={snack.open}
        autoHideDuration={3500}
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
