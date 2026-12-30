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
  FormControlLabel,
  Grid,
  IconButton,
  Paper,
  Snackbar,
  Stack,
  Switch,
  Tab,
  Tabs,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import ArrowUpwardOutlinedIcon from "@mui/icons-material/ArrowUpwardOutlined";
import ArrowDownwardOutlinedIcon from "@mui/icons-material/ArrowDownwardOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import SaveOutlinedIcon from "@mui/icons-material/SaveOutlined";
import UndoOutlinedIcon from "@mui/icons-material/UndoOutlined";
import { AdminShell } from "@/components/admin/AdminShell";
import { clientApi } from "@/lib/api";
import type { SiteConfig } from "@/lib/types";

type SiteTab = "brand" | "seo" | "features" | "screenshots" | "faq" | "links";

function moveItem<T>(list: T[], from: number, to: number): T[] {
  if (to < 0 || to >= list.length) return list;
  const copy = [...list];
  const [moved] = copy.splice(from, 1);
  copy.splice(to, 0, moved);
  return copy;
}

export default function AdminSitePage() {
  const [cfg, setCfg] = useState<SiteConfig | null>(null);
  const [savedSnapshot, setSavedSnapshot] = useState<string>("");
  const [activeTab, setActiveTab] = useState<SiteTab>("brand");
  const [saving, setSaving] = useState(false);
  const [snack, setSnack] = useState<{ open: boolean; msg: string; severity: "success" | "error" }>({
    open: false,
    msg: "",
    severity: "success",
  });

  useEffect(() => {
    clientApi<SiteConfig>("/api/admin/site")
      .then((data) => {
        setCfg(data);
        setSavedSnapshot(JSON.stringify(data));
      })
      .catch((e) =>
        setSnack({
          open: true,
          msg: e instanceof Error ? e.message : "加载站点配置失败",
          severity: "error",
        })
      );
  }, []);

  const isDirty = cfg ? JSON.stringify(cfg) !== savedSnapshot : false;

  const save = async () => {
    if (!cfg) return;
    setSaving(true);
    try {
      const updated = await clientApi<SiteConfig>("/api/admin/site", {
        method: "PUT",
        body: JSON.stringify(cfg),
      });
      setCfg(updated);
      setSavedSnapshot(JSON.stringify(updated));
      setSnack({ open: true, msg: "网站基础信息与 SEO 配置已保存并同步至官网。", severity: "success" });
    } catch (e) {
      setSnack({
        open: true,
        msg: e instanceof Error ? e.message : "保存失败",
        severity: "error",
      });
    } finally {
      setSaving(false);
    }
  };

  const resetChanges = () => {
    if (!savedSnapshot) return;
    setCfg(JSON.parse(savedSnapshot) as SiteConfig);
    setSnack({ open: true, msg: "已撤销未保存的更改。", severity: "success" });
  };

  return (
    <AdminShell
      title="网站与 SEO 内容管理"
      subtitle="按 6 大业务分类清晰管理官网首屏、SEO 元信息、特性卡片、实机截图、FAQ 与页脚导航"
      actions={
        <>
          {isDirty && <Chip label="有未保存更改" color="warning" size="small" />}
          <Button
            variant="outlined"
            color="inherit"
            size="small"
            startIcon={<UndoOutlinedIcon />}
            disabled={!isDirty || saving}
            onClick={resetChanges}
          >
            撤销修改
          </Button>
          <Button
            variant="contained"
            size="small"
            startIcon={<SaveOutlinedIcon />}
            disabled={!cfg || saving}
            onClick={save}
          >
            {saving ? "保存中..." : "保存配置"}
          </Button>
        </>
      }
    >
      {!cfg ? (
        <Box sx={{ py: 10, display: "flex", justifyContent: "center" }}>
          <CircularProgress />
        </Box>
      ) : (
        <Stack spacing={3}>
          <Paper sx={{ px: 1 }}>
            <Tabs
              value={activeTab}
              onChange={(_, val: SiteTab) => setActiveTab(val)}
              variant="scrollable"
              scrollButtons="auto"
            >
              <Tab value="brand" label="品牌与首屏" />
              <Tab value="seo" label="SEO 与公开开关" />
              <Tab value="features" label={`核心特性 (${cfg.features.length})`} />
              <Tab value="screenshots" label={`实机截图 (${cfg.screenshots.length})`} />
              <Tab value="faq" label={`常见问答 (${cfg.faqs.length})`} />
              <Tab value="links" label={`社区与外链 (${cfg.footer_links.length})`} />
            </Tabs>
          </Paper>

          {/* 1. Brand & Hero */}
          {activeTab === "brand" && (
            <Stack spacing={3}>
              <Card>
                <CardHeader title="品牌标识与首屏文案 (Hero)" />
                <Divider />
                <CardContent>
                  <Grid container spacing={2.5}>
                    <Grid size={{ xs: 12, md: 6 }}>
                      <TextField
                        label="站点品牌名称"
                        value={cfg.site_name}
                        onChange={(e) => setCfg({ ...cfg, site_name: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12, md: 6 }}>
                      <TextField
                        label="开源协议标注"
                        value={cfg.license_name}
                        onChange={(e) => setCfg({ ...cfg, license_name: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12 }}>
                      <TextField
                        label="品牌副标语 (Tagline)"
                        value={cfg.tagline}
                        onChange={(e) => setCfg({ ...cfg, tagline: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12 }}>
                      <TextField
                        label="首屏大标题 (H1)"
                        value={cfg.hero_title}
                        onChange={(e) => setCfg({ ...cfg, hero_title: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12 }}>
                      <TextField
                        label="首屏简介"
                        value={cfg.hero_subtitle}
                        onChange={(e) => setCfg({ ...cfg, hero_subtitle: e.target.value })}
                        multiline
                        rows={3}
                        fullWidth
                      />
                    </Grid>
                  </Grid>
                </CardContent>
              </Card>

              <Card>
                <CardHeader
                  title="官网顶部公告横幅"
                  action={
                    <Chip
                      size="small"
                      label={cfg.announcement_enabled ? "已开启" : "已关闭"}
                      color={cfg.announcement_enabled ? "success" : "default"}
                    />
                  }
                />
                <Divider />
                <CardContent>
                  <Stack spacing={2.5}>
                    <FormControlLabel
                      control={
                        <Switch
                          checked={cfg.announcement_enabled}
                          onChange={(e) =>
                            setCfg({ ...cfg, announcement_enabled: e.target.checked })
                          }
                        />
                      }
                      label="在官网首页顶部展示公告横幅"
                    />
                    {cfg.announcement_enabled && (
                      <Grid container spacing={2}>
                        <Grid size={{ xs: 12, md: 8 }}>
                          <TextField
                            label="公告文案"
                            value={cfg.announcement_text}
                            onChange={(e) =>
                              setCfg({ ...cfg, announcement_text: e.target.value })
                            }
                            fullWidth
                          />
                        </Grid>
                        <Grid size={{ xs: 12, md: 4 }}>
                          <TextField
                            label="跳转链接"
                            value={cfg.announcement_url}
                            onChange={(e) =>
                              setCfg({ ...cfg, announcement_url: e.target.value })
                            }
                            fullWidth
                          />
                        </Grid>
                      </Grid>
                    )}
                  </Stack>
                </CardContent>
              </Card>
            </Stack>
          )}

          {/* 2. SEO & Public Controls */}
          {activeTab === "seo" && (
            <Stack spacing={3}>
              <Card>
                <CardHeader title="搜索引擎优化 (SEO / OpenGraph / Canonical)" />
                <Divider />
                <CardContent>
                  <Grid container spacing={2.5}>
                    <Grid size={{ xs: 12, md: 6 }}>
                      <TextField
                        label="SEO Title"
                        value={cfg.seo_title}
                        onChange={(e) => setCfg({ ...cfg, seo_title: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12, md: 6 }}>
                      <TextField
                        label="Canonical 规范域名"
                        helperText="同时用于动态生成 sitemap.xml 与 robots.txt"
                        value={cfg.canonical_url}
                        onChange={(e) => setCfg({ ...cfg, canonical_url: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12, md: 6 }}>
                      <TextField
                        label="SEO Keywords（英文逗号分隔）"
                        value={cfg.seo_keywords}
                        onChange={(e) => setCfg({ ...cfg, seo_keywords: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12, md: 6 }}>
                      <TextField
                        label="OG 社交分享封面 URL"
                        value={cfg.og_image_url}
                        onChange={(e) => setCfg({ ...cfg, og_image_url: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12 }}>
                      <TextField
                        label="SEO Meta Description"
                        value={cfg.seo_description}
                        onChange={(e) => setCfg({ ...cfg, seo_description: e.target.value })}
                        multiline
                        rows={3}
                        fullWidth
                      />
                    </Grid>
                  </Grid>
                </CardContent>
              </Card>

              <Card>
                <CardHeader title="公开统计页面开关" />
                <Divider />
                <CardContent>
                  <FormControlLabel
                    control={
                      <Switch
                        checked={cfg.show_public_stats}
                        onChange={(e) =>
                          setCfg({ ...cfg, show_public_stats: e.target.checked })
                        }
                      />
                    }
                    label="对外公开「社区硬件与环境统计」页面 (/stats)"
                  />
                  <Typography variant="caption" color="text.secondary" sx={{ display: "block", ml: 6 }}>
                    开启后官网导航栏将展示「硬件统计」入口，展示脱敏聚合后的社区 GPU / 内存 / OS / Steam Deck 占比。
                  </Typography>
                </CardContent>
              </Card>
            </Stack>
          )}

          {/* 3. Core Features */}
          {activeTab === "features" && (
            <Stack spacing={2.5}>
              <Stack direction="row" sx={{ justifyContent: "space-between", alignItems: "center" }}>
                <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                  首页核心特性卡片（共 {cfg.features.length} 项）
                </Typography>
                <Button
                  variant="contained"
                  size="small"
                  startIcon={<AddOutlinedIcon />}
                  onClick={() =>
                    setCfg({
                      ...cfg,
                      features: [
                        ...cfg.features,
                        {
                          id: `feat-${Date.now()}`,
                          tag: "FEATURE",
                          title: "新特性标题",
                          description: "描述这项特性的核心价值",
                        },
                      ],
                    })
                  }
                >
                  添加特性
                </Button>
              </Stack>

              {cfg.features.map((f, idx) => (
                <Card key={f.id}>
                  <CardHeader
                    title={`特性 #${idx + 1} · ${f.title || "未命名"}`}
                    titleTypographyProps={{ variant: "subtitle2" }}
                    action={
                      <Stack direction="row" spacing={0.5}>
                        <Tooltip title="上移">
                          <span>
                            <IconButton
                              size="small"
                              disabled={idx === 0}
                              onClick={() =>
                                setCfg({ ...cfg, features: moveItem(cfg.features, idx, idx - 1) })
                              }
                            >
                              <ArrowUpwardOutlinedIcon fontSize="small" />
                            </IconButton>
                          </span>
                        </Tooltip>
                        <Tooltip title="下移">
                          <span>
                            <IconButton
                              size="small"
                              disabled={idx === cfg.features.length - 1}
                              onClick={() =>
                                setCfg({ ...cfg, features: moveItem(cfg.features, idx, idx + 1) })
                              }
                            >
                              <ArrowDownwardOutlinedIcon fontSize="small" />
                            </IconButton>
                          </span>
                        </Tooltip>
                        <Tooltip title="删除">
                          <IconButton
                            size="small"
                            color="error"
                            onClick={() =>
                              setCfg({
                                ...cfg,
                                features: cfg.features.filter((_, i) => i !== idx),
                              })
                            }
                          >
                            <DeleteOutlineOutlinedIcon fontSize="small" />
                          </IconButton>
                        </Tooltip>
                      </Stack>
                    }
                  />
                  <Divider />
                  <CardContent>
                    <Grid container spacing={2}>
                      <Grid size={{ xs: 12, sm: 4 }}>
                        <TextField
                          label="角标标签"
                          size="small"
                          value={f.tag}
                          onChange={(e) => {
                            const next = [...cfg.features];
                            next[idx] = { ...f, tag: e.target.value };
                            setCfg({ ...cfg, features: next });
                          }}
                          fullWidth
                        />
                      </Grid>
                      <Grid size={{ xs: 12, sm: 8 }}>
                        <TextField
                          label="特性标题"
                          size="small"
                          value={f.title}
                          onChange={(e) => {
                            const next = [...cfg.features];
                            next[idx] = { ...f, title: e.target.value };
                            setCfg({ ...cfg, features: next });
                          }}
                          fullWidth
                        />
                      </Grid>
                      <Grid size={{ xs: 12 }}>
                        <TextField
                          label="详细说明"
                          size="small"
                          multiline
                          rows={2}
                          value={f.description}
                          onChange={(e) => {
                            const next = [...cfg.features];
                            next[idx] = { ...f, description: e.target.value };
                            setCfg({ ...cfg, features: next });
                          }}
                          fullWidth
                        />
                      </Grid>
                    </Grid>
                  </CardContent>
                </Card>
              ))}
            </Stack>
          )}

          {/* 4. Real Screenshots */}
          {activeTab === "screenshots" && (
            <Stack spacing={2.5}>
              <Stack direction="row" sx={{ justifyContent: "space-between", alignItems: "center" }}>
                <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                  首页实机预览截图（共 {cfg.screenshots.length} 张）
                </Typography>
                <Button
                  variant="contained"
                  size="small"
                  startIcon={<AddOutlinedIcon />}
                  onClick={() =>
                    setCfg({
                      ...cfg,
                      screenshots: [
                        ...cfg.screenshots,
                        {
                          title: "新界面截图",
                          caption: "截图说明文字",
                          image_url: "/previews/001.png",
                        },
                      ],
                    })
                  }
                >
                  添加截图
                </Button>
              </Stack>

              {cfg.screenshots.map((shot, idx) => (
                <Card key={`${idx}-${shot.image_url}`}>
                  <CardHeader
                    title={`预览 #${idx + 1} · ${shot.title || "未命名"}`}
                    titleTypographyProps={{ variant: "subtitle2" }}
                    action={
                      <Stack direction="row" spacing={0.5}>
                        <Tooltip title="上移">
                          <span>
                            <IconButton
                              size="small"
                              disabled={idx === 0}
                              onClick={() =>
                                setCfg({
                                  ...cfg,
                                  screenshots: moveItem(cfg.screenshots, idx, idx - 1),
                                })
                              }
                            >
                              <ArrowUpwardOutlinedIcon fontSize="small" />
                            </IconButton>
                          </span>
                        </Tooltip>
                        <Tooltip title="下移">
                          <span>
                            <IconButton
                              size="small"
                              disabled={idx === cfg.screenshots.length - 1}
                              onClick={() =>
                                setCfg({
                                  ...cfg,
                                  screenshots: moveItem(cfg.screenshots, idx, idx + 1),
                                })
                              }
                            >
                              <ArrowDownwardOutlinedIcon fontSize="small" />
                            </IconButton>
                          </span>
                        </Tooltip>
                        <Tooltip title="删除">
                          <IconButton
                            size="small"
                            color="error"
                            onClick={() =>
                              setCfg({
                                ...cfg,
                                screenshots: cfg.screenshots.filter((_, i) => i !== idx),
                              })
                            }
                          >
                            <DeleteOutlineOutlinedIcon fontSize="small" />
                          </IconButton>
                        </Tooltip>
                      </Stack>
                    }
                  />
                  <Divider />
                  <CardContent>
                    <Grid container spacing={2.5} sx={{ alignItems: "center" }}>
                      <Grid size={{ xs: 12, md: 4 }}>
                        <Box
                          component="img"
                          src={shot.image_url}
                          alt={shot.title}
                          sx={{
                            width: "100%",
                            aspectRatio: "16 / 9",
                            objectFit: "cover",
                            borderRadius: 1,
                            border: "1px solid #262b36",
                            display: "block",
                          }}
                        />
                      </Grid>
                      <Grid size={{ xs: 12, md: 8 }}>
                        <Grid container spacing={2}>
                          <Grid size={{ xs: 12, sm: 6 }}>
                            <TextField
                              label="Tab 标题"
                              size="small"
                              value={shot.title}
                              onChange={(e) => {
                                const next = [...cfg.screenshots];
                                next[idx] = { ...shot, title: e.target.value };
                                setCfg({ ...cfg, screenshots: next });
                              }}
                              fullWidth
                            />
                          </Grid>
                          <Grid size={{ xs: 12, sm: 6 }}>
                            <TextField
                              label="图片路径 / URL"
                              size="small"
                              value={shot.image_url}
                              onChange={(e) => {
                                const next = [...cfg.screenshots];
                                next[idx] = { ...shot, image_url: e.target.value };
                                setCfg({ ...cfg, screenshots: next });
                              }}
                              fullWidth
                            />
                          </Grid>
                          <Grid size={{ xs: 12 }}>
                            <TextField
                              label="底栏说明文案"
                              size="small"
                              value={shot.caption}
                              onChange={(e) => {
                                const next = [...cfg.screenshots];
                                next[idx] = { ...shot, caption: e.target.value };
                                setCfg({ ...cfg, screenshots: next });
                              }}
                              fullWidth
                            />
                          </Grid>
                        </Grid>
                      </Grid>
                    </Grid>
                  </CardContent>
                </Card>
              ))}
            </Stack>
          )}

          {/* 5. FAQ */}
          {activeTab === "faq" && (
            <Stack spacing={2.5}>
              <Stack direction="row" sx={{ justifyContent: "space-between", alignItems: "center" }}>
                <Typography variant="subtitle1" sx={{ fontWeight: 600 }}>
                  常见问题（自动注入 SEO FAQPage 结构化数据 · 共 {cfg.faqs.length} 条）
                </Typography>
                <Button
                  variant="contained"
                  size="small"
                  startIcon={<AddOutlinedIcon />}
                  onClick={() =>
                    setCfg({
                      ...cfg,
                      faqs: [
                        ...cfg.faqs,
                        {
                          id: `faq-${Date.now()}`,
                          question: "新的常见问题？",
                          answer: "填写清晰简洁的解答内容。",
                        },
                      ],
                    })
                  }
                >
                  添加问答
                </Button>
              </Stack>

              {cfg.faqs.map((item, idx) => (
                <Card key={item.id}>
                  <CardHeader
                    title={`FAQ #${idx + 1} · ${item.question || "未填写问题"}`}
                    titleTypographyProps={{ variant: "subtitle2" }}
                    action={
                      <Stack direction="row" spacing={0.5}>
                        <Tooltip title="上移">
                          <span>
                            <IconButton
                              size="small"
                              disabled={idx === 0}
                              onClick={() =>
                                setCfg({ ...cfg, faqs: moveItem(cfg.faqs, idx, idx - 1) })
                              }
                            >
                              <ArrowUpwardOutlinedIcon fontSize="small" />
                            </IconButton>
                          </span>
                        </Tooltip>
                        <Tooltip title="下移">
                          <span>
                            <IconButton
                              size="small"
                              disabled={idx === cfg.faqs.length - 1}
                              onClick={() =>
                                setCfg({ ...cfg, faqs: moveItem(cfg.faqs, idx, idx + 1) })
                              }
                            >
                              <ArrowDownwardOutlinedIcon fontSize="small" />
                            </IconButton>
                          </span>
                        </Tooltip>
                        <Tooltip title="删除">
                          <IconButton
                            size="small"
                            color="error"
                            onClick={() =>
                              setCfg({
                                ...cfg,
                                faqs: cfg.faqs.filter((_, i) => i !== idx),
                              })
                            }
                          >
                            <DeleteOutlineOutlinedIcon fontSize="small" />
                          </IconButton>
                        </Tooltip>
                      </Stack>
                    }
                  />
                  <Divider />
                  <CardContent>
                    <Stack spacing={2}>
                      <TextField
                        label="问题标题"
                        size="small"
                        value={item.question}
                        onChange={(e) => {
                          const next = [...cfg.faqs];
                          next[idx] = { ...item, question: e.target.value };
                          setCfg({ ...cfg, faqs: next });
                        }}
                        fullWidth
                      />
                      <TextField
                        label="解答内容"
                        size="small"
                        multiline
                        rows={3}
                        value={item.answer}
                        onChange={(e) => {
                          const next = [...cfg.faqs];
                          next[idx] = { ...item, answer: e.target.value };
                          setCfg({ ...cfg, faqs: next });
                        }}
                        fullWidth
                      />
                    </Stack>
                  </CardContent>
                </Card>
              ))}
            </Stack>
          )}

          {/* 6. Links */}
          {activeTab === "links" && (
            <Stack spacing={3}>
              <Card>
                <CardHeader title="官方源码与社区入口" />
                <Divider />
                <CardContent>
                  <Grid container spacing={2}>
                    <Grid size={{ xs: 12, md: 4 }}>
                      <TextField
                        label="GitHub 仓库 URL"
                        size="small"
                        value={cfg.github_url}
                        onChange={(e) => setCfg({ ...cfg, github_url: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12, md: 4 }}>
                      <TextField
                        label="社区讨论 / 交流群 URL"
                        size="small"
                        value={cfg.community_url}
                        onChange={(e) => setCfg({ ...cfg, community_url: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                    <Grid size={{ xs: 12, md: 4 }}>
                      <TextField
                        label="项目文档 URL"
                        size="small"
                        value={cfg.docs_url}
                        onChange={(e) => setCfg({ ...cfg, docs_url: e.target.value })}
                        fullWidth
                      />
                    </Grid>
                  </Grid>
                </CardContent>
              </Card>

              <Card>
                <CardHeader
                  title={`页脚导航链接（共 ${cfg.footer_links.length} 项）`}
                  action={
                    <Button
                      variant="contained"
                      size="small"
                      startIcon={<AddOutlinedIcon />}
                      onClick={() =>
                        setCfg({
                          ...cfg,
                          footer_links: [
                            ...cfg.footer_links,
                            { label: "新链接", url: "https://" },
                          ],
                        })
                      }
                    >
                      添加链接
                    </Button>
                  }
                />
                <Divider />
                <CardContent>
                  <Stack spacing={2}>
                    {cfg.footer_links.map((link, idx) => (
                      <Stack
                        key={`${idx}-${link.label}`}
                        direction={{ xs: "column", md: "row" }}
                        spacing={2}
                        sx={{ alignItems: { xs: "stretch", md: "center" } }}
                      >
                        <TextField
                          label="链接名称"
                          size="small"
                          value={link.label}
                          onChange={(e) => {
                            const next = [...cfg.footer_links];
                            next[idx] = { ...link, label: e.target.value };
                            setCfg({ ...cfg, footer_links: next });
                          }}
                          sx={{ flex: 1 }}
                        />
                        <TextField
                          label="跳转地址"
                          size="small"
                          value={link.url}
                          onChange={(e) => {
                            const next = [...cfg.footer_links];
                            next[idx] = { ...link, url: e.target.value };
                            setCfg({ ...cfg, footer_links: next });
                          }}
                          sx={{ flex: 2 }}
                        />
                        <Stack direction="row" spacing={0.5} sx={{ justifyContent: "flex-end" }}>
                          <IconButton
                            size="small"
                            disabled={idx === 0}
                            onClick={() =>
                              setCfg({
                                ...cfg,
                                footer_links: moveItem(cfg.footer_links, idx, idx - 1),
                              })
                            }
                          >
                            <ArrowUpwardOutlinedIcon fontSize="small" />
                          </IconButton>
                          <IconButton
                            size="small"
                            disabled={idx === cfg.footer_links.length - 1}
                            onClick={() =>
                              setCfg({
                                ...cfg,
                                footer_links: moveItem(cfg.footer_links, idx, idx + 1),
                              })
                            }
                          >
                            <ArrowDownwardOutlinedIcon fontSize="small" />
                          </IconButton>
                          <IconButton
                            size="small"
                            color="error"
                            onClick={() =>
                              setCfg({
                                ...cfg,
                                footer_links: cfg.footer_links.filter((_, i) => i !== idx),
                              })
                            }
                          >
                            <DeleteOutlineOutlinedIcon fontSize="small" />
                          </IconButton>
                        </Stack>
                      </Stack>
                    ))}
                  </Stack>
                </CardContent>
              </Card>
            </Stack>
          )}
        </Stack>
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
