"use client";

import React, { useEffect, useState } from "react";
import {
  Box,
  Button,
  Chip,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  FormControlLabel,
  Grid,
  MenuItem,
  Paper,
  Stack,
  Switch,
  TextField,
  Typography,
} from "@mui/material";
import BugReportOutlinedIcon from "@mui/icons-material/BugReportOutlined";
import { clientApi } from "@/lib/api";
import type { CrashReportDto } from "@/lib/types";

interface CrashDetailDialogProps {
  item: CrashReportDto | null;
  onClose: () => void;
  onSaved: (msg: string) => void;
  onError: (msg: string) => void;
}

export function CrashDetailDialog({
  item,
  onClose,
  onSaved,
  onError,
}: CrashDetailDialogProps) {
  const [editStatus, setEditStatus] = useState("open");
  const [editNote, setEditNote] = useState("");
  const [applyToFp, setApplyToFp] = useState(true);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!item) return;
    setEditStatus(item.status);
    setEditNote(item.admin_note || "");
    setApplyToFp(true);
  }, [item]);

  const handleSave = async () => {
    if (!item) return;
    setSaving(true);
    try {
      await clientApi(`/api/admin/crashes/${item.id}`, {
        method: "PUT",
        body: JSON.stringify({
          status: editStatus,
          admin_note: editNote,
          apply_to_fingerprint: applyToFp,
        }),
      });
      onSaved(applyToFp ? "已批量更新该崩溃指纹下的全部记录。" : "已更新该条崩溃记录。");
      onClose();
    } catch (e) {
      onError(e instanceof Error ? e.message : "更新失败");
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={Boolean(item)} onClose={onClose} maxWidth="md" fullWidth>
      <DialogTitle>
        <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
          <BugReportOutlinedIcon color="error" />
          <span>崩溃详情与脱敏堆栈</span>
        </Stack>
      </DialogTitle>
      <DialogContent dividers>
        {item && (
          <Stack spacing={2.5}>
            <Box>
              <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                {item.title}
              </Typography>
              <Stack direction="row" spacing={1} useFlexGap sx={{ flexWrap: "wrap", mt: 1 }}>
                <Chip size="small" label={`FP: ${item.fingerprint}`} variant="outlined" />
                <Chip
                  size="small"
                  label={`OS: ${item.os || "-"} / ${item.arch || "-"}`}
                  variant="outlined"
                />
                <Chip size="small" label={`App: v${item.app_version || "-"}`} variant="outlined" />
                <Chip size="small" label={`Loader: ${item.loader_type || "-"}`} variant="outlined" />
                <Chip size="small" label={`MC: ${item.mc_version || "-"}`} variant="outlined" />
                <Chip size="small" label={`Java: ${item.java_major || "-"}`} variant="outlined" />
                {item.gpu_vendor && (
                  <Chip
                    size="small"
                    label={`GPU: ${item.gpu_vendor} ${item.gpu_driver || ""}`}
                    variant="outlined"
                  />
                )}
              </Stack>
            </Box>

            <Paper variant="outlined" sx={{ p: 2, bgcolor: "#0d1017", overflowX: "auto" }}>
              <Typography
                component="pre"
                variant="caption"
                sx={{
                  fontFamily: "monospace",
                  color: "#f87171",
                  m: 0,
                  whiteSpace: "pre-wrap",
                  lineHeight: 1.6,
                }}
              >
                {item.stack_summary}
              </Typography>
            </Paper>

            <Grid container spacing={2}>
              <Grid size={{ xs: 12, sm: 4 }}>
                <TextField
                  select
                  size="small"
                  label="处理状态"
                  value={editStatus}
                  onChange={(e) => setEditStatus(e.target.value)}
                  fullWidth
                >
                  <MenuItem value="open">待排查 (open)</MenuItem>
                  <MenuItem value="investigating">排查中 (investigating)</MenuItem>
                  <MenuItem value="fixed">已修复 (fixed)</MenuItem>
                  <MenuItem value="ignored">已忽略 (ignored)</MenuItem>
                </TextField>
              </Grid>
              <Grid size={{ xs: 12, sm: 8 }}>
                <TextField
                  size="small"
                  label="排查备注 / 修复版本号"
                  placeholder="例如：已在 v0.2.1 升级 LWJGL 解决"
                  value={editNote}
                  onChange={(e) => setEditNote(e.target.value)}
                  fullWidth
                />
              </Grid>
            </Grid>

            <FormControlLabel
              control={<Switch checked={applyToFp} onChange={(e) => setApplyToFp(e.target.checked)} />}
              label={`批量同步状态到相同指纹 (${item.fingerprint}) 的全部历史记录`}
            />
          </Stack>
        )}
      </DialogContent>
      <DialogActions sx={{ px: 3, py: 2 }}>
        <Button onClick={onClose} color="inherit">
          关闭
        </Button>
        <Button variant="contained" disabled={saving} onClick={handleSave}>
          {saving ? "保存中..." : "保存处理状态"}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
