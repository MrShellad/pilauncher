import { signal } from "nsh";
import type { ToastTone } from "nsh-oreui";
import {
  LauncherAudio,
  LauncherBackdrop,
  LauncherDiagnostics,
  LauncherDownloads,
  LauncherJava,
  LauncherSettings,
  LauncherStorage,
  type AccountDto,
  type AudioStateDto,
  type BackdropStateDto,
  type ConnectivityProbeDto,
  type HostMemoryBudgetDto,
  type JavaRuntimeDto,
  type PlatformSummaryDto,
  type SettingsDto,
  type StorageStatsDto,
  type StorageSummaryDto,
  type UpdateAppearanceInputDto,
  type UpdateDiagnosticsSettingsInputDto,
  type UpdateDownloadSettingsInputDto,
  type UpdateGameDefaultsInputDto,
  type UpdateGeneralSettingsInputDto,
  type UpdateInputSettingsInputDto,
} from "ore/launcher";
import type { OreIconName } from "../../components/OreIcon";
import { ensurePixelFontRegistered } from "../../layout/pixelFont";
import { ensureOppoFontRegistered } from "../../layout/uiFont";
import { UI_SCALE_MAX_PCT, UI_SCALE_MIN_PCT } from "../../layout/uiScale";
import { readHostMemoryBudget } from "../../utils/memoryBudget";

export type SettingsSectionId =
  | "general"
  | "appearance"
  | "input"
  | "java_runtime"
  | "game_defaults"
  | "network"
  | "storage"
  | "account"
  | "diagnostics";

export type SettingsNavGroupId = "launcher" | "game" | "network_storage" | "system";

export interface SettingsNavItem {
  id: SettingsSectionId;
  group: SettingsNavGroupId;
  label: string;
  icon: OreIconName;
  accentBg: string;
  accentBorder: string;
  iconColor: string;
}

export const SETTINGS_NAV_GROUPS: readonly { id: SettingsNavGroupId; label: string }[] = [
  { id: "launcher", label: "启动器" },
  { id: "game", label: "游戏" },
  { id: "network_storage", label: "网络与存储" },
  { id: "system", label: "系统" },
] as const;

export const SETTINGS_NAV_ITEMS: readonly SettingsNavItem[] = [
  // 一、启动器
  {
    id: "general",
    group: "launcher",
    label: "通用与行为",
    icon: "settings",
    accentBg: "#183D3D",
    accentBorder: "#2A9D8F",
    iconColor: "#7AE5D8",
  },
  {
    id: "appearance",
    group: "launcher",
    label: "外观与显示",
    icon: "sparkles",
    accentBg: "#1D3557",
    accentBorder: "#457B9D",
    iconColor: "#8ECAE6",
  },
  {
    id: "input",
    group: "launcher",
    label: "控制与输入",
    icon: "gamepad",
    accentBg: "#322449",
    accentBorder: "#7E57C2",
    iconColor: "#C4B5FD",
  },
  // 二、游戏
  {
    id: "java_runtime",
    group: "game",
    label: "Java 运行时",
    icon: "cpu",
    accentBg: "#1E4623",
    accentBorder: "#3C8527",
    iconColor: "#7EE05A",
  },
  {
    id: "game_defaults",
    group: "game",
    label: "默认游戏配置",
    icon: "sliders",
    accentBg: "#24472B",
    accentBorder: "#4E9F3D",
    iconColor: "#A3F7BF",
  },
  // 三、网络与存储
  {
    id: "network",
    group: "network_storage",
    label: "下载与网络",
    icon: "download",
    accentBg: "#432818",
    accentBorder: "#C86B2B",
    iconColor: "#FFA94D",
  },
  {
    id: "storage",
    group: "network_storage",
    label: "存储与数据",
    icon: "folder-input",
    accentBg: "#3C352E",
    accentBorder: "#8D7B68",
    iconColor: "#E5D3B3",
  },
  // 四、系统
  {
    id: "account",
    group: "system",
    label: "账号与安全",
    icon: "user",
    accentBg: "#473812",
    accentBorder: "#C9A227",
    iconColor: "#FFE066",
  },
  {
    id: "diagnostics",
    group: "system",
    label: "诊断与关于",
    icon: "info",
    accentBg: "#2E3440",
    accentBorder: "#6C7A89",
    iconColor: "#D8DEE9",
  },
] as const;

export type JavaMajorSlot = 8 | 17 | 21 | 25;

export type ConnectivityFilterTab = "all" | "dns" | "meta" | "cdn";

export interface JavaMajorSlotDef {
  major: JavaMajorSlot;
  title: string;
  placeholder: string;
}

export const JAVA_MAJOR_SLOTS: readonly JavaMajorSlotDef[] = [
  {
    major: 8,
    title: "Java 8",
    placeholder: "自动匹配本机 JDK 8 或托管 JRE 8",
  },
  {
    major: 17,
    title: "Java 17",
    placeholder: "自动匹配本机 JDK 17 或托管 JRE 17",
  },
  {
    major: 21,
    title: "Java 21",
    placeholder: "自动匹配本机 JDK 21 或托管 JRE 21",
  },
  {
    major: 25,
    title: "Java 25",
    placeholder: "自动匹配本机 JDK 25 或托管 JRE 25",
  },
] as const;

export function parseJavaMajorOption(label: string): JavaMajorSlot {
  if (label.includes("8")) return 8;
  if (label.includes("17")) return 17;
  if (label.includes("25")) return 25;
  return 21;
}

export function parseJavaProviderKey(label: string): "adoptium" | "mojang" | "zulu" {
  const lower = label.toLowerCase();
  if (lower.includes("mojang")) return "mojang";
  if (lower.includes("zulu")) return "zulu";
  return "adoptium";
}

function formatErrorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  return String(err);
}

export function formatStorageBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = bytes;
  let unitIdx = 0;
  while (value >= 1024 && unitIdx < units.length - 1) {
    value /= 1024;
    unitIdx += 1;
  }
  if (unitIdx === 0) return `${Math.round(value)} B`;
  const precision = value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(precision)} ${units[unitIdx]}`;
}

export interface SettingsStoreInit {
  platformInfo: PlatformSummaryDto;
  settings: () => SettingsDto;
  accounts: () => AccountDto[];
  selectedInstanceId?: () => string | null;
  peekBackdropState?: () => BackdropStateDto;
  initialSection?: SettingsSectionId;
  section?: () => SettingsSectionId;
  onSelectSection?: (section: SettingsSectionId) => void;
  onSettingsChange?: (next: SettingsDto) => void;
  onBackdropChange?: (next: BackdropStateDto) => void;
  onChangeUiScale: (scale: number) => void;
  onChangeDefaultMemoryMaxMb: (memoryMaxMb: number) => void;
  onBuildDiagnostics: () => string;
  onOpenLogin: () => void;
  onSelectAccount: (id: string) => void;
  onLogoutAccount: (id: string) => void;
  onRestartOnboarding?: () => void;
}

/**
 * Reactive Settings UI state store.
 * - Java Runtime page (`LauncherJava`) is wired end-to-end to `ore-java`, SQLite `java_runtimes`,
 *   native OS file dialogs, and `settings.json` in-memory persistence.
 * - Remaining planned sections retain clean frontend state awaiting their respective milestones.
 */
export function createSettingsUiStore(init: SettingsStoreInit) {
  const s = init.settings();
  const isAndroid = init.platformInfo.os.toLowerCase() === "android";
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

  // 1. General & Behavior (real backend-wired state persisted to settings.json)
  const normalizeUiLocale = (raw: string) =>
    raw === "system" ? "system" : raw.startsWith("en") ? "en" : "zh-CN";
  const locale = signal(normalizeUiLocale(s.locale || "zh-CN"));
  const defaultPage = signal(s.defaultStartPage === "instances" ? "instances" : "home");
  const afterLaunchAction = signal(s.afterLaunchAction || "keep_open");
  const showSnapshots = signal(Boolean(s.showSnapshots));
  const showOldVersions = signal(Boolean(s.showOldVersions));
  const openLogOnLaunch = signal(Boolean(s.openLogOnLaunch));
  const openCrashReportOnCrash = signal(s.openCrashReportOnCrash ?? true);

  const commitGeneral = (patch: UpdateGeneralSettingsInputDto): SettingsDto | null => {
    try {
      const updated = LauncherSettings.updateGeneral(patch);
      locale.set(normalizeUiLocale(updated.locale || "zh-CN"));
      defaultPage.set(updated.defaultStartPage === "instances" ? "instances" : "home");
      afterLaunchAction.set(updated.afterLaunchAction || "keep_open");
      showSnapshots.set(Boolean(updated.showSnapshots));
      showOldVersions.set(Boolean(updated.showOldVersions));
      openLogOnLaunch.set(Boolean(updated.openLogOnLaunch));
      openCrashReportOnCrash.set(updated.openCrashReportOnCrash ?? true);
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast("保存通用与行为设置失败", formatErrorMessage(err), "danger", 4000);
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
    showSnapshots.set(checked);
    commitGeneral({ showSnapshots: checked });
  };

  const setGeneralShowOldVersions = (checked: boolean) => {
    showOldVersions.set(checked);
    commitGeneral({ showOldVersions: checked });
  };

  const setGeneralOpenLogOnLaunch = (checked: boolean) => {
    openLogOnLaunch.set(checked);
    commitGeneral({ openLogOnLaunch: checked });
  };

  const setGeneralOpenCrashReportOnCrash = (checked: boolean) => {
    openCrashReportOnCrash.set(checked);
    commitGeneral({ openCrashReportOnCrash: checked });
  };

  // 2. Appearance & Display (real backend-wired state persisted to settings.json)
  const theme = signal(s.theme || "dark");
  const previewUiScalePct = signal<number | null>(null);
  const bigScreenMode = signal(s.bigScreenMode || "auto");
  const uiFontPreset = signal(s.uiFontPreset || "system");
  const showHomeSkin3d = signal(s.showHomeSkin3d);
  const highContrast = signal(s.highContrast);
  const reducedMotion = signal(s.reducedMotion);

  const commitAppearance = (patch: UpdateAppearanceInputDto): SettingsDto | null => {
    try {
      const updated = LauncherSettings.updateAppearance(patch);
      theme.set(updated.theme || "dark");
      bigScreenMode.set(updated.bigScreenMode || "auto");
      uiFontPreset.set(updated.uiFontPreset || "system");
      showHomeSkin3d.set(updated.showHomeSkin3d);
      highContrast.set(updated.highContrast);
      reducedMotion.set(updated.reducedMotion);
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast("保存外观与显示设置失败", formatErrorMessage(err), "danger", 4000);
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
    showHomeSkin3d.set(checked);
    commitAppearance({ showHomeSkin3d: checked });
  };

  const setAppearanceHighContrast = (checked: boolean) => {
    highContrast.set(checked);
    commitAppearance({ highContrast: checked });
  };

  const setAppearanceReducedMotion = (checked: boolean) => {
    reducedMotion.set(checked);
    commitAppearance({ reducedMotion: checked });
  };

  // 2a. Layered Backdrop & Minecraft 3D Panorama (official MSA + consent gates, custom path)
  const defaultBackdropState: BackdropStateDto = {
    mode: s.backdropMode || "scenic",
    panoramaSource: "follow_selected_instance",
    panoramaVersionId: undefined,
    panoramaCustomPath: undefined,
    panoramaUseResourcePack: true,
    panoramaRotationSpeed: 1.0,
    panoramaBlur: 0.2,
    parallaxEnabled: true,
    parallaxStrength: 0.5,
    customWallpaperPath: undefined,
    customWallpaperUri: undefined,
    hasMicrosoftAccount: false,
    consentAccepted: false,
    blockReason: "disabled",
    installedVersions: [],
    activeLabel: undefined,
    activeArchiveKind: undefined,
    activeSourcePath: undefined,
    activeEntryPrefix: undefined,
  };
  const activeSelectedInstanceId = () => init.selectedInstanceId?.() ?? null;
  const initialBackdropState = init.peekBackdropState?.() ?? defaultBackdropState;
  const backdropState = signal<BackdropStateDto>(initialBackdropState);
  const backdropBlurPreviewPct = signal<number | null>(null);
  const backdropSpeedPreviewPct = signal<number | null>(null);
  const backdropParallaxStrengthPreviewPct = signal<number | null>(null);
  const backdropCustomPathInput = signal<string>(
    initialBackdropState.panoramaCustomPath ?? "",
  );
  const panoramaConsentDialogOpen = signal(false);
  const pendingPanoramaSource = signal<string | null>(null);
  const isRescanningBackdrop = signal(false);
  const isPickingBackdropPath = signal(false);

  const syncBackdropState = (next: BackdropStateDto) => {
    backdropState.set(next);
    backdropCustomPathInput.set(next.panoramaCustomPath ?? "");
    init.onBackdropChange?.(next);
    try {
      init.onSettingsChange?.(LauncherSettings.load());
    } catch {
      // Ignore transient settings refresh errors.
    }
  };

  const refreshBackdropState = () => {
    try {
      const fresh = LauncherBackdrop.state(activeSelectedInstanceId());
      backdropState.set(fresh);
      backdropCustomPathInput.set(fresh.panoramaCustomPath ?? "");
      init.onBackdropChange?.(fresh);
      return fresh;
    } catch {
      return backdropState();
    }
  };

  const setBackdropMode = (nextMode: string) => {
    const latest = refreshBackdropState();
    try {
      const updated = LauncherBackdrop.updateConfig(
        { mode: nextMode },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
      if (
        nextMode === "panorama" &&
        updated.panoramaSource !== "custom_path" &&
        latest.hasMicrosoftAccount &&
        !updated.consentAccepted
      ) {
        pendingPanoramaSource.set(updated.panoramaSource);
        panoramaConsentDialogOpen.set(true);
      }
    } catch (err) {
      showToast("切换背景模式失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const selectPanoramaSource = (nextSource: string) => {
    const latest = refreshBackdropState();
    const needsOfficialGate =
      nextSource === "follow_selected_instance" || nextSource === "installed_version";
    if (needsOfficialGate && latest.hasMicrosoftAccount && !latest.consentAccepted) {
      pendingPanoramaSource.set(nextSource);
      panoramaConsentDialogOpen.set(true);
      return;
    }
    try {
      const updated = LauncherBackdrop.updateConfig(
        { mode: "panorama", panoramaSource: nextSource },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
      if (needsOfficialGate && !updated.hasMicrosoftAccount) {
        showToast(
          "需要微软正版授权",
          "请先登录微软正版账号后再启用本机游戏全景；当前将自动回退至分层风景壁纸。",
          "warning",
          4000,
        );
      }
    } catch (err) {
      showToast("切换全景来源失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const openPanoramaConsentDialog = () => {
    const latest = refreshBackdropState();
    if (!latest.hasMicrosoftAccount) {
      showToast(
        "需要微软正版授权",
        "请先在账号管理中登录微软正版账号，再授权读取本机 Minecraft 全景背景。",
        "warning",
        4000,
      );
      return;
    }
    pendingPanoramaSource.set(
      latest.panoramaSource === "custom_path"
        ? "follow_selected_instance"
        : latest.panoramaSource,
    );
    panoramaConsentDialogOpen.set(true);
  };

  const confirmGamePanoramaConsent = () => {
    try {
      let updated = LauncherBackdrop.grantConsent(activeSelectedInstanceId());
      const desiredSource = pendingPanoramaSource();
      pendingPanoramaSource.set(null);
      if (
        desiredSource &&
        (desiredSource === "follow_selected_instance" ||
          desiredSource === "installed_version") &&
        updated.panoramaSource !== desiredSource
      ) {
        updated = LauncherBackdrop.updateConfig(
          { panoramaSource: desiredSource },
          activeSelectedInstanceId(),
        );
      }
      syncBackdropState(updated);
      panoramaConsentDialogOpen.set(false);
      if (updated.activeLabel) {
        showToast(
          "已启用 MC 动态全景背景",
          `正在展示 ${updated.activeLabel} 3D 全景背景。`,
          "success",
        );
      } else {
        showToast(
          "已记录全景读取授权",
          "暂未在本机检测到可用的已部署客户端核心，安装或部署任意 Java 版实例后将自动切换为 3D 全景。",
          "info",
          4200,
        );
      }
    } catch (err) {
      panoramaConsentDialogOpen.set(false);
      showToast("无法启用 MC 动态全景", formatErrorMessage(err), "danger", 4000);
    }
  };

  const revokeGamePanoramaConsent = () => {
    try {
      const updated = LauncherBackdrop.revokeConsent(activeSelectedInstanceId());
      syncBackdropState(updated);
      showToast(
        "已撤回游戏全景授权",
        "已停止读取本机游戏全景贴图，当前已回退至分层风景壁纸。",
        "info",
      );
    } catch (err) {
      showToast("撤回全景授权失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const selectPanoramaVersion = (versionId: string) => {
    try {
      const updated = LauncherBackdrop.updateConfig(
        {
          mode: "panorama",
          panoramaSource: "installed_version",
          panoramaVersionId: versionId,
        },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast("切换全景版本失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const setPanoramaUseResourcePack = (checked: boolean) => {
    try {
      const updated = LauncherBackdrop.updateConfig(
        { panoramaUseResourcePack: checked },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast("保存材质包全景设置失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const setPanoramaBlurPreviewPct = (pct: number) => {
    backdropBlurPreviewPct.set(Math.min(100, Math.max(0, Math.round(pct))));
  };

  const setPanoramaBlurPct = (pct: number) => {
    const clamped = Math.min(100, Math.max(0, Math.round(pct)));
    backdropBlurPreviewPct.set(null);
    try {
      const updated = LauncherBackdrop.updateConfig(
        { panoramaBlur: clamped / 100 },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast("保存全景虚化设置失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const setPanoramaSpeedPreviewPct = (pct: number) => {
    backdropSpeedPreviewPct.set(Math.min(200, Math.max(0, Math.round(pct))));
  };

  const setPanoramaSpeedPct = (pct: number) => {
    const clamped = Math.min(200, Math.max(0, Math.round(pct)));
    backdropSpeedPreviewPct.set(null);
    try {
      const updated = LauncherBackdrop.updateConfig(
        { panoramaRotationSpeed: clamped / 100 },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast("保存全景转速设置失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const setBackdropParallaxEnabled = (checked: boolean) => {
    try {
      const updated = LauncherBackdrop.updateConfig(
        { parallaxEnabled: checked },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast("保存视差背景设置失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const setBackdropParallaxStrengthPreviewPct = (pct: number) => {
    backdropParallaxStrengthPreviewPct.set(Math.min(100, Math.max(0, Math.round(pct))));
  };

  const setBackdropParallaxStrengthPct = (pct: number) => {
    const clamped = Math.min(100, Math.max(0, Math.round(pct)));
    backdropParallaxStrengthPreviewPct.set(null);
    try {
      const updated = LauncherBackdrop.updateConfig(
        { parallaxStrength: clamped / 100 },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast("保存视差强度失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const pickCustomWallpaperImage = async () => {
    if (isPickingBackdropPath()) return;
    isPickingBackdropPath.set(true);
    try {
      const picked = await LauncherBackdrop.pickCustomWallpaper(
        activeSelectedInstanceId(),
      );
      if (picked) {
        syncBackdropState(picked);
        showToast(
          "已应用自定义壁纸",
          picked.activeLabel
            ? `当前壁纸：${picked.activeLabel}`
            : "已更新自定义静态壁纸。",
          "success",
        );
      }
    } catch (err) {
      showToast("选择自定义壁纸失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isPickingBackdropPath.set(false);
    }
  };

  const clearCustomWallpaperImage = () => {
    try {
      const updated = LauncherBackdrop.updateConfig(
        { mode: "scenic", customWallpaperPath: "" },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
      showToast("已恢复默认壁纸", "已切换回默认 5 层视差壁纸。", "info");
    } catch (err) {
      showToast("恢复默认壁纸失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const applyBackdropCustomPath = (path: string) => {
    backdropCustomPathInput.set(path);
    try {
      const updated = LauncherBackdrop.updateConfig(
        {
          mode: "panorama",
          panoramaSource: "custom_path",
          panoramaCustomPath: path,
        },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast("更新自定义全景路径失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const pickBackdropCustomFolder = async () => {
    if (isPickingBackdropPath()) return;
    isPickingBackdropPath.set(true);
    try {
      const picked = await LauncherBackdrop.pickCustomFolder(
        activeSelectedInstanceId(),
      );
      if (picked) {
        syncBackdropState(picked);
        showToast(
          "已更新自定义全景目录",
          picked.activeLabel
            ? `已加载自定义全景：${picked.activeLabel}`
            : "所选目录内未检测到完整的 6 面标准 PNG 全景图（panorama_0..5.png）。",
          picked.activeLabel ? "success" : "warning",
        );
      }
    } catch (err) {
      showToast("选择自定义全景目录失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isPickingBackdropPath.set(false);
    }
  };

  const pickBackdropCustomArchive = async () => {
    if (isPickingBackdropPath()) return;
    isPickingBackdropPath.set(true);
    try {
      const picked = await LauncherBackdrop.pickCustomArchive(
        activeSelectedInstanceId(),
      );
      if (picked) {
        syncBackdropState(picked);
        showToast(
          "已更新自定义全景材质包",
          picked.activeLabel
            ? `已加载自定义全景包：${picked.activeLabel}`
            : "所选压缩包内未检测到完整的 6 面标准 PNG 全景图（panorama_0..5.png）。",
          picked.activeLabel ? "success" : "warning",
        );
      }
    } catch (err) {
      showToast("选择自定义全景压缩包失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isPickingBackdropPath.set(false);
    }
  };

  const rescanBackdropCatalog = async () => {
    if (isRescanningBackdrop()) return;
    isRescanningBackdrop.set(true);
    try {
      const fresh = await LauncherBackdrop.rescan(activeSelectedInstanceId());
      syncBackdropState(fresh);
      showToast(
        "本机全景扫描完成",
        fresh.installedVersions.length > 0
          ? `检测到 ${fresh.installedVersions.length} 个包含完整全景的已安装 Minecraft 版本。`
          : "暂未在 versions 目录检测到包含全景图的 Minecraft 客户端核心。",
        fresh.installedVersions.length > 0 ? "success" : "info",
      );
    } catch (err) {
      showToast("扫描本机全景失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isRescanningBackdrop.set(false);
    }
  };

  // 2b. Background Audio (real backend-wired state with official account + consent gates)
  const defaultAudioState: AudioStateDto = {
    source: "off",
    playbackStatus: "stopped",
    blockReason: "disabled",
    hasMicrosoftAccount: false,
    consentAccepted: false,
    localGameMenuTrackCount: 0,
    customFolderTrackCount: 0,
    customFolderPath: undefined,
    volume: 0.35,
    pauseWhenGameRunning: true,
    currentTrackId: undefined,
    currentTrackTitle: undefined,
    activeTrackCount: 0,
  };
  let initialAudioState = defaultAudioState;
  try {
    initialAudioState = LauncherAudio.state();
  } catch {
    initialAudioState = defaultAudioState;
  }

  const audioState = signal<AudioStateDto>(initialAudioState);
  const audioVolumePreviewPct = signal<number | null>(null);
  const audioCustomFolderInput = signal<string>(initialAudioState.customFolderPath ?? "");
  const musicConsentDialogOpen = signal(false);
  const isRescanningAudio = signal(false);
  const isPickingAudioFolder = signal(false);

  const syncAudioState = (next: AudioStateDto) => {
    audioState.set(next);
    audioCustomFolderInput.set(next.customFolderPath ?? "");
  };

  const refreshAudioState = () => {
    try {
      const fresh = LauncherAudio.state();
      syncAudioState(fresh);
      return fresh;
    } catch {
      return audioState();
    }
  };

  const selectAudioSource = (nextSource: string) => {
    const latest = refreshAudioState();
    if (nextSource === "local_game_menu") {
      if (!latest.hasMicrosoftAccount) {
        showToast(
          "需要微软正版授权",
          "请先在账号管理中登录微软正版账号，再启用本机游戏主菜单音乐。",
          "warning",
          4000,
        );
        return;
      }
      if (!latest.consentAccepted) {
        musicConsentDialogOpen.set(true);
        return;
      }
    }

    try {
      const updated = LauncherAudio.updateConfig({ source: nextSource });
      syncAudioState(updated);
    } catch (err) {
      showToast("切换背景音乐来源失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const confirmGameMusicConsent = () => {
    try {
      const updated = LauncherAudio.grantConsentAndEnable();
      syncAudioState(updated);
      musicConsentDialogOpen.set(false);
      if (updated.localGameMenuTrackCount > 0) {
        showToast(
          "已启用正版主菜单音乐",
          `已检测到 ${updated.localGameMenuTrackCount} 首本机主菜单音轨，开始只读播放。`,
          "success",
        );
      } else {
        showToast(
          "已记录音乐读取授权",
          "暂未在本机检测到已下载的 Minecraft 主菜单音乐，安装任意 Java 版实例后将自动解锁。",
          "info",
          4200,
        );
      }
    } catch (err) {
      musicConsentDialogOpen.set(false);
      showToast("无法启用正版主菜单音乐", formatErrorMessage(err), "danger", 4000);
    }
  };

  const revokeGameMusicConsent = () => {
    try {
      const updated = LauncherAudio.revokeConsent();
      syncAudioState(updated);
      showToast("已撤回授权并关闭", "已停止播放并清除本机游戏音乐读取授权。", "info");
    } catch (err) {
      showToast("撤回授权失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const setAudioVolumePreviewPct = (pct: number) => {
    const clamped = Math.min(100, Math.max(0, Math.round(pct)));
    audioVolumePreviewPct.set(clamped);
    try {
      LauncherAudio.setLiveVolume(clamped / 100);
    } catch {
      // Ignore transient live volume updates during drag.
    }
  };

  const setAudioVolumePct = (pct: number) => {
    const clamped = Math.min(100, Math.max(0, Math.round(pct)));
    audioVolumePreviewPct.set(null);
    try {
      const updated = LauncherAudio.updateConfig({ volume: clamped / 100 });
      syncAudioState(updated);
    } catch (err) {
      showToast("更新音量失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const setAudioPauseWhenGameRunning = (checked: boolean) => {
    try {
      const updated = LauncherAudio.updateConfig({ pauseWhenGameRunning: checked });
      syncAudioState(updated);
    } catch (err) {
      showToast("保存自动静音设置失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const applyAudioCustomFolderPath = (path: string) => {
    audioCustomFolderInput.set(path);
    try {
      const updated = LauncherAudio.updateConfig({
        source: "custom_folder",
        customFolderPath: path,
      });
      syncAudioState(updated);
    } catch (err) {
      showToast("更新自定义音乐目录失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const pickAudioCustomFolder = async () => {
    if (isPickingAudioFolder()) return;
    isPickingAudioFolder.set(true);
    try {
      const picked = await LauncherAudio.pickCustomFolder();
      if (picked) {
        syncAudioState(picked);
        showToast(
          "已更新自定义音乐目录",
          picked.customFolderTrackCount > 0
            ? `扫描到 ${picked.customFolderTrackCount} 首受支持的本地音频文件。`
            : "所选目录内暂未发现受支持的音频文件（.ogg / .mp3 / .flac / .wav）。",
          picked.customFolderTrackCount > 0 ? "success" : "warning",
        );
      }
    } catch (err) {
      showToast("选择自定义音乐目录失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isPickingAudioFolder.set(false);
    }
  };

  const toggleAudioPlayPause = () => {
    try {
      const updated = LauncherAudio.togglePlayPause();
      syncAudioState(updated);
    } catch (err) {
      showToast("切换播放状态失败", formatErrorMessage(err), "warning", 3500);
    }
  };

  const nextAudioTrack = () => {
    try {
      const updated = LauncherAudio.nextTrack();
      syncAudioState(updated);
    } catch (err) {
      showToast("切歌失败", formatErrorMessage(err), "warning", 3500);
    }
  };

  const prevAudioTrack = () => {
    try {
      const updated = LauncherAudio.prevTrack();
      syncAudioState(updated);
    } catch (err) {
      showToast("切歌失败", formatErrorMessage(err), "warning", 3500);
    }
  };

  const rescanAudioCatalog = async () => {
    if (isRescanningAudio()) return;
    isRescanningAudio.set(true);
    try {
      const updated = await LauncherAudio.rescan();
      syncAudioState(updated);
      showToast(
        "已重新扫描本地音乐",
        updated.source === "custom_folder"
          ? `自定义目录共发现 ${updated.customFolderTrackCount} 首音轨。`
          : `本机游戏资源共发现 ${updated.localGameMenuTrackCount} 首主菜单音轨。`,
        "info",
      );
    } catch (err) {
      showToast("重新扫描音乐失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isRescanningAudio.set(false);
    }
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

  const persistInputPatch = (patch: UpdateInputSettingsInputDto) => {
    try {
      const updated = LauncherSettings.updateInput(patch);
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
      init.onSettingsChange?.(updated);
    } catch (err) {
      showToast("保存输入设置失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const setInputEnableGamepad = (checked: boolean) => {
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

  // 4. Java Runtime (real backend-wired state)
  const downloadJavaVersion = signal("Java 21 (LTS)");
  const downloadJavaProvider = signal("Adoptium (Temurin)");
  const javaPath8 = signal(s.javaPath8 ?? "");
  const javaPath17 = signal(s.javaPath17 ?? "");
  const javaPath21 = signal(s.javaPath21 ?? "");
  const javaPath25 = signal(s.javaPath25 ?? "");

  let initialJavas: JavaRuntimeDto[] = [];
  try {
    initialJavas = LauncherJava.list();
  } catch {
    initialJavas = [];
  }
  const detectedJavas = signal<JavaRuntimeDto[]>(initialJavas);
  const isScanningJava = signal(false);
  const isDownloadingJava = signal(false);
  const testingJavaMajor = signal<JavaMajorSlot | null>(null);

  const getJavaSlotPath = (major: JavaMajorSlot) => {
    if (major === 8) return javaPath8();
    if (major === 17) return javaPath17();
    if (major === 21) return javaPath21();
    return javaPath25();
  };

  const setLocalJavaSlotPath = (major: JavaMajorSlot, value: string) => {
    if (major === 8) javaPath8.set(value);
    else if (major === 17) javaPath17.set(value);
    else if (major === 21) javaPath21.set(value);
    else javaPath25.set(value);
  };

  const applySettingsJavaSlots = (next: SettingsDto) => {
    javaPath8.set(next.javaPath8 ?? "");
    javaPath17.set(next.javaPath17 ?? "");
    javaPath21.set(next.javaPath21 ?? "");
    javaPath25.set(next.javaPath25 ?? "");
    init.onSettingsChange?.(next);
  };

  const commitJavaSlotPath = (major: JavaMajorSlot, value: string) => {
    setLocalJavaSlotPath(major, value);
    try {
      const trimmed = value.trim();
      const updated = LauncherJava.setMajorPath(major, trimmed.length > 0 ? trimmed : null);
      init.onSettingsChange?.(updated);
    } catch (err) {
      showToast(`保存 Java ${major} 路径失败`, formatErrorMessage(err), "danger", 4000);
    }
  };

  const refreshCachedJavas = () => {
    try {
      detectedJavas.set(LauncherJava.list());
    } catch {
      // Keep last known list if cache read fails.
    }
  };

  const scanJavaRuntimes = async () => {
    if (isScanningJava()) return;
    isScanningJava.set(true);
    try {
      const found = await LauncherJava.scan();
      detectedJavas.set(found);
      const sysCount = found.filter((r) => !r.isManaged).length;
      const managedCount = found.filter((r) => r.isManaged).length;
      showToast(
        "Java 扫描完成",
        `共发现 ${found.length} 个运行时（系统 ${sysCount} · 托管 ${managedCount}）`,
        found.length > 0 ? "success" : "info",
      );
    } catch (err) {
      showToast("扫描本机 Java 失败", formatErrorMessage(err), "danger", 4500);
    } finally {
      isScanningJava.set(false);
    }
  };

  const autoMatchJavaRuntimes = async () => {
    if (isScanningJava()) return;
    isScanningJava.set(true);
    try {
      const result = await LauncherJava.autoMatch();
      detectedJavas.set(result.runtimes);
      applySettingsJavaSlots(result.settings);
      if (result.matchedMajors.length > 0) {
        const matchedText = result.matchedMajors.map((m) => `Java ${m}`).join("、");
        showToast(
          "Java 自动匹配完成",
          `已填充 ${matchedText} 路径（共探测到 ${result.runtimes.length} 个运行时）`,
          "success",
          3500,
        );
      } else {
        showToast(
          "Java 自动匹配完成",
          `共探测到 ${result.runtimes.length} 个运行时，未找到可匹配的主版本`,
          "info",
          3500,
        );
      }
    } catch (err) {
      showToast("自动匹配 Java 失败", formatErrorMessage(err), "danger", 4500);
    } finally {
      isScanningJava.set(false);
    }
  };

  const autoMatchSingleSlot = (major: JavaMajorSlot) => {
    const hostArch = init.platformInfo.arch.toLowerCase();
    const candidates = detectedJavas()
      .filter(
        (rt) =>
          rt.isValid &&
          rt.majorVersion === major &&
          rt.arch.toLowerCase() === hostArch,
      )
      .sort((a, b) => {
        if (a.isManaged !== b.isManaged) return a.isManaged ? -1 : 1;
        return b.fullVersion.localeCompare(a.fullVersion);
      });
    const best = candidates[0];
    if (best) {
      commitJavaSlotPath(major, best.path);
      showToast(
        `Java ${major} 已自动匹配`,
        `${best.vendor} ${best.fullVersion} · ${best.arch}`,
        "success",
      );
    } else {
      commitJavaSlotPath(major, "");
      showToast(`Java ${major}`, "未在本机找到对应版本，已清空路径。", "info");
    }
  };

  const testJavaSlot = async (major: JavaMajorSlot) => {
    if (testingJavaMajor() !== null) return;
    testingJavaMajor.set(major);
    try {
      const explicit = getJavaSlotPath(major).trim();
      const result = await LauncherJava.inspectSlot(major, explicit.length > 0 ? explicit : null);
      refreshCachedJavas();
      if (explicit.length === 0 && result.majorMatches) {
        commitJavaSlotPath(major, result.runtime.path);
      }
      if (result.majorMatches) {
        showToast(
          `Java ${result.runtime.majorVersion} 验证通过`,
          `${result.runtime.vendor} ${result.runtime.fullVersion} · ${result.runtime.arch}`,
          "success",
          3500,
        );
      } else {
        showToast(
          `Java 版本不匹配（检测到 Java ${result.runtime.majorVersion}）`,
          `当前槽位期望 Java ${result.expectedMajor} · ${result.runtime.vendor} ${result.runtime.fullVersion}`,
          "warning",
          4500,
        );
      }
    } catch (err) {
      showToast(`Java ${major} 测试失败`, formatErrorMessage(err), "danger", 4500);
    } finally {
      testingJavaMajor.set(null);
    }
  };

  const downloadManagedJava = async (
    major: JavaMajorSlot,
    providerLabel: string,
    autoBindOnComplete = false,
  ) => {
    if (isDownloadingJava()) return;
    const providerKey = parseJavaProviderKey(providerLabel);
    isDownloadingJava.set(true);
    showToast(
      `正在下载 Java ${major}`,
      `发行源：${providerLabel}（${init.platformInfo.arch}），请稍候...`,
      "info",
      4000,
    );
    try {
      const rt = await LauncherJava.downloadManaged(major, providerKey);
      refreshCachedJavas();
      if (autoBindOnComplete) {
        commitJavaSlotPath(major, rt.path);
      }
      showToast(
        `Java ${rt.majorVersion} 下载完成`,
        `${rt.vendor} ${rt.fullVersion} · ${rt.arch}`,
        "success",
        4000,
      );
    } catch (err) {
      showToast(`下载 Java ${major} 失败`, formatErrorMessage(err), "danger", 5000);
    } finally {
      isDownloadingJava.set(false);
    }
  };

  const browseLocalJavaForSlot = async (major: JavaMajorSlot): Promise<boolean> => {
    try {
      const picked = await LauncherJava.pickBinaryFile();
      if (!picked || picked.trim().length === 0) {
        return false;
      }
      const res = await LauncherJava.inspectSlot(major, picked);
      refreshCachedJavas();
      commitJavaSlotPath(major, res.runtime.path);
      if (res.majorMatches) {
        showToast(
          `已绑定 Java ${res.runtime.majorVersion}`,
          `${res.runtime.vendor} ${res.runtime.fullVersion} · ${res.runtime.arch}`,
          "success",
        );
      } else {
        showToast(
          `已绑定（注意：检测到 Java ${res.runtime.majorVersion}）`,
          `当前槽位期望 Java ${major} · ${res.runtime.fullVersion}`,
          "warning",
          4500,
        );
      }
      return true;
    } catch (err) {
      showToast(`选择 Java ${major} 失败`, formatErrorMessage(err), "danger", 4500);
      return false;
    }
  };

  const openJavaPicker = (major: JavaMajorSlot) => {
    javaPickerSource.set("system");
    javaPickerMajor.set(major);
  };

  // 5. Game Defaults (Java Edition — wired end-to-end to settings.json in-memory cache)
  const deriveResolutionPreset = (w?: number, h?: number) => {
    if (w === 1280 && h === 720) return "1280x720";
    if (w === 1280 && h === 800) return "1280x800";
    if (w === 1920 && h === 1080) return "1920x1080";
    if (w && h) return "custom";
    return "default";
  };

  const memoryMinMb = signal(s.defaultMemoryMinMb);
  const defaultFullscreen = signal(s.defaultFullscreen);
  const resolutionPreset = signal(
    deriveResolutionPreset(s.defaultWindowWidth, s.defaultWindowHeight),
  );
  const customWidth = signal(s.defaultWindowWidth ? String(s.defaultWindowWidth) : "1280");
  const customHeight = signal(s.defaultWindowHeight ? String(s.defaultWindowHeight) : "720");
  const windowDimError = signal<string | null>(null);
  const enableGamemode = signal(s.enableGamemode);
  const enableMangohud = signal(s.enableMangohud);
  const gcPreset = signal(s.defaultGcPreset || "default");
  const extraJvmArgs = signal(s.defaultJvmArgs);
  const envVarsText = signal(s.defaultEnvVars);
  const preLaunchHook = signal(s.defaultPreLaunchHook ?? "");
  const wrapperHook = signal(s.defaultWrapperCommand ?? "");
  const postExitHook = signal(s.defaultPostExitHook ?? "");

  const applyGameDefaultsFromSettings = (next: SettingsDto) => {
    memoryMinMb.set(next.defaultMemoryMinMb);
    defaultFullscreen.set(next.defaultFullscreen);
    resolutionPreset.set(
      deriveResolutionPreset(next.defaultWindowWidth, next.defaultWindowHeight),
    );
    customWidth.set(next.defaultWindowWidth ? String(next.defaultWindowWidth) : "1280");
    customHeight.set(next.defaultWindowHeight ? String(next.defaultWindowHeight) : "720");
    windowDimError.set(null);
    enableGamemode.set(next.enableGamemode);
    enableMangohud.set(next.enableMangohud);
    gcPreset.set(next.defaultGcPreset || "default");
    extraJvmArgs.set(next.defaultJvmArgs);
    envVarsText.set(next.defaultEnvVars);
    preLaunchHook.set(next.defaultPreLaunchHook ?? "");
    wrapperHook.set(next.defaultWrapperCommand ?? "");
    postExitHook.set(next.defaultPostExitHook ?? "");
    init.onSettingsChange?.(next);
  };

  const commitGameDefaults = (patch: UpdateGameDefaultsInputDto): SettingsDto | null => {
    try {
      const updated = LauncherSettings.updateGameDefaults(patch);
      memoryMinMb.set(updated.defaultMemoryMinMb);
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast("保存默认游戏配置失败", formatErrorMessage(err), "danger", 4000);
      return null;
    }
  };

  const hostMemory = signal<HostMemoryBudgetDto>(readHostMemoryBudget());
  const refreshHostMemory = () => {
    hostMemory.set(readHostMemoryBudget());
  };

  const memoryMaxPreviewMb = signal<number | null>(null);
  const memoryMinPreviewMb = signal<number | null>(null);

  const setGameMemoryRangePreviewMb = (minMb: number, maxMb: number) => {
    const budget = hostMemory();
    const clampedMax = Math.min(budget.maxAllocatableMb, Math.max(512, Math.round(maxMb)));
    const clampedMin = Math.min(clampedMax, Math.max(512, Math.round(minMb)));
    memoryMinPreviewMb.set(clampedMin);
    memoryMaxPreviewMb.set(clampedMax);
  };

  const setGameMemoryRangeMb = (minMb: number, maxMb: number) => {
    const budget = hostMemory();
    const clampedMax = Math.min(budget.maxAllocatableMb, Math.max(512, Math.round(maxMb)));
    const clampedMin = Math.min(clampedMax, Math.max(512, Math.round(minMb)));
    memoryMinPreviewMb.set(null);
    memoryMaxPreviewMb.set(null);
    memoryMinMb.set(clampedMin);
    commitGameDefaults({
      defaultMemoryMaxMb: clampedMax,
      defaultMemoryMinMb: clampedMin,
    });
  };

  const setGameMemoryMaxPreviewMb = (maxMb: number) => {
    const budget = hostMemory();
    const clamped = Math.min(budget.maxAllocatableMb, Math.max(512, maxMb));
    memoryMaxPreviewMb.set(clamped);
  };

  const setGameMemoryMaxMb = (maxMb: number) => {
    const budget = hostMemory();
    const clamped = Math.min(budget.maxAllocatableMb, Math.max(512, maxMb));
    memoryMaxPreviewMb.set(null);
    commitGameDefaults({ defaultMemoryMaxMb: clamped });
  };

  const setGameMemoryMinPreviewMb = (minMb: number) => {
    const ceiling = memoryMaxPreviewMb() ?? init.settings().defaultMemoryMaxMb;
    memoryMinMb.set(Math.min(minMb, ceiling));
  };

  const setGameMemoryMinMb = (minMb: number) => {
    const ceiling = init.settings().defaultMemoryMaxMb;
    const clamped = Math.min(minMb, ceiling);
    memoryMinMb.set(clamped);
    commitGameDefaults({ defaultMemoryMinMb: clamped });
  };

  const setGameFullscreen = (checked: boolean) => {
    defaultFullscreen.set(checked);
    commitGameDefaults({ defaultFullscreen: checked });
  };

  const setGameResolutionPreset = (preset: string) => {
    resolutionPreset.set(preset);
    windowDimError.set(null);
    if (preset === "default") {
      commitGameDefaults({ defaultWindowWidth: 0, defaultWindowHeight: 0 });
    } else if (preset === "1280x720") {
      customWidth.set("1280");
      customHeight.set("720");
      commitGameDefaults({ defaultWindowWidth: 1280, defaultWindowHeight: 720 });
    } else if (preset === "1280x800") {
      customWidth.set("1280");
      customHeight.set("800");
      commitGameDefaults({ defaultWindowWidth: 1280, defaultWindowHeight: 800 });
    } else if (preset === "1920x1080") {
      customWidth.set("1920");
      customHeight.set("1080");
      commitGameDefaults({ defaultWindowWidth: 1920, defaultWindowHeight: 1080 });
    } else if (preset === "custom") {
      const w = Number.parseInt(customWidth().trim(), 10);
      const h = Number.parseInt(customHeight().trim(), 10);
      if (
        Number.isFinite(w) &&
        Number.isFinite(h) &&
        w >= 320 &&
        w <= 7680 &&
        h >= 240 &&
        h <= 4320
      ) {
        commitGameDefaults({ defaultWindowWidth: w, defaultWindowHeight: h });
      }
    }
  };

  const setGameCustomResolution = (nextWidthRaw: string, nextHeightRaw: string) => {
    customWidth.set(nextWidthRaw);
    customHeight.set(nextHeightRaw);
    const w = Number.parseInt(nextWidthRaw.trim(), 10);
    const h = Number.parseInt(nextHeightRaw.trim(), 10);
    if (
      !Number.isFinite(w) ||
      !Number.isFinite(h) ||
      w < 320 ||
      w > 7680 ||
      h < 240 ||
      h > 4320
    ) {
      windowDimError.set("宽度需在 320–7680、高度需在 240–4320 之间");
      return;
    }
    windowDimError.set(null);
    commitGameDefaults({ defaultWindowWidth: w, defaultWindowHeight: h });
  };

  const setGameEnableGamemode = (checked: boolean) => {
    enableGamemode.set(checked);
    commitGameDefaults({ enableGamemode: checked });
  };

  const setGameEnableMangohud = (checked: boolean) => {
    enableMangohud.set(checked);
    commitGameDefaults({ enableMangohud: checked });
  };

  const setGameGcPreset = (preset: string) => {
    gcPreset.set(preset);
    commitGameDefaults({ defaultGcPreset: preset });
  };

  const setGameExtraJvmArgs = (value: string) => {
    extraJvmArgs.set(value);
    commitGameDefaults({ defaultJvmArgs: value });
  };

  const setGameEnvVarsText = (value: string) => {
    envVarsText.set(value);
    commitGameDefaults({ defaultEnvVars: value });
  };

  const setGamePreLaunchHook = (value: string) => {
    preLaunchHook.set(value);
    commitGameDefaults({ defaultPreLaunchHook: value });
  };

  const setGameWrapperHook = (value: string) => {
    wrapperHook.set(value);
    commitGameDefaults({ defaultWrapperCommand: value });
  };

  const setGamePostExitHook = (value: string) => {
    postExitHook.set(value);
    commitGameDefaults({ defaultPostExitHook: value });
  };

  const resetGameDefaults = () => {
    try {
      const reset = LauncherSettings.resetGameDefaults();
      applyGameDefaultsFromSettings(reset);
      showToast(
        "已恢复默认游戏配置",
        "内存、窗口分辨率、GC 参数与启动钩子已重置，Java 路径保持不变。",
        "success",
      );
    } catch (err) {
      showToast("恢复默认游戏配置失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  // 6. Download & Network (real backend-wired state with encrypted SQLite proxy password vault)
  const mirrorSource = signal(s.mirrorMode || "official");
  const customMirrorUrl = signal(s.customMirrorUrl ?? "");
  const maxConcurrency = signal(Math.min(16, Math.max(2, s.maxConcurrency || 8)));
  const maxConcurrentWrites = signal(Math.min(16, Math.max(2, s.maxConcurrentWrites || 8)));
  const retryCount = signal(String(s.maxRetries || 3));
  const proxyMode = signal(s.proxyMode || "system");
  const proxyHost = signal(s.proxyHost ?? "");
  const proxyPort = signal(s.proxyPort ? String(s.proxyPort) : "7890");
  const proxyUsername = signal(s.proxyUsername ?? "");
  const proxyPassword = signal("");
  const hasProxyPassword = signal(Boolean(s.hasProxyPassword));
  const isProbingNetwork = signal(false);
  const probingTargetId = signal<string | null>(null);
  const connectivityDialogOpen = signal(false);
  const connectivityFilter = signal<ConnectivityFilterTab>("all");
  const connectivityReport = signal<ConnectivityProbeDto | null>(null);
  const connectivityError = signal<string | null>(null);

  const commitDownloadSettings = (patch: UpdateDownloadSettingsInputDto): SettingsDto | null => {
    try {
      const updated = LauncherSettings.updateDownloadSettings(patch);
      hasProxyPassword.set(Boolean(updated.hasProxyPassword));
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast("保存下载与网络配置失败", formatErrorMessage(err), "danger", 4000);
      return null;
    }
  };

  const setDownloadMirrorSource = (mode: string) => {
    mirrorSource.set(mode);
    commitDownloadSettings({ mirrorMode: mode });
  };

  const setDownloadCustomMirrorUrl = (value: string) => {
    customMirrorUrl.set(value);
    const trimmed = value.trim();
    if (trimmed.length === 0 || trimmed.startsWith("http://") || trimmed.startsWith("https://")) {
      commitDownloadSettings({ customMirrorUrl: trimmed });
    }
  };

  const setDownloadMaxConcurrencyPreview = (value: number) => {
    maxConcurrency.set(Math.min(16, Math.max(2, Math.round(value))));
  };

  const setDownloadMaxConcurrency = (value: number) => {
    const clamped = Math.min(16, Math.max(2, Math.round(value)));
    maxConcurrency.set(clamped);
    commitDownloadSettings({ maxConcurrency: clamped });
  };

  const setDownloadMaxConcurrentWritesPreview = (value: number) => {
    maxConcurrentWrites.set(Math.min(16, Math.max(2, Math.round(value))));
  };

  const setDownloadMaxConcurrentWrites = (value: number) => {
    const clamped = Math.min(16, Math.max(2, Math.round(value)));
    maxConcurrentWrites.set(clamped);
    commitDownloadSettings({ maxConcurrentWrites: clamped });
  };

  const setDownloadRetryCount = (value: string) => {
    retryCount.set(value);
    const parsed = Number.parseInt(value, 10);
    if (Number.isFinite(parsed) && parsed >= 1 && parsed <= 10) {
      commitDownloadSettings({ maxRetries: parsed });
    }
  };

  const setDownloadProxyMode = (mode: string) => {
    proxyMode.set(mode);
    commitDownloadSettings({ proxyMode: mode });
  };

  const setDownloadProxyHost = (value: string) => {
    proxyHost.set(value);
    commitDownloadSettings({ proxyHost: value.trim() });
  };

  const setDownloadProxyPort = (value: string) => {
    proxyPort.set(value);
    const trimmed = value.trim();
    if (trimmed.length === 0) {
      commitDownloadSettings({ proxyPort: 0 });
      return;
    }
    const parsed = Number.parseInt(trimmed, 10);
    if (Number.isFinite(parsed) && parsed >= 1 && parsed <= 65535) {
      commitDownloadSettings({ proxyPort: parsed });
    }
  };

  const setDownloadProxyUsername = (value: string) => {
    proxyUsername.set(value);
    commitDownloadSettings({ proxyUsername: value.trim() });
  };

  const setDownloadProxyPassword = (value: string) => {
    proxyPassword.set(value);
    if (value.length > 0) {
      commitDownloadSettings({ proxyPassword: value });
    }
  };

  const clearDownloadProxyPassword = () => {
    proxyPassword.set("");
    const updated = commitDownloadSettings({ clearProxyPassword: true });
    if (updated) {
      showToast("代理密码已清除", "已从本地加密保险库移除代理密码。", "info", 3000);
    }
  };

  const probeDownloadConnectivity = async (
    scope: ConnectivityFilterTab = "all",
    targetId: string | null = null,
  ) => {
    if (isProbingNetwork()) return;
    isProbingNetwork.set(true);
    probingTargetId.set(targetId);
    connectivityError.set(null);
    try {
      const report = await LauncherDownloads.probeConnectivity(scope, targetId);
      const prev = connectivityReport();
      if ((targetId !== null || scope !== "all") && prev && prev.entries.length > 0) {
        // Merge updated node(s) in-place into the existing full diagnostic table so other tabs stay populated.
        const updatedById = new Map(report.entries.map((e) => [e.id, e]));
        const merged = prev.entries.map((old) => updatedById.get(old.id) ?? old);
        for (const fresh of report.entries) {
          if (!merged.some((e) => e.id === fresh.id)) {
            merged.push(fresh);
          }
        }
        connectivityReport.set({
          ...prev,
          mirrorMode: report.mirrorMode,
          proxyMode: report.proxyMode,
          testedScope: report.testedScope,
          totalDurationMs: report.totalDurationMs,
          recommendedMirror: report.recommendedMirror ?? prev.recommendedMirror,
          recommendationReason:
            targetId !== null && report.entries.length === 1
              ? `${report.entries[0].label}：${
                  report.entries[0].reachable
                    ? `畅通（${report.entries[0].latencyMs} ms）`
                    : (report.entries[0].error ?? "不可达")
                }`
              : report.recommendationReason,
          entries: merged,
        });
      } else {
        connectivityReport.set(report);
      }
    } catch (err) {
      connectivityError.set(formatErrorMessage(err));
    } finally {
      isProbingNetwork.set(false);
      probingTargetId.set(null);
    }
  };

  const openConnectivityDialog = () => {
    connectivityFilter.set("all");
    connectivityDialogOpen.set(true);
    void probeDownloadConnectivity("all", null);
  };

  const applyRecommendedMirrorAndReprobe = (mode: string) => {
    setDownloadMirrorSource(mode);
    showToast("已切换下载源", `已切换为推荐模式并重新验证连通性。`, "success", 3000);
    void probeDownloadConnectivity("all", null);
  };

  // 7. Storage & Data (real backend-wired stats, data root override, OS folder opening, cache purge)
  let initialStorageSummary: StorageSummaryDto | null = null;
  try {
    initialStorageSummary = LauncherStorage.summary();
  } catch {
    initialStorageSummary = null;
  }

  const activeDataRootPath = signal(
    initialStorageSummary?.activeRoot ??
      (isAndroid ? "/Android/data/org.orelauncher.app/files" : "<AppData>/OreLauncher"),
  );
  const defaultDataRootPath = signal(
    initialStorageSummary?.defaultRoot ?? activeDataRootPath(),
  );
  const configuredDataRootPath = signal<string | null>(
    initialStorageSummary?.configuredRoot ?? null,
  );
  const dataRootRestartRequired = signal(Boolean(initialStorageSummary?.restartRequired));
  const dataRootPath = signal(
    initialStorageSummary?.configuredRoot ?? activeDataRootPath(),
  );
  const storageStatsRaw = signal<StorageStatsDto | null>(null);
  const isLoadingStorageStats = signal(false);
  const isChangingDataRoot = signal(false);
  const isClearingCache = signal(false);
  const openingStorageDir = signal<string | null>(null);

  const applyStorageStats = (stats: StorageStatsDto) => {
    storageStatsRaw.set(stats);
    activeDataRootPath.set(stats.activeRoot);
    defaultDataRootPath.set(stats.defaultRoot);
    configuredDataRootPath.set(stats.configuredRoot ?? null);
    dataRootRestartRequired.set(stats.restartRequired);
    dataRootPath.set(stats.configuredRoot ?? stats.activeRoot);
  };

  const storageStats = () => {
    const raw = storageStatsRaw();
    if (!raw) {
      return {
        loaded: false,
        total: "待统计",
        instances: "待统计",
        sharedPools: "待统计",
        managedJava: "待统计",
        cache: "待统计",
        logs: "待统计",
      };
    }
    const instCountPrefix = `${raw.instancesCount} 个实例 · `;
    const metaSuffix =
      raw.metaCacheEntries > 0 ? `（含 ${raw.metaCacheEntries} 条元数据）` : "";
    return {
      loaded: true,
      total: formatStorageBytes(raw.totalBytes),
      instances: `${instCountPrefix}${formatStorageBytes(raw.instancesBytes)}`,
      sharedPools: formatStorageBytes(raw.sharedPoolsBytes),
      managedJava: formatStorageBytes(raw.managedJavaBytes),
      cache: `${formatStorageBytes(raw.cacheBytes)}${metaSuffix}`,
      logs: formatStorageBytes(raw.logsBytes),
    };
  };

  const refreshStorageStats = async (notify = false) => {
    if (isLoadingStorageStats()) return;
    isLoadingStorageStats.set(true);
    try {
      const fresh = await LauncherStorage.stats();
      applyStorageStats(fresh);
      if (notify) {
        showToast(
          "空间占用统计",
          `当前总占用 ${formatStorageBytes(fresh.totalBytes)}（${fresh.instancesCount} 个实例 · 缓存 ${formatStorageBytes(fresh.cacheBytes)}）`,
          "info",
          3000,
        );
      }
    } catch (err) {
      if (notify) {
        showToast("空间占用统计", `统计失败：${formatErrorMessage(err)}`, "danger", 4000);
      }
    } finally {
      isLoadingStorageStats.set(false);
    }
  };

  const pickDataRoot = async () => {
    if (isChangingDataRoot()) return;
    isChangingDataRoot.set(true);
    try {
      const updated = await LauncherStorage.pickDataRoot();
      if (!updated) return;
      applyStorageStats(updated);
      if (updated.restartRequired && updated.configuredRoot) {
        showToast(
          "数据根目录已更新",
          `重启启动器后将切换至：${updated.configuredRoot}`,
          "success",
          4500,
        );
      } else {
        showToast("数据根目录未变更", "所选路径与当前运行目录一致。", "info", 3000);
      }
    } catch (err) {
      showToast("更改数据根目录失败", formatErrorMessage(err), "danger", 4500);
    } finally {
      isChangingDataRoot.set(false);
    }
  };

  const applyTypedDataRoot = async (rawPath: string) => {
    if (isChangingDataRoot()) return;
    const trimmed = rawPath.trim();
    if (trimmed === (configuredDataRootPath() ?? activeDataRootPath())) {
      return;
    }
    isChangingDataRoot.set(true);
    try {
      const updated = await LauncherStorage.setDataRoot(trimmed.length > 0 ? trimmed : null);
      applyStorageStats(updated);
      if (updated.restartRequired) {
        const target = updated.configuredRoot ?? updated.defaultRoot;
        showToast("数据根目录已更新", `重启启动器后生效：${target}`, "success", 4500);
      } else {
        showToast("已恢复当前目录", "启动器将在下次启动时继续使用当前目录。", "info", 3000);
      }
    } catch (err) {
      dataRootPath.set(configuredDataRootPath() ?? activeDataRootPath());
      showToast("设置数据根目录失败", formatErrorMessage(err), "danger", 4500);
    } finally {
      isChangingDataRoot.set(false);
    }
  };

  const resetDataRootToDefault = async () => {
    if (isChangingDataRoot()) return;
    isChangingDataRoot.set(true);
    try {
      const updated = await LauncherStorage.setDataRoot(null);
      applyStorageStats(updated);
      showToast(
        "已恢复默认数据目录",
        updated.restartRequired
          ? `重启启动器后将切回默认路径：${updated.defaultRoot}`
          : `当前已使用默认路径：${updated.defaultRoot}`,
        "success",
        4000,
      );
    } catch (err) {
      showToast("恢复默认目录失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isChangingDataRoot.set(false);
    }
  };

  const copyDataRootPath = async () => {
    const target = dataRootPath();
    try {
      const copied = await LauncherStorage.copyPath(target);
      showToast(
        copied ? "已复制数据目录路径" : "数据目录路径",
        target,
        copied ? "success" : "info",
        3000,
      );
    } catch (err) {
      showToast("复制路径失败", formatErrorMessage(err), "danger", 3500);
    }
  };

  const openStorageDir = async (
    kind: "root" | "instances" | "shared_pools" | "logs",
    label: string,
  ) => {
    if (openingStorageDir() !== null) return;
    openingStorageDir.set(kind);
    try {
      const opened = await LauncherStorage.openDir(kind);
      showToast(`已打开${label}`, opened, "info", 3000);
    } catch (err) {
      showToast(`打开${label}失败`, formatErrorMessage(err), "danger", 4000);
    } finally {
      openingStorageDir.set(null);
    }
  };

  const clearDownloadTempCache = async () => {
    if (isClearingCache()) return;
    isClearingCache.set(true);
    clearCacheDialogOpen.set(false);
    try {
      const result = await LauncherStorage.clearCache();
      applyStorageStats(result.stats);
      const freedText = formatStorageBytes(result.freedBytes);
      const summary =
        result.freedBytes > 0 || result.clearedMetaEntries > 0
          ? `已释放 ${freedText}（${result.removedFiles} 个临时文件），并清除 ${result.clearedMetaEntries} 条元数据缓存。`
          : "当前缓存目录与元数据缓存已为空，无残留文件。";
      showToast("缓存已清理", summary, "success", 3500);
    } catch (err) {
      showToast("清理缓存失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isClearingCache.set(false);
    }
  };

  const selectSection = (section: SettingsSectionId) => {
    localActiveSection.set(section);
    init.onSelectSection?.(section);
    if (section === "storage" && storageStatsRaw() === null) {
      void refreshStorageStats(false);
    }
    if (section === "game_defaults") {
      refreshHostMemory();
    }
  };

  if (activeSection() === "storage") {
    void refreshStorageStats(false);
  }

  // 8. Account & Security
  const autoRefreshToken = signal(true);

  // 9. Diagnostics & About (real backend-wired state persisted to settings.json)
  const logLevel = signal(s.logLevel || "info");
  const logRetentionDays = signal(String(s.logRetentionDays || 7));
  const developerMode = signal(Boolean(s.developerMode));
  const reportPreview = signal("");
  const isExportingReport = signal(false);
  const isResettingAll = signal(false);
  const thirdPartyNoticesText = signal("");

  const ensureThirdPartyNoticesLoaded = () => {
    if (thirdPartyNoticesText().length > 0) return;
    try {
      thirdPartyNoticesText.set(LauncherDiagnostics.thirdPartyNotices());
    } catch (err) {
      thirdPartyNoticesText.set(
        `无法读取 THIRD_PARTY_NOTICES.md：${formatErrorMessage(err)}`,
      );
    }
  };

  const openThirdPartyNotices = () => {
    ensureThirdPartyNoticesLoaded();
    noticesDialogOpen.set(true);
  };

  const openLegalDialog = () => {
    legalDialogOpen.set(true);
  };

  const restartOnboarding = () => {
    init.onRestartOnboarding?.();
  };

  const commitDiagnostics = (
    patch: UpdateDiagnosticsSettingsInputDto,
  ): SettingsDto | null => {
    try {
      const updated = LauncherSettings.updateDiagnostics(patch);
      logLevel.set(updated.logLevel || "info");
      logRetentionDays.set(String(updated.logRetentionDays || 7));
      developerMode.set(Boolean(updated.developerMode));
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast("保存诊断设置失败", formatErrorMessage(err), "danger", 4000);
      return null;
    }
  };

  const setDiagnosticsLogLevel = (next: string) => {
    const updated = commitDiagnostics({ logLevel: next });
    if (updated) {
      showToast(
        "已切换日志级别",
        updated.logLevel === "debug"
          ? "已热切换至详细（Debug）日志级别。"
          : "已热切换至标准（Info）日志级别。",
        "info",
      );
    }
  };

  const setDiagnosticsLogRetentionDays = (daysStr: string) => {
    const parsed = Number.parseInt(daysStr, 10);
    if (!Number.isFinite(parsed)) return;
    const updated = commitDiagnostics({ logRetentionDays: parsed });
    if (updated) {
      showToast(
        "已更新日志保留策略",
        `历史日志将保留 ${updated.logRetentionDays} 天，已自动清理过期文件。`,
        "info",
      );
    }
  };

  const setDiagnosticsDeveloperMode = (enabled: boolean) => {
    commitDiagnostics({ developerMode: enabled });
  };

  const generateDiagnosticReport = () => {
    try {
      reportPreview.set(init.onBuildDiagnostics());
    } catch (err) {
      showToast("生成诊断报告失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const copyDiagnosticReport = async () => {
    const content = reportPreview();
    if (!content) return;
    try {
      const ok = await LauncherDiagnostics.copyReport(content);
      if (ok) {
        showToast("已复制诊断报告", "已将脱敏诊断报告复制到系统剪贴板。", "success");
      } else {
        showToast("复制失败", "系统剪贴板当前不可用。", "warning");
      }
    } catch (err) {
      showToast("复制诊断报告失败", formatErrorMessage(err), "danger", 4000);
    }
  };

  const exportDiagnosticReport = async () => {
    if (isExportingReport()) return;
    isExportingReport.set(true);
    try {
      const result = await LauncherDiagnostics.exportReport(null);
      showToast(
        "已导出诊断报告",
        `已保存至 ${result.fileName}（已强制脱敏）。`,
        "success",
        4000,
      );
    } catch (err) {
      showToast("导出诊断报告失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isExportingReport.set(false);
    }
  };

  const resetAllSettings = () => {
    if (isResettingAll()) return;
    isResettingAll.set(true);
    try {
      const defaults = LauncherSettings.resetAll();
      locale.set(normalizeUiLocale(defaults.locale || "zh-CN"));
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

      memoryMaxPreviewMb.set(null);
      memoryMinMb.set(defaults.defaultMemoryMinMb);
      resolutionPreset.set("default");
      gcPreset.set(defaults.defaultGcPreset || "default");

      mirrorSource.set(defaults.mirrorMode || "official");
      customMirrorUrl.set(defaults.customMirrorUrl ?? "");
      maxConcurrency.set(defaults.maxConcurrency);
      maxConcurrentWrites.set(defaults.maxConcurrentWrites);
      retryCount.set(String(defaults.maxRetries));
      proxyMode.set(defaults.proxyMode || "system");
      proxyHost.set(defaults.proxyHost ?? "");
      proxyPort.set(String(defaults.proxyPort ?? 7890));
      proxyUsername.set(defaults.proxyUsername ?? "");
      proxyPassword.set("");
      hasProxyPassword.set(false);

      logLevel.set(defaults.logLevel || "info");
      logRetentionDays.set(String(defaults.logRetentionDays || 7));
      developerMode.set(Boolean(defaults.developerMode));
      reportPreview.set("");
      resetAllDialogOpen.set(false);

      init.onSettingsChange?.(defaults);
      showToast(
        "已恢复默认设置",
        "已重置 settings.json 并热重载所有启动器配置。",
        "success",
        4000,
      );
    } catch (err) {
      showToast("恢复默认设置失败", formatErrorMessage(err), "danger", 4000);
    } finally {
      isResettingAll.set(false);
    }
  };

  return {
    platformInfo: init.platformInfo,
    settings: init.settings,
    isAndroid,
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
    openJavaPicker,
    dismissToast,
    showToast,

    onChangeUiScale: init.onChangeUiScale,
    onChangeDefaultMemoryMaxMb: init.onChangeDefaultMemoryMaxMb,
    onBuildDiagnostics: init.onBuildDiagnostics,
    onOpenLogin: init.onOpenLogin,

    // 1 (real backend actions)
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

    // 2 (real backend actions)
    theme,
    previewUiScalePct,
    bigScreenMode,
    uiFontPreset,
    showHomeSkin3d,
    highContrast,
    reducedMotion,
    setAppearanceUiScalePreview,
    setAppearanceUiScale,
    setAppearanceTheme,
    setAppearanceBigScreenMode,
    setAppearanceFontPreset,
    setAppearanceShowHomeSkin3d,
    setAppearanceHighContrast,
    setAppearanceReducedMotion,

    // 2a (Layered backdrop & MC 3D panorama)
    backdropState,
    backdropBlurPreviewPct,
    backdropSpeedPreviewPct,
    backdropParallaxStrengthPreviewPct,
    backdropCustomPathInput,
    panoramaConsentDialogOpen,
    isRescanningBackdrop,
    isPickingBackdropPath,
    refreshBackdropState,
    setBackdropMode,
    selectPanoramaSource,
    openPanoramaConsentDialog,
    confirmGamePanoramaConsent,
    revokeGamePanoramaConsent,
    selectPanoramaVersion,
    setPanoramaUseResourcePack,
    setPanoramaBlurPreviewPct,
    setPanoramaBlurPct,
    setPanoramaSpeedPreviewPct,
    setPanoramaSpeedPct,
    setBackdropParallaxEnabled,
    setBackdropParallaxStrengthPreviewPct,
    setBackdropParallaxStrengthPct,
    pickCustomWallpaperImage,
    clearCustomWallpaperImage,
    applyBackdropCustomPath,
    pickBackdropCustomFolder,
    pickBackdropCustomArchive,
    rescanBackdropCatalog,

    // 2b (Background audio)
    audioState,
    audioVolumePreviewPct,
    audioCustomFolderInput,
    musicConsentDialogOpen,
    isRescanningAudio,
    isPickingAudioFolder,
    refreshAudioState,
    selectAudioSource,
    confirmGameMusicConsent,
    revokeGameMusicConsent,
    setAudioVolumePreviewPct,
    setAudioVolumePct,
    setAudioPauseWhenGameRunning,
    applyAudioCustomFolderPath,
    pickAudioCustomFolder,
    toggleAudioPlayPause,
    nextAudioTrack,
    prevAudioTrack,
    rescanAudioCatalog,

    // 3
    enableGamepad,
    inputRoutingMode,
    legendMode,
    glyphStyle,
    buttonLayout,
    stickDeadzonePct,
    stickDeadzonePreviewPct,
    repeatSpeed,
    setInputEnableGamepad,
    setInputRoutingMode,
    setInputButtonLayout,
    setInputStickDeadzonePreviewPct,
    setInputStickDeadzonePct,
    setInputRepeatSpeed,
    setInputLegendMode,
    setInputGlyphStyle,

    // 4 (real backend actions)
    downloadJavaVersion,
    downloadJavaProvider,
    getJavaSlotPath,
    setLocalJavaSlotPath,
    commitJavaSlotPath,
    detectedJavas,
    isScanningJava,
    isDownloadingJava,
    testingJavaMajor,
    scanJavaRuntimes,
    autoMatchJavaRuntimes,
    autoMatchSingleSlot,
    testJavaSlot,
    downloadManagedJava,
    browseLocalJavaForSlot,

    // 5 (real backend actions)
    hostMemory,
    refreshHostMemory,
    memoryMaxPreviewMb,
    memoryMinPreviewMb,
    memoryMinMb,
    defaultFullscreen,
    resolutionPreset,
    customWidth,
    customHeight,
    windowDimError,
    enableGamemode,
    enableMangohud,
    gcPreset,
    extraJvmArgs,
    envVarsText,
    preLaunchHook,
    wrapperHook,
    postExitHook,
    setGameMemoryRangePreviewMb,
    setGameMemoryRangeMb,
    setGameMemoryMaxPreviewMb,
    setGameMemoryMaxMb,
    setGameMemoryMinPreviewMb,
    setGameMemoryMinMb,
    setGameFullscreen,
    setGameResolutionPreset,
    setGameCustomResolution,
    setGameEnableGamemode,
    setGameEnableMangohud,
    setGameGcPreset,
    setGameExtraJvmArgs,
    setGameEnvVarsText,
    setGamePreLaunchHook,
    setGameWrapperHook,
    setGamePostExitHook,
    resetGameDefaults,

    // 6 (real backend actions)
    mirrorSource,
    customMirrorUrl,
    maxConcurrency,
    maxConcurrentWrites,
    retryCount,
    proxyMode,
    proxyHost,
    proxyPort,
    proxyUsername,
    proxyPassword,
    hasProxyPassword,
    isProbingNetwork,
    probingTargetId,
    connectivityDialogOpen,
    connectivityFilter,
    connectivityReport,
    connectivityError,
    setDownloadMirrorSource,
    setDownloadCustomMirrorUrl,
    setDownloadMaxConcurrencyPreview,
    setDownloadMaxConcurrency,
    setDownloadMaxConcurrentWritesPreview,
    setDownloadMaxConcurrentWrites,
    setDownloadRetryCount,
    setDownloadProxyMode,
    setDownloadProxyHost,
    setDownloadProxyPort,
    setDownloadProxyUsername,
    setDownloadProxyPassword,
    clearDownloadProxyPassword,
    probeDownloadConnectivity,
    openConnectivityDialog,
    applyRecommendedMirrorAndReprobe,
    clearDownloadTempCache,

    // 7 (real backend actions)
    dataRootPath,
    activeDataRootPath,
    defaultDataRootPath,
    configuredDataRootPath,
    dataRootRestartRequired,
    storageStats,
    isLoadingStorageStats,
    isChangingDataRoot,
    isClearingCache,
    openingStorageDir,
    refreshStorageStats,
    pickDataRoot,
    applyTypedDataRoot,
    resetDataRootToDefault,
    copyDataRootPath,
    openStorageDir,

    // 8
    accounts: init.accounts,
    onSelectAccount: init.onSelectAccount,
    onLogoutAccount: init.onLogoutAccount,
    autoRefreshToken,

    // 9 (real backend actions)
    logLevel,
    logRetentionDays,
    developerMode,
    reportPreview,
    isExportingReport,
    isResettingAll,
    thirdPartyNoticesText,
    openThirdPartyNotices,
    openLegalDialog,
    restartOnboarding,
    hasRestartOnboarding: Boolean(init.onRestartOnboarding),
    setDiagnosticsLogLevel,
    setDiagnosticsLogRetentionDays,
    setDiagnosticsDeveloperMode,
    generateDiagnosticReport,
    copyDiagnosticReport,
    exportDiagnosticReport,
    resetAllSettings,
  };
}

export type SettingsUiStore = ReturnType<typeof createSettingsUiStore>;
