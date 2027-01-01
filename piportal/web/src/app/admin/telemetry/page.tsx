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
  Snackbar,
  Stack,
  ToggleButton,
  ToggleButtonGroup,
  Typography,
} from "@mui/material";
import PlayArrowOutlinedIcon from "@mui/icons-material/PlayArrowOutlined";
import RefreshOutlinedIcon from "@mui/icons-material/RefreshOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import {
  DonutShareChart,
  HorizontalBarRankChart,
  MultiMetricAreaChart,
  ReleaseDownloadsBarChart,
} from "@/components/admin/AnalyticsCharts";
import { clientApi } from "@/lib/api";
import type { ComprehensiveAnalyticsDto } from "@/lib/types";

export default function AdminTelemetryPage() {
  const [days, setDays] = useState(30);
  const [data, setData] = useState<ComprehensiveAnalyticsDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [snack, setSnack] = useState({ open: false, msg: "" });

  const load = async (windowDays = days) => {
    setLoading(true);
    try {
      const res = await clientApi<ComprehensiveAnalyticsDto>(
        `/api/admin/analytics/summary?days=${windowDays}`
      );
      setData(res);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load(days);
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
    await load(days);
  };

  return (
    <AdminShell
      title="各平台下载与激活量深度分析"
      subtitle="可视化对比各平台下载量、启动器激活趋势、DAU/WAU/MAU 活跃留存与下载转化率"
      actions={
        <>
          <ToggleButtonGroup
            size="small"
            exclusive
            value={days}
            onChange={(_, v: number | null) => {
              if (!v) return;
              setDays(v);
              load(v);
            }}
          >
            <ToggleButton value={7}>7 天</ToggleButton>
            <ToggleButton value={14}>14 天</ToggleButton>
            <ToggleButton value={30}>30 天</ToggleButton>
            <ToggleButton value={90}>90 天</ToggleButton>
          </ToggleButtonGroup>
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
            onClick={() => load(days)}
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
              { label: "累计包体下载", value: data.total_downloads.toLocaleString(), color: "#fbbf24" },
              { label: "累计激活总量", value: data.total_activations.toLocaleString(), color: "#6cc349" },
              { label: "下载→激活转化", value: `${data.activation_conversion_percent}%`, color: "#34d399" },
              { label: "日活 / 月活", value: `${data.dau} / ${data.mau}`, color: "#60a5fa" },
              { label: "Steam Deck 激活", value: data.steam_deck_count.toLocaleString(), color: "#a78bfa" },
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
                      {k.value}
                    </Typography>
                  </CardContent>
                </Card>
              </Grid>
            ))}
          </Grid>

          <Card>
            <CardHeader title={`近 ${data.window_days} 天下载 / 激活 / DAU / 硬件调查 / 反馈全指标趋势`} />
            <Divider />
            <CardContent>
              <MultiMetricAreaChart
                data={data.timeline}
                height={320}
                series={["downloads", "activations", "dau", "hardware_submissions", "feedbacks"]}
              />
            </CardContent>
          </Card>

          <Grid container spacing={2.5}>
            <Grid size={{ xs: 12, md: 4 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="各平台下载量占比 (OS)" titleTypographyProps={{ variant: "subtitle2" }} />
                <Divider />
                <CardContent>
                  <DonutShareChart items={data.downloads_by_os} height={210} />
                </CardContent>
              </Card>
            </Grid>
            <Grid size={{ xs: 12, md: 4 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="各架构下载量占比 (Arch)" titleTypographyProps={{ variant: "subtitle2" }} />
                <Divider />
                <CardContent>
                  <DonutShareChart items={data.downloads_by_arch} height={210} />
                </CardContent>
              </Card>
            </Grid>
            <Grid size={{ xs: 12, md: 4 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="激活设备形态占比" titleTypographyProps={{ variant: "subtitle2" }} />
                <Divider />
                <CardContent>
                  <DonutShareChart items={data.activations_by_form_factor} height={210} />
                </CardContent>
              </Card>
            </Grid>
          </Grid>

          <Grid container spacing={2.5}>
            <Grid size={{ xs: 12, lg: 6 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="各版本累计下载对比" titleTypographyProps={{ variant: "subtitle2" }} />
                <Divider />
                <CardContent>
                  <ReleaseDownloadsBarChart items={data.downloads_by_release} height={250} />
                </CardContent>
              </Card>
            </Grid>
            <Grid size={{ xs: 12, lg: 6 }}>
              <Card sx={{ height: "100%" }}>
                <CardHeader title="启动器激活版本分布" titleTypographyProps={{ variant: "subtitle2" }} />
                <Divider />
                <CardContent>
                  <HorizontalBarRankChart items={data.activations_by_version} color="#52a535" height={250} />
                </CardContent>
              </Card>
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
