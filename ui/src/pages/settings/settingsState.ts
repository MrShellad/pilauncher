import { signal } from "nsh";
import type { ToastTone } from "nsh-oreui";
import { settingsBridge } from "../../bridge";
import { t } from "../../i18n";
import { isMobileHostOs, triggerHapticSelection } from "../../utils/haptics";
import { createGameSettingsSlice } from "./state/gameState";
import { createLauncherSettingsSlice } from "./state/launcherState";
import { createMediaSettingsSlice } from "./state/mediaState";
import { createNetworkStorageSlice } from "./state/networkStorageState";
import { createSystemSettingsSlice } from "./state/systemState";
import {
  formatErrorMessage,
  type JavaMajorSlot,
  type SettingsSectionId,
  type SettingsSliceContext,
  type SettingsStoreInit,
} from "./state/types";

export {
  JAVA_MAJOR_SLOTS,
  SETTINGS_NAV_GROUPS,
  SETTINGS_NAV_ITEMS,
  formatStorageBytes,
  parseJavaMajorOption,
  parseJavaProviderKey,
  type ConnectivityFilterTab,
  type JavaMajorSlot,
  type JavaMajorSlotDef,
  type SettingsNavGroupId,
  type SettingsNavItem,
  type SettingsSectionId,
  type SettingsStoreInit,
} from "./state/types";

/**
 * Reactive Settings UI state store composed from five cohesive domain slices
 * (`launcher`, `media`, `game`, `networkStorage`, `system`).
 */
export function createSettingsUiStore(init: SettingsStoreInit) {
  const initialSettings = init.settings();
  const isAndroid =
    isMobileHostOs() || init.platformInfo.os.toLowerCase() === "android";
  const isMobile = isMobileHostOs() || init.platformInfo.os.toLowerCase() === "android";
  const isLinuxOrSteamDeck =
    init.platformInfo.os.toLowerCase() === "linux" || init.platformInfo.isSteamDeck;

  // Navigation & overlay state (supports controlled section lifted above ThemeProvider)
  const localActiveSection = signal<SettingsSectionId>(init.initialSection ?? "general");
  const activeSection = () => init.section?.() ?? localActiveSection();
  const toastOpen = signal(false);
  const toastTitle = signal("");
  const toastDesc = signal("");
  const toastTone = signal<ToastTone>("info");
  const clearCacheDialogOpen = signal(false);
  const clearTokensDialogOpen = signal(false);
  const noticesDialogOpen = signal(false);
  const legalDialogOpen = signal(false);
  const liveLogsDialogOpen = signal(false);
  const resetAllDialogOpen = signal(false);
  const javaPickerMajor = signal<JavaMajorSlot | null>(null);
  const javaPickerSource = signal<"system" | "managed">("system");

  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let toastSeq = 0;

  const dismissToast = () => {
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    toastOpen.set(false);
  };

  const showToast = (
    title: string,
    description: string,
    tone: ToastTone = "info",
    durationMs = 3000,
  ) => {
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    toastSeq += 1;
    const seq = toastSeq;
    toastTitle.set(title);
    toastDesc.set(description);
    toastTone.set(tone);
    toastOpen.set(true);
    if (durationMs > 0) {
      toastTimer = setTimeout(() => {
        if (toastSeq === seq) {
          toastTimer = null;
          toastOpen.set(false);
        }
      }, durationMs);
    }
  };

  const ctx: SettingsSliceContext = {
    init,
    initialSettings,
    isAndroid,
    isMobile,
    isLinuxOrSteamDeck,
    showToast,
    clearCacheDialogOpen,
    noticesDialogOpen,
    legalDialogOpen,
    javaPickerMajor,
    javaPickerSource,
  };

  const { applyDefaults: resetLauncher, ...launcherSlice } =
    createLauncherSettingsSlice(ctx);
  const mediaSlice = createMediaSettingsSlice(ctx);
  const { applyDefaults: resetGame, ...gameSlice } = createGameSettingsSlice(ctx);
  const {
    applyDefaults: resetNetworkStorage,
    storageStatsRaw,
    ...networkStorageSlice
  } = createNetworkStorageSlice(ctx);
  const { applyDefaults: resetSystem, ...systemSlice } = createSystemSettingsSlice(ctx);

  const selectSection = (section: SettingsSectionId) => {
    if (activeSection() !== section) {
      triggerHapticSelection();
    }
    localActiveSection.set(section);
    init.onSelectSection?.(section);
    if (section === "storage" && storageStatsRaw() === null) {
      void networkStorageSlice.refreshStorageStats(false);
    }
    if (section === "game_defaults") {
      gameSlice.refreshHostMemory();
    }
  };

  if (activeSection() === "storage") {
    void networkStorageSlice.refreshStorageStats(false);
  }

  const resetAllSettings = () => {
    if (systemSlice.isResettingAll()) return;
    systemSlice.isResettingAll.set(true);
    try {
      const defaults = settingsBridge.resetAll();
      resetLauncher(defaults);
      resetGame(defaults);
      resetNetworkStorage(defaults);
      resetSystem(defaults);
      resetAllDialogOpen.set(false);

      init.onSettingsChange?.(defaults);
      showToast(
        t("settings.state.reset_all_title"),
        t("settings.state.reset_all_desc"),
        "success",
        4000,
      );
    } catch (err) {
      showToast(
        t("settings.state.reset_all_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      systemSlice.isResettingAll.set(false);
    }
  };

  return {
    platformInfo: init.platformInfo,
    settings: init.settings,
    isAndroid,
    isMobile,
    isLinuxOrSteamDeck,

    activeSection,
    selectSection,
    toastOpen,
    toastTitle,
    toastDesc,
    toastTone,
    clearCacheDialogOpen,
    clearTokensDialogOpen,
    noticesDialogOpen,
    legalDialogOpen,
    liveLogsDialogOpen,
    resetAllDialogOpen,
    javaPickerMajor,
    javaPickerSource,
    dismissToast,
    showToast,

    onChangeUiScale: init.onChangeUiScale,
    onChangeDefaultMemoryMaxMb: init.onChangeDefaultMemoryMaxMb,
    onBuildDiagnostics: init.onBuildDiagnostics,
    onOpenLogin: init.onOpenLogin,

    ...launcherSlice,
    ...mediaSlice,
    ...gameSlice,
    ...networkStorageSlice,
    ...systemSlice,
    resetAllSettings,
  };
}

export type SettingsUiStore = ReturnType<typeof createSettingsUiStore>;
