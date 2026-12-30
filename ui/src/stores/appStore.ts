import { cleanup, effect, signal } from "nsh";
import { BackHandler, isAvailable as isMobileAvailable } from "nsh/mobile";
import {
  appBridge,
  callBridgeSafe,
  diagnosticsBridge,
  inputBridge,
  settingsBridge,
  storageBridge,
  type InstanceDto,
  type PlatformSummaryDto,
} from "../bridge";
import { CURRENT_LEGAL_VERSION } from "../data/legalDocuments";
import {
  type GlyphStyle,
  type NavActionName,
  bindGlobalLauncherKeymap,
  dispatchNavAction,
  handleSystemBack,
  installPointerModalitySync,
  recordGamepadActivity,
  setGlobalNavHandlers,
} from "../focus";
import type { NavSection, SubpageHeaderConfig } from "../layout/AppShell";
import { TITLE_BAR_HEIGHT_DESKTOP } from "../layout/windowChrome";
import type { MarketContentKind } from "../pages/downloads/marketplaceData";
import type {
  OnboardingFinishPayload,
  OnboardingMode,
} from "../pages/onboarding/onboardingState";
import type { SettingsSectionId } from "../pages/settings/settingsState";
import { createAccountsStore } from "./accountsStore";
import { createBackdropStore } from "./backdropStore";
import { createInstancesStore } from "./instancesStore";
import { createLaunchStore, type HostWindowController } from "./launchStore";
import { createSettingsStore } from "./settingsStore";
import { createTasksStore } from "./tasksStore";
import { isMobileHostOs, triggerHapticSelection } from "../utils/haptics";

export function createLauncherAppStore(hostWindow: HostWindowController | null) {
  const platformInfo: PlatformSummaryDto = appBridge.platformSummary();
  const isAndroidHost = platformInfo.os.toLowerCase() === "android";
  const isEphemeralSession = callBridgeSafe(
    () => storageBridge.summary().isEphemeral,
    false,
  );

  const settingsStore = createSettingsStore(platformInfo);

  const activeSection = signal<NavSection>(
    settingsStore.initialSettings.defaultStartPage === "instances" ? "instances" : "home",
  );
  const settingsInitialSection = signal<SettingsSectionId>("general");
  const downloadsInitialCategory = signal<MarketContentKind>("mod");
  const subpageHeader = signal<SubpageHeaderConfig | null>(null);
  const wardrobeOpen = signal(false);

  const globalToastOpen = signal(false);
  const globalToastTitle = signal("");
  const globalToastDesc = signal("");

  // Late-bound callbacks break circular wiring cleanly between cohesive domain stores.
  let refreshBackdropRef = (_instId?: string | null) => {};
  let refreshTasksRef = () => {};
  let openTaskDrawerSilentRef = () => {};
  let handleExitedRunningRef = (
    _exited: readonly InstanceDto[],
    _all: readonly InstanceDto[],
  ) => {};

  const accountsStore = createAccountsStore(() => refreshBackdropRef());

  const instancesStore = createInstancesStore({
    isEphemeralSession,
    setActiveSection: (sec) => activeSection.set(sec),
    refreshBackdrop: (instId) => refreshBackdropRef(instId),
    refreshTasks: () => refreshTasksRef(),
    openTaskDrawerSilent: () => openTaskDrawerSilentRef(),
    onExitedRunningInstances: (exited, all) => handleExitedRunningRef(exited, all),
  });

  const backdropStore = createBackdropStore({
    isMobile: isMobileHostOs(),
    initialSelectedInstanceId: instancesStore.initialSelectedInstanceId,
    initialBackdropMode: settingsStore.initialSettings.backdropMode,
    selectedInstanceId: () => instancesStore.selectedInstanceId(),
    activeSection: () => activeSection(),
    subpageHeader: () => subpageHeader(),
    instances: () => instancesStore.instances(),
    settings: () => settingsStore.settings(),
  });
  refreshBackdropRef = backdropStore.refreshBackdrop;

  const launchStore = createLaunchStore({
    hostWindow,
    isAndroidHost,
    platformInfo,
    getSettings: () => settingsStore.settings(),
    refreshInstances: instancesStore.refreshInstances,
    refreshAccounts: accountsStore.refreshAccounts,
    openInstanceDetailSection: instancesStore.openInstanceDetailSection,
  });
  handleExitedRunningRef = launchStore.handleExitedRunningInstances;

  const resolveInitialOnboardingMode = (): OnboardingMode | null => {
    if (platformInfo.forceOnboarding) {
      return "full";
    }
    if (isEphemeralSession) {
      return null;
    }
    let resolvedSettings = settingsStore.initialSettings;
    const hasExistingData =
      instancesStore.initialInstances.length > 0 ||
      accountsStore.initialAccounts.length > 0;
    if (!resolvedSettings.onboardingCompleted && !hasExistingData) {
      return "full";
    }
    if (!resolvedSettings.onboardingCompleted && hasExistingData) {
      // Existing Alpha user upgrading: skip full wizard silently; still enforce legal gate if unsigned.
      try {
        resolvedSettings = settingsBridge.updateGeneral({
          onboardingCompleted: true,
        });
        settingsStore.settings.set(resolvedSettings);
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

  const tasksStore = createTasksStore({
    getInstances: () => instancesStore.instances(),
    refreshInstances: instancesStore.refreshInstances,
    isOnboardingActive: () => onboardingMode() !== null,
  });
  refreshTasksRef = tasksStore.refreshTasks;
  openTaskDrawerSilentRef = () => tasksStore.taskDrawerOpen.set(true);
  tasksStore.startTaskPolling();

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

  // Throttled native gamepad bridge pump (~30Hz) with automatic suspension while any
  // Minecraft instance is running so launcher input never collides with the game.
  let lastInputSuspended = false;
  const gamepadPollTimer = setInterval(() => {
    const anyGameRunning = instancesStore.instances().some((i) => i.status === "running");
    const shouldSuspend = anyGameRunning || !settingsStore.settings().enableGamepad;
    if (shouldSuspend !== lastInputSuspended) {
      lastInputSuspended = shouldSuspend;
      try {
        inputBridge.setSuspended(shouldSuspend);
      } catch {
        // Ignore transient bridge errors.
      }
    }
    if (shouldSuspend) return;

    try {
      const snap = inputBridge.pollState();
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

  const navOrder: readonly NavSection[] = ["home", "instances", "downloads", "settings"];

  const selectSection = (sec: NavSection) => {
    if (onboardingMode() !== null) return;
    if (activeSection() !== sec) {
      triggerHapticSelection();
    }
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
    onToggleTaskDrawer: tasksStore.toggleTaskDrawer,
    onRefresh: () => {
      instancesStore.refreshInstances();
      accountsStore.refreshAccounts();
      tasksStore.refreshTasks();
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

  const handleOnboardingFinished = (payload: OnboardingFinishPayload) => {
    onboardingMode.set(null);
    onboardingManualRestart.set(false);
    subpageHeader.set(null);
    if (payload.createDraft) {
      // Do not force-open TaskDrawer; BottomTaskBar shows live deployment cleanly on HomePage.
      instancesStore.handleCreateCustomInstance(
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

  const handleBuildReport = () => diagnosticsBridge.buildReport();

  return {
    platformInfo,
    isAndroidHost,
    activeSection,
    settingsInitialSection,
    downloadsInitialCategory,
    subpageHeader,
    wardrobeOpen,
    onboardingMode,
    onboardingManualRestart,
    globalToastOpen,
    globalToastTitle,
    globalToastDesc,
    selectSection,
    handleOnboardingFinished,
    handleDeclineLegalExit,
    handleBuildReport,
    settingsStore,
    backdropStore,
    accountsStore,
    tasksStore,
    instancesStore,
    launchStore,
  };
}
