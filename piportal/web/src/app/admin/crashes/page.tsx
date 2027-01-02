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
  Divider,
  Grid,
  IconButton,
  MenuItem,
  Paper,
  Snackbar,
  Stack,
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
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import PlayArrowOutlinedIcon from "@mui/icons-material/PlayArrowOutlined";
import RefreshOutlinedIcon from "@mui/icons-material/RefreshOutlined";
import VisibilityOutlinedIcon from "@mui/icons-material/VisibilityOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { DonutShareChart, HorizontalBarRankChart } from "@/components/admin/AnalyticsCharts";
import { CrashDetailDialog } from "@/components/admin/crashes/CrashDetailDialog";
import {
  CRASH_STATUS_LABELS,
  CRASH_TYPE_LABELS,
  CrashGroupsTable,
  formatCrashTime,
} from "@/components/admin/crashes/CrashGroupsTable";
import { PlatformIcon } from "@/components/PlatformIcon";
import { clientApi } from "@/lib/api";
import type { CrashListResponse, CrashReportDto } from "@/lib/types";

const SAMPLE_CRASHES = [
  {
    crash_type: "jvm_crash",
    title: "GLFW Vulkan 上下文初始化失败 (ERROR 65543)",
    exception_class: "org.lwjgl.glfw.GLFWError",
    exit_code: -1073740791,
    stack_summary:
      "org.lwjgl.glfw.GLFWError: WGL: Failed to create OpenGL/Vulkan context\n  at C:\\Users\\demo_user\\AppData\\Roaming\\PiLauncher\\runtime\\java21\\bin\\javaw.exe\n  at net.minecraft.client.main.Main.main(Main.java:214)",
    app_version: "0.2.0",
    os: "windows",
    arch: "x64",
    gpu_vendor: "NVIDIA",
    gpu_driver: "566.14",
    java_major: "21",
    loader_type: "Fabric",
    mc_version: "1.21.4",
    is_steam_deck: false,
  },
  {
    crash_type: "mod_conflict",
    title: "Sodium 与 Iris 着色器版本不兼容导致渲染线程退出",
    exception_class: "java.lang.NoSuchMethodError",
    exit_code: -1,
    stack_summary:
      "java.lang.NoSuchMethodError: net.caffeinemc.mods.sodium.client.render.chunk.RenderSection\n  at /home/deck/.local/share/PiLauncher/instances/deck-pack/mods/iris.jar",
    app_version: "0.2.0",
    os: "linux",
    arch: "x64",
    gpu_vendor: "AMD",
    gpu_driver: "Mesa 24.2.3",
    java_major: "21",
    loader_type: "Fabric",
    mc_version: "1.21.4",
    is_steam_deck: true,
  },
  {
    crash_type: "launcher_panic",
    title: "手柄输入轮询线程异常中断",
    exception_class: "ore_input::GamepadDisconnectedPanic",
    exit_code: 101,
    stack_summary:
      "thread 'gamepad-worker' panicked at crates/ore-input/src/lib.rs:142: unexpected EOF\n  token=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ0ZXN0In0.secretSignature99999",
    app_version: "0.2.0",
    os: "linux",
    arch: "x64",
    gpu_vendor: "AMD",
    gpu_driver: "Mesa 24.2",
    java_major: "N/A",
    loader_type: "Vanilla",
    mc_version: "1.21.4",
    is_steam_deck: true,
  },
];

export default function AdminCrashesPage() {
  const [data, setData] = useState<CrashListResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [activeTab, setActiveTab] = useState<"groups" | "list">("groups");
  const [statusFilter, setStatusFilter] = useState("");
  const [typeFilter, setTypeFilter] = useState("");
  const [osFilter, setOsFilter] = useState("");
  const [fpFilter, setFpFilter] = useState("");
  const [keyword, setKeyword] = useState("");
  const [inspectItem, setInspectItem] = useState<CrashReportDto | null>(null);
  const [snack, setSnack] = useState<{
    open: boolean;
    msg: string;
    severity: "success" | "error" | "info";
  }>({ open: false, msg: "", severity: "success" });

  const load = async (
    st = statusFilter,
    tp = typeFilter,
    os = osFilter,
    fp = fpFilter,
    kw = keyword
  ) => {
    setLoading(true);
    try {
      const qs = new URLSearchParams();
      if (st) qs.set("status", st);
      if (tp) qs.set("crash_type", tp);
      if (os) qs.set("os", os);
      if (fp) qs.set("fingerprint", fp);
      if (kw.trim()) qs.set("q", kw.trim());
      const res = await clientApi<CrashListResponse>(`/api/admin/crashes?${qs.toString()}`);
      setData(res);
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "加载崩溃日志失败",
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

  const simulateCrash = async () => {
    const picked = SAMPLE_CRASHES[Math.floor(Math.random() * SAMPLE_CRASHES.length)];
    try {
      await clientApi("/api/v1/crashes", {
        method: "POST",
        body: JSON.stringify({
          ...picked,
          install_id: `sim-crash-${Math.random().toString(36).slice(2, 8)}`,
          channel: "stable",
        }),
      });
      setSnack({
        open: true,
        msg: "已模拟上报 1 条崩溃日志（自动完成路径用户名与 Token 脱敏并归入指纹聚合）。",
        severity: "info",
      });
      await load();
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "模拟上报失败",
        severity: "error",
      });
    }
  };

  const markGroupFixed = async (sampleId: string, fingerprint: string) => {
    try {
      await clientApi(`/api/admin/crashes/${sampleId}`, {
        method: "PUT",
        body: JSON.stringify({
          status: "fixed",
          admin_note: "已在聚合榜一键标记修复",
          apply_to_fingerprint: true,
        }),
      });
      setSnack({ open: true, msg: `崩溃指纹 ${fingerprint} 已全部标记为已修复。`, severity: "success" });
      await load();
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "标记失败",
        severity: "error",
      });
    }
  };

  const removeCrash = async (id: string) => {
    if (!window.confirm("确认删除该条崩溃日志？")) return;
    await clientApi(`/api/admin/crashes/${id}`, { method: "DELETE" });
    await load();
  };

  return (
    <AdminShell
      title="结构化崩溃日志聚合（Crash Reports）"
      subtitle="按崩溃指纹自动归并游戏闪退与启动器 Panic，严格脱敏本机路径用户名与账号凭据"
      actions={
        <>
          <Button
            size="small"
            variant="contained"
            color="warning"
            startIcon={<PlayArrowOutlinedIcon />}
            onClick={simulateCrash}
          >
            模拟崩溃上报
          </Button>
          <Button
            size="small"
            variant="outlined"
            color="inherit"
            startIcon={<RefreshOutlinedIcon />}
            onClick={() => load()}
          >
            刷新
          </Button>
        </>
      }
    >
      <Grid container spacing={2}>
        {[
          { label: "累计崩溃上报", value: data?.total_reports ?? 0, color: "#ef4444" },
          { label: "独立崩溃指纹", value: data?.unique_fingerprints ?? 0, color: "#f59e0b" },
          { label: "待排查 / 排查中", value: data?.open_count ?? 0, color: "#3b82f6" },
          { label: "Steam Deck 崩溃", value: data?.steam_deck_count ?? 0, color: "#818cf8" },
        ].map((kpi) => (
          <Grid key={kpi.label} size={{ xs: 6, md: 3 }}>
            <Card>
              <CardContent>
                <Typography variant="caption" color="text.secondary">
                  {kpi.label}
                </Typography>
                <Typography
                  variant="h4"
                  sx={{ fontFamily: "monospace", fontWeight: 700, color: kpi.color, mt: 0.5 }}
                >
                  {kpi.value.toLocaleString()}
                </Typography>
              </CardContent>
            </Card>
          </Grid>
        ))}
      </Grid>

      <Grid container spacing={2.5}>
        <Grid size={{ xs: 12, md: 4 }}>
          <Card sx={{ height: "100%" }}>
            <CardHeader title="崩溃类型分布" slotProps={{ title: { variant: "subtitle2" } }} />
            <Divider />
            <CardContent>
              <DonutShareChart items={data?.by_type || []} height={200} emptyText="暂无崩溃样本" />
            </CardContent>
          </Card>
        </Grid>
        <Grid size={{ xs: 12, md: 4 }}>
          <Card sx={{ height: "100%" }}>
            <CardHeader title="操作系统分布" slotProps={{ title: { variant: "subtitle2" } }} />
            <Divider />
            <CardContent>
              <HorizontalBarRankChart
                items={data?.by_os || []}
                color="#38bdf8"
                height={200}
                emptyText="暂无崩溃样本"
              />
            </CardContent>
          </Card>
        </Grid>
        <Grid size={{ xs: 12, md: 4 }}>
          <Card sx={{ height: "100%" }}>
            <CardHeader title="加载器分布 (Loader)" slotProps={{ title: { variant: "subtitle2" } }} />
            <Divider />
            <CardContent>
              <HorizontalBarRankChart
                items={data?.by_loader || []}
                color="#a855f7"
                height={200}
                emptyText="暂无崩溃样本"
              />
            </CardContent>
          </Card>
        </Grid>
      </Grid>

      <Paper sx={{ px: 1 }}>
        <Tabs value={activeTab} onChange={(_, v: "groups" | "list") => setActiveTab(v)}>
          <Tab value="groups" label={`高频崩溃指纹聚合榜 (${data?.top_groups.length ?? 0})`} />
          <Tab value="list" label={`原始脱敏崩溃明细 (${data?.items.length ?? 0})`} />
        </Tabs>
      </Paper>

      {loading && !data ? (
        <Box sx={{ py: 8, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : activeTab === "groups" ? (
        <CrashGroupsTable
          groups={data?.top_groups || []}
          onDrillDown={(fp) => {
            setFpFilter(fp);
            setActiveTab("list");
            load(statusFilter, typeFilter, osFilter, fp, keyword);
          }}
          onMarkFixed={markGroupFixed}
        />
      ) : (
        <Stack spacing={2}>
          <Card>
            <CardContent>
              <Grid container spacing={1.5} sx={{ alignItems: "center" }}>
                <Grid size={{ xs: 12, md: 3.5 }}>
                  <TextField
                    size="small"
                    label="搜索标题 / 异常类 / 堆栈 / MC 版本"
                    value={keyword}
                    onChange={(e) => setKeyword(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") load(statusFilter, typeFilter, osFilter, fpFilter, keyword);
                    }}
                    fullWidth
                  />
                </Grid>
                <Grid size={{ xs: 6, md: 2 }}>
                  <TextField
                    select
                    size="small"
                    label="状态"
                    value={statusFilter}
                    onChange={(e) => {
                      setStatusFilter(e.target.value);
                      load(e.target.value, typeFilter, osFilter, fpFilter, keyword);
                    }}
                    fullWidth
                  >
                    <MenuItem value="">全部状态</MenuItem>
                    <MenuItem value="open">待排查</MenuItem>
                    <MenuItem value="investigating">排查中</MenuItem>
                    <MenuItem value="fixed">已修复</MenuItem>
                    <MenuItem value="ignored">已忽略</MenuItem>
                  </TextField>
                </Grid>
                <Grid size={{ xs: 6, md: 2 }}>
                  <TextField
                    select
                    size="small"
                    label="类型"
                    value={typeFilter}
                    onChange={(e) => {
                      setTypeFilter(e.target.value);
                      load(statusFilter, e.target.value, osFilter, fpFilter, keyword);
                    }}
                    fullWidth
                  >
                    <MenuItem value="">全部类型</MenuItem>
                    {Object.entries(CRASH_TYPE_LABELS).map(([k, v]) => (
                      <MenuItem key={k} value={k}>
                        {v}
                      </MenuItem>
                    ))}
                  </TextField>
                </Grid>
                <Grid size={{ xs: 6, md: 2 }}>
                  <TextField
                    select
                    size="small"
                    label="平台 OS"
                    value={osFilter}
                    onChange={(e) => {
                      setOsFilter(e.target.value);
                      load(statusFilter, typeFilter, e.target.value, fpFilter, keyword);
                    }}
                    fullWidth
                  >
                    <MenuItem value="">全部 OS</MenuItem>
                    <MenuItem value="windows">Windows</MenuItem>
                    <MenuItem value="linux">Linux</MenuItem>
                    <MenuItem value="macos">macOS</MenuItem>
                    <MenuItem value="android">Android</MenuItem>
                  </TextField>
                </Grid>
                <Grid size={{ xs: 6, md: 2.5 }}>
                  <Stack direction="row" spacing={1}>
                    <Button
                      variant="contained"
                      fullWidth
                      onClick={() => load(statusFilter, typeFilter, osFilter, fpFilter, keyword)}
                    >
                      查询
                    </Button>
                    {fpFilter && (
                      <Button
                        variant="outlined"
                        color="inherit"
                        onClick={() => {
                          setFpFilter("");
                          load(statusFilter, typeFilter, osFilter, "", keyword);
                        }}
                      >
                        清除指纹
                      </Button>
                    )}
                  </Stack>
                </Grid>
              </Grid>
            </CardContent>
          </Card>

          <Card>
            <TableContainer>
              <Table size="small">
                <TableHead>
                  <TableRow>
                    <TableCell>时间</TableCell>
                    <TableCell>标题 / 指纹</TableCell>
                    <TableCell>环境</TableCell>
                    <TableCell>状态</TableCell>
                    <TableCell align="right">操作</TableCell>
                  </TableRow>
                </TableHead>
                <TableBody>
                  {(data?.items || []).map((item) => {
                    const st = CRASH_STATUS_LABELS[item.status] || {
                      label: item.status,
                      color: "default" as const,
                    };
                    return (
                      <TableRow key={item.id} hover>
                        <TableCell sx={{ fontFamily: "monospace", fontSize: 12, whiteSpace: "nowrap" }}>
                          {formatCrashTime(item.created_at)}
                        </TableCell>
                        <TableCell>
                          <Typography variant="body2" sx={{ fontWeight: 600 }}>
                            {item.title}
                          </Typography>
                          <Typography
                            variant="caption"
                            color="text.secondary"
                            sx={{ fontFamily: "monospace" }}
                          >
                            {item.fingerprint} · {CRASH_TYPE_LABELS[item.crash_type] || item.crash_type}
                            {item.exit_code !== null && item.exit_code !== undefined
                              ? ` · exit=${item.exit_code}`
                              : ""}
                          </Typography>
                        </TableCell>
                        <TableCell sx={{ whiteSpace: "nowrap" }}>
                          <Stack direction="row" spacing={0.75} sx={{ alignItems: "center" }}>
                            <PlatformIcon os={item.os} size={15} />
                            <Typography variant="caption">
                              {item.os || "-"} · {item.loader_type || "-"} {item.mc_version || ""}
                            </Typography>
                            {item.is_steam_deck && <Chip size="small" label="Deck" color="secondary" />}
                          </Stack>
                        </TableCell>
                        <TableCell>
                          <Chip size="small" label={st.label} color={st.color} variant="outlined" />
                        </TableCell>
                        <TableCell align="right" sx={{ whiteSpace: "nowrap" }}>
                          <Tooltip title="查看脱敏堆栈与处理">
                            <IconButton size="small" color="info" onClick={() => setInspectItem(item)}>
                              <VisibilityOutlinedIcon fontSize="small" />
                            </IconButton>
                          </Tooltip>
                          <Tooltip title="删除记录">
                            <IconButton size="small" color="error" onClick={() => removeCrash(item.id)}>
                              <DeleteOutlineOutlinedIcon fontSize="small" />
                            </IconButton>
                          </Tooltip>
                        </TableCell>
                      </TableRow>
                    );
                  })}
                </TableBody>
              </Table>
            </TableContainer>
          </Card>
        </Stack>
      )}

      <CrashDetailDialog
        item={inspectItem}
        onClose={() => setInspectItem(null)}
        onSaved={async (msg) => {
          setSnack({ open: true, msg, severity: "success" });
          await load();
        }}
        onError={(msg) => setSnack({ open: true, msg, severity: "error" })}
      />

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
