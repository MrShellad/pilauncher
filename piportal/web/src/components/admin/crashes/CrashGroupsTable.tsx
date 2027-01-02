"use client";

import React from "react";
import {
  Button,
  Card,
  CardContent,
  CardHeader,
  Chip,
  Divider,
  IconButton,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tooltip,
  Typography,
} from "@mui/material";
import CheckCircleOutlineOutlinedIcon from "@mui/icons-material/CheckCircleOutlineOutlined";
import { PlatformIcon } from "@/components/PlatformIcon";
import type { CrashGroupSummaryDto } from "@/lib/types";

export const CRASH_TYPE_LABELS: Record<string, string> = {
  game_crash: "游戏崩溃",
  launcher_panic: "启动器 Panic",
  jvm_crash: "JVM 闪退",
  mod_conflict: "Mod 冲突",
  other: "其他异常",
};

export const CRASH_STATUS_LABELS: Record<
  string,
  { label: string; color: "error" | "warning" | "success" | "default" }
> = {
  open: { label: "待排查", color: "error" },
  investigating: { label: "排查中", color: "warning" },
  fixed: { label: "已修复", color: "success" },
  ignored: { label: "已忽略", color: "default" },
};

export function formatCrashTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

interface CrashGroupsTableProps {
  groups: CrashGroupSummaryDto[];
  onDrillDown: (fingerprint: string) => void;
  onMarkFixed: (sampleId: string, fingerprint: string) => void;
}

export function CrashGroupsTable({
  groups,
  onDrillDown,
  onMarkFixed,
}: CrashGroupsTableProps) {
  return (
    <Card>
      <CardHeader
        title="高频崩溃聚合榜（按 Fingerprint 自动去重归并）"
        subheader="点击指纹可下钻查看明细，或一键将同指纹全部历史崩溃标记为已修复"
      />
      <Divider />
      {groups.length === 0 ? (
        <CardContent sx={{ py: 6, textAlign: "center" }}>
          <Typography variant="body2" color="text.secondary">
            暂无崩溃记录，可点击右上角「模拟崩溃上报」体验自动脱敏与指纹聚合。
          </Typography>
        </CardContent>
      ) : (
        <TableContainer>
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell>指纹 / 崩溃标题</TableCell>
                <TableCell>类型 / 退出码</TableCell>
                <TableCell>状态</TableCell>
                <TableCell>频次 / 影响设备</TableCell>
                <TableCell>主平台 / Loader</TableCell>
                <TableCell>最近发生</TableCell>
                <TableCell align="right">操作</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {groups.map((g) => {
                const st = CRASH_STATUS_LABELS[g.status] || {
                  label: g.status,
                  color: "default" as const,
                };
                return (
                  <TableRow key={g.fingerprint} hover>
                    <TableCell>
                      <Typography variant="body2" sx={{ fontWeight: 600 }}>
                        {g.title}
                      </Typography>
                      <Typography
                        variant="caption"
                        color="text.secondary"
                        sx={{ fontFamily: "monospace" }}
                      >
                        FP: {g.fingerprint}
                        {g.exception_class ? ` · ${g.exception_class}` : ""}
                      </Typography>
                    </TableCell>
                    <TableCell sx={{ whiteSpace: "nowrap" }}>
                      <Chip
                        size="small"
                        label={CRASH_TYPE_LABELS[g.crash_type] || g.crash_type}
                        variant="outlined"
                      />
                      {g.exit_code !== null && g.exit_code !== undefined && (
                        <Typography
                          variant="caption"
                          color="text.secondary"
                          sx={{ display: "block", fontFamily: "monospace", mt: 0.25 }}
                        >
                          exit={g.exit_code}
                        </Typography>
                      )}
                    </TableCell>
                    <TableCell>
                      <Chip size="small" label={st.label} color={st.color} variant="outlined" />
                    </TableCell>
                    <TableCell sx={{ fontFamily: "monospace", whiteSpace: "nowrap" }}>
                      <Typography variant="body2" sx={{ fontWeight: 700, color: "#ef4444" }}>
                        {g.occurrences} 次
                      </Typography>
                      <Typography variant="caption" color="text.secondary">
                        {g.affected_installs} 台设备
                      </Typography>
                    </TableCell>
                    <TableCell sx={{ whiteSpace: "nowrap" }}>
                      <Stack direction="row" spacing={0.75} sx={{ alignItems: "center" }}>
                        <PlatformIcon os={g.top_os} size={15} />
                        <Typography variant="caption">{g.top_os}</Typography>
                        <Chip size="small" label={g.top_loader} variant="outlined" />
                      </Stack>
                    </TableCell>
                    <TableCell sx={{ fontFamily: "monospace", fontSize: 12, whiteSpace: "nowrap" }}>
                      {formatCrashTime(g.latest_seen_at)}
                    </TableCell>
                    <TableCell align="right" sx={{ whiteSpace: "nowrap" }}>
                      <Button
                        size="small"
                        variant="outlined"
                        onClick={() => onDrillDown(g.fingerprint)}
                        sx={{ mr: 1 }}
                      >
                        看明细
                      </Button>
                      {g.status !== "fixed" && (
                        <Tooltip title="将该指纹下全部崩溃标为已修复">
                          <IconButton
                            size="small"
                            color="success"
                            onClick={() => onMarkFixed(g.sample_id, g.fingerprint)}
                          >
                            <CheckCircleOutlineOutlinedIcon fontSize="small" />
                          </IconButton>
                        </Tooltip>
                      )}
                    </TableCell>
                  </TableRow>
                );
              })}
            </TableBody>
          </Table>
        </TableContainer>
      )}
    </Card>
  );
}
