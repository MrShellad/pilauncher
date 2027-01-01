"use client";

import React, { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  Chip,
  IconButton,
  InputAdornment,
  Stack,
  TextField,
  Typography,
} from "@mui/material";
import AdminPanelSettingsOutlinedIcon from "@mui/icons-material/AdminPanelSettingsOutlined";
import VisibilityOutlinedIcon from "@mui/icons-material/VisibilityOutlined";
import VisibilityOffOutlinedIcon from "@mui/icons-material/VisibilityOffOutlined";
import ArrowBackOutlinedIcon from "@mui/icons-material/ArrowBackOutlined";
import { clientApi } from "@/lib/api";
import {
  clearCachedAdminSession,
  useAdminContext,
} from "@/components/admin/AdminPersistentFrame";

export default function AdminLoginPage() {
  const router = useRouter();
  const { basePath } = useAdminContext();
  const [username, setUsername] = useState("admin");
  const [password, setPassword] = useState("");
  const [showPwd, setShowPwd] = useState(false);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);

  const onSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError("");
    setLoading(true);
    try {
      await clientApi("/api/admin/auth/login", {
        method: "POST",
        body: JSON.stringify({ username, password }),
      });
      clearCachedAdminSession();
      router.replace(basePath);
    } catch (err) {
      setError(err instanceof Error ? err.message : "登录失败");
    } finally {
      setLoading(false);
    }
  };

  return (
    <Box
      sx={{
        minHeight: "100vh",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        p: 2,
      }}
    >
      <Card sx={{ width: "100%", maxWidth: 420 }}>
        <CardContent sx={{ p: 4 }}>
          <Stack spacing={3}>
            <Stack spacing={1} sx={{ alignItems: "center", textAlign: "center" }}>
              <Box
                sx={{
                  width: 48,
                  height: 48,
                  borderRadius: 2,
                  bgcolor: "rgba(82, 165, 53, 0.14)",
                  color: "primary.light",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                }}
              >
                <AdminPanelSettingsOutlinedIcon fontSize="medium" />
              </Box>
              <Chip label="PIPORTAL ADMIN" size="small" color="primary" variant="outlined" />
              <Typography variant="h5">管理面板登录</Typography>
              <Typography variant="body2" color="text.secondary">
                管理官网 SEO、包体发布、激活统计、硬件调查与客户端 Push
              </Typography>
            </Stack>

            {error && <Alert severity="error">{error}</Alert>}

            <Box component="form" onSubmit={onSubmit}>
              <Stack spacing={2.5}>
                <TextField
                  label="管理员账号"
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  autoComplete="username"
                  fullWidth
                  required
                />
                <TextField
                  label="密码"
                  type={showPwd ? "text" : "password"}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  autoComplete="current-password"
                  helperText="默认密码可通过环境变量 PIPORTAL_ADMIN_PASSWORD 配置"
                  fullWidth
                  required
                  slotProps={{
                    input: {
                      endAdornment: (
                        <InputAdornment position="end">
                          <IconButton
                            edge="end"
                            onClick={() => setShowPwd((v) => !v)}
                            aria-label="切换密码显示"
                          >
                            {showPwd ? <VisibilityOffOutlinedIcon /> : <VisibilityOutlinedIcon />}
                          </IconButton>
                        </InputAdornment>
                      ),
                    },
                  }}
                />
                <Button
                  type="submit"
                  variant="contained"
                  size="large"
                  fullWidth
                  disabled={loading}
                >
                  {loading ? "登录中..." : "进入控制台"}
                </Button>
              </Stack>
            </Box>

            <Box sx={{ textAlign: "center" }}>
              <Button
                component={Link}
                href="/"
                size="small"
                color="inherit"
                startIcon={<ArrowBackOutlinedIcon fontSize="small" />}
              >
                返回展示官网
              </Button>
            </Box>
          </Stack>
        </CardContent>
      </Card>
    </Box>
  );
}
