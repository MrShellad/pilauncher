import { colorScheme } from "nsh";

export interface UiThemePalette {
  isLight: boolean;
  highContrast: boolean;
  solidBackdrop: string;
  shellScrim: string;
  sheetBg: string;
  level1Bg: string;
  level2Bg: string;
  level1Highlight: string;
  level2Highlight: string;
  border: string;
  dividerTop0: string;
  dividerBottom0: string;
  dividerTop1: string;
  dividerBottom1: string;
  dividerTop2: string;
  dividerBottom2: string;
  textPrimary: string;
  textSecondary: string;
  textMuted: string;
  textCaption: string;
}

const DARK_NORMAL: UiThemePalette = {
  isLight: false,
  highContrast: false,
  solidBackdrop: "#141618",
  shellScrim: "rgba(20, 21, 24, 0.84)",
  sheetBg: "#48494A",
  level1Bg: "#313233",
  level2Bg: "#242526",
  level1Highlight: "#3D3E40",
  level2Highlight: "#2E2F31",
  border: "#1E1E1F",
  dividerTop0: "#313233",
  dividerBottom0: "#5C5D60",
  dividerTop1: "#1E1E1F",
  dividerBottom1: "#48494A",
  dividerTop2: "#141516",
  dividerBottom2: "#3A3B3D",
  textPrimary: "#FFFFFF",
  textSecondary: "#D0D1D4",
  textMuted: "#A5A7AC",
  textCaption: "#96989E",
};

const DARK_HIGH_CONTRAST: UiThemePalette = {
  isLight: false,
  highContrast: true,
  solidBackdrop: "#0C0D0F",
  shellScrim: "rgba(10, 11, 13, 0.92)",
  sheetBg: "#2B2C2E",
  level1Bg: "#1E1E1F",
  level2Bg: "#141516",
  level1Highlight: "#48494A",
  level2Highlight: "#313233",
  border: "#FFFFFF",
  dividerTop0: "#141516",
  dividerBottom0: "#B1B2B5",
  dividerTop1: "#0C0D0F",
  dividerBottom1: "#8C8D90",
  dividerTop2: "#000000",
  dividerBottom2: "#707174",
  textPrimary: "#FFFFFF",
  textSecondary: "#FFFFFF",
  textMuted: "#E6E8EB",
  textCaption: "#E6E8EB",
};

const LIGHT_NORMAL: UiThemePalette = {
  isLight: true,
  highContrast: false,
  solidBackdrop: "#D0D1D4",
  shellScrim: "rgba(230, 232, 235, 0.90)",
  sheetBg: "#E6E8EB",
  level1Bg: "#D0D1D4",
  level2Bg: "#C0C2C6",
  level1Highlight: "#F4F6F8",
  level2Highlight: "#E6E8EB",
  border: "#1E1E1F",
  dividerTop0: "#B1B2B5",
  dividerBottom0: "#F4F6F8",
  dividerTop1: "#8C8D90",
  dividerBottom1: "#E6E8EB",
  dividerTop2: "#707174",
  dividerBottom2: "#D0D1D4",
  textPrimary: "#1E1E1F",
  textSecondary: "#3A3C3F",
  textMuted: "#56585D",
  textCaption: "#64666B",
};

const LIGHT_HIGH_CONTRAST: UiThemePalette = {
  isLight: true,
  highContrast: true,
  solidBackdrop: "#F4F6F8",
  shellScrim: "rgba(255, 255, 255, 0.95)",
  sheetBg: "#FFFFFF",
  level1Bg: "#E6E8EB",
  level2Bg: "#D0D1D4",
  level1Highlight: "#FFFFFF",
  level2Highlight: "#F4F6F8",
  border: "#000000",
  dividerTop0: "#48494A",
  dividerBottom0: "#FFFFFF",
  dividerTop1: "#1E1E1F",
  dividerBottom1: "#F4F6F8",
  dividerTop2: "#000000",
  dividerBottom2: "#E6E8EB",
  textPrimary: "#000000",
  textSecondary: "#000000",
  textMuted: "#1E1E1F",
  textCaption: "#1E1E1F",
};

interface AppearanceThemeConfig {
  mode: "dark" | "light" | "system";
  highContrast: boolean;
}

let themeConfigReader: () => AppearanceThemeConfig = () => ({
  mode: "dark",
  highContrast: false,
});

/**
 * Connects the palette resolver to the app's reactive settings accessor without writing
 * any signal during render/mount (zero reactive re-run warnings).
 */
export function bindUiThemeConfigSource(reader: () => { mode: string; highContrast: boolean }): void {
  themeConfigReader = () => {
    const raw = reader();
    const mode: "dark" | "light" | "system" =
      raw.mode === "light" ? "light" : raw.mode === "system" ? "system" : "dark";
    return { mode, highContrast: raw.highContrast };
  };
}

/** Reactive active surface & typography palette (follows OS dark/light automatically when `mode === "system"`). */
export function uiThemePalette(): UiThemePalette {
  const cfg = themeConfigReader();
  const resolved: "dark" | "light" =
    cfg.mode === "system" ? colorScheme() : cfg.mode;
  return resolved === "light"
    ? cfg.highContrast
      ? LIGHT_HIGH_CONTRAST
      : LIGHT_NORMAL
    : cfg.highContrast
      ? DARK_HIGH_CONTRAST
      : DARK_NORMAL;
}
