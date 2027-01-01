"use client";

import React, { useEffect, useState } from "react";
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
  MenuItem,
  Paper,
  Snackbar,
  Stack,
  Switch,
  Tab,
  Tabs,
  TextField,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import DownloadOutlinedIcon from "@mui/icons-material/DownloadOutlined";
import PlayArrowOutlinedIcon from "@mui/icons-material/PlayArrowOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { DonutShareChart, HorizontalBarRankChart } from "@/components/admin/AnalyticsCharts";
import { PlatformIcon } from "@/components/PlatformIcon";
import { clientApi } from "@/lib/api";
import type { DistributionItem, HardwareReportDto, SurveyCampaignDto } from "@/lib/types";

function HwCard({
  title,
  items,
  chart = "bar",
  barColor = "#52a535",
}: {
  title: string;
  items: DistributionItem[];
  chart?: "donut" | "bar";
  barColor?: string;
}) {
  return (
    <Card sx={{ height: "100%" }}>
      <CardHeader title={title} titleTypographyProps={{ variant: "subtitle2" }} />
      <Divider />
      <CardContent>
        {chart === "donut" ? (
          <DonutShareChart items={items} height={210} emptyText="暂无回收样本" />
        ) : (
          <HorizontalBarRankChart items={items} color={barColor} height={220} emptyText="暂无回收样本" />
        )}
      </CardContent>
    </Card>
  );
}

export default function AdminHardwarePage() {
  const [activeTab, setActiveTab] = useState<"analytics" | "campaigns">("analytics");
  const [campaigns, setCampaigns] = useState<SurveyCampaignDto[]>([]);
  const [selectedCampaign, setSelectedCampaign] = useState<string>("");
  const [osFilter, setOsFilter] = useState<string>("");
  const [report, setReport] = useState<HardwareReportDto | null>(null);
  const [snack, setSnack] = useState({ open: false, msg: "" });

  const [createOpen, setCreateOpen] = useState(false);
  const [slug, setSlug] = useState("");
  const [title, setTitle] = useState("");
  const [desc, setDesc] = useState("");
  const [sampleRate, setSampleRate] = useState("100");
  const [cooldown, setCooldown] = useState("90");

  const load = async (cid = selectedCampaign, os = osFilter) => {
    const qs = new URLSearchParams();
    if (cid) qs.set("campaign_id", cid);
    if (os) qs.set("os", os);
    const [cList, rep] = await Promise.all([
      clientApi<SurveyCampaignDto[]>("/api/admin/hardware/campaigns"),
      clientApi<HardwareReportDto>(`/api/admin/hardware/report?${qs.toString()}`),
    ]);
    setCampaigns(cList);
    setReport(rep);
  };

  useEffect(() => {
    load();
  }, []);

  const createCampaign = async (e: React.FormEvent) => {
    e.preventDefault();
    await clientApi("/api/admin/hardware/campaigns", {
      method: "POST",
      body: JSON.stringify({
        slug,
        title,
        description: desc,
        active: true,
        sample_rate_percent: Number(sampleRate) || 100,
        cooldown_days: Number(cooldown) || 90,
      }),
    });
    setCreateOpen(false);
    setSlug("");
    setTitle("");
    setDesc("");
    setSnack({ open: true, msg: "新硬件调查活动已创建并启用。" });
    await load();
  };

  const toggleCampaign = async (c: SurveyCampaignDto) => {
    await clientApi(`/api/admin/hardware/campaigns/${c.id}`, {
      method: "PUT",
      body: JSON.stringify({
        slug: c.slug,
        title: c.title,
        description: c.description,
        active: !c.active,
        sample_rate_percent: c.sample_rate_percent,
        cooldown_days: c.cooldown_days,
        ends_at: c.ends_at,
      }),
    });
    await load();
  };

  const simulateHardwareSubmit = async () => {
    const active = campaigns.find((c) => c.active);
    if (!active) {
      setSnack({ open: true, msg: "请先在「调查活动配置」中启用至少一个调查活动。" });
      return;
    }
    const presets = [
      {
        os: "linux",
        os_version: "SteamOS 3.6",
        arch: "x64",
        device_form_factor: "steam_deck",
        is_steam_deck: true,
        cpu_vendor: "AMD",
        cpu_model: "AMD Custom APU 0405",
        cpu_cores_logical: 8,
        ram_total_mb: 16384,
        gpu_vendor: "AMD",
        gpu_model: "AMD Radeon VanGogh",
        display_width: 1280,
        display_height: 800,
        gamepad_type: "SteamDeck",
        java_major: 21,
        preferred_loader: "Fabric",
      },
      {
        os: "windows",
        os_version: "Windows 11 24H2",
        arch: "x64",
        device_form_factor: "desktop",
        is_steam_deck: false,
        cpu_vendor: "Intel",
        cpu_model: "Core i7-14700K",
        cpu_cores_logical: 28,
        ram_total_mb: 32768,
        gpu_vendor: "NVIDIA",
        gpu_model: "NVIDIA GeForce RTX 4070",
        display_width: 2560,
        display_height: 1440,
        gamepad_type: "Xbox",
        java_major: 21,
        preferred_loader: "NeoForge",
      },
      {
        os: "macos",
        os_version: "macOS 15",
        arch: "arm64",
        device_form_factor: "desktop",
        is_steam_deck: false,
        cpu_vendor: "Apple",
        cpu_model: "Apple M3 Pro",
        cpu_cores_logical: 12,
        ram_total_mb: 18432,
        gpu_vendor: "Apple",
        gpu_model: "Apple M3 Pro GPU",
        display_width: 2560,
        display_height: 1600,
        gamepad_type: "PlayStation",
        java_major: 17,
        preferred_loader: "Vanilla",
      },
    ];
    const p = presets[Math.floor(Math.random() * presets.length)];
    await clientApi("/api/v1/survey/submit", {
      method: "POST",
      body: JSON.stringify({
        campaign_id: active.id,
        install_id: `sim-hw-${Math.random().toString(36).slice(2, 10)}`,
        ...p,
        gpu_backend: "Vulkan",
        ui_scale: 1.0,
        jvm_max_mem_mb: 6144,
        locale: "zh-CN",
      }),
    });
    setSnack({ open: true, msg: `已模拟提交 1 份匿名硬件调查（${p.gpu_model} · ${p.os}）` });
    await load();
  };

  return (
    <AdminShell
      title="硬件调查回收系统（类 Steam 硬件统计）"
      subtitle="分模块管理抽样活动配置与多维硬件统计看板，支持脱敏 CSV 一键导出"
      actions={
        <>
          <Button
            variant="contained"
            color="warning"
            size="small"
            startIcon={<PlayArrowOutlinedIcon />}
            onClick={simulateHardwareSubmit}
          >
            模拟提交
          </Button>
          <Button
            component="a"
            href={`/api/admin/hardware/export${selectedCampaign ? `?campaign_id=${selectedCampaign}` : ""}`}
            variant="outlined"
            color="inherit"
            size="small"
            startIcon={<DownloadOutlinedIcon />}
          >
            导出 CSV
          </Button>
          <Button
            variant="contained"
            size="small"
            startIcon={<AddOutlinedIcon />}
            onClick={() => setCreateOpen(true)}
          >
            新建活动
          </Button>
        </>
      }
    >
      <Paper sx={{ px: 1 }}>
        <Tabs value={activeTab} onChange={(_, v: "analytics" | "campaigns") => setActiveTab(v)}>
          <Tab value="analytics" label={`硬件分布统计看板 (${report?.total_submissions ?? 0})`} />
          <Tab value="campaigns" label={`调查活动与抽样配置 (${campaigns.length})`} />
        </Tabs>
      </Paper>

      {activeTab === "campaigns" ? (
        <Stack spacing={2}>
          {campaigns.map((c) => (
            <Card key={c.id}>
              <CardHeader
                title={
                  <Stack direction="row" spacing={1} useFlexGap sx={{ alignItems: "center", flexWrap: "wrap" }}>
                    <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                      {c.title}
                    </Typography>
                    <Chip
                      size="small"
                      label={c.active ? "收集中" : "已暂停"}
                      color={c.active ? "success" : "default"}
                    />
                    <Chip size="small" variant="outlined" label={`抽样 ${c.sample_rate_percent}%`} />
                    <Chip size="small" variant="outlined" label={`冷却 ${c.cooldown_days} 天`} />
                  </Stack>
                }
                subheader={`Slug: ${c.slug} · 已回收去重样本：${c.submission_count}`}
                action={
                  <FormControlLabel
                    control={<Switch checked={c.active} onChange={() => toggleCampaign(c)} />}
                    label={c.active ? "已开启" : "已暂停"}
                  />
                }
              />
              <Divider />
              <CardContent>
                <Typography variant="body2" color="text.secondary">
                  {c.description}
                </Typography>
              </CardContent>
            </Card>
          ))}
        </Stack>
      ) : (
        <Stack spacing={3}>
          <Grid container spacing={2} sx={{ alignItems: "center" }}>
            <Grid size={{ xs: 12, md: 4 }}>
              <TextField
                select
                label="按调查活动筛选"
                size="small"
                value={selectedCampaign}
                onChange={(e) => {
                  setSelectedCampaign(e.target.value);
                  load(e.target.value, osFilter);
                }}
                fullWidth
              >
                <MenuItem value="">全部活动汇总</MenuItem>
                {campaigns.map((c) => (
                  <MenuItem key={c.id} value={c.id}>
                    {c.title} ({c.submission_count})
                  </MenuItem>
                ))}
              </TextField>
            </Grid>
            <Grid size={{ xs: 12, md: 4 }}>
              <TextField
                select
                label="按操作系统交叉筛选"
                size="small"
                value={osFilter}
                onChange={(e) => {
                  setOsFilter(e.target.value);
                  load(selectedCampaign, e.target.value);
                }}
                fullWidth
              >
                <MenuItem value="">
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <PlatformIcon os="universal" size={16} />
                    <span>全部 OS</span>
                  </Stack>
                </MenuItem>
                <MenuItem value="windows">
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <PlatformIcon os="windows" size={16} />
                    <span>Windows</span>
                  </Stack>
                </MenuItem>
                <MenuItem value="linux">
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <PlatformIcon os="linux" size={16} />
                    <span>Linux / SteamOS</span>
                  </Stack>
                </MenuItem>
                <MenuItem value="macos">
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <PlatformIcon os="macos" size={16} />
                    <span>macOS</span>
                  </Stack>
                </MenuItem>
                <MenuItem value="android">
                  <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                    <PlatformIcon os="android" size={16} />
                    <span>Android</span>
                  </Stack>
                </MenuItem>
              </TextField>
            </Grid>
            <Grid size={{ xs: 12, md: 4 }}>
              <Paper
                sx={{
                  px: 2,
                  height: 40,
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                }}
              >
                <Typography variant="caption" color="text.secondary">
                  当前筛选样本总数
                </Typography>
                <Typography variant="subtitle1" color="warning.main" sx={{ fontFamily: "monospace", fontWeight: 700 }}>
                  {report?.total_submissions ?? 0}
                </Typography>
              </Paper>
            </Grid>
          </Grid>

          {!report ? (
            <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
              <CircularProgress />
            </Box>
          ) : (
            <Grid container spacing={2.5}>
              <Grid size={{ xs: 12, md: 6, lg: 4 }}>
                <HwCard title="操作系统 (OS)" items={report.os} chart="donut" />
              </Grid>
              <Grid size={{ xs: 12, md: 6, lg: 4 }}>
                <HwCard title="设备形态 (PC / Steam Deck / 掌机)" items={report.form_factor} chart="donut" />
              </Grid>
              <Grid size={{ xs: 12, md: 6, lg: 4 }}>
                <HwCard title="显卡厂商 (GPU Vendor)" items={report.gpu_vendor} chart="donut" />
              </Grid>
              <Grid size={{ xs: 12, md: 6 }}>
                <HwCard title="热门显卡型号 (Top GPUs)" items={report.gpu_model} barColor="#52a535" />
              </Grid>
              <Grid size={{ xs: 12, md: 6 }}>
                <HwCard title="物理内存档位 (RAM)" items={report.ram_bucket} barColor="#3b82f6" />
              </Grid>
              <Grid size={{ xs: 12, md: 6 }}>
                <HwCard title="CPU 逻辑线程数" items={report.cpu_cores} barColor="#06b6d4" />
              </Grid>
              <Grid size={{ xs: 12, md: 6 }}>
                <HwCard title="主屏分辨率分布" items={report.resolution} barColor="#a855f7" />
              </Grid>
              <Grid size={{ xs: 12, md: 4 }}>
                <HwCard title="游戏手柄类型" items={report.gamepad} chart="donut" />
              </Grid>
              <Grid size={{ xs: 12, md: 4 }}>
                <HwCard title="Java 主版本" items={report.java_major} chart="donut" />
              </Grid>
              <Grid size={{ xs: 12, md: 4 }}>
                <HwCard title="常用 Mod 加载器" items={report.preferred_loader} chart="donut" />
              </Grid>
            </Grid>
          )}
        </Stack>
      )}

      <Dialog open={createOpen} onClose={() => setCreateOpen(false)} maxWidth="sm" fullWidth>
        <DialogTitle>新建硬件调查活动</DialogTitle>
        <Box component="form" onSubmit={createCampaign}>
          <DialogContent dividers>
            <Stack spacing={2.5}>
              <TextField
                label="活动标识 (slug)"
                placeholder="2027-q1-survey"
                value={slug}
                onChange={(e) => setSlug(e.target.value)}
                fullWidth
                required
              />
              <TextField
                label="活动标题"
                placeholder="2027 Q1 硬件与掌机调研"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                fullWidth
                required
              />
              <TextField
                label="向用户展示的透明说明文案"
                multiline
                rows={3}
                value={desc}
                onChange={(e) => setDesc(e.target.value)}
                fullWidth
                required
              />
              <Grid container spacing={2}>
                <Grid size={{ xs: 6 }}>
                  <TextField
                    label="抽样比例 (%)"
                    type="number"
                    value={sampleRate}
                    onChange={(e) => setSampleRate(e.target.value)}
                    fullWidth
                  />
                </Grid>
                <Grid size={{ xs: 6 }}>
                  <TextField
                    label="冷却天数"
                    type="number"
                    value={cooldown}
                    onChange={(e) => setCooldown(e.target.value)}
                    fullWidth
                  />
                </Grid>
              </Grid>
            </Stack>
          </DialogContent>
          <DialogActions sx={{ px: 3, py: 2 }}>
            <Button onClick={() => setCreateOpen(false)} color="inherit">
              取消
            </Button>
            <Button type="submit" variant="contained">
              创建并启用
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
