"use client";

import React, { useEffect, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Chip,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  FormControlLabel,
  Grid,
  IconButton,
  MenuItem,
  Paper,
  Stack,
  Switch,
  TextField,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import NetworkCheckOutlinedIcon from "@mui/icons-material/NetworkCheckOutlined";
import { clientApi } from "@/lib/api";
import type { ArtifactMirrorDto, MirrorProbeResultDto, ReleaseArtifactDto } from "@/lib/types";
import { REGION_OPTIONS } from "./helpers";

interface ArtifactMirrorsDialogProps {
  target: ReleaseArtifactDto | null;
  onClose: () => void;
  onSaved: (msg: string) => void;
  onNotify: (msg: string, severity: "success" | "error" | "info") => void;
}

export function ArtifactMirrorsDialog({
  target,
  onClose,
  onSaved,
  onNotify,
}: ArtifactMirrorsDialogProps) {
  const [mirrorList, setMirrorList] = useState<ArtifactMirrorDto[]>([]);
  const [newLabel, setNewLabel] = useState("");
  const [newRegion, setNewRegion] = useState("cn");
  const [newUrl, setNewUrl] = useState("");
  const [newPriority, setNewPriority] = useState("10");
  const [saving, setSaving] = useState(false);
  const [probing, setProbing] = useState(false);
  const [probeResults, setProbeResults] = useState<MirrorProbeResultDto[]>([]);

  useEffect(() => {
    if (!target) return;
    setMirrorList(target.mirrors ? target.mirrors.map((m) => ({ ...m })) : []);
    setNewLabel("");
    setNewRegion("cn");
    setNewUrl("");
    setNewPriority(String(((target.mirrors?.length || 0) + 1) * 10));
    setProbeResults([]);
  }, [target]);

  const addMirrorRow = () => {
    const label = newLabel.trim();
    const url = newUrl.trim();
    if (!label || !url) {
      onNotify("请填写镜像名称与下载链接 URL", "error");
      return;
    }
    if (!url.startsWith("http://") && !url.startsWith("https://")) {
      onNotify("镜像 URL 必须以 http:// 或 https:// 开头", "error");
      return;
    }
    setMirrorList((prev) =>
      [
        ...prev,
        {
          id: `m-${Math.random().toString(36).slice(2, 10)}`,
          label,
          region: newRegion,
          url,
          priority: Number(newPriority) || 10,
          enabled: true,
        },
      ].sort((a, b) => a.priority - b.priority)
    );
    setNewLabel("");
    setNewUrl("");
    setNewPriority(String((mirrorList.length + 2) * 10));
  };

  const saveMirrors = async () => {
    if (!target) return;
    setSaving(true);
    try {
      const updated = await clientApi<ArtifactMirrorDto[]>(
        `/api/admin/artifacts/${target.id}/mirrors`,
        {
          method: "PUT",
          body: JSON.stringify({ mirrors: mirrorList }),
        }
      );
      setMirrorList(updated);
      onSaved(`镜像源配置已保存（共 ${updated.length} 个）。`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "保存镜像源失败", "error");
    } finally {
      setSaving(false);
    }
  };

  const probeMirrors = async () => {
    if (!target) return;
    setProbing(true);
    try {
      const res = await clientApi<MirrorProbeResultDto[]>(
        `/api/admin/artifacts/${target.id}/mirrors/probe`,
        { method: "POST" }
      );
      setProbeResults(res);
      if (res.length === 0) {
        onNotify("当前包体暂无已保存的外部或镜像链接可供测活。", "info");
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "镜像测活失败", "error");
    } finally {
      setProbing(false);
    }
  };

  const primaryProbe = probeResults.find((p) => p.id === "primary");

  return (
    <Dialog open={Boolean(target)} onClose={onClose} maxWidth="md" fullWidth>
      <DialogTitle>
        <Stack
          direction="row"
          spacing={1.5}
          sx={{ alignItems: "center", justifyContent: "space-between" }}
        >
          <Box>
            <Typography variant="h6" sx={{ fontWeight: 600 }}>
              多镜像源配置与连通性测活
            </Typography>
            <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
              {target?.file_name} · 镜像下载路径 /dl/{target?.id}?mirror=&lt;id&gt;
            </Typography>
          </Box>
          <Button
            size="small"
            variant="outlined"
            color="info"
            startIcon={<NetworkCheckOutlinedIcon />}
            disabled={probing}
            onClick={probeMirrors}
          >
            {probing ? "测活中..." : "一键测活已保存镜像"}
          </Button>
        </Stack>
      </DialogTitle>
      <DialogContent dividers>
        <Stack spacing={2.5}>
          <Paper variant="outlined" sx={{ p: 2, bgcolor: "rgba(255,255,255,0.02)" }}>
            <Typography variant="subtitle2" sx={{ mb: 1.5, fontWeight: 600 }}>
              新增下载镜像节点
            </Typography>
            <Grid container spacing={1.5} sx={{ alignItems: "center" }}>
              <Grid size={{ xs: 12, sm: 3 }}>
                <TextField
                  size="small"
                  label="镜像名称"
                  placeholder="国内高速节点"
                  value={newLabel}
                  onChange={(e) => setNewLabel(e.target.value)}
                  fullWidth
                />
              </Grid>
              <Grid size={{ xs: 6, sm: 2.5 }}>
                <TextField
                  select
                  size="small"
                  label="区域"
                  value={newRegion}
                  onChange={(e) => setNewRegion(e.target.value)}
                  fullWidth
                >
                  {REGION_OPTIONS.map((opt) => (
                    <MenuItem key={opt.value} value={opt.value}>
                      {opt.label}
                    </MenuItem>
                  ))}
                </TextField>
              </Grid>
              <Grid size={{ xs: 6, sm: 1.5 }}>
                <TextField
                  size="small"
                  label="优先级"
                  type="number"
                  value={newPriority}
                  onChange={(e) => setNewPriority(e.target.value)}
                  fullWidth
                />
              </Grid>
              <Grid size={{ xs: 12, sm: 3.5 }}>
                <TextField
                  size="small"
                  label="镜像下载直链 URL"
                  placeholder="https://cdn.example.org/..."
                  value={newUrl}
                  onChange={(e) => setNewUrl(e.target.value)}
                  fullWidth
                />
              </Grid>
              <Grid size={{ xs: 12, sm: 1.5 }}>
                <Button variant="outlined" fullWidth onClick={addMirrorRow} startIcon={<AddOutlinedIcon />}>
                  添加
                </Button>
              </Grid>
            </Grid>
          </Paper>

          {mirrorList.length === 0 ? (
            <Alert severity="info">
              尚未配置备用镜像源。配置后，官网下载中心将展示多线路下载按钮，并统一归集下载计数。
            </Alert>
          ) : (
            <Stack spacing={1.25}>
              {mirrorList.map((m, idx) => {
                const probe = probeResults.find((p) => p.id === m.id);
                return (
                  <Paper key={m.id} variant="outlined" sx={{ p: 1.5 }}>
                    <Stack
                      direction={{ xs: "column", sm: "row" }}
                      spacing={1.5}
                      sx={{ alignItems: { sm: "center" }, justifyContent: "space-between" }}
                    >
                      <Box sx={{ minWidth: 0, flex: 1 }}>
                        <Stack
                          direction="row"
                          spacing={1}
                          useFlexGap
                          sx={{ alignItems: "center", flexWrap: "wrap" }}
                        >
                          <Typography variant="body2" sx={{ fontWeight: 600 }}>
                            {m.label}
                          </Typography>
                          <Chip size="small" label={m.region.toUpperCase()} variant="outlined" />
                          <Chip size="small" label={`P${m.priority}`} variant="outlined" />
                          {probe && (
                            <Chip
                              size="small"
                              color={probe.reachable ? "success" : "error"}
                              label={
                                probe.reachable
                                  ? `${probe.latency_ms ?? 0}ms · ${probe.message}`
                                  : probe.message
                              }
                            />
                          )}
                        </Stack>
                        <Typography
                          variant="caption"
                          color="text.secondary"
                          noWrap
                          sx={{ fontFamily: "monospace", display: "block", mt: 0.5 }}
                        >
                          {m.url}
                        </Typography>
                      </Box>
                      <Stack direction="row" spacing={1} sx={{ alignItems: "center", flexShrink: 0 }}>
                        <FormControlLabel
                          control={
                            <Switch
                              size="small"
                              checked={m.enabled}
                              onChange={(e) =>
                                setMirrorList((prev) =>
                                  prev.map((item, i) =>
                                    i === idx ? { ...item, enabled: e.target.checked } : item
                                  )
                                )
                              }
                            />
                          }
                          label={m.enabled ? "启用" : "停用"}
                        />
                        <IconButton
                          size="small"
                          color="error"
                          onClick={() => setMirrorList((prev) => prev.filter((_, i) => i !== idx))}
                        >
                          <DeleteOutlineOutlinedIcon fontSize="small" />
                        </IconButton>
                      </Stack>
                    </Stack>
                  </Paper>
                );
              })}
            </Stack>
          )}

          {primaryProbe && (
            <Alert severity={primaryProbe.reachable ? "success" : "error"}>
              主外部链接探测：
              {primaryProbe.reachable
                ? `${primaryProbe.latency_ms}ms · ${primaryProbe.message}`
                : primaryProbe.message}
            </Alert>
          )}
        </Stack>
      </DialogContent>
      <DialogActions sx={{ px: 3, py: 2 }}>
        <Button onClick={onClose} color="inherit">
          关闭
        </Button>
        <Button variant="contained" disabled={saving} onClick={saveMirrors}>
          {saving ? "保存中..." : "保存镜像配置"}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
