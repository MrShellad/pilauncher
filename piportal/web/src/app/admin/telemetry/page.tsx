"use client";

import React, { useEffect, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  CardHeader,
  CircularProgress,
  Divider,
  Grid,
  LinearProgress,
  Snackbar,
  Stack,
  Typography,
} from "@mui/material";
import PlayArrowOutlinedIcon from "@mui/icons-material/PlayArrowOutlined";
import RefreshOutlinedIcon from "@mui/icons-material/RefreshOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { clientApi } from "@/lib/api";
import type { DistributionItem, TelemetryOverview } from "@/lib/types";

function DistCard({
  title,
  items,
  color = "primary",
}: {
  title: string;
  items: DistributionItem[];
  color?: "primary" | "info" | "secondary";
}) {
  return (
    <Card sx={{ height: "100%" }}>
      <CardHeader title={title} titleTypographyProps={{ variant: "subtitle1" }} />
      <Divider />
      <CardContent>
        {items.length === 0 ? (
          <Typography variant="body2" color="text.secondary">
            暂无数据
          </Typography>
        ) : (
          <Stack spacing={2}>
            {items.map((item) => (
              <Box key={item.label}>
                <Stack direction="row" sx={{ justifyContent: "space-between", mb: 0.75 }}>
                  <Typography variant="body2">{item.label}</Typography>
                  <Typography variant="caption" color="text.secondary" sx={{ fontFamily: "monospace" }}>
                    {item.count} ({item.percent.toFixed(1)}%)
                  </Typography>
                </Stack>
                <LinearProgress
                  variant="determinate"
                  color={color}
                  value={item.percent}
                  sx={{ height: 8, borderRadius: 1, bgcolor: "#262b36" }}
                />
              </Box>
            ))}
          </Stack>
        )}
      </CardContent>
    </Card>
  );
}

export default function AdminTelemetryPage() {
  const [data, setData] = useState<TelemetryOverview | null>(null);
  const [loading, setLoading] = useState(true);
  const [snack, setSnack] = useState({ open: false, msg: "" });

  const load = async () => {
    setLoading(true);
    try {
      const res = await clientApi<TelemetryOverview>("/api/admin/telemetry");
      setData(res);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const simulateClientActivation = async () => {
    const samples = [
      { os: "windows", arch: "x64", form: "desktop", ver: "0.1.0-alpha.1" },
      { os: "linux", arch: "x64", form: "steam_deck", ver: "0.1.0-alpha.1" },
      { os: "macos", arch: "arm64", form: "desktop", ver: "0.1.0-alpha.1" },
      { os: "android", arch: "arm64", form: "mobile_landscape", ver: "0.1.0-alpha.1" },
    ];
    const picked = samples[Math.floor(Math.random() * samples.length)];
    const installId = `sim-${picked.os}-${Math.random().toString(36).slice(2, 10)}`;
    await clientApi("/api/v1/telemetry/activate", {
      method: "POST",
      body: JSON.stringify({
        install_id: installId,
        app_version: picked.ver,
        channel: "alpha",
        os: picked.os,
        arch: picked.arch,
        device_form_factor: picked.form,
        locale: "zh-CN",
      }),
    });
    setSnack({
      open: true,
      msg: `已模拟上报 1 台匿名客户端激活（${picked.os}/${picked.arch} · ${picked.form}）`,
    });
    await load();
  };

  return (
    <AdminShell
      title="启动器激活与活跃度统计"
      subtitle="基于匿名随机 install_id 幂等去重统计累计激活量、DAU / WAU / MAU、版本升级率与 Steam Deck 占比"
      actions={
        <>
          <Button
            variant="contained"
            color="warning"
            size="small"
            startIcon={<PlayArrowOutlinedIcon />}
            onClick={simulateClientActivation}
          >
            模拟激活上报
          </Button>
          <Button
            variant="outlined"
            color="inherit"
            size="small"
            startIcon={<RefreshOutlinedIcon />}
            onClick={load}
            disabled={loading}
          >
            刷新
          </Button>
        </>
      }
    >
      {!data ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : (
        <Stack spacing={3}>
          <Grid container spacing={2}>
            {[
              { label: "累计激活总量", value: data.total_activations, color: "#6cc349" },
              { label: "今日新增激活", value: data.today_activations, color: "#f3f4f6" },
              { label: "日活 (DAU)", value: data.dau, color: "#60a5fa" },
              { label: "月活 (MAU)", value: data.mau, color: "#fbbf24" },
              { label: "Steam Deck 设备", value: data.steam_deck_count, color: "#a78bfa" },
            ].map((k) => (
              <Grid key={k.label} size={{ xs: 6, md: 4, lg: 2.4 }}>
                <Card>
                  <CardContent>
                    <Typography variant="caption" color="text.secondary">
                      {k.label}
                    </Typography>
                    <Typography
                      variant="h4"
                      sx={{ fontFamily: "monospace", color: k.color, fontWeight: 700, mt: 0.75 }}
                    >
                      {k.value.toLocaleString()}
                    </Typography>
                  </CardContent>
                </Card>
              </Grid>
            ))}
          </Grid>

          <Grid container spacing={2.5}>
            <Grid size={{ xs: 12, md: 4 }}>
              <DistCard title="操作系统分布" items={data.os_distribution} color="primary" />
            </Grid>
            <Grid size={{ xs: 12, md: 4 }}>
              <DistCard title="启动器版本占比" items={data.version_distribution} color="info" />
            </Grid>
            <Grid size={{ xs: 12, md: 4 }}>
              <DistCard title="设备形态占比" items={data.form_factor_distribution} color="secondary" />
            </Grid>
          </Grid>
        </Stack>
      )}

      <Snackbar
        open={snack.open}
        autoHideDuration={3500}
        onClose={() => setSnack((s) => ({ ...s, open: false }))}
        anchorOrigin={{ vertical: "bottom", horizontal: "right" }}
      >
        <Alert
          severity="success"
          variant="filled"
          onClose={() => setSnack((s) => ({ ...s, open: false }))}
        >
          {snack.msg}
        </Alert>
      </Snackbar>
    </AdminShell>
  );
}
