import { colorScheme, computed, setColorScheme, signal } from "nsh";
import {
  inputBridge,
  settingsBridge,
  type PlatformSummaryDto,
  type SettingsDto,
} from "../bridge";
import {
  type ButtonLayout,
  type GlyphStyle,
  setButtonLayout,
  setFocusReducedMotion,
  setGlyphOverride,
} from "../focus";
import { resolveEffectiveLocale, syncAppLocale } from "../i18n";
import { type BigScreenPreference, resolveLayoutMetrics } from "../layout/breakpoints";
import { bindUiThemeConfigSource } from "../layout/themePalette";
import { resolveUiFontFamily } from "../layout/uiFont";
import { bindUiScaleSource } from "../layout/uiScale";
import { setupDesktopMenuBar } from "../layout/windowChrome";
import { syncHapticFeedbackEnabled } from "../utils/haptics";

export interface SettingsStore {
  initialSettings: SettingsDto;
  settings: ReturnType<typeof signal<SettingsDto>>;
  commitSettings: (next: SettingsDto) => void;
  effectiveLocale: () => "zh-CN" | "en";
  handleUiScale: (scale: number) => void;
  handleDefaultMemoryMaxMb: (memoryMaxMb: number) => void;
  metrics: () => ReturnType<typeof resolveLayoutMetrics>;
  resolvedFontFamily: () => string;
  themeScopeKey: () => string;
}

export function createSettingsStore(platformInfo: PlatformSummaryDto): SettingsStore {
  const initialSettings = settingsBridge.load();
  const settings = signal<SettingsDto>(initialSettings);

  bindUiThemeConfigSource(() => ({
    mode: settings().theme || "dark",
    highContrast: settings().highContrast,
  }));
  bindUiScaleSource(() => settings().uiScale || 1);

  const applyHostLocale = (pref: string) => {
    syncAppLocale(pref);
    setupDesktopMenuBar();
  };
  queueMicrotask(() => applyHostLocale(initialSettings.locale || "system"));

  const effectiveLocale = () => resolveEffectiveLocale(settings().locale);

  const applyHostColorScheme = (themeMode: string) => {
    const scheme =
      themeMode === "light" || themeMode === "system" ? themeMode : "dark";
    setColorScheme(scheme);
  };
  if (initialSettings.theme && initialSettings.theme !== "dark") {
    queueMicrotask(() => applyHostColorScheme(initialSettings.theme));
  }

  const applyInputPreferences = (next: SettingsDto) => {
    const override = next.inputGlyphOverride as GlyphStyle | null;
    setGlyphOverride(override ?? null);
    const layout: ButtonLayout =
      next.inputButtonLayout === "swapped" ? "swapped" : "standard";
    setButtonLayout(layout);
    setFocusReducedMotion(Boolean(next.reducedMotion));
    syncHapticFeedbackEnabled(next.hapticFeedbackEnabled ?? true);
    try {
      const effectiveMode = next.enableGamepad
        ? next.inputRoutingMode || "auto"
        : "keyboard_steam_input";
      inputBridge.setRoutingMode(effectiveMode);
    } catch {
      // Ignore transient bridge errors in headless environments.
    }
  };
  queueMicrotask(() => applyInputPreferences(initialSettings));

  const commitSettings = (next: SettingsDto) => {
    if (next.theme !== settings().theme) {
      applyHostColorScheme(next.theme || "dark");
    }
    if (next.locale !== settings().locale) {
      applyHostLocale(next.locale || "system");
    }
    applyInputPreferences(next);
    settings.set(next);
  };

  const handleUiScale = (scale: number) => {
    commitSettings(settingsBridge.setUiScale(scale));
  };

  const handleDefaultMemoryMaxMb = (memoryMaxMb: number) => {
    commitSettings(settingsBridge.setDefaultMemoryMaxMb(memoryMaxMb));
  };

  const metrics = () =>
    resolveLayoutMetrics(
      platformInfo.isSteamDeck,
      settings().showInputLegend,
      (settings().bigScreenMode || "auto") as BigScreenPreference,
    );

  const resolvedFontFamily = () =>
    resolveUiFontFamily(settings().uiFontPreset || "system");

  const themeScopeKey = computed(() => {
    const s = settings();
    const mode = s.theme || "dark";
    const scheme =
      mode === "system" ? colorScheme() : mode === "light" ? "light" : "dark";
    return `${scheme}|${s.highContrast ? "high" : "normal"}|${s.uiScale || 1}|${s.reducedMotion ? "1" : "0"}`;
  });

  return {
    initialSettings,
    settings,
    commitSettings,
    effectiveLocale,
    handleUiScale,
    handleDefaultMemoryMaxMb,
    metrics,
    resolvedFontFamily,
    themeScopeKey,
  };
}
