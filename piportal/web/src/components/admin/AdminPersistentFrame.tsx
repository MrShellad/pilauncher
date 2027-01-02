"use client";

import React, { createContext, useContext, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import {
  AppBar,
  Box,
  Button,
  Chip,
  CircularProgress,
  CssBaseline,
  Divider,
  Drawer,
  IconButton,
  List,
  ListItemButton,
  ListItemIcon,
  ListItemText,
  ListSubheader,
  Stack,
  Toolbar,
  Typography,
  useMediaQuery,
} from "@mui/material";
import { ThemeProvider, useTheme } from "@mui/material/styles";
import DashboardOutlinedIcon from "@mui/icons-material/DashboardOutlined";
import LanguageOutlinedIcon from "@mui/icons-material/LanguageOutlined";
import Inventory2OutlinedIcon from "@mui/icons-material/Inventory2Outlined";
import InsightsOutlinedIcon from "@mui/icons-material/InsightsOutlined";
import MemoryOutlinedIcon from "@mui/icons-material/MemoryOutlined";
import FeedbackOutlinedIcon from "@mui/icons-material/FeedbackOutlined";
import BugReportOutlinedIcon from "@mui/icons-material/BugReportOutlined";
import NotificationsActiveOutlinedIcon from "@mui/icons-material/NotificationsActiveOutlined";
import PhotoLibraryOutlinedIcon from "@mui/icons-material/PhotoLibraryOutlined";
import WebhookOutlinedIcon from "@mui/icons-material/WebhookOutlined";
import StorageOutlinedIcon from "@mui/icons-material/StorageOutlined";
import SecurityOutlinedIcon from "@mui/icons-material/SecurityOutlined";
import VpnKeyOutlinedIcon from "@mui/icons-material/VpnKeyOutlined";
import HistoryEduOutlinedIcon from "@mui/icons-material/HistoryEduOutlined";
import OpenInNewOutlinedIcon from "@mui/icons-material/OpenInNewOutlined";
import LogoutOutlinedIcon from "@mui/icons-material/LogoutOutlined";
import MenuIcon from "@mui/icons-material/Menu";
import { clientApi } from "@/lib/api";
import { adminMuiTheme } from "./muiTheme";

const DRAWER_WIDTH = 256;

interface AdminMe {
  id: string;
  username: string;
  role: string;
}

interface AdminHeaderMeta {
  title: string;
  subtitle?: string;
}

interface AdminContextValue {
  me: AdminMe | null;
  basePath: string;
  setHeaderMeta: (meta: AdminHeaderMeta) => void;
}

const AdminContext = createContext<AdminContextValue>({
  me: null,
  basePath: "",
  setHeaderMeta: () => {},
});

export function useAdminContext() {
  return useContext(AdminContext);
}

let cachedAdminSession: AdminMe | null = null;

export function clearCachedAdminSession() {
  cachedAdminSession = null;
}

/** Resolve randomized `/m/<code...>` base path from current URL or middleware cookie. */
export function resolveAdminBasePath(pathname: string, initialBase?: string): string {
  const fromPath = pathname.match(/^(\/m\/[A-Za-z0-9_-]{8,64})/)?.[1];
  if (fromPath) return fromPath;
  if (initialBase && initialBase.startsWith("/m/")) return initialBase;
  if (typeof document !== "undefined") {
    const cookieMatch = document.cookie.match(/(?:^|;\s*)piportal_admin_base=([^;]+)/);
    if (cookieMatch) {
      const decoded = decodeURIComponent(cookieMatch[1]);
      if (decoded.startsWith("/m/")) return decoded;
    }
  }
  return "/m/invalid";
}

function stripAdminPrefix(pathname: string): string {
  const mMatch = pathname.match(/^\/m\/[A-Za-z0-9_-]{8,64}(\/.*)?$/);
  if (mMatch) return mMatch[1] || "/";
  if (pathname === "/admin") return "/";
  if (pathname.startsWith("/admin/")) return pathname.slice("/admin".length);
  return pathname;
}

const NAV_GROUPS = [
  {
    group: "分析总览",
    items: [{ subPath: "", label: "综合统计仪表盘", icon: DashboardOutlinedIcon }],
  },
  {
    group: "官网与分发",
    items: [
      { subPath: "/site", label: "网站与 SEO 管理", icon: LanguageOutlinedIcon },
      { subPath: "/media", label: "官网媒体素材库", icon: PhotoLibraryOutlinedIcon },
      { subPath: "/releases", label: "包体上传与发布", icon: Inventory2OutlinedIcon },
    ],
  },
  {
    group: "用户洞察与推送",
    items: [
      { subPath: "/telemetry", label: "下载与激活分析", icon: InsightsOutlinedIcon },
      { subPath: "/hardware", label: "硬件调查统计", icon: MemoryOutlinedIcon },
      { subPath: "/feedback", label: "用户反馈中心", icon: FeedbackOutlinedIcon },
      { subPath: "/crashes", label: "崩溃日志聚合", icon: BugReportOutlinedIcon },
      { subPath: "/push", label: "客户端消息 PUSH", icon: NotificationsActiveOutlinedIcon },
    ],
  },
  {
    group: "安全与运维",
    items: [
      { subPath: "/security", label: "账号安全与会话", icon: SecurityOutlinedIcon },
      { subPath: "/api-keys", label: "CI/CD 发版 Token", icon: VpnKeyOutlinedIcon },
      { subPath: "/webhooks", label: "Webhook 运维告警", icon: WebhookOutlinedIcon },
      { subPath: "/ops", label: "系统运维与备份", icon: StorageOutlinedIcon },
      { subPath: "/audit", label: "操作审计日志", icon: HistoryEduOutlinedIcon },
    ],
  },
];

function AdminFrameInner({
  children,
  initialBasePath,
}: {
  children: React.ReactNode;
  initialBasePath?: string;
}) {
  const pathname = usePathname();
  const router = useRouter();
  const theme = useTheme();
  const isDesktop = useMediaQuery(theme.breakpoints.up("lg"));

  const basePath = useMemo(
    () => resolveAdminBasePath(pathname, initialBasePath),
    [pathname, initialBasePath]
  );
  const subRoute = useMemo(() => stripAdminPrefix(pathname), [pathname]);
  const isLoginPage = subRoute === "/login";

  const [mobileOpen, setMobileOpen] = useState(false);
  const [me, setMe] = useState<AdminMe | null>(cachedAdminSession);
  const [checking, setChecking] = useState(!isLoginPage && cachedAdminSession === null);
  const [headerMeta, setHeaderMeta] = useState<AdminHeaderMeta>({
    title: "PiPortal 控制台",
    subtitle: "统计分析、反馈回收、包体分发与客户端 Push",
  });

  useEffect(() => {
    if (isLoginPage) {
      setChecking(false);
      return;
    }
    if (cachedAdminSession) {
      setMe(cachedAdminSession);
      setChecking(false);
      return;
    }
    let active = true;
    clientApi<AdminMe>("/api/admin/auth/me")
      .then((user) => {
        cachedAdminSession = user;
        if (active) {
          setMe(user);
          setChecking(false);
        }
      })
      .catch(() => {
        cachedAdminSession = null;
        if (active) {
          router.replace(`${basePath}/login`);
        }
      });
    return () => {
      active = false;
    };
  }, [isLoginPage, router, basePath]);

  if (isLoginPage) {
    return (
      <AdminContext.Provider value={{ me, basePath, setHeaderMeta }}>
        <Box sx={{ minHeight: "100vh", bgcolor: "background.default" }}>{children}</Box>
      </AdminContext.Provider>
    );
  }

  const handleLogout = async () => {
    try {
      await clientApi("/api/admin/auth/logout", { method: "POST" });
    } finally {
      clearCachedAdminSession();
      setMe(null);
      router.replace(`${basePath}/login`);
    }
  };

  if (checking) {
    return (
      <Box
        sx={{
          minHeight: "100vh",
          bgcolor: "background.default",
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          gap: 2,
        }}
      >
        <CircularProgress size={32} color="primary" />
        <Typography variant="body2" color="text.secondary">
          正在校验管理员会话...
        </Typography>
      </Box>
    );
  }

  const drawerContent = (
    <Box sx={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <Toolbar sx={{ px: 2.5, gap: 1.5 }}>
        <Box
          component="img"
          src="/logo.png"
          alt="PiPortal"
          sx={{ width: 30, height: 30, borderRadius: 1 }}
        />
        <Box sx={{ minWidth: 0 }}>
          <Typography variant="subtitle1" noWrap sx={{ fontWeight: 700, lineHeight: 1.2 }}>
            PiPortal
          </Typography>
          <Typography variant="caption" color="text.secondary" noWrap>
            Secure Console
          </Typography>
        </Box>
      </Toolbar>
      <Divider />
      <Box sx={{ flex: 1, overflowY: "auto", py: 1 }}>
        {NAV_GROUPS.map((section) => (
          <List
            key={section.group}
            dense
            subheader={
              <ListSubheader
                component="div"
                sx={{
                  bgcolor: "transparent",
                  color: "text.secondary",
                  fontSize: "0.72rem",
                  fontWeight: 600,
                  letterSpacing: "0.06em",
                  textTransform: "uppercase",
                  lineHeight: "32px",
                  px: 2.5,
                }}
              >
                {section.group}
              </ListSubheader>
            }
          >
            {section.items.map((item) => {
              const targetHref = `${basePath}${item.subPath}`;
              const active =
                item.subPath === ""
                  ? subRoute === "/" || subRoute === ""
                  : subRoute.startsWith(item.subPath);
              const Icon = item.icon;
              return (
                <ListItemButton
                  key={item.subPath || "root"}
                  component={Link}
                  href={targetHref}
                  prefetch
                  selected={active}
                  onClick={() => setMobileOpen(false)}
                  sx={{
                    mx: 1.25,
                    my: 0.25,
                    borderRadius: 1.5,
                    py: 1,
                    "&.Mui-selected": {
                      bgcolor: "rgba(82, 165, 53, 0.16)",
                      color: "#a0e081",
                      "& .MuiListItemIcon-root": {
                        color: "#6cc349",
                      },
                      "&:hover": {
                        bgcolor: "rgba(82, 165, 53, 0.22)",
                      },
                    },
                  }}
                >
                  <ListItemIcon sx={{ minWidth: 36, color: "text.secondary" }}>
                    <Icon fontSize="small" />
                  </ListItemIcon>
                  <ListItemText
                    primary={item.label}
                    slotProps={{
                      primary: {
                        sx: {
                          fontSize: "0.875rem",
                          fontWeight: active ? 600 : 500,
                        },
                      },
                    }}
                  />
                </ListItemButton>
              );
            })}
          </List>
        ))}
      </Box>
    </Box>
  );

  return (
    <AdminContext.Provider value={{ me, basePath, setHeaderMeta }}>
      <Box sx={{ display: "flex", minHeight: "100vh", bgcolor: "background.default" }}>
        <AppBar
          position="fixed"
          sx={{
            width: { lg: `calc(100% - ${DRAWER_WIDTH}px)` },
            ml: { lg: `${DRAWER_WIDTH}px` },
          }}
        >
          <Toolbar sx={{ gap: 2 }}>
            {!isDesktop && (
              <IconButton
                color="inherit"
                edge="start"
                onClick={() => setMobileOpen(true)}
                aria-label="打开菜单"
              >
                <MenuIcon />
              </IconButton>
            )}
            <Box sx={{ flex: 1, minWidth: 0 }}>
              <Typography variant="subtitle1" noWrap sx={{ fontWeight: 600, lineHeight: 1.2 }}>
                {headerMeta.title}
              </Typography>
              {headerMeta.subtitle && (
                <Typography
                  variant="caption"
                  color="text.secondary"
                  noWrap
                  sx={{ display: { xs: "none", sm: "block" } }}
                >
                  {headerMeta.subtitle}
                </Typography>
              )}
            </Box>

            <Stack direction="row" spacing={1.5} sx={{ alignItems: "center" }}>
              <Typography
                variant="caption"
                color="text.secondary"
                sx={{ fontFamily: "monospace", display: { xs: "none", md: "block" } }}
              >
                @{me?.username}
              </Typography>
              <Chip label={me?.role || "owner"} size="small" color="primary" variant="outlined" />
              <Button
                component={Link}
                href="/"
                size="small"
                variant="outlined"
                color="inherit"
                startIcon={<OpenInNewOutlinedIcon fontSize="small" />}
              >
                看官网
              </Button>
              <Button
                size="small"
                variant="outlined"
                color="error"
                startIcon={<LogoutOutlinedIcon fontSize="small" />}
                onClick={handleLogout}
              >
                退出
              </Button>
            </Stack>
          </Toolbar>
        </AppBar>

        <Box component="nav" sx={{ width: { lg: DRAWER_WIDTH }, flexShrink: { lg: 0 } }}>
          {isDesktop ? (
            <Drawer
              variant="permanent"
              open
              sx={{
                "& .MuiDrawer-paper": {
                  boxSizing: "border-box",
                  width: DRAWER_WIDTH,
                },
              }}
            >
              {drawerContent}
            </Drawer>
          ) : (
            <Drawer
              variant="temporary"
              open={mobileOpen}
              onClose={() => setMobileOpen(false)}
              ModalProps={{ keepMounted: true }}
              sx={{
                "& .MuiDrawer-paper": {
                  boxSizing: "border-box",
                  width: DRAWER_WIDTH,
                },
              }}
            >
              {drawerContent}
            </Drawer>
          )}
        </Box>

        <Box
          component="main"
          sx={{
            flexGrow: 1,
            minWidth: 0,
            width: { lg: `calc(100% - ${DRAWER_WIDTH}px)` },
            pt: "80px",
            pb: 6,
            px: { xs: 2, sm: 3, md: 4 },
          }}
        >
          <Box sx={{ maxWidth: 1320, mx: "auto" }}>{children}</Box>
        </Box>
      </Box>
    </AdminContext.Provider>
  );
}

export function AdminPersistentFrame({
  children,
  initialBasePath,
}: {
  children: React.ReactNode;
  initialBasePath?: string;
}) {
  return (
    <ThemeProvider theme={adminMuiTheme}>
      <CssBaseline />
      <AdminFrameInner initialBasePath={initialBasePath}>{children}</AdminFrameInner>
    </ThemeProvider>
  );
}
