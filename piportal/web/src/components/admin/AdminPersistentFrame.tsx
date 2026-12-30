"use client";

import React, { createContext, useContext, useEffect, useState } from "react";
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
import NotificationsActiveOutlinedIcon from "@mui/icons-material/NotificationsActiveOutlined";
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
  setHeaderMeta: (meta: AdminHeaderMeta) => void;
}

const AdminContext = createContext<AdminContextValue>({
  me: null,
  setHeaderMeta: () => {},
});

export function useAdminContext() {
  return useContext(AdminContext);
}

let cachedAdminSession: AdminMe | null = null;

export function clearCachedAdminSession() {
  cachedAdminSession = null;
}

const NAV_GROUPS = [
  {
    group: "总览",
    items: [
      { href: "/admin", label: "数据仪表盘", icon: DashboardOutlinedIcon },
    ],
  },
  {
    group: "官网与分发",
    items: [
      { href: "/admin/site", label: "网站与 SEO 管理", icon: LanguageOutlinedIcon },
      { href: "/admin/releases", label: "包体上传与发布", icon: Inventory2OutlinedIcon },
    ],
  },
  {
    group: "客户端云服务",
    items: [
      { href: "/admin/telemetry", label: "激活与活跃统计", icon: InsightsOutlinedIcon },
      { href: "/admin/hardware", label: "硬件调查回收", icon: MemoryOutlinedIcon },
      { href: "/admin/push", label: "客户端消息 PUSH", icon: NotificationsActiveOutlinedIcon },
    ],
  },
];

function AdminFrameInner({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const router = useRouter();
  const theme = useTheme();
  const isDesktop = useMediaQuery(theme.breakpoints.up("lg"));
  const isLoginPage = pathname === "/admin/login";

  const [mobileOpen, setMobileOpen] = useState(false);
  const [me, setMe] = useState<AdminMe | null>(cachedAdminSession);
  const [checking, setChecking] = useState(!isLoginPage && cachedAdminSession === null);
  const [headerMeta, setHeaderMeta] = useState<AdminHeaderMeta>({
    title: "PiPortal 控制台",
    subtitle: "管理官网内容、包体分发、统计与客户端 Push",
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
          router.replace("/admin/login");
        }
      });
    return () => {
      active = false;
    };
  }, [isLoginPage, router]);

  if (isLoginPage) {
    return (
      <Box sx={{ minHeight: "100vh", bgcolor: "background.default" }}>
        {children}
      </Box>
    );
  }

  const handleLogout = async () => {
    try {
      await clientApi("/api/admin/auth/logout", { method: "POST" });
    } finally {
      clearCachedAdminSession();
      setMe(null);
      router.replace("/admin/login");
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
            Admin Console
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
              const active =
                item.href === "/admin"
                  ? pathname === "/admin"
                  : pathname.startsWith(item.href);
              const Icon = item.icon;
              return (
                <ListItemButton
                  key={item.href}
                  component={Link}
                  href={item.href}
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
    <AdminContext.Provider value={{ me, setHeaderMeta }}>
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
              <Chip
                label={me?.role || "owner"}
                size="small"
                color="primary"
                variant="outlined"
              />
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

        <Box
          component="nav"
          sx={{ width: { lg: DRAWER_WIDTH }, flexShrink: { lg: 0 } }}
        >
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

export function AdminPersistentFrame({ children }: { children: React.ReactNode }) {
  return (
    <ThemeProvider theme={adminMuiTheme}>
      <CssBaseline />
      <AdminFrameInner>{children}</AdminFrameInner>
    </ThemeProvider>
  );
}
