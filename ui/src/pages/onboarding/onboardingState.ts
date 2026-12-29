import { signal } from "nsh";
import {
  LauncherAudio,
  LauncherBackdrop,
  LauncherDownloads,
  LauncherJava,
  LauncherSettings,
  LauncherStorage,
  LauncherVersions,
  type AccountDto,
  type AudioStateDto,
  type BackdropStateDto,
  type ConnectivityProbeDto,
  type JavaRuntimeDto,
  type PlatformSummaryDto,
  type SettingsDto,
  type StorageSummaryDto,
  type VersionCatalogDto,
} from "ore/launcher";
import type { CreateInstanceDraft } from "../../components/CreateInstanceFlow";
import {
  CURRENT_LEGAL_VERSION,
  CURRENT_ONBOARDING_VERSION,
  type LegalDocTab,
} from "../../data/legalDocuments";
import { defaultInstanceName, suggestFolderName } from "../../data/gameVersions";
import type { SubpageStepItem } from "../../layout/AppShell";
import type { NavSection } from "../../layout/AppShell";
import { ensurePixelFontRegistered } from "../../layout/pixelFont";
import { ensureOppoFontRegistered } from "../../layout/uiFont";

export type OnboardingMode = "full" | "legal_only";

export type OnboardingStepId =
  | "welcome"
  | "legal"
  | "look_input"
  | "network_storage"
  | "account"
  | "environment"
  | "first_instance";

export type FirstInstancePreset = "vanilla_latest" | "modded_latest" | "skip";
export type ModdedLoaderChoice = "fabric" | "neoforge";
export type SkipDestination = "home" | "downloads";

export interface OnboardingFinishPayload {
  landingSection: NavSection;
  createDraft?: CreateInstanceDraft | null;
  shouldAutoDeploy: boolean;
  toastTitle?: string;
  toastDescription?: string;
}

export interface OnboardingStoreInit {
  mode: OnboardingMode;
  isManualRestart?: boolean;
  platformInfo: PlatformSummaryDto;
  settings: () => SettingsDto;
  accounts: () => AccountDto[];
  backdropState: () => BackdropStateDto;
  effectiveLocale: () => string;
  onSettingsChange: (next: SettingsDto) => void;
  onBackdropChange: (next: BackdropStateDto) => void;
  onRefreshAccounts: () => void;
  onFinished: (payload: OnboardingFinishPayload) => void;
  onDeclineExit: () => void;
}

const ORDERED_STEPS: readonly OnboardingStepId[] = [
  "welcome",
  "legal",
  "look_input",
  "network_storage",
  "account",
  "environment",
  "first_instance",
];

const HEADER_STEPS: readonly { id: OnboardingStepId; label: string }[] = [
  { id: "legal", label: "1. 协议" },
  { id: "look_input", label: "2. 偏好" },
  { id: "network_storage", label: "3. 网络" },
  { id: "account", label: "4. 账号" },
  { id: "environment", label: "5. 环境" },
  { id: "first_instance", label: "6. 实例" },
];

function safeLoadStorageSummary(): StorageSummaryDto {
  try {
    return LauncherStorage.summary();
  } catch {
    return {
      activeRoot: "",
      defaultRoot: "",
      configuredRoot: null,
      restartRequired: false,
      isEphemeral: false,
    };
  }
}

function safeLoadAudioState(): AudioStateDto {
  try {
    return LauncherAudio.state();
  } catch {
    return {
      source: "off",
      customFolder: null,
      volume: 0.35,
      pauseWhenGameRunning: true,
      hasMicrosoftAccount: false,
      consentAccepted: false,
      blockReason: "microsoft_account_required",
      playbackStatus: "stopped",
      currentTrackTitle: null,
      activeTrackCount: 0,
      gameMenuTrackCount: 0,
      customTrackCount: 0,
    };
  }
}

function safeLoadCachedCatalog(): VersionCatalogDto {
  try {
    return LauncherVersions.cachedCatalog();
  } catch {
    return {
      latestRelease: "1.21.4",
      latestSnapshot: "1.21.4",
      totalVersions: 1,
      fromCache: true,
      groups: [],
    };
  }
}

function safeListJava(): JavaRuntimeDto[] {
  try {
    return LauncherJava.list();
  } catch {
    return [];
  }
}

export function createOnboardingStore(init: OnboardingStoreInit) {
  const isAndroid = init.platformInfo.os.toLowerCase() === "android";
  const canResumeAfterLegal =
    init.mode === "full" &&
    !init.isManualRestart &&
    init.settings().legalAcceptedVersion >= CURRENT_LEGAL_VERSION;
  const initialStep: OnboardingStepId =
    init.mode === "legal_only"
      ? "legal"
      : canResumeAfterLegal
        ? "look_input"
        : "welcome";

  const step = signal<OnboardingStepId>(initialStep);
  const legalTab = signal<LegalDocTab>("terms");
  const declineDialogOpen = signal(false);
  const skipDialogOpen = signal(false);

  // Step 2 preview signals
  const previewUiScalePct = signal<number | null>(null);

  // Step 3: Network & Storage
  const probeLoading = signal(false);
  const probeReport = signal<ConnectivityProbeDto | null>(null);
  const probeError = signal<string | null>(null);
  const storageSummary = signal<StorageSummaryDto>(safeLoadStorageSummary());
  const changingDataRoot = signal(false);
  const proxyHostDraft = signal(init.settings().proxyHost ?? "127.0.0.1");
  const proxyPortDraft = signal(String(init.settings().proxyPort ?? 7890));
  const dataRootNotice = signal<string | null>(null);

  // Step 5: Environment (Java & Memory & Optional Consents)
  const javaRuntimes = signal<JavaRuntimeDto[]>(safeListJava());
  const javaScanning = signal(false);
  const javaScannedOnce = signal(false);
  const javaScanError = signal<string | null>(null);
  const previewMemoryMb = signal<number | null>(null);
  const audioState = signal<AudioStateDto>(safeLoadAudioState());
  const envStatusNotice = signal<string | null>(null);

  // Step 6: First Instance
  const versionCatalog = signal<VersionCatalogDto>(safeLoadCachedCatalog());
  const catalogRefreshing = signal(false);
  const selectedPreset = signal<FirstInstancePreset>("vanilla_latest");
  const selectedModLoader = signal<ModdedLoaderChoice>("fabric");
  const skipDestination = signal<SkipDestination>("home");
  const resolvedLoaderVersion = signal<Record<string, string>>({});
  const loaderFetching = signal(false);

  const initialRelease = () => versionCatalog().latestRelease || "1.21.4";
  const customInstanceName = signal(defaultInstanceName(initialRelease(), "vanilla"));
  const nameTouched = signal(false);

  const hasMicrosoftAccount = () =>
    init.accounts().some((a) => a.provider === "microsoft");

  const activeAccount = () => {
    const list = init.accounts();
    return list.find((a) => a.isActive) ?? list[0] ?? null;
  };

  const hasAcceptedCurrentLegal = () =>
    init.settings().legalAcceptedVersion >= CURRENT_LEGAL_VERSION;

  const currentStepItems = (): SubpageStepItem[] => {
    if (init.mode === "legal_only") {
      return [{ label: "用户协议与隐私政策更新", state: "current" }];
    }
    const cur = step();
    const curOrderIdx = ORDERED_STEPS.indexOf(cur);
    return HEADER_STEPS.map((item) => {
      const idx = ORDERED_STEPS.indexOf(item.id);
      const state: SubpageStepItem["state"] =
        item.id === cur ? "current" : idx < curOrderIdx ? "done" : "upcoming";
      return { label: item.label, state };
    });
  };

  const currentStepNumber = (): number => {
    if (init.mode === "legal_only") return 1;
    const idx = HEADER_STEPS.findIndex((s) => s.id === step());
    return idx >= 0 ? idx + 1 : 0;
  };

  const totalStepCount = () => (init.mode === "legal_only" ? 1 : HEADER_STEPS.length);

  const syncInstanceNameIfUntouched = () => {
    if (nameTouched()) return;
    const ver = initialRelease();
    const preset = selectedPreset();
    if (preset === "modded_latest") {
      customInstanceName.set(defaultInstanceName(ver, selectedModLoader()));
    } else {
      customInstanceName.set(defaultInstanceName(ver, "vanilla"));
    }
  };

  const setLocale = (localeValue: string) => {
    try {
      const next = LauncherSettings.updateGeneral({ locale: localeValue });
      init.onSettingsChange(next);
    } catch {
      // Keep UI responsive in headless environments.
    }
  };

  const persistLegalAcceptance = (): SettingsDto => {
    const next = LauncherSettings.updateGeneral({
      legalAcceptedVersion: CURRENT_LEGAL_VERSION,
      legalAcceptedAtMs: Date.now(),
    });
    init.onSettingsChange(next);
    return next;
  };

  const persistOnboardingComplete = (): SettingsDto => {
    const next = LauncherSettings.updateGeneral({
      legalAcceptedVersion: Math.max(
        init.settings().legalAcceptedVersion,
        CURRENT_LEGAL_VERSION,
      ),
      legalAcceptedAtMs: init.settings().legalAcceptedAtMs ?? Date.now(),
      onboardingCompleted: true,
      onboardingVersion: CURRENT_ONBOARDING_VERSION,
    });
    init.onSettingsChange(next);
    return next;
  };

  const ensureSuggestedMirrorForLocale = () => {
    // Only suggest auto_fallback once when still on default official and locale is Chinese.
    const cur = init.settings();
    if (
      cur.mirrorMode === "official" &&
      init.effectiveLocale().toLowerCase().startsWith("zh")
    ) {
      try {
        const next = LauncherSettings.updateDownloadSettings({
          mirrorMode: "auto_fallback",
        });
        init.onSettingsChange(next);
      } catch {
        // Ignore transient update error.
      }
    }
  };

  const enterStep = (nextStep: OnboardingStepId) => {
    step.set(nextStep);
    if (nextStep === "environment") {
      audioState.set(safeLoadAudioState());
      if (!isAndroid && !javaScannedOnce()) {
        void runJavaAutoScan();
      }
    } else if (nextStep === "first_instance") {
      syncInstanceNameIfUntouched();
      void refreshCatalogQuietly();
      if (selectedPreset() === "modded_latest") {
        void fetchModLoaderVersion(selectedModLoader());
      }
    }
  };

  const acceptLegalAndContinue = () => {
    persistLegalAcceptance();
    if (init.mode === "legal_only") {
      init.onFinished({
        landingSection:
          init.settings().defaultStartPage === "instances" ? "instances" : "home",
        shouldAutoDeploy: false,
        toastTitle: "协议确认已完成",
        toastDescription: "已记录当前版本《用户协议》与《隐私政策》确认状态。",
      });
      return;
    }
    ensureSuggestedMirrorForLocale();
    enterStep("look_input");
  };

  const acceptLegalAndSkipToHome = () => {
    persistLegalAcceptance();
    persistOnboardingComplete();
    init.onFinished({
      landingSection: "home",
      shouldAutoDeploy: false,
      toastTitle: "欢迎使用 OreLauncher",
      toastDescription: "已使用默认配置进入启动器，您可随时在「设置 → 通用与行为」重跑引导。",
    });
  };

  const skipRemainingToHome = () => {
    if (!hasAcceptedCurrentLegal()) {
      step.set("legal");
      return;
    }
    skipDialogOpen.set(false);
    persistOnboardingComplete();
    init.onFinished({
      landingSection: "home",
      shouldAutoDeploy: false,
      toastTitle: "已跳过剩余引导",
      toastDescription: "当前已修改的偏好均已保存，随时可在设置页重新调整。",
    });
  };

  const goNext = () => {
    const cur = step();
    if (cur === "welcome") {
      enterStep("legal");
      return;
    }
    if (cur === "legal") {
      acceptLegalAndContinue();
      return;
    }
    const idx = ORDERED_STEPS.indexOf(cur);
    if (idx >= 0 && idx + 1 < ORDERED_STEPS.length) {
      enterStep(ORDERED_STEPS[idx + 1]);
    }
  };

  const goBack = () => {
    if (init.mode === "legal_only") {
      declineDialogOpen.set(true);
      return;
    }
    const cur = step();
    const idx = ORDERED_STEPS.indexOf(cur);
    if (idx > 0) {
      enterStep(ORDERED_STEPS[idx - 1]);
    }
  };

  // Step 2: Appearance & Input handlers
  const setUiScale = (scale: number) => {
    previewUiScalePct.set(null);
    try {
      const next = LauncherSettings.updateAppearance({ uiScale: scale });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setTheme = (theme: string) => {
    try {
      const next = LauncherSettings.updateAppearance({ theme });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setFontPreset = (uiFontPreset: string) => {
    if (uiFontPreset === "pixel") {
      ensurePixelFontRegistered();
    } else if (uiFontPreset === "oppo") {
      ensureOppoFontRegistered();
    }
    try {
      const next = LauncherSettings.updateAppearance({ uiFontPreset });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setButtonLayout = (inputButtonLayout: string) => {
    try {
      const next = LauncherSettings.updateInput({ inputButtonLayout });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setGlyphOverride = (raw: string) => {
    try {
      const next = LauncherSettings.updateInput({
        inputGlyphOverride: raw === "auto" ? "" : raw,
      });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  // Step 3: Network & Storage handlers
  const setMirrorMode = (mirrorMode: string) => {
    try {
      const next = LauncherSettings.updateDownloadSettings({ mirrorMode });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setProxyMode = (proxyMode: string) => {
    try {
      const portNum = Number.parseInt(proxyPortDraft(), 10);
      const next = LauncherSettings.updateDownloadSettings({
        proxyMode,
        proxyHost: proxyHostDraft().trim() || undefined,
        proxyPort: Number.isFinite(portNum) && portNum > 0 ? portNum : 7890,
      });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const commitProxyEndpoint = () => {
    const mode = init.settings().proxyMode;
    if (mode !== "http" && mode !== "socks5") return;
    setProxyMode(mode);
  };

  const runConnectivityProbe = async () => {
    if (probeLoading()) return;
    probeLoading.set(true);
    probeError.set(null);
    try {
      const report = await LauncherDownloads.probeConnectivity();
      probeReport.set(report);
    } catch (err) {
      probeError.set(err instanceof Error ? err.message : String(err));
    } finally {
      probeLoading.set(false);
    }
  };

  const pickDataRoot = async () => {
    if (isAndroid || changingDataRoot()) return;
    changingDataRoot.set(true);
    dataRootNotice.set(null);
    try {
      const res = await LauncherStorage.pickDataRoot();
      if (res) {
        storageSummary.set(safeLoadStorageSummary());
        dataRootNotice.set(
          "已记录新数据目录（重启启动器后生效）。为避免重复下载，稍后创建实例将仅保存配置、重启后再开始部署。",
        );
      }
    } catch (err) {
      dataRootNotice.set(err instanceof Error ? err.message : String(err));
    } finally {
      changingDataRoot.set(false);
    }
  };

  const resetDataRoot = async () => {
    if (isAndroid || changingDataRoot()) return;
    changingDataRoot.set(true);
    dataRootNotice.set(null);
    try {
      await LauncherStorage.setDataRoot(undefined);
      storageSummary.set(safeLoadStorageSummary());
      dataRootNotice.set("已恢复为默认数据目录。");
    } catch (err) {
      dataRootNotice.set(err instanceof Error ? err.message : String(err));
    } finally {
      changingDataRoot.set(false);
    }
  };

  // Step 5: Environment handlers
  const runJavaAutoScan = async () => {
    if (isAndroid || javaScanning()) return;
    javaScanning.set(true);
    javaScanError.set(null);
    try {
      const outcome = await LauncherJava.autoMatch();
      javaRuntimes.set(outcome.runtimes);
      init.onSettingsChange(outcome.settings);
      javaScannedOnce.set(true);
    } catch (err) {
      javaScanError.set(err instanceof Error ? err.message : String(err));
      javaRuntimes.set(safeListJava());
      javaScannedOnce.set(true);
    } finally {
      javaScanning.set(false);
    }
  };

  const setAutoDownloadJre = (enabled: boolean) => {
    try {
      const next = LauncherSettings.updateGameDefaults({ autoDownloadJre: enabled });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setDefaultMemoryMaxMb = (mb: number) => {
    previewMemoryMb.set(null);
    try {
      const next = LauncherSettings.setDefaultMemoryMaxMb(mb);
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const togglePanoramaConsent = (enabled: boolean) => {
    if (!hasMicrosoftAccount()) return;
    envStatusNotice.set(null);
    try {
      if (enabled) {
        const nextBd = LauncherBackdrop.grantConsent(null);
        init.onBackdropChange(nextBd);
        init.onSettingsChange(LauncherSettings.load());
        envStatusNotice.set("已开启 MC 动态全景授权，部署任意游戏版本后自动生效。");
      } else {
        const nextBd = LauncherBackdrop.updateConfig({ mode: "scenic" });
        init.onBackdropChange(nextBd);
        init.onSettingsChange(LauncherSettings.load());
      }
    } catch (err) {
      envStatusNotice.set(err instanceof Error ? err.message : String(err));
    }
  };

  const toggleMusicConsent = (enabled: boolean) => {
    if (!hasMicrosoftAccount()) return;
    envStatusNotice.set(null);
    try {
      if (enabled) {
        const nextAudio = LauncherAudio.grantConsentAndEnable();
        audioState.set(nextAudio);
        envStatusNotice.set("已开启 MC 主菜单音乐授权，安装游戏资源后自动播放。");
      } else {
        const nextAudio = LauncherAudio.updateConfig({ source: "off" });
        audioState.set(nextAudio);
      }
    } catch (err) {
      envStatusNotice.set(err instanceof Error ? err.message : String(err));
    }
  };

  // Step 6: First Instance handlers
  const refreshCatalogQuietly = async () => {
    if (catalogRefreshing()) return;
    catalogRefreshing.set(true);
    try {
      const fresh = await LauncherVersions.refreshCatalog(false);
      versionCatalog.set(fresh);
      syncInstanceNameIfUntouched();
    } catch {
      // Offline / slow network: cached catalog remains usable.
    } finally {
      catalogRefreshing.set(false);
    }
  };

  const fetchModLoaderVersion = async (loader: ModdedLoaderChoice) => {
    const mcVer = initialRelease();
    const key = `${mcVer}::${loader}`;
    if (resolvedLoaderVersion()[key]) return;
    loaderFetching.set(true);
    try {
      const res = await LauncherVersions.loaderVersions(mcVer, loader, false);
      const rec = res.versions.find((v) => v.recommended) ?? res.versions[0];
      if (rec) {
        resolvedLoaderVersion.set({ ...resolvedLoaderVersion(), [key]: rec.version });
      }
    } catch {
      // Fallback: backend deploy will resolve latest compatible loader or warn cleanly.
    } finally {
      loaderFetching.set(false);
    }
  };

  const selectPreset = (preset: FirstInstancePreset) => {
    selectedPreset.set(preset);
    syncInstanceNameIfUntouched();
    if (preset === "modded_latest") {
      void fetchModLoaderVersion(selectedModLoader());
    }
  };

  const selectModLoader = (loader: ModdedLoaderChoice) => {
    selectedModLoader.set(loader);
    syncInstanceNameIfUntouched();
    void fetchModLoaderVersion(loader);
  };

  const completeFirstInstance = () => {
    persistOnboardingComplete();
    const preset = selectedPreset();
    const restartPending = storageSummary().restartRequired;

    if (preset === "skip") {
      const dest = skipDestination();
      init.onFinished({
        landingSection: dest,
        createDraft: null,
        shouldAutoDeploy: false,
        toastTitle: "初始化配置已完成",
        toastDescription:
          dest === "downloads"
            ? "已进入资源与整合包市场，挑选喜欢的内容开始游玩吧。"
            : "欢迎使用 OreLauncher！点击「创建首个实例」即可开始游戏。",
      });
      return;
    }

    const mcVer = initialRelease();
    const loaderKind = preset === "modded_latest" ? selectedModLoader() : "vanilla";
    const loaderVer =
      loaderKind === "vanilla"
        ? undefined
        : resolvedLoaderVersion()[`${mcVer}::${loaderKind}`];
    const finalName =
      customInstanceName().trim() || defaultInstanceName(mcVer, loaderKind);

    const draft: CreateInstanceDraft = {
      name: finalName,
      folderName: suggestFolderName(finalName),
      gameVersion: mcVer,
      loaderKind,
      loaderVersion: loaderVer,
    };

    init.onFinished({
      landingSection: "home",
      createDraft: draft,
      shouldAutoDeploy: !restartPending,
      toastTitle: restartPending
        ? `已创建实例：${finalName}（待重启后部署）`
        : `欢迎使用 OreLauncher！正在后台部署 ${finalName}`,
      toastDescription: restartPending
        ? "您更改了数据根目录，请重启启动器后再开始下载游戏资源。"
        : "部署进度显示在底部状态栏，完成后点击「启动游戏」即可开玩。",
    });
  };

  return {
    mode: init.mode,
    isAndroid,
    platformInfo: init.platformInfo,
    settings: init.settings,
    accounts: init.accounts,
    backdropState: init.backdropState,
    effectiveLocale: init.effectiveLocale,
    onRefreshAccounts: init.onRefreshAccounts,
    onDeclineExit: init.onDeclineExit,

    step,
    legalTab,
    declineDialogOpen,
    skipDialogOpen,
    previewUiScalePct,
    probeLoading,
    probeReport,
    probeError,
    storageSummary,
    changingDataRoot,
    proxyHostDraft,
    proxyPortDraft,
    dataRootNotice,
    javaRuntimes,
    javaScanning,
    javaScannedOnce,
    javaScanError,
    previewMemoryMb,
    audioState,
    envStatusNotice,
    versionCatalog,
    catalogRefreshing,
    selectedPreset,
    selectedModLoader,
    skipDestination,
    resolvedLoaderVersion,
    loaderFetching,
    customInstanceName,
    nameTouched,

    hasMicrosoftAccount,
    activeAccount,
    hasAcceptedCurrentLegal,
    currentStepItems,
    currentStepNumber,
    totalStepCount,
    latestRelease: initialRelease,

    setLocale,
    enterStep,
    goNext,
    goBack,
    acceptLegalAndContinue,
    acceptLegalAndSkipToHome,
    skipRemainingToHome,
    setUiScale,
    setTheme,
    setFontPreset,
    setButtonLayout,
    setGlyphOverride,
    setMirrorMode,
    setProxyMode,
    commitProxyEndpoint,
    runConnectivityProbe,
    pickDataRoot,
    resetDataRoot,
    runJavaAutoScan,
    setAutoDownloadJre,
    setDefaultMemoryMaxMb,
    togglePanoramaConsent,
    toggleMusicConsent,
    selectPreset,
    selectModLoader,
    completeFirstInstance,
  };
}

export type OnboardingStore = ReturnType<typeof createOnboardingStore>;
