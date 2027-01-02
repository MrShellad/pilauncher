"use client";

import React, { useEffect, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Stack,
  TextField,
} from "@mui/material";
import BlockOutlinedIcon from "@mui/icons-material/BlockOutlined";
import { clientApi } from "@/lib/api";
import type { ReleaseDto } from "@/lib/types";

interface YankReleaseDialogProps {
  target: ReleaseDto | null;
  onClose: () => void;
  onSuccess: (msg: string) => void;
  onError: (msg: string) => void;
}

export function YankReleaseDialog({
  target,
  onClose,
  onSuccess,
  onError,
}: YankReleaseDialogProps) {
  const [reason, setReason] = useState("");
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    if (target) setReason("");
  }, [target]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!target) return;
    setSubmitting(true);
    try {
      await clientApi<ReleaseDto>(`/api/admin/releases/${target.id}/yank`, {
        method: "POST",
        body: JSON.stringify({ reason: reason.trim() }),
      });
      onSuccess(`已紧急撤回版本 v${target.version}，下载链接已即时阻断。`);
      onClose();
    } catch (err) {
      onError(err instanceof Error ? err.message : "撤回失败");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <Dialog
      open={Boolean(target)}
      onClose={() => {
        if (!submitting) onClose();
      }}
      maxWidth="xs"
      fullWidth
    >
      <DialogTitle>紧急撤回版本 v{target?.version}</DialogTitle>
      <Box component="form" onSubmit={handleSubmit}>
        <DialogContent dividers>
          <Stack spacing={2}>
            <Alert severity="error">
              撤回后该版本将立刻从官网下载中心、更新时间轴和自动更新源中隐藏，并阻断其所有包体下载链接；若当前为
              LATEST，系统会自动回退到该渠道上一个稳定版本。
            </Alert>
            <TextField
              label="撤回原因（将记录至审计日志）"
              size="small"
              multiline
              rows={3}
              placeholder="例如：发现 Windows 11 启动器闪退，紧急回退"
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              fullWidth
              required
            />
          </Stack>
        </DialogContent>
        <DialogActions sx={{ px: 3, py: 2 }}>
          <Button onClick={onClose} color="inherit" disabled={submitting}>
            取消
          </Button>
          <Button
            type="submit"
            variant="contained"
            color="error"
            startIcon={<BlockOutlinedIcon />}
            disabled={submitting}
          >
            {submitting ? "撤回中..." : "确认紧急撤回"}
          </Button>
        </DialogActions>
      </Box>
    </Dialog>
  );
}
