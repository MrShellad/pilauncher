"use client";

import { createTheme } from "@mui/material/styles";

/**
 * Dedicated Material UI dark theme for PiPortal Admin Console.
 * Scoped strictly inside `/admin/layout.tsx` so public OreUI pages remain untouched.
 */
export const adminMuiTheme = createTheme({
  palette: {
    mode: "dark",
    primary: {
      main: "#52a535",
      light: "#6cc349",
      dark: "#3c8527",
      contrastText: "#ffffff",
    },
    secondary: {
      main: "#7345e5",
      light: "#9471e0",
      dark: "#5d2cc6",
    },
    info: {
      main: "#3b82f6",
    },
    warning: {
      main: "#f59e0b",
    },
    error: {
      main: "#ef4444",
    },
    success: {
      main: "#52a535",
    },
    background: {
      default: "#0f1115",
      paper: "#161922",
    },
    divider: "#262b36",
    text: {
      primary: "#f3f4f6",
      secondary: "#9ca3af",
    },
  },
  shape: {
    borderRadius: 8,
  },
  typography: {
    fontFamily:
      '"Sarasa UI SC", "Sarasa Gothic SC", system-ui, -apple-system, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif',
    h5: {
      fontWeight: 600,
      letterSpacing: "-0.01em",
    },
    h6: {
      fontWeight: 600,
      fontSize: "1rem",
    },
    button: {
      textTransform: "none",
      fontWeight: 500,
    },
  },
  components: {
    // Prevent MUI ModalManager from injecting padding-right / overflow:hidden onto body & AppBar
    // when html already reserves `scrollbar-gutter: stable`, eliminating right-edge layout shift.
    MuiModal: {
      defaultProps: {
        disableScrollLock: true,
      },
    },
    MuiDialog: {
      defaultProps: {
        disableScrollLock: true,
      },
    },
    MuiPopover: {
      defaultProps: {
        disableScrollLock: true,
      },
    },
    MuiMenu: {
      defaultProps: {
        disableScrollLock: true,
      },
    },
    MuiSelect: {
      defaultProps: {
        MenuProps: {
          disableScrollLock: true,
        },
      },
    },
    MuiTextField: {
      defaultProps: {
        slotProps: {
          select: {
            MenuProps: {
              disableScrollLock: true,
            },
          },
        },
      },
    },
    MuiPaper: {
      defaultProps: {
        elevation: 0,
      },
      styleOverrides: {
        root: {
          backgroundImage: "none",
          border: "1px solid #262b36",
        },
      },
    },
    MuiCard: {
      defaultProps: {
        elevation: 0,
      },
      styleOverrides: {
        root: {
          backgroundImage: "none",
          border: "1px solid #262b36",
        },
      },
    },
    MuiAppBar: {
      defaultProps: {
        elevation: 0,
      },
      styleOverrides: {
        root: {
          backgroundImage: "none",
          backgroundColor: "#14171f",
          borderBottom: "1px solid #262b36",
          paddingRight: "0 !important",
        },
      },
    },
    MuiDrawer: {
      styleOverrides: {
        paper: {
          backgroundImage: "none",
          backgroundColor: "#12151c",
          borderRight: "1px solid #262b36",
        },
      },
    },
    MuiButton: {
      defaultProps: {
        disableElevation: true,
      },
    },
    MuiTableCell: {
      styleOverrides: {
        head: {
          backgroundColor: "#1c202b",
          color: "#cbd5e1",
          fontWeight: 600,
          borderBottom: "1px solid #262b36",
        },
        body: {
          borderBottom: "1px solid #20242f",
        },
      },
    },
    MuiTab: {
      styleOverrides: {
        root: {
          minHeight: 44,
          fontWeight: 500,
        },
      },
    },
  },
});
