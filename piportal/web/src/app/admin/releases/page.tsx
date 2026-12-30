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
  Tooltip,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import CloudUploadOutlinedIcon from "@mui/icons-material/CloudUploadOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import DownloadOutlinedIcon from "@mui/icons-material/DownloadOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { clientApi, formatBytes } from "@/lib/api";
import type { ReleaseDto } from "@/lib/types";

export default function AdminReleasesPage() {
  const [releases, setReleases] = useState<ReleaseDto[]>([]);
  const [filterTab, setFilterTab] = useState("all");
  const [loading, setLoading] = useState(true);
  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  // New Release Dialog
  const [relOpen, setRelOpen] = useState(false);
  const [version, setVersion] = useState("");
  const [channel, setChannel] = useState<"stable" | "beta" | "alpha">("stable");
  const [status, setStatus] = useState<"published" | "draft">("published");
  const [title, setTitle] = useState("");
  const [changelog, setChangelog] = useState("");
  const [isLatest, setIsLatest] = useState(true);

  // Add Artifact Dialog
  const [targetReleaseId, setTargetReleaseId] = useState<string | null>(null);
  const [artMode, setArtMode] = useState<"upload" | "external_url">("upload");
  const [artOs, setArtOs] = useState("windows");
  const [artArch, setArtArch] = useState("x64");
  const [artFormat, setArtFormat] = useState("exe");
  const [artRec, setArtRec] = useState(true);
  const [artFile, setArtFile] = useState<File | null>(null);
  const [artName, setArtName] = useState("");
  const [artUrl, setArtUrl] = useState("");
  const [artSize, setArtSize] = useState("");
  const [artSha, setArtSha] = useState("");
  const [submitting, setSubmitting] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      const list = await clientApi<ReleaseDto[]>("/api/admin/releases");
      setReleases(list);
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

  const visibleReleases = useMemo(() => {
    if (filterTab === "all") return releases;
    if (filterTab === "draft") return releases.filter((r) => r.status === "draft");
    return releases.filter((r) => r.channel === filterTab && r.status !== "draft");
  }, [releases, filterTab]);

  const createRelease = async (e: React.FormEvent) => {
    e.preventDefault();
    setSubmitting(true);
    try {
      await clientApi("/api/admin/releases", {
        method: "POST",
        body: JSON.stringify({
          version,
          channel,
          status,
          title,
          changelog_md: changelog,
          is_latest: isLatest,
        }),
      });
      setRelOpen(false);
      setVersion("");
      setTitle("");
      setChangelog("");
      setSnack({ open: true, msg: "新版本已创建并同步至更新日志时间轴。", severity: "success" });
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "创建失败",
        severity: "error",
      });
    } finally {
      setSubmitting(false);
    }
  };

  const addArtifact = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!targetReleaseId) return;
    setSubmitting(true);
    try {
      if (artMode === "upload") {
        if (!artFile) throw new Error("请先选择安装包文件");
        const fd = new FormData();
        fd.append("os", artOs);
        fd.append("arch", artArch);
        fd.append("package_format", artFormat);
        fd.append("is_recommended", String(artRec));
        fd.append("file", artFile);
        await clientApi(`/api/admin/releases/${targetReleaseId}/artifacts/upload`, {
          method: "POST",
          body: fd,
        });
        setSnack({ open: true, msg: "包体已上传并自动生成 SHA-256 校验值。", severity: "success" });
      } else {
        await clientApi(`/api/admin/releases/${targetReleaseId}/artifacts/link`, {
          method: "POST",
          body: JSON.stringify({
            os: artOs,
            arch: artArch,
            package_format: artFormat,
            file_name: artName || `PiLauncher-${artOs}-${artArch}.${artFormat}`,
            external_url: artUrl,
            file_size: Number(artSize) || 0,
            sha256: artSha,
            is_recommended: artRec,
          }),
        });
        setSnack({ open: true, msg: "外部下载链接已绑定到该版本。", severity: "success" });
      }
      setTargetReleaseId(null);
      setArtFile(null);
      setArtUrl("");
      setArtSha("");
      await load();
    } catch (err) {
      setSnack({
        open: true,
        msg: err instanceof Error ? err.message : "添加包体失败",
        severity: "error",
      });
    } finally {
      setSubmitting(false);
    }
  };

  const removeRelease = async (id: string) => {
    if (!confirm("确认删除该发布版本及其托管包体？")) return;
    await clientApi(`/api/admin/releases/${id}`, { method: "DELETE" });
    await load();
  };

  const removeArtifact = async (id: string) => {
    if (!confirm("确认删除该下载包体？")) return;
    await clientApi(`/api/admin/artifacts/${id}`, { method: "DELETE" });
    await load();
  };

  return (
    <AdminShell
      title="包体上传与发布管理"
      subtitle="按渠道管理官网下载包体、更新日志时间轴与客户端自动更新检查源"
      actions={
        <Button
          variant="contained"
          size="small"
          startIcon={<AddOutlinedIcon />}
          onClick={() => setRelOpen(true)}
        >
          新建发布版本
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
            value="stable"
            label={`Stable (${releases.filter((r) => r.channel === "stable" && r.status !== "draft").length})`}
          />
          <Tab
            value="beta"
            label={`Beta (${releases.filter((r) => r.channel === "beta" && r.status !== "draft").length})`}
          />
          <Tab
            value="alpha"
            label={`Alpha (${releases.filter((r) => r.channel === "alpha" && r.status !== "draft").length})`}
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
              当前分类暂无版本记录，点击右上角「新建发布版本」即可创建。
            </Typography>
          </CardContent>
        </Card>
      ) : (
        <Stack spacing={2.5}>
          {visibleReleases.map((rel) => (
            <Card key={rel.id}>
              <CardHeader
                title={
                  <Stack direction="row" spacing={1} useFlexGap sx={{ alignItems: "center", flexWrap: "wrap" }}>
                    <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                      {rel.title}
                    </Typography>
                    <Chip label={`v${rel.version}`} size="small" color="primary" />
                    <Chip label={rel.channel.toUpperCase()} size="small" variant="outlined" />
                    <Chip
                      label={rel.status}
                      size="small"
                      color={rel.status === "published" ? "success" : "warning"}
                      variant="outlined"
                    />
                    {rel.is_latest && <Chip label="LATEST" size="small" color="secondary" />}
                  </Stack>
                }
                subheader={`更新接口：/api/v1/releases/latest?channel=${rel.channel}`}
                subheaderTypographyProps={{ sx: { fontFamily: "monospace", fontSize: 12, mt: 0.5 } }}
                action={
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <Button
                      size="small"
                      variant="outlined"
                      startIcon={<CloudUploadOutlinedIcon />}
                      onClick={() => setTargetReleaseId(rel.id)}
                    >
                      添加包体 / 外链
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
                    暂无下载包体，点击右上角「添加包体 / 外链」上传安装包或绑定外部下载链接。
                  </Typography>
                </CardContent>
              ) : (
                <TableContainer>
                  <Table size="small">
                    <TableHead>
                      <TableRow>
                        <TableCell>平台 / 架构</TableCell>
                        <TableCell>文件名</TableCell>
                        <TableCell>托管模式</TableCell>
                        <TableCell>大小</TableCell>
                        <TableCell>下载量</TableCell>
                        <TableCell>SHA-256</TableCell>
                        <TableCell align="right">操作</TableCell>
                      </TableRow>
                    </TableHead>
                    <TableBody>
                      {rel.artifacts.map((art) => (
                        <TableRow key={art.id} hover>
                          <TableCell sx={{ whiteSpace: "nowrap" }}>
                            <Chip
                              size="small"
                              variant="outlined"
                              label={`${art.os}/${art.arch} · ${art.package_format}`}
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
                            {art.download_count}
                          </TableCell>
                          <TableCell sx={{ fontFamily: "monospace", fontSize: 11, maxWidth: 150 }}>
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
                            <Tooltip title="删除包体">
                              <IconButton
                                size="small"
                                color="error"
                                onClick={() => removeArtifact(art.id)}
                              >
                                <DeleteOutlineOutlinedIcon fontSize="small" />
                              </IconButton>
                            </Tooltip>
                          </TableCell>
                        </TableRow>
                      ))}
                    </TableBody>
                  </Table>
                </TableContainer>
              )}
            </Card>
          ))}
        </Stack>
      )}

      {/* New Release Dialog */}
      <Dialog open={relOpen} onClose={() => setRelOpen(false)} maxWidth="sm" fullWidth>
        <DialogTitle>新建发布版本</DialogTitle>
        <Box component="form" onSubmit={createRelease}>
          <DialogContent dividers>
            <Stack spacing={2.5}>
              <Grid container spacing={2}>
                <Grid size={{ xs: 6 }}>
                  <TextField
                    label="版本号 (SemVer)"
                    placeholder="0.2.0"
                    value={version}
                    onChange={(e) => setVersion(e.target.value)}
                    fullWidth
                    required
                  />
                </Grid>
                <Grid size={{ xs: 6 }}>
                  <TextField
                    select
                    label="发布渠道"
                    value={channel}
                    onChange={(e) => setChannel(e.target.value as "stable" | "beta" | "alpha")}
                    fullWidth
                  >
                    <MenuItem value="stable">stable</MenuItem>
                    <MenuItem value="beta">beta</MenuItem>
                    <MenuItem value="alpha">alpha</MenuItem>
                  </TextField>
                </Grid>
              </Grid>
              <TextField
                label="版本标题"
                placeholder="PiLauncher 0.2.0 正式版"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                fullWidth
                required
              />
              <TextField
                select
                label="发布状态"
                value={status}
                onChange={(e) => setStatus(e.target.value as "published" | "draft")}
                fullWidth
              >
                <MenuItem value="published">published（立即公开至官网与时间轴）</MenuItem>
                <MenuItem value="draft">draft（草稿，不公开）</MenuItem>
              </TextField>
              <TextField
                label="更新日志（每行一条，将渲染为时间轴要点）"
                multiline
                rows={4}
                value={changelog}
                onChange={(e) => setChangelog(e.target.value)}
                fullWidth
              />
              <FormControlLabel
                control={<Switch checked={isLatest} onChange={(e) => setIsLatest(e.target.checked)} />}
                label="设为该渠道最新推荐版本"
              />
            </Stack>
          </DialogContent>
          <DialogActions sx={{ px: 3, py: 2 }}>
            <Button onClick={() => setRelOpen(false)} color="inherit">
              取消
            </Button>
            <Button type="submit" variant="contained" disabled={submitting}>
              {submitting ? "创建中..." : "创建版本"}
            </Button>
          </DialogActions>
        </Box>
      </Dialog>

      {/* Add Artifact Dialog */}
      <Dialog
        open={Boolean(targetReleaseId)}
        onClose={() => setTargetReleaseId(null)}
        maxWidth="sm"
        fullWidth
      >
        <DialogTitle>添加下载包体</DialogTitle>
        <Box component="form" onSubmit={addArtifact}>
          <DialogContent dividers>
            <Stack spacing={2.5}>
              <Tabs
                value={artMode}
                onChange={(_, v: "upload" | "external_url") => setArtMode(v)}
                variant="fullWidth"
              >
                <Tab value="upload" label="直接上传包体" />
                <Tab value="external_url" label="绑定外部下载链接" />
              </Tabs>

              <Grid container spacing={2}>
                <Grid size={{ xs: 4 }}>
                  <TextField
                    select
                    label="系统 OS"
                    size="small"
                    value={artOs}
                    onChange={(e) => setArtOs(e.target.value)}
                    fullWidth
                  >
                    <MenuItem value="windows">windows</MenuItem>
                    <MenuItem value="linux">linux</MenuItem>
                    <MenuItem value="macos">macos</MenuItem>
                    <MenuItem value="android">android</MenuItem>
                  </TextField>
                </Grid>
                <Grid size={{ xs: 4 }}>
                  <TextField
                    select
                    label="CPU 架构"
                    size="small"
                    value={artArch}
                    onChange={(e) => setArtArch(e.target.value)}
                    fullWidth
                  >
                    <MenuItem value="x64">x64</MenuItem>
                    <MenuItem value="arm64">arm64</MenuItem>
                    <MenuItem value="universal">universal</MenuItem>
                  </TextField>
                </Grid>
                <Grid size={{ xs: 4 }}>
                  <TextField
                    label="包体格式"
                    size="small"
                    value={artFormat}
                    onChange={(e) => setArtFormat(e.target.value)}
                    fullWidth
                  />
                </Grid>
              </Grid>

              {artMode === "upload" ? (
                <Paper
                  component="label"
                  sx={{
                    p: 3,
                    textAlign: "center",
                    cursor: "pointer",
                    borderStyle: "dashed",
                    bgcolor: "#11141c",
                    display: "block",
                  }}
                >
                  <CloudUploadOutlinedIcon color="primary" sx={{ fontSize: 32, mb: 1 }} />
                  <Typography variant="body2">
                    {artFile
                      ? `已选文件：${artFile.name} (${formatBytes(artFile.size)})`
                      : "点击选择安装包文件上传"}
                  </Typography>
                  <Typography variant="caption" color="text.secondary">
                    服务端将原子落盘并自动计算 SHA-256 校验和
                  </Typography>
                  <input
                    type="file"
                    hidden
                    onChange={(e) => setArtFile(e.target.files?.[0] || null)}
                  />
                </Paper>
              ) : (
                <Stack spacing={2}>
                  <TextField
                    label="外部下载直链 URL"
                    size="small"
                    placeholder="https://github.com/.../PiLauncher.exe"
                    value={artUrl}
                    onChange={(e) => setArtUrl(e.target.value)}
                    fullWidth
                    required
                  />
                  <TextField
                    label="展示文件名"
                    size="small"
                    placeholder="PiLauncher-0.2.0-win64.exe"
                    value={artName}
                    onChange={(e) => setArtName(e.target.value)}
                    fullWidth
                    required
                  />
                  <Grid container spacing={2}>
                    <Grid size={{ xs: 6 }}>
                      <TextField
                        label="文件大小（字节，可选）"
                        size="small"
                        type="number"
                        value={artSize}
                        onChange={(e) => setArtSize(e.target.value)}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 6 }}>
                      <TextField
                        label="SHA-256 校验值（可选）"
                        size="small"
                        value={artSha}
                        onChange={(e) => setArtSha(e.target.value)}
                        fullWidth
                      />
                    </Grid>
                  </Grid>
                </Stack>
              )}

              <FormControlLabel
                control={<Switch checked={artRec} onChange={(e) => setArtRec(e.target.checked)} />}
                label="标记为该平台推荐下载包体"
              />
            </Stack>
          </DialogContent>
          <DialogActions sx={{ px: 3, py: 2 }}>
            <Button onClick={() => setTargetReleaseId(null)} color="inherit">
              取消
            </Button>
            <Button type="submit" variant="contained" disabled={submitting}>
              {submitting ? "处理中..." : "确认添加"}
            </Button>
          </DialogActions>
        </Box>
      </Dialog>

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
