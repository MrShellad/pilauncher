import { View, cleanup, colorScheme, computed, effect, locale, mount, setColorScheme, signal } from "nsh";
import { Window, currentWindow, isAvailable as isDesktopAvailable } from "nsh/desktop";
import { BackHandler, isAvailable as isMobileAvailable } from "nsh/mobile";
import { setLocale } from "nsh/i18n";
import { ThemeProvider, Toast } from "nsh-oreui";
import {
  LauncherAccounts,
  LauncherApp,
  LauncherBackdrop,
  LauncherDiagnostics,
  LauncherInput,
  LauncherInstances,
  LauncherSettings,
  LauncherStorage,
  LauncherTasks,
  type AccountDto,
  type BackdropStateDto,
  type InstanceDto,
  type LaunchResultDto,
  type SettingsDto,
  type TaskDto,
  type UpdateInstanceInputDto,
} from "ore/launcher";
import { AccountsDrawer } from "./src/components/AccountsDrawer";
import { syncBackdropParallaxConfig } from "./src/components/backdrop";
import {
  CrashDiagnosticsDialog,
  type CrashDiagnosticsPayload,
} from "./src/components/CrashDiagnosticsDialog";
import type { CreateInstanceDraft } from "./src/components/CreateInstanceFlow";
import { MicrosoftLoginDialog } from "./src/components/MicrosoftLoginDialog";
import { TaskDrawer } from "./src/components/TaskDrawer";
import { CURRENT_LEGAL_VERSION } from "./src/data/legalDocuments";
import {
  AppShell,
  type NavSection,
  type SubpageHeaderConfig,
} from "./src/layout/AppShell";
import {
  type ButtonLayout,
  type GlyphStyle,
  type NavActionName,
  bindGlobalLauncherKeymap,
  dispatchNavAction,
  handleSystemBack,
  installPointerModalitySync,
  recordGamepadActivity,
  setButtonLayout,
  setFocusReducedMotion,
  setGlobalNavHandlers,
  setGlyphOverride,
} from "./src/focus";
import { type BigScreenPreference, resolveLayoutMetrics } from "./src/layout/breakpoints";
import { ensurePixelFontRegistered } from "./src/layout/pixelFont";
import { bindUiThemeConfigSource } from "./src/layout/themePalette";
import { resolveUiFontFamily } from "./src/layout/uiFont";
import { bindUiScaleSource } from "./src/layout/uiScale";
import {
  TITLE_BAR_HEIGHT_DESKTOP,
  resolveChromeInsets,
  safeViewportSize,
  setupDesktopMenuBar,
} from "./src/layout/windowChrome";
import { DownloadsPage } from "./src/pages/DownloadsPage";
import type { MarketContentKind } from "./src/pages/downloads/marketplaceData";
import { HomePage } from "./src/pages/HomePage";
import {
  InstancesManagePage,
  type RequestedInstanceDetailTarget,
} from "./src/pages/InstancesManagePage";
import type { InstanceDetailSection } from "./src/pages/InstanceDetailPage";
import {
  OnboardingFlow,
} from "./src/pages/onboarding/OnboardingFlow";
import type {
  OnboardingFinishPayload,
  OnboardingMode,
} from "./src/pages/onboarding/onboardingState";
import { SettingsPage } from "./src/pages/SettingsPage";
import type { SettingsSectionId } from "./src/pages/settings/settingsState";
import { WardrobePage } from "./src/pages/WardrobePage";
import { summarizeTasks } from "./src/utils/tasks";

function safeListTasks(): TaskDto[] {
  try {
    return LauncherTasks.list();
  } catch {
    return [];
  }
}

function instancesFingerprint(list: readonly InstanceDto[]): string {
  if (list.length === 0) return "";
  return list
    .map(
      (i) =>
        `${i.id}|${i.slug}|${i.name}|${i.gameVersion}|${i.loaderKind}|${i.loaderVersion ?? ""}|${i.status}|${i.totalPlaySecs}|${i.memoryMaxMb ?? ""}|${i.javaOverridePath ?? ""}|${i.extraJvmArgs}|${i.windowWidth ?? ""}|${i.windowHeight ?? ""}|${i.fullscreen ?? ""}|${i.wrapperCommand ?? ""}`,
    )
    .join(";");
}

function tasksFingerprint(list: readonly TaskDto[]): string {
  if (list.length === 0) return "";
  return list
    .map((t) => {
      const stepsSig = t.steps
        .map((s) => `${s.id}:${s.state}:${s.completedUnits}/${s.totalUnits}`)
        .join(",");
      return `${t.taskId}|${t.state}|${t.phase}|${t.stage}|${t.currentStepIndex}|${t.completedItems}/${t.totalItems}|${t.failedItems}|${t.downloadedBytes}/${t.totalBytes}|${t.speedBytesPerSec}|${t.cancellable ? 1 : 0}|${t.statusMessage ?? ""}|${t.activeFile ?? ""}|${t.errorMessage ?? ""}|${stepsSig}`;
    })
    .join(";");
}

function backdropFingerprint(s: BackdropStateDto): string {
  return `${s.mode}|${s.panoramaSource}|${s.panoramaVersionId ?? ""}|${s.panoramaCustomPath ?? ""}|${s.panoramaUseResourcePack ? 1 : 0}|${s.panoramaRotationSpeed}|${s.panoramaBlur}|${s.parallaxEnabled ? 1 : 0}|${s.parallaxStrength}|${s.customWallpaperPath ?? ""}|${s.customWallpaperUri ?? ""}|${s.hasMicrosoftAccount ? 1 : 0}|${s.consentAccepted ? 1 : 0}|${s.blockReason ?? ""}|${s.activeLabel ?? ""}|${s.activeArchiveKind ?? ""}|${s.activeSourcePath ?? ""}|${s.activeEntryPrefix ?? ""}|${s.installedVersions.map((v) => v.id).join(",")}`;
}

export default function App() {
  setupDesktopMenuBar();
  ensurePixelFontRegistered();

  const hostWindow = isDesktopAvailable ? currentWindow() : null;
  const platformInfo = LauncherApp.platformSummary();
  const isAndroidHost = platformInfo.os.toLowerCase() === "android";
  const initialSettings = LauncherSettings.load();
  const settings = signal<SettingsDto>(initialSettings);

  const activeSection = signal<NavSection>(
    initialSettings.defaultStartPage === "instances" ? "instances" : "home",
  );
  const settingsInitialSection = signal<SettingsSectionId>("general");
  const downloadsInitialCategory = signal<MarketContentKind>("mod");
  const subpageHeader = signal<SubpageHeaderConfig | null>(null);
  const wardrobeOpen = signal(false);
  const accountsDrawerOpen = signal(false);
  const microsoftLoginOpen = signal(false);
  const microsoftLoginLaunchPrompt = signal(false);
  const taskDrawerOpen = signal(false);
  const crashDialogPayload = signal<CrashDiagnosticsPayload | null>(null);
  const requestedDetailTarget = signal<RequestedInstanceDetailTarget | null>(null);
  let detailRequestSeq = 0;
  const requestedCreateSeq = signal(0);
  let createRequestSeq = 0;

  const initialTasks = safeListTasks();
  const managedTasks = signal<TaskDto[]>(initialTasks);

  const initialInstances = LauncherInstances.list();
  const instances = signal<InstanceDto[]>(initialInstances);
  const initialSelectedInstanceId =
    initialInstances.length > 0 ? initialInstances[0].id : null;
  const selectedInstanceId = signal<string | null>(initialSelectedInstanceId);
  const initialAccounts = LauncherAccounts.list();
  const accounts = signal<AccountDto[]>(initialAccounts);

  const fallbackBackdropState = (mode: string): BackdropStateDto => ({
    mode: mode || "scenic",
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
    blockReason: "microsoft_account_required",
    installedVersions: [],
    activeLabel: undefined,
    activeArchiveKind: undefined,
    activeSourcePath: undefined,
    activeEntryPrefix: undefined,
  });

  const safeLoadBackdrop = (
    instId: string | null,
    fallbackMode = initialSettings.backdropMode,
  ): BackdropStateDto => {
    try {
      return LauncherBackdrop.state(instId);
    } catch {
      return fallbackBackdropState(fallbackMode);
    }
  };

  const initialBackdrop = safeLoadBackdrop(
    initialSelectedInstanceId,
    initialSettings.backdropMode,
  );
  let lastBackdropFp = backdropFingerprint(initialBackdrop);
  let latestBackdropSnapshot = initialBackdrop;
  const backdropState = signal<BackdropStateDto>(initialBackdrop);
  const commitBackdropState = (next: BackdropStateDto) => {
    latestBackdropSnapshot = next;
    const fp = backdropFingerprint(next);
    if (fp !== lastBackdropFp) {
      lastBackdropFp = fp;
      backdropState.set(next);
    }
  };
  const peekBackdropState = () => latestBackdropSnapshot;
  const refreshBackdrop = (instId = selectedInstanceId()) => {
    commitBackdropState(safeLoadBackdrop(instId));
  };

  effect(() => {
    const instId = selectedInstanceId();
    queueMicrotask(() => refreshBackdrop(instId));
  });

  effect(() => {
    const bd = backdropState();
    const isHome = activeSection() === "home" && subpageHeader() === null;
    const gameRunning = instances().some((i) => i.status === "running");
    const reduced = settings().reducedMotion;
    const hasActivePanorama =
      bd.mode === "panorama" && Boolean(bd.activeArchiveKind && bd.activeSourcePath);
    const isLayeredParallaxEligible =
      bd.mode !== "off" && !hasActivePanorama && bd.parallaxEnabled;
    syncBackdropParallaxConfig(
      isLayeredParallaxEligible && isHome && !gameRunning,
      bd.parallaxStrength,
      reduced,
    );
  });

  bindUiThemeConfigSource(() => ({
    mode: settings().theme || "dark",
    highContrast: settings().highContrast,
  }));
  bindUiScaleSource(() => settings().uiScale || 1);

  const applyHostLocale = (pref: string) => {
    try {
      const normalized = pref.trim();
      setLocale(!normalized || normalized === "system" ? null : normalized);
    } catch {
      // Headless or unsupported locale tags fall back safely without throwing.
    }
  };
  queueMicrotask(() => applyHostLocale(initialSettings.locale || "zh-CN"));

  const effectiveLocale = () => {
    const pref = settings().locale || "zh-CN";
    if (pref === "system") {
      return locale() || "zh-CN";
    }
    return pref;
  };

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
    try {
      const effectiveMode = next.enableGamepad
        ? next.inputRoutingMode || "auto"
        : "keyboard_steam_input";
      LauncherInput.setRoutingMode(effectiveMode);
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
      applyHostLocale(next.locale || "zh-CN");
    }
    applyInputPreferences(next);
    settings.set(next);
  };
  const isEphemeralSession = (() => {
    try {
      return LauncherStorage.summary().isEphemeral;
    } catch {
      return false;
    }
  })();

  const resolveInitialOnboardingMode = (): OnboardingMode | null => {
    if (platformInfo.forceOnboarding) {
      return "full";
    }
    if (isEphemeralSession) {
      return null;
    }
    let resolvedSettings = initialSettings;
    const hasExistingData = initialInstances.length > 0 || initialAccounts.length > 0;
    if (!resolvedSettings.onboardingCompleted && !hasExistingData) {
      return "full";
    }
    if (!resolvedSettings.onboardingCompleted && hasExistingData) {
      // Existing Alpha user upgrading: skip full wizard silently; still enforce legal gate if unsigned.
      try {
        resolvedSettings = LauncherSettings.updateGeneral({
          onboardingCompleted: true,
        });
        settings.set(resolvedSettings);
      } catch {
        // Ignore transient write errors.
      }
    }
    if (resolvedSettings.legalAcceptedVersion < CURRENT_LEGAL_VERSION) {
      return "legal_only";
    }
    return null;
  };

  const onboardingMode = signal<OnboardingMode | null>(resolveInitialOnboardingMode());
  const onboardingManualRestart = signal(false);
  const globalToastOpen = signal(false);
  const globalToastTitle = signal("");
  const globalToastDesc = signal("");

  // Hide native desktop window controls (- □ × / traffic lights) during full-stage OOBE
  // and restore them seamlessly once entering the main launcher shell.
  effect(() => {
    const inOnboarding = onboardingMode() !== null;
    if (!hostWindow || isAndroidHost) return;
    try {
      hostWindow.set({
        titleBar: {
          style: "hidden",
          height: TITLE_BAR_HEIGHT_DESKTOP,
          controls: inOnboarding ? "app" : "system",
        },
      });
    } catch {
      // Ignore in headless environments without a native desktop window handle.
    }
  });

  let lastTasksFp = tasksFingerprint(initialTasks);
  let lastInstancesFp = instancesFingerprint(initialInstances);
  const prevInstanceStatuses = new Map<string, string>(
    initialInstances.map((inst) => [inst.id, inst.status]),
  );
  const userStoppedIds = new Set<string>();
  let pendingWindowRestore: "minimize" | "hide_until_exit" | null = null;

  const openCreateInstanceFlow = () => {
    createRequestSeq += 1;
    requestedCreateSeq.set(createRequestSeq);
    activeSection.set("instances");
  };

  const openInstanceDetailSection = (
    instanceId: string,
    section: InstanceDetailSection,
  ) => {
    selectedInstanceId.set(instanceId);
    detailRequestSeq += 1;
    requestedDetailTarget.set({
      instanceId,
      section,
      seq: detailRequestSeq,
    });
    activeSection.set("instances");
  };

  const restoreHostWindow = () => {
    if (!hostWindow || isAndroidHost) return;
    if (pendingWindowRestore === "hide_until_exit") {
      hostWindow.show();
      hostWindow.focus();
      pendingWindowRestore = null;
    } else if (pendingWindowRestore === "minimize") {
      hostWindow.restore();
      hostWindow.focus();
      pendingWindowRestore = null;
    }
  };

  const commitInstances = (next: InstanceDto[]) => {
    const exitedFromRunning: InstanceDto[] = [];
    for (const inst of next) {
      if (prevInstanceStatuses.get(inst.id) === "running" && inst.status !== "running") {
        exitedFromRunning.push(inst);
      }
    }
    prevInstanceStatuses.clear();
    for (const inst of next) {
      prevInstanceStatuses.set(inst.id, inst.status);
    }

    const fp = instancesFingerprint(next);
    if (fp !== lastInstancesFp) {
      lastInstancesFp = fp;
      instances.set(next);
      refreshBackdrop(selectedInstanceId());
    }
    const currentSelected = selectedInstanceId();
    if (currentSelected && !next.some((inst) => inst.id === currentSelected)) {
      selectedInstanceId.set(next.length > 0 ? next[0].id : null);
    }

    if (exitedFromRunning.length > 0) {
      const anyStillRunning = next.some((inst) => inst.status === "running");
      if (!anyStillRunning && pendingWindowRestore === "hide_until_exit") {
        restoreHostWindow();
      }

      for (const exited of exitedFromRunning) {
        const wasUserStopped = userStoppedIds.delete(exited.id);
        if (wasUserStopped || !settings().openCrashReportOnCrash) {
          continue;
        }
        try {
          const runtime = LauncherInstances.runtimeState(exited.id, 12);
          const hasNonZeroExit =
            runtime.lastExitCode != null && runtime.lastExitCode !== 0;
          const hasCrashSummary = Boolean(
            runtime.lastCrashSummary && runtime.lastCrashSummary.trim().length > 0,
          );
          if (hasNonZeroExit || hasCrashSummary) {
            restoreHostWindow();
            crashDialogPayload.set({
              instanceId: exited.id,
              instanceName: exited.name,
              exitCode: runtime.lastExitCode ?? null,
              crashSummary: runtime.lastCrashSummary ?? null,
              recentLogs: runtime.logs,
            });
            break;
          }
        } catch {
          // Ignore transient runtime state read error during instance cleanup.
        }
      }
    }
  };

  const refreshInstances = () => {
    try {
      commitInstances(LauncherInstances.list());
    } catch {
      // Keep previous list on transient bridge error.
    }
  };

  const refreshAccounts = () => {
    try {
      accounts.set(LauncherAccounts.list());
      refreshBackdrop(selectedInstanceId());
    } catch {
      // Keep previous list on transient bridge error.
    }
  };

  const refreshTasks = () => {
    const next = safeListTasks();
    const fp = tasksFingerprint(next);
    if (fp !== lastTasksFp) {
      const hadInstanceTask =
        managedTasks().some((t) => t.taskKind === "install_instance") ||
        next.some((t) => t.taskKind === "install_instance");
      lastTasksFp = fp;
      managedTasks.set(next);
      if (hadInstanceTask) {
        refreshInstances();
      }
    } else if (
      instances().some((i) => i.status === "installing" || i.status === "running")
    ) {
      refreshInstances();
    }
  };

  // Throttled global Task Manager & running-game polling (300ms when active, 600ms idle).
  // Only commits to signals when snapshots actually change.
  let idleTick = 0;
  const taskPollTimer = setInterval(() => {
    const isOpen = taskDrawerOpen();
    const current = managedTasks();
    const hadActive =
      current.some((t) => t.state === "running" || t.state === "queued") ||
      instances().some((i) => i.status === "installing" || i.status === "running");
    if (!isOpen && !hadActive) {
      idleTick += 1;
      if (idleTick % 2 !== 0) return;
    }
    refreshTasks();
  }, 300);
  cleanup(() => clearInterval(taskPollTimer));

  // Throttled native gamepad bridge pump (~30Hz) with automatic suspension while any
  // Minecraft instance is running so launcher input never collides with the game.
  let lastInputSuspended = false;
  const gamepadPollTimer = setInterval(() => {
    const anyGameRunning = instances().some((i) => i.status === "running");
    const shouldSuspend = anyGameRunning || !settings().enableGamepad;
    if (shouldSuspend !== lastInputSuspended) {
      lastInputSuspended = shouldSuspend;
      try {
        LauncherInput.setSuspended(shouldSuspend);
      } catch {
        // Ignore transient bridge errors.
      }
    }
    if (shouldSuspend) return;

    try {
      const snap = LauncherInput.pollState();
      if (snap.actions.length > 0) {
        const glyphs = (snap.glyphStyle || "xbox") as GlyphStyle;
        recordGamepadActivity(glyphs);
        for (const rawAction of snap.actions) {
          dispatchNavAction(rawAction as NavActionName, "gamepad");
        }
      }
    } catch {
      // Ignore transient input bridge errors.
    }
  }, 32);
  cleanup(() => clearInterval(gamepadPollTimer));

  const taskSummary = () => summarizeTasks(managedTasks());

  const openTaskDrawer = () => {
    refreshTasks();
    taskDrawerOpen.set(true);
  };

  const toggleTaskDrawer = () => {
    if (onboardingMode() !== null) return;
    if (taskDrawerOpen()) {
      taskDrawerOpen.set(false);
    } else {
      openTaskDrawer();
    }
  };

  const navOrder: readonly NavSection[] = ["home", "instances", "downloads", "settings"];

  const selectSection = (sec: NavSection) => {
    if (onboardingMode() !== null) return;
    subpageHeader.set(null);
    wardrobeOpen.set(false);
    if (sec === "settings") {
      settingsInitialSection.set("general");
    } else if (sec === "downloads") {
      downloadsInitialCategory.set("mod");
    }
    activeSection.set(sec);
  };

  const cycleSection = (delta: number) => {
    const idx = navOrder.indexOf(activeSection());
    const nextIdx = (idx + delta + navOrder.length) % navOrder.length;
    selectSection(navOrder[nextIdx]);
  };

  setGlobalNavHandlers({
    onTabPrev: () => cycleSection(-1),
    onTabNext: () => cycleSection(1),
    onToggleTaskDrawer: toggleTaskDrawer,
    onRefresh: () => {
      refreshInstances();
      refreshAccounts();
      refreshTasks();
    },
  });

  bindGlobalLauncherKeymap({
    onSelectSectionByIndex: (idx) => {
      const target = navOrder[idx];
      if (target) selectSection(target);
    },
  });
  installPointerModalitySync();

  if (isAndroidHost && isMobileAvailable) {
    const stopBack = BackHandler.on("press", () => {
      if (handleSystemBack()) {
        return true;
      }
      const activeSub = subpageHeader();
      if (activeSub) {
        activeSub.onBack();
        return true;
      }
      if (onboardingMode() === null && activeSection() !== "home") {
        selectSection("home");
        return true;
      }
      return false;
    });
    cleanup(() => stopBack());
  }

  const activeAccount = (): AccountDto | null => {
    const list = accounts();
    return list.find((a) => a.isActive) ?? list[0] ?? null;
  };

  const handleDeployInstance = (id: string, openDrawer = true) => {
    void LauncherInstances.deploy(id, true)
      .then(() => {
        refreshInstances();
        refreshTasks();
        if (openDrawer) {
          taskDrawerOpen.set(true);
        }
      })
      .catch(() => {
        refreshInstances();
        refreshTasks();
      });
  };

  const handleCancelDeployInstance = (id: string) => {
    try {
      LauncherInstances.cancelDeploy(id);
    } catch {
      // Fallback: if task already finished or detached, remove unready record cleanly.
    }
    refreshTasks();
    refreshInstances();
  };

  const handleLaunchInstance = async (id: string): Promise<LaunchResultDto> => {
    userStoppedIds.delete(id);
    try {
      const launched = await LauncherInstances.launch(id);
      refreshInstances();
      refreshAccounts();

      const currentSettings = settings();
      if (currentSettings.openLogOnLaunch) {
        openInstanceDetailSection(id, "logs");
      }

      if (!isAndroidHost && hostWindow && !platformInfo.isGamescopeSession) {
        if (currentSettings.afterLaunchAction === "minimize") {
          hostWindow.minimize();
          pendingWindowRestore = "minimize";
        } else if (currentSettings.afterLaunchAction === "hide_until_exit") {
          hostWindow.hide();
          pendingWindowRestore = "hide_until_exit";
        }
      }
      return launched;
    } catch (err) {
      refreshInstances();
      throw err;
    }
  };

  const handleStopInstance = (id: string): boolean => {
    userStoppedIds.add(id);
    try {
      const stopped = LauncherInstances.stop(id);
      refreshInstances();
      return stopped;
    } catch {
      refreshInstances();
      return false;
    }
  };

  const handleSelectAccount = (id: string) => {
    accounts.set(LauncherAccounts.setActive(id));
    refreshBackdrop(selectedInstanceId());
  };

  const handleLogoutAccount = (id: string) => {
    accounts.set(LauncherAccounts.logout(id));
    refreshBackdrop(selectedInstanceId());
  };

  const openAccountsDrawer = () => {
    refreshAccounts();
    accountsDrawerOpen.set(true);
  };

  const openMicrosoftLogin = (forLaunchPrompt = false) => {
    accountsDrawerOpen.set(false);
    microsoftLoginLaunchPrompt.set(forLaunchPrompt);
    microsoftLoginOpen.set(true);
  };

  const handleCreateQuickInstance = (name: string, gameVersion: string) => {
    const created = LauncherInstances.createJava({
      name,
      gameVersion,
      loaderKind: "vanilla",
    });
    commitInstances(LauncherInstances.list());
    selectedInstanceId.set(created.id);
    if (!isEphemeralSession) {
      handleDeployInstance(created.id, true);
    }
  };

  const handleCreateCustomInstance = (
    draft: CreateInstanceDraft,
    autoDeploy = true,
    openDrawer = true,
  ) => {
    const created = LauncherInstances.createJava({
      name: draft.name,
      folderName: draft.folderName,
      gameVersion: draft.gameVersion,
      loaderKind: draft.loaderKind,
      loaderVersion: draft.loaderVersion,
    });
    commitInstances(LauncherInstances.list());
    selectedInstanceId.set(created.id);
    if (!isEphemeralSession && autoDeploy) {
      handleDeployInstance(created.id, openDrawer);
    }
  };

  const handleOnboardingFinished = (payload: OnboardingFinishPayload) => {
    onboardingMode.set(null);
    onboardingManualRestart.set(false);
    subpageHeader.set(null);
    if (payload.createDraft) {
      // Do not force-open TaskDrawer; BottomTaskBar shows live deployment cleanly on HomePage.
      handleCreateCustomInstance(
        payload.createDraft,
        payload.shouldAutoDeploy,
        false,
      );
    }
    activeSection.set(payload.landingSection);
    if (payload.toastTitle) {
      globalToastTitle.set(payload.toastTitle);
      globalToastDesc.set(payload.toastDescription ?? "");
      globalToastOpen.set(true);
    }
  };

  const handleDeclineLegalExit = () => {
    if (!isAndroidHost && hostWindow) {
      hostWindow.close();
    }
  };

  const handleUpdateInstance = (input: UpdateInstanceInputDto): InstanceDto => {
    const updated = LauncherInstances.updateJava(input);
    commitInstances(LauncherInstances.list());
    return updated;
  };

  const handleDeleteInstance = (id: string) => {
    LauncherInstances.remove(id);
    const updated = LauncherInstances.list();
    commitInstances(updated);
    if (selectedInstanceId() === id) {
      selectedInstanceId.set(updated.length > 0 ? updated[0].id : null);
    }
  };

  const handleUiScale = (scale: number) => {
    commitSettings(LauncherSettings.setUiScale(scale));
  };

  const handleDefaultMemoryMaxMb = (memoryMaxMb: number) => {
    commitSettings(LauncherSettings.setDefaultMemoryMaxMb(memoryMaxMb));
  };

  const handleBuildReport = () => LauncherDiagnostics.buildReport();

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
    const scheme = mode === "system" ? colorScheme() : mode === "light" ? "light" : "dark";
    return `${scheme}|${s.highContrast ? "high" : "normal"}|${s.uiScale || 1}|${s.reducedMotion ? "1" : "0"}`;
  });

  // Remounts ThemeProvider cleanly ONLY when core OreTheme signals change (scheme, contrast,
  // uiScale, reducedMotion); changing UI font, home visuals, or any other setting updates
  // reactively in-place with zero remounts.
  const renderThemedApp = () => {
    const [scheme, contrast, uiScaleRaw, reducedRaw] = themeScopeKey().split("|");
    const uiScale = Number.parseFloat(uiScaleRaw) || 1;
    const reducedMotion = reducedRaw === "1";

    return (
      <ThemeProvider
        colorScheme={scheme}
        contrast={contrast}
        uiScale={uiScale}
        reducedMotion={reducedMotion}
        fontFamily={resolvedFontFamily()}
      >
        {onboardingMode() !== null ? (
          <OnboardingFlow
            mode={onboardingMode() ?? "full"}
            isManualRestart={onboardingManualRestart()}
            platformInfo={platformInfo}
            settings={settings}
            accounts={accounts}
            backdropState={backdropState}
            metrics={metrics}
            effectiveLocale={effectiveLocale}
            alwaysShowInputLegend={() => settings().inputLegendMode === "always"}
            onSettingsChange={commitSettings}
            onBackdropChange={commitBackdropState}
            onRefreshAccounts={refreshAccounts}
            onFinished={handleOnboardingFinished}
            onDeclineExit={handleDeclineLegalExit}
          />
        ) : (
        <AppShell
          activeSection={activeSection}
          onSelectSection={selectSection}
          subpageHeader={subpageHeader}
          metrics={metrics}
          isGamescopeSession={platformInfo.isGamescopeSession}
          alwaysShowInputLegend={() => settings().inputLegendMode === "always"}
          backdropState={backdropState}
          reducedMotion={() => settings().reducedMotion}
          isGameRunning={() => instances().some((i) => i.status === "running")}
          taskSummary={taskSummary}
          taskDrawerOpen={taskDrawerOpen}
          onOpenTaskDrawer={openTaskDrawer}
        >
      {activeSection() === "home" ? (
        wardrobeOpen() ? (
          <WardrobePage
            activeAccount={activeAccount}
            metrics={metrics}
            reducedMotion={() => settings().reducedMotion}
            onBack={() => {
              wardrobeOpen.set(false);
              subpageHeader.set(null);
            }}
            onOpenAccounts={() => openMicrosoftLogin(false)}
            onAccountsChanged={refreshAccounts}
            onSubpageHeaderChange={(cfg) => subpageHeader.set(cfg)}
          />
        ) : (
          <HomePage
            instances={instances}
            selectedInstanceId={selectedInstanceId}
            activeAccount={activeAccount}
            settings={settings}
            metrics={metrics}
            isSteamDeck={platformInfo.isSteamDeck}
            onSelectInstance={(id) => selectedInstanceId.set(id)}
            onCreateInstance={handleCreateQuickInstance}
            onDeleteInstance={handleDeleteInstance}
            onDeployInstance={(id) => handleDeployInstance(id, true)}
            onLaunchInstance={handleLaunchInstance}
            onStopInstance={handleStopInstance}
            onRequireLogin={() => openMicrosoftLogin(true)}
            onOpenTaskDrawer={openTaskDrawer}
            onOpenAccounts={() => openAccountsDrawer()}
            onOpenWardrobe={() => wardrobeOpen.set(true)}
            onOpenInstanceDetail={(id) => openInstanceDetailSection(id, "overview")}
            onOpenCreateInstance={openCreateInstanceFlow}
          />
        )
      ) : null}

      {activeSection() === "instances" ? (
        <View
          class={
            isDesktopAvailable
              ? "flex-1 flex-col px-4 pt-3 w-full min-h-0"
              : subpageHeader()?.flushEdgeToEdge
                ? "flex-1 flex-col w-full min-h-0"
                : "flex-1 flex-col px-2 pt-1.5 w-full min-h-0"
          }
        >
          <InstancesManagePage
            instances={instances}
            selectedInstanceId={selectedInstanceId}
            activeAccount={activeAccount}
            settings={settings}
            onSettingsChange={commitSettings}
            onBackdropChange={commitBackdropState}
            effectiveLocale={effectiveLocale}
            tasks={managedTasks}
            requestedDetailTarget={() => requestedDetailTarget()}
            onConsumeDetailTarget={() => requestedDetailTarget.set(null)}
            requestedCreateSeq={() => requestedCreateSeq()}
            onConsumeCreateRequest={() => requestedCreateSeq.set(0)}
            onSelect={(id) => {
              selectedInstanceId.set(id);
              subpageHeader.set(null);
              activeSection.set("home");
            }}
            onPinHomeDefault={(id) => {
              selectedInstanceId.set(id);
            }}
            onCreate={handleCreateCustomInstance}
            onUpdate={handleUpdateInstance}
            onDelete={handleDeleteInstance}
            onDeploy={(id) => handleDeployInstance(id, true)}
            onCancelDeploy={handleCancelDeployInstance}
            onLaunch={handleLaunchInstance}
            onStop={handleStopInstance}
            onRequireLogin={() => openMicrosoftLogin(true)}
            onRefreshInstances={refreshInstances}
            onOpenTaskDrawer={openTaskDrawer}
            onDownloadStarted={() => {
              refreshTasks();
            }}
            onSubpageHeaderChange={(cfg) => subpageHeader.set(cfg)}
          />
        </View>
      ) : null}

      {activeSection() === "downloads" ? (
        <View
          class={
            isDesktopAvailable
              ? "flex-1 flex-col px-4 pt-3 w-full min-h-0"
              : "flex-1 flex-col w-full min-h-0"
          }
        >
          <DownloadsPage
            instances={instances}
            uiScale={() => settings().uiScale || 1}
            locale={effectiveLocale}
            initialCategory={downloadsInitialCategory()}
            onSubpageHeaderChange={(cfg) => subpageHeader.set(cfg)}
            onDownloadStarted={() => {
              refreshTasks();
            }}
            onOpenTaskDrawer={openTaskDrawer}
            onNavigateInstances={() => {
              subpageHeader.set(null);
              activeSection.set("instances");
            }}
          />
        </View>
      ) : null}

      {activeSection() === "settings" ? (
        <View
          class={
            isDesktopAvailable
              ? "flex-1 flex-col px-4 pt-3 pb-4 w-full min-h-0"
              : "flex-1 flex-col w-full min-h-0"
          }
        >
          <SettingsPage
            platformInfo={platformInfo}
            settings={settings}
            accounts={accounts}
            selectedInstanceId={selectedInstanceId}
            peekBackdropState={peekBackdropState}
            initialSection={settingsInitialSection()}
            section={settingsInitialSection}
            onSelectSection={(sec) => settingsInitialSection.set(sec)}
            onSettingsChange={commitSettings}
            onBackdropChange={commitBackdropState}
            onChangeUiScale={handleUiScale}
            onChangeDefaultMemoryMaxMb={handleDefaultMemoryMaxMb}
            onBuildDiagnostics={handleBuildReport}
            onOpenLogin={() => openMicrosoftLogin(false)}
            onSelectAccount={handleSelectAccount}
            onLogoutAccount={handleLogoutAccount}
            onRestartOnboarding={() => {
              subpageHeader.set(null);
              onboardingManualRestart.set(true);
              onboardingMode.set("full");
            }}
          />
        </View>
      ) : null}

      <AccountsDrawer
        open={() => accountsDrawerOpen()}
        onClose={() => {
          accountsDrawerOpen.set(false);
        }}
        accounts={accounts}
        onRequestLogin={() => openMicrosoftLogin(false)}
        onSelectAccount={handleSelectAccount}
      />

      <MicrosoftLoginDialog
        open={() => microsoftLoginOpen()}
        msaClientConfigured={platformInfo.msaClientConfigured}
        reducedMotion={() => settings().reducedMotion}
        launchPrompt={() => microsoftLoginLaunchPrompt()}
        onClose={() => {
          microsoftLoginOpen.set(false);
          microsoftLoginLaunchPrompt.set(false);
        }}
        onSucceeded={() => {
          refreshAccounts();
        }}
      />

      <TaskDrawer
        open={() => taskDrawerOpen()}
        onClose={() => taskDrawerOpen.set(false)}
        tasks={managedTasks}
        onRefreshTasks={refreshTasks}
        settings={settings}
        showGamepadHints={() => metrics().showInputLegend}
        onOpenNetworkSettings={() => {
          subpageHeader.set(null);
          settingsInitialSection.set("network");
          activeSection.set("settings");
        }}
      />

      <CrashDiagnosticsDialog
        payload={() => crashDialogPayload()}
        onClose={() => crashDialogPayload.set(null)}
        onOpenInstanceLogs={(instanceId) =>
          openInstanceDetailSection(instanceId, "logs")
        }
      />

      <View
        style={{
          position: "absolute",
          right:
            (resolveChromeInsets(metrics().compactHeight, platformInfo.isGamescopeSession).isDesktop
              ? 0
              : resolveChromeInsets(metrics().compactHeight, platformInfo.isGamescopeSession).right) +
            16,
          bottom:
            resolveChromeInsets(metrics().compactHeight, platformInfo.isGamescopeSession).bottom +
            16,
          width: Math.min(
            420,
            Math.max(240, safeViewportSize(metrics().compactHeight, platformInfo.isGamescopeSession).width - 32),
          ),
          pointerEvents: globalToastOpen() ? "auto" : "none",
        }}
      >
        <Toast
          open={globalToastOpen()}
          tone="success"
          title={globalToastTitle()}
          description={globalToastDesc()}
          dismissible={true}
          onDismiss={() => globalToastOpen.set(false)}
        />
      </View>
        </AppShell>
        )}
      </ThemeProvider>
    );
  };

  return (
    <View style={{ flex: 1, width: "100%", height: "100%", flexDirection: "column" }}>
      {renderThemedApp()}
    </View>
  );
}

mount(() => (
  <Window
    id="main"
    title="OreLauncher"
    size={{ width: 1280, height: 800 }}
    minSize={{ width: 1280, height: 800 }}
    titleBar={{ style: "hidden", height: TITLE_BAR_HEIGHT_DESKTOP }}
  >
    <App />
  </Window>
));
