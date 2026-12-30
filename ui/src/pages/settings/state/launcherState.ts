import { signal } from "nsh";
import {
  settingsBridge,
  type SettingsDto,
  type UpdateAppearanceInputDto,
  type UpdateGeneralSettingsInputDto,
  type UpdateInputSettingsInputDto,
} from "../../../bridge";
import { t } from "../../../i18n";
import { ensurePixelFontRegistered } from "../../../layout/pixelFont";
import { ensureOppoFontRegistered } from "../../../layout/uiFont";
import { UI_SCALE_MAX_PCT, UI_SCALE_MIN_PCT } from "../../../layout/uiScale";
import {
  syncHapticFeedbackEnabled,
  triggerHapticImpact,
} from "../../../utils/haptics";
import { formatErrorMessage, type SettingsSliceContext } from "./types";

export function createLauncherSettingsSlice(ctx: SettingsSliceContext) {
  const { init, initialSettings: s, showToast } = ctx;

  // 1. General & Behavior (real backend-wired state persisted to settings.json)
  const normalizeUiLocale = (raw: string) =>
    raw === "system" ? "system" : raw.startsWith("en") ? "en" : "zh-CN";
  const locale = signal(normalizeUiLocale(s.locale || "system"));
  const defaultPage = signal(s.defaultStartPage === "instances" ? "instances" : "home");
  const afterLaunchAction = signal(s.afterLaunchAction || "keep_open");
  const showSnapshots = signal(Boolean(s.showSnapshots));
  const showOldVersions = signal(Boolean(s.showOldVersions));
  const openLogOnLaunch = signal(Boolean(s.openLogOnLaunch));
  const openCrashReportOnCrash = signal(s.openCrashReportOnCrash ?? true);

  const commitGeneral = (patch: UpdateGeneralSettingsInputDto): SettingsDto | null => {
    try {
      const updated = settingsBridge.updateGeneral(patch);
      locale.set(normalizeUiLocale(updated.locale || "system"));
      defaultPage.set(updated.defaultStartPage === "instances" ? "instances" : "home");
      afterLaunchAction.set(updated.afterLaunchAction || "keep_open");
      showSnapshots.set(Boolean(updated.showSnapshots));
      showOldVersions.set(Boolean(updated.showOldVersions));
      openLogOnLaunch.set(Boolean(updated.openLogOnLaunch));
      openCrashReportOnCrash.set(updated.openCrashReportOnCrash ?? true);
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast(
        t("settings.state.save_general_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
      return null;
    }
  };

  const setGeneralLocale = (nextLocale: string) => {
    locale.set(nextLocale);
    commitGeneral({ locale: nextLocale });
  };

  const setGeneralDefaultPage = (nextPage: string) => {
    defaultPage.set(nextPage);
    commitGeneral({ defaultStartPage: nextPage });
  };

  const setGeneralAfterLaunchAction = (nextAction: string) => {
    afterLaunchAction.set(nextAction);
    commitGeneral({ afterLaunchAction: nextAction });
  };

  const setGeneralShowSnapshots = (checked: boolean) => {
    triggerHapticImpact("light");
    showSnapshots.set(checked);
    commitGeneral({ showSnapshots: checked });
  };

  const setGeneralShowOldVersions = (checked: boolean) => {
    triggerHapticImpact("light");
    showOldVersions.set(checked);
    commitGeneral({ showOldVersions: checked });
  };

  const setGeneralOpenLogOnLaunch = (checked: boolean) => {
    triggerHapticImpact("light");
    openLogOnLaunch.set(checked);
    commitGeneral({ openLogOnLaunch: checked });
  };

  const setGeneralOpenCrashReportOnCrash = (checked: boolean) => {
    triggerHapticImpact("light");
    openCrashReportOnCrash.set(checked);
    commitGeneral({ openCrashReportOnCrash: checked });
  };

  // 2. Appearance & Display (real backend-wired state persisted to settings.json)
  const theme = signal(s.theme || "dark");
  const previewUiScalePct = signal<number | null>(null);
  const bigScreenMode = signal(s.bigScreenMode || "auto");
  const uiFontPreset = signal(s.uiFontPreset || "system");
  const showHomeSkin3d = signal(s.showHomeSkin3d);
  const allowInstancePackTheme = signal(s.allowInstancePackTheme ?? true);
  const highContrast = signal(s.highContrast);
  const reducedMotion = signal(s.reducedMotion);

  const commitAppearance = (patch: UpdateAppearanceInputDto): SettingsDto | null => {
    try {
      const updated = settingsBridge.updateAppearance(patch);
      theme.set(updated.theme || "dark");
      bigScreenMode.set(updated.bigScreenMode || "auto");
      uiFontPreset.set(updated.uiFontPreset || "system");
      showHomeSkin3d.set(updated.showHomeSkin3d);
      allowInstancePackTheme.set(updated.allowInstancePackTheme ?? true);
      highContrast.set(updated.highContrast);
      reducedMotion.set(updated.reducedMotion);
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast(
        t("settings.state.save_appearance_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
      return null;
    }
  };

  const setAppearanceUiScalePreview = (pct: number) => {
    const clamped = Math.min(UI_SCALE_MAX_PCT, Math.max(UI_SCALE_MIN_PCT, Math.round(pct)));
    previewUiScalePct.set(clamped);
  };

  const setAppearanceUiScale = (scale: number) => {
    const minScale = UI_SCALE_MIN_PCT / 100;
    const maxScale = UI_SCALE_MAX_PCT / 100;
    const clamped = Math.round(Math.min(maxScale, Math.max(minScale, scale)) * 100) / 100;
    previewUiScalePct.set(null);
    commitAppearance({ uiScale: clamped });
  };

  const setAppearanceTheme = (mode: string) => {
    theme.set(mode);
    commitAppearance({ theme: mode });
  };

  const setAppearanceBigScreenMode = (mode: string) => {
    bigScreenMode.set(mode);
    commitAppearance({ bigScreenMode: mode });
  };

  const setAppearanceFontPreset = (preset: string) => {
    uiFontPreset.set(preset);
    if (preset === "pixel") {
      ensurePixelFontRegistered();
    } else if (preset === "oppo") {
      ensureOppoFontRegistered();
    }
    commitAppearance({ uiFontPreset: preset });
  };

  const setAppearanceShowHomeSkin3d = (checked: boolean) => {
    triggerHapticImpact("light");
    showHomeSkin3d.set(checked);
    commitAppearance({ showHomeSkin3d: checked });
  };

  const setAppearanceAllowInstancePackTheme = (checked: boolean) => {
    triggerHapticImpact("light");
    allowInstancePackTheme.set(checked);
    commitAppearance({ allowInstancePackTheme: checked });
  };

  const setAppearanceHighContrast = (checked: boolean) => {
    triggerHapticImpact("light");
    highContrast.set(checked);
    commitAppearance({ highContrast: checked });
  };

  const setAppearanceReducedMotion = (checked: boolean) => {
    triggerHapticImpact("light");
    reducedMotion.set(checked);
    commitAppearance({ reducedMotion: checked });
  };


  // 3. Controls & Input (persisted to settings.json + synced to live ore-input backend)
  const enableGamepad = signal(s.enableGamepad);
  const inputRoutingMode = signal(s.inputRoutingMode || "auto");
  const buttonLayout = signal(s.inputButtonLayout === "swapped" ? "swapped" : "standard");
  const stickDeadzonePct = signal(s.inputStickDeadzonePct || 35);
  const stickDeadzonePreviewPct = signal<number | null>(null);
  const repeatSpeed = signal(s.inputRepeatSpeed || "normal");
  const legendMode = signal(
    s.inputLegendMode || (s.showInputLegend ? "auto" : "hidden"),
  );
  const glyphStyle = signal(s.inputGlyphOverride ?? "auto");
  const hapticFeedbackEnabled = signal(s.hapticFeedbackEnabled ?? true);

  const persistInputPatch = (patch: UpdateInputSettingsInputDto) => {
    try {
      const updated = settingsBridge.updateInput(patch);
      enableGamepad.set(updated.enableGamepad);
      inputRoutingMode.set(updated.inputRoutingMode || "auto");
      buttonLayout.set(updated.inputButtonLayout === "swapped" ? "swapped" : "standard");
      stickDeadzonePct.set(updated.inputStickDeadzonePct || 35);
      stickDeadzonePreviewPct.set(null);
      repeatSpeed.set(updated.inputRepeatSpeed || "normal");
      legendMode.set(
        updated.inputLegendMode || (updated.showInputLegend ? "auto" : "hidden"),
      );
      glyphStyle.set(updated.inputGlyphOverride ?? "auto");
      hapticFeedbackEnabled.set(updated.hapticFeedbackEnabled ?? true);
      syncHapticFeedbackEnabled(updated.hapticFeedbackEnabled ?? true);
      init.onSettingsChange?.(updated);
    } catch (err) {
      showToast(
        t("settings.state.save_input_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const setInputEnableGamepad = (checked: boolean) => {
    triggerHapticImpact("light");
    enableGamepad.set(checked);
    persistInputPatch({ enableGamepad: checked });
  };

  const setInputRoutingMode = (mode: string) => {
    inputRoutingMode.set(mode);
    persistInputPatch({ routingMode: mode });
  };

  const setInputButtonLayout = (layout: string) => {
    buttonLayout.set(layout);
    persistInputPatch({ buttonLayout: layout });
  };

  const setInputStickDeadzonePreviewPct = (pct: number) => {
    const clamped = Math.max(15, Math.min(60, Math.round(pct)));
    stickDeadzonePreviewPct.set(clamped);
  };

  const setInputStickDeadzonePct = (pct: number) => {
    const clamped = Math.max(15, Math.min(60, Math.round(pct)));
    stickDeadzonePct.set(clamped);
    stickDeadzonePreviewPct.set(null);
    persistInputPatch({ stickDeadzonePct: clamped });
  };

  const setInputRepeatSpeed = (speed: string) => {
    repeatSpeed.set(speed);
    persistInputPatch({ repeatSpeed: speed });
  };

  const setInputLegendMode = (mode: string) => {
    legendMode.set(mode);
    persistInputPatch({ legendMode: mode });
  };

  const setInputGlyphStyle = (style: string) => {
    glyphStyle.set(style);
    persistInputPatch({ glyphOverride: style });
  };

  const setInputHapticFeedbackEnabled = (checked: boolean) => {
    hapticFeedbackEnabled.set(checked);
    syncHapticFeedbackEnabled(checked);
    persistInputPatch({ hapticFeedbackEnabled: checked });
    if (checked) {
      triggerHapticImpact("light");
    }
  };

  const applyDefaults = (defaults: SettingsDto) => {
    locale.set(normalizeUiLocale(defaults.locale || "system"));
    defaultPage.set(defaults.defaultStartPage === "instances" ? "instances" : "home");
    afterLaunchAction.set(defaults.afterLaunchAction || "keep_open");
    showSnapshots.set(Boolean(defaults.showSnapshots));
    showOldVersions.set(Boolean(defaults.showOldVersions));
    openLogOnLaunch.set(Boolean(defaults.openLogOnLaunch));
    openCrashReportOnCrash.set(defaults.openCrashReportOnCrash ?? true);

    theme.set(defaults.theme || "dark");
    previewUiScalePct.set(null);
    bigScreenMode.set(defaults.bigScreenMode || "auto");
    uiFontPreset.set(defaults.uiFontPreset || "system");
    showHomeSkin3d.set(defaults.showHomeSkin3d);
    allowInstancePackTheme.set(defaults.allowInstancePackTheme ?? true);
    highContrast.set(defaults.highContrast);
    reducedMotion.set(defaults.reducedMotion);

    enableGamepad.set(defaults.enableGamepad);
    inputRoutingMode.set(defaults.inputRoutingMode || "auto");
    buttonLayout.set(defaults.inputButtonLayout || "standard");
    stickDeadzonePct.set(defaults.inputStickDeadzonePct || 35);
    stickDeadzonePreviewPct.set(null);
    repeatSpeed.set(defaults.inputRepeatSpeed || "normal");
    legendMode.set(defaults.inputLegendMode || "auto");
    glyphStyle.set(defaults.inputGlyphOverride ?? "auto");
    hapticFeedbackEnabled.set(defaults.hapticFeedbackEnabled ?? true);
    syncHapticFeedbackEnabled(defaults.hapticFeedbackEnabled ?? true);
  };

  return {
    // 1. General
    locale,
    defaultPage,
    afterLaunchAction,
    showSnapshots,
    showOldVersions,
    openLogOnLaunch,
    openCrashReportOnCrash,
    setGeneralLocale,
    setGeneralDefaultPage,
    setGeneralAfterLaunchAction,
    setGeneralShowSnapshots,
    setGeneralShowOldVersions,
    setGeneralOpenLogOnLaunch,
    setGeneralOpenCrashReportOnCrash,

    // 2. Appearance
    theme,
    previewUiScalePct,
    bigScreenMode,
    uiFontPreset,
    showHomeSkin3d,
    allowInstancePackTheme,
    highContrast,
    reducedMotion,
    setAppearanceUiScalePreview,
    setAppearanceUiScale,
    setAppearanceTheme,
    setAppearanceBigScreenMode,
    setAppearanceFontPreset,
    setAppearanceShowHomeSkin3d,
    setAppearanceAllowInstancePackTheme,
    setAppearanceHighContrast,
    setAppearanceReducedMotion,

    // 3. Input
    enableGamepad,
    inputRoutingMode,
    legendMode,
    glyphStyle,
    buttonLayout,
    stickDeadzonePct,
    stickDeadzonePreviewPct,
    repeatSpeed,
    hapticFeedbackEnabled,
    setInputEnableGamepad,
    setInputRoutingMode,
    setInputButtonLayout,
    setInputStickDeadzonePreviewPct,
    setInputStickDeadzonePct,
    setInputRepeatSpeed,
    setInputLegendMode,
    setInputGlyphStyle,
    setInputHapticFeedbackEnabled,

    applyDefaults,
  };
}
