import { signal } from "nsh";
import {
  audioBridge,
  backdropBridge,
  downloadsBridge,
  javaBridge,
  settingsBridge,
  storageBridge,
  versionsBridge,
  type AccountDto,
  type AudioStateDto,
  type BackdropStateDto,
  type ConnectivityProbeDto,
  type JavaRuntimeDto,
  type PlatformSummaryDto,
  type SettingsDto,
  type StorageSummaryDto,
  type VersionCatalogDto,
} from "../../bridge";
import type { CreateInstanceDraft } from "../../components/CreateInstanceFlow";
import {
  CURRENT_LEGAL_VERSION,
  CURRENT_ONBOARDING_VERSION,
  type LegalDocTab,
} from "../../data/legalDocuments";
import { defaultInstanceName, suggestFolderName } from "../../data/gameVersions";
import { t } from "../../i18n";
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

const HEADER_STEPS: readonly {
  id: OnboardingStepId;
  labelKey:
    | "onboarding.steps.legal"
    | "onboarding.steps.look_input"
    | "onboarding.steps.network_storage"
    | "onboarding.steps.account"
    | "onboarding.steps.environment"
    | "onboarding.steps.first_instance";
}[] = [
  { id: "legal", labelKey: "onboarding.steps.legal" },
  { id: "look_input", labelKey: "onboarding.steps.look_input" },
  { id: "network_storage", labelKey: "onboarding.steps.network_storage" },
  { id: "account", labelKey: "onboarding.steps.account" },
  { id: "environment", labelKey: "onboarding.steps.environment" },
  { id: "first_instance", labelKey: "onboarding.steps.first_instance" },
];

function safeLoadStorageSummary(): StorageSummaryDto {
  try {
    return storageBridge.summary();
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
    return audioBridge.state();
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
    return versionsBridge.cachedCatalog();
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
    return javaBridge.list();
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
      return [{ label: t("onboarding.legal_update_step"), state: "current" }];
    }
    const cur = step();
    const curOrderIdx = ORDERED_STEPS.indexOf(cur);
    return HEADER_STEPS.map((item) => {
      const idx = ORDERED_STEPS.indexOf(item.id);
      const state: SubpageStepItem["state"] =
        item.id === cur ? "current" : idx < curOrderIdx ? "done" : "upcoming";
      return { label: t(item.labelKey), state };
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
      const next = settingsBridge.updateGeneral({ locale: localeValue });
      init.onSettingsChange(next);
    } catch {
      // Keep UI responsive in headless environments.
    }
  };

  const persistLegalAcceptance = (): SettingsDto => {
    const next = settingsBridge.updateGeneral({
      legalAcceptedVersion: CURRENT_LEGAL_VERSION,
      legalAcceptedAtMs: Date.now(),
    });
    init.onSettingsChange(next);
    return next;
  };

  const persistOnboardingComplete = (): SettingsDto => {
    const next = settingsBridge.updateGeneral({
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
        const next = settingsBridge.updateDownloadSettings({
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
        toastTitle: t("onboarding.toast.legal_done_title"),
        toastDescription: t("onboarding.toast.legal_done_desc"),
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
      toastTitle: t("onboarding.toast.welcome_title"),
      toastDescription: t("onboarding.toast.welcome_skip_desc"),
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
      toastTitle: t("onboarding.toast.skipped_title"),
      toastDescription: t("onboarding.toast.skipped_desc"),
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
      const next = settingsBridge.updateAppearance({ uiScale: scale });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setTheme = (theme: string) => {
    try {
      const next = settingsBridge.updateAppearance({ theme });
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
      const next = settingsBridge.updateAppearance({ uiFontPreset });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setButtonLayout = (inputButtonLayout: string) => {
    try {
      const next = settingsBridge.updateInput({ inputButtonLayout });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setGlyphOverride = (raw: string) => {
    try {
      const next = settingsBridge.updateInput({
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
      const next = settingsBridge.updateDownloadSettings({ mirrorMode });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setProxyMode = (proxyMode: string) => {
    try {
      const portNum = Number.parseInt(proxyPortDraft(), 10);
      const next = settingsBridge.updateDownloadSettings({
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
      const report = await downloadsBridge.probeConnectivity();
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
      const res = await storageBridge.pickDataRoot();
      if (res) {
        storageSummary.set(safeLoadStorageSummary());
        dataRootNotice.set(t("onboarding.notices.data_root_changed"));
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
      await storageBridge.setDataRoot(undefined);
      storageSummary.set(safeLoadStorageSummary());
      dataRootNotice.set(t("onboarding.notices.data_root_reset"));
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
      const outcome = await javaBridge.autoMatch();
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
      const next = settingsBridge.updateGameDefaults({ autoDownloadJre: enabled });
      init.onSettingsChange(next);
    } catch {
      // Ignore error.
    }
  };

  const setDefaultMemoryMaxMb = (mb: number) => {
    previewMemoryMb.set(null);
    try {
      const next = settingsBridge.setDefaultMemoryMaxMb(mb);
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
        const nextBd = backdropBridge.grantConsent(null);
        init.onBackdropChange(nextBd);
        init.onSettingsChange(settingsBridge.load());
        envStatusNotice.set(t("onboarding.notices.panorama_enabled"));
      } else {
        const nextBd = backdropBridge.updateConfig({ mode: "scenic" });
        init.onBackdropChange(nextBd);
        init.onSettingsChange(settingsBridge.load());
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
        const nextAudio = audioBridge.grantConsentAndEnable();
        audioState.set(nextAudio);
        envStatusNotice.set(t("onboarding.notices.music_enabled"));
      } else {
        const nextAudio = audioBridge.updateConfig({ source: "off" });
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
      const fresh = await versionsBridge.refreshCatalog(false);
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
      const res = await versionsBridge.loaderVersions(mcVer, loader, false);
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
        toastTitle: t("onboarding.toast.finished_title"),
        toastDescription:
          dest === "downloads"
            ? t("onboarding.toast.finished_downloads_desc")
            : t("onboarding.toast.finished_home_desc"),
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
        ? t("onboarding.toast.created_restart_title", { name: finalName })
        : t("onboarding.toast.created_deploying_title", { name: finalName }),
      toastDescription: restartPending
        ? t("onboarding.toast.created_restart_desc")
        : t("onboarding.toast.created_deploying_desc"),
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
