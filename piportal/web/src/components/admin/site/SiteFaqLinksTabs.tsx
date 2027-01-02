"use client";

import React from "react";
import {
  Button,
  Card,
  CardContent,
  CardHeader,
  Divider,
  Grid,
  IconButton,
  Stack,
  TextField,
  Tooltip,
  Typography,
} from "@mui/material";
import AddOutlinedIcon from "@mui/icons-material/AddOutlined";
import ArrowDownwardOutlinedIcon from "@mui/icons-material/ArrowDownwardOutlined";
import ArrowUpwardOutlinedIcon from "@mui/icons-material/ArrowUpwardOutlined";
import DeleteOutlineOutlinedIcon from "@mui/icons-material/DeleteOutlineOutlined";
import type { SiteConfig } from "@/lib/types";

function moveItem<T>(list: T[], from: number, to: number): T[] {
  if (to < 0 || to >= list.length) return list;
  const copy = [...list];
  const [moved] = copy.splice(from, 1);
  copy.splice(to, 0, moved);
  return copy;
}

interface SiteFaqLinksTabsProps {
  activeTab: "faq" | "links";
  cfg: SiteConfig;
  setCfg: React.Dispatch<React.SetStateAction<SiteConfig | null>>;
}

export function SiteFaqLinksTabs({ activeTab, cfg, setCfg }: SiteFaqLinksTabsProps) {
  if (activeTab === "faq") {
    return (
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
              slotProps={{ title: { variant: "subtitle2" } }}
              action={
                <Stack direction="row" spacing={0.5}>
                  <Tooltip title="上移">
                    <span>
                      <IconButton
                        size="small"
                        disabled={idx === 0}
                        onClick={() => setCfg({ ...cfg, faqs: moveItem(cfg.faqs, idx, idx - 1) })}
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
                        onClick={() => setCfg({ ...cfg, faqs: moveItem(cfg.faqs, idx, idx + 1) })}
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
                        setCfg({ ...cfg, faqs: cfg.faqs.filter((_, i) => i !== idx) })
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
    );
  }

  return (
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
                  footer_links: [...cfg.footer_links, { label: "新链接", url: "https://" }],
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
                      setCfg({ ...cfg, footer_links: moveItem(cfg.footer_links, idx, idx - 1) })
                    }
                  >
                    <ArrowUpwardOutlinedIcon fontSize="small" />
                  </IconButton>
                  <IconButton
                    size="small"
                    disabled={idx === cfg.footer_links.length - 1}
                    onClick={() =>
                      setCfg({ ...cfg, footer_links: moveItem(cfg.footer_links, idx, idx + 1) })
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
  );
}
