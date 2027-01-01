import { cleanup, effect, signal } from "nsh";
import {
  instancesBridge,
  type HostMemoryBudgetDto,
  type InstanceReadinessDto,
  type PlaySessionDto,
  type UpdateJavaInstanceConfigDto,
} from "../../bridge";
import { formatLoaderLabel } from "../../data/gameVersions";
import { t } from "../../i18n";
import { readHostMemoryBudget } from "../../utils/memoryBudget";
import { resolveInstanceCover } from "../../utils/versionCover";
import type { MarketContentKind } from "../downloads/marketplaceData";
import {
  instanceSupportsMods,
  isShaderLoaderMod,
  presetToDimensions,
  resolveResolutionPreset,
  resolveVisibleDetailNavItems,
  type InstanceDetailPageProps,
  type InstanceDetailSection,
  type ResolutionPresetId,
} from "./instanceDetailConfig";
import { createLogsStore, type LogsStore } from "./logs/logsState";
import { createModsStore, type ModsStore } from "./mods/modsState";
import {
  createPacksStore,
  type ContentPackKind,
  type PacksStore,
} from "./packs/packsState";
import {
  createScreenshotsStore,
  type ScreenshotsStore,
} from "./screenshots/screenshotsState";

export type IntegrityCheckPhase = "idle" | "checking" | "done" | "error";

export {
  DETAIL_NAV_GROUPS,
  DETAIL_NAV_ITEMS,
  deployStatusText,
  formatMemoryMb,
  formatPlayTime,
  resolveResolutionPreset,
  type InstanceDetailNavGroupId,
  type InstanceDetailNavItem,
  type InstanceDetailPageProps,
  type InstanceDetailSection,
  type ResolutionPresetId,
} from "./instanceDetailConfig";

/**
 * Isolated reactive UI store for `InstanceDetailPage`.
 *
 * Persistence pattern: Inspired by Modrinth App
 * (`apps/app-frontend/src/pages/instance/components/settings-modal/`, GPL-3.0-only) —
 * every setting writes atomically to SQLite immediately on change with no manual Save button.
 */
export function createInstanceDetailStore(props: InstanceDetailPageProps) {
  const initial = props.instance();
  const initialSettings = props.settings();

  const initialModded = instanceSupportsMods(initial);
  const sanitizeInitialSection = (
    sec: InstanceDetailSection | undefined,
  ): InstanceDetailSection => {
    if (!sec) return "overview";
    if (!initialModded && (sec === "mods" || sec === "shaderpacks")) {
      return "overview";
    }
    return sec;
  };
  const activeSection = signal<InstanceDetailSection>(
    sanitizeInitialSection(props.initialSection),
  );
  let lastAppliedSectionSeq = -1;
  effect(() => {
    const req = props.requestedSection?.();
    if (!req || req.seq === lastAppliedSectionSeq) return;
    lastAppliedSectionSeq = req.seq;
    const target = req.section;
    if (
      !instanceSupportsMods(props.instance()) &&
      (target === "mods" || target === "shaderpacks")
    ) {
      activeSection.set("overview");
      return;
    }
    activeSection.set(target);
  });
  const addingContentKind = signal<MarketContentKind | null>(null);
  const draftName = signal(initial.name);
  const nameError = signal<string | null>(null);
  const confirmDelete = signal(false);

  const initialJava = initial.javaConfig;
  const hostMemory = signal<HostMemoryBudgetDto>(readHostMemoryBudget());
  const useGlobalMemory = signal(initialJava?.memoryMaxMb == null);
  const customMemoryMb = signal(initialJava?.memoryMaxMb ?? initialSettings.defaultMemoryMaxMb);

  const initialExtraJvmArgs = initialJava?.extraJvmArgs ?? "";
  const initialJavaFollowsGlobal =
    initialJava?.javaOverridePath == null &&
    initialExtraJvmArgs.trim().length === 0 &&
    initialJava?.wrapperCommand == null;
  const useGlobalJavaEnv = signal(initialJavaFollowsGlobal);
  const javaPath = signal(initialJava?.javaOverridePath ?? initialSettings.defaultJavaPath ?? "");
  const extraJvmArgs = signal(
    initialExtraJvmArgs.trim().length > 0
      ? initialExtraJvmArgs
      : initialSettings.defaultJvmArgs,
  );
  const wrapperCommand = signal(
    initialJava?.wrapperCommand ?? initialSettings.defaultWrapperCommand ?? "",
  );

  const initialWindowFollowsGlobal =
    initialJava?.fullscreen == null &&
    initialJava?.windowWidth == null &&
    initialJava?.windowHeight == null;
  const initialW = initialJava?.windowWidth ?? initialSettings.defaultWindowWidth ?? 0;
  const initialH = initialJava?.windowHeight ?? initialSettings.defaultWindowHeight ?? 0;
  const useGlobalWindow = signal(initialWindowFollowsGlobal);
  const fullscreen = signal(initialJava?.fullscreen ?? initialSettings.defaultFullscreen);
  const windowWidth = signal(initialW);
  const windowHeight = signal(initialH);
  const resolutionPreset = signal<ResolutionPresetId>(
    resolveResolutionPreset(initialW, initialH),
  );
  const customWidthText = signal(initialW > 0 ? String(initialW) : "1280");
  const customHeightText = signal(initialH > 0 ? String(initialH) : "720");
  const windowDimError = signal<string | null>(null);
  const envError = signal<string | null>(null);

  const contentNotice = signal<string | null>(null);
  const readiness = signal<InstanceReadinessDto | null>(null);
  const integrityDialogOpen = signal(false);
  const integrityPhase = signal<IntegrityCheckPhase>("idle");
  const integrityActiveStep = signal(0);
  const integrityError = signal<string | null>(null);
  const launching = signal(false);
  const deployFeedback = signal<string | null>(null);

  let integritySeq = 0;
  let integrityStepTimer: ReturnType<typeof setInterval> | null = null;
  let cachedLogsStore: LogsStore | null = null;
  let cachedModsStore: ModsStore | null = null;
  let cachedResourcePacksStore: PacksStore | null = null;
  let cachedShaderPacksStore: PacksStore | null = null;
  let cachedScreenshotsStore: ScreenshotsStore | null = null;
  let downloadedInAddFlow = false;

  const launchToastOpen = signal(false);
  const launchToastTone = signal<"info" | "success" | "warning" | "danger">("info");
  const launchToastTitle = signal("");
  const launchToastDesc = signal("");
  let toastSeq = 0;
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  const dismissLaunchToast = () => {
    toastSeq += 1;
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    launchToastOpen.set(false);
  };

  cleanup(() => {
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
  });

  const showLaunchToast = (
    tone: "info" | "success" | "warning" | "danger",
    title: string,
    desc = "",
    autoDismissMs?: number,
  ) => {
    const seq = ++toastSeq;
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    launchToastTone.set(tone);
    launchToastTitle.set(title);
    launchToastDesc.set(desc);
    launchToastOpen.set(true);
    const timeoutMs = autoDismissMs ?? (tone === "danger" ? 6000 : 4000);
    if (timeoutMs > 0) {
      toastTimer = setTimeout(() => {
        if (toastSeq === seq) {
          launchToastOpen.set(false);
          toastTimer = null;
        }
      }, timeoutMs);
    }
  };

  const getLogsStore = (): LogsStore => {
    if (cachedLogsStore === null) {
      cachedLogsStore = createLogsStore(() => props.instance().id, showLaunchToast);
    }
    return cachedLogsStore;
  };

  const getModsStore = (): ModsStore => {
    if (cachedModsStore === null) {
      cachedModsStore = createModsStore(props.instance, showLaunchToast);
    }
    return cachedModsStore;
  };

  const getPacksStore = (kind: ContentPackKind): PacksStore => {
    if (kind === "resourcepack") {
      if (cachedResourcePacksStore === null) {
        cachedResourcePacksStore = createPacksStore(
          props.instance,
          "resourcepack",
          showLaunchToast,
        );
      }
      return cachedResourcePacksStore;
    }
    if (cachedShaderPacksStore === null) {
      cachedShaderPacksStore = createPacksStore(
        props.instance,
        "shader",
        showLaunchToast,
      );
    }
    return cachedShaderPacksStore;
  };

  const getScreenshotsStore = (): ScreenshotsStore => {
    if (cachedScreenshotsStore === null) {
      cachedScreenshotsStore = createScreenshotsStore(
        props.instance,
        showLaunchToast,
        props.onBackdropChange,
      );
    }
    return cachedScreenshotsStore;
  };

  // For modded Java instances, kick off a single cached scan of `mods/` and `shaderpacks/`
  // on entry so the sidebar immediately reflects real shader engine / shaderpack availability
  // without refetching on tab switches.
  if (initialModded) {
    getModsStore();
    getPacksStore("shader");
  }

  const supportsMods = () => instanceSupportsMods(props.instance());
  const hasEnabledShaderMod = () => {
    if (!supportsMods() || cachedModsStore === null) return false;
    return cachedModsStore.mods().some(isShaderLoaderMod);
  };
  const supportsShaders = () => {
    if (!supportsMods()) return false;
    if (hasEnabledShaderMod()) return true;
    return cachedShaderPacksStore !== null && cachedShaderPacksStore.packs().length > 0;
  };
  const isProbingShaderSupport = () =>
    supportsMods() &&
    ((cachedModsStore?.loading() ?? false) ||
      (cachedShaderPacksStore?.loading() ?? false));
  const visibleNavItems = () =>
    resolveVisibleDetailNavItems(props.instance(), supportsShaders());
  const effectiveSection = (): InstanceDetailSection => {
    const cur = activeSection();
    if (cur === "mods" && !supportsMods()) return "overview";
    if (cur === "shaderpacks" && !supportsShaders() && !isProbingShaderSupport()) {
      return "overview";
    }
    return cur;
  };
  const clearIntegrityTimer = () => {
    if (integrityStepTimer !== null) {
      clearInterval(integrityStepTimer);
      integrityStepTimer = null;
    }
  };
  cleanup(() => clearIntegrityTimer());

  const safeFetchPlaySessions = (id: string): PlaySessionDto[] => {
    try {
      return instancesBridge.playSessions(id, 365);
    } catch {
      return [];
    }
  };
  const playSessions = signal<PlaySessionDto[]>(safeFetchPlaySessions(initial.id));
  const refreshPlaySessions = () => {
    playSessions.set(safeFetchPlaySessions(props.instance().id));
  };

  const syncHeader = (title: string) => {
    const inst = props.instance();
    const selected = props.isSelectedForHome();
    props.onHeaderChange({
      title,
      backLabel: t("instances.list.back_to_list"),
      onBack: props.onBack,
      steps: null,
      action: {
        label: selected
          ? t("instances.list.header_launch_from_home")
          : t("instances.list.header_pin_home"),
        accent: true,
        onPress: () => props.onSelectForHome(inst.id),
      },
    });
  };

  const syncAddContentHeader = (kind: MarketContentKind) => {
    const inst = props.instance();
    const labelMap: Record<MarketContentKind, { title: string; back: string }> = {
      mod: {
        title: t("instanceDetail.add_content.mod_title", { name: inst.name }),
        back: t("instanceDetail.add_content.mod_back"),
      },
      resourcepack: {
        title: t("instanceDetail.add_content.resourcepack_title", { name: inst.name }),
        back: t("instanceDetail.add_content.resourcepack_back"),
      },
      shader: {
        title: t("instanceDetail.add_content.shader_title", { name: inst.name }),
        back: t("instanceDetail.add_content.shader_back"),
      },
      modpack: {
        title: t("instanceDetail.add_content.modpack_title", { name: inst.name }),
        back: t("instanceDetail.add_content.modpack_back"),
      },
    };
    const meta = labelMap[kind];
    props.onHeaderChange({
      title: meta.title,
      backLabel: meta.back,
      onBack: closeAddContent,
      steps: null,
      action: null,
      flushEdgeToEdge: true,
    });
  };

  const openAddContent = (kind: MarketContentKind) => {
    downloadedInAddFlow = false;
    addingContentKind.set(kind);
    syncAddContentHeader(kind);
  };

  const notifyAddFlowDownloadStarted = () => {
    downloadedInAddFlow = true;
    props.onDownloadStarted?.();
  };

  const closeAddContent = () => {
    const kind = addingContentKind();
    addingContentKind.set(null);
    syncHeader(props.instance().name);
    // Only re-scan the tab if the user actually downloaded something while in Add Content.
    if (downloadedInAddFlow && kind !== null) {
      downloadedInAddFlow = false;
      if (kind === "mod" && cachedModsStore !== null) {
        void cachedModsStore.refresh();
      } else if (kind === "resourcepack" && cachedResourcePacksStore !== null) {
        void cachedResourcePacksStore.refresh();
      } else if (kind === "shader" && cachedShaderPacksStore !== null) {
        void cachedShaderPacksStore.refresh();
      }
    }
  };

  const switchSection = (section: InstanceDetailSection) => {
    activeSection.set(section);
    confirmDelete.set(false);
    contentNotice.set(null);
    if (section === "overview") {
      refreshPlaySessions();
    } else if (section === "environment") {
      hostMemory.set(readHostMemoryBudget());
    }
  };

  const commitEnvPatch = (patch: UpdateJavaInstanceConfigDto) => {
    try {
      props.onUpdate({ id: props.instance().id, javaConfig: patch });
      envError.set(null);
    } catch (err) {
      envError.set(err instanceof Error ? err.message : String(err));
    }
  };

  const setWindowResolutionPreset = (rawPreset: string) => {
    const preset = rawPreset as ResolutionPresetId;
    resolutionPreset.set(preset);
    windowDimError.set(null);
    const dims = presetToDimensions(preset);
    if (dims !== null) {
      const [w, h] = dims;
      windowWidth.set(w);
      windowHeight.set(h);
      if (w > 0 && h > 0) {
        customWidthText.set(String(w));
        customHeightText.set(String(h));
      }
      commitEnvPatch({ useGlobalWindow: false, windowWidth: w, windowHeight: h });
      return;
    }
    const parsedW = Number.parseInt(customWidthText().trim(), 10);
    const parsedH = Number.parseInt(customHeightText().trim(), 10);
    if (
      Number.isFinite(parsedW) &&
      Number.isFinite(parsedH) &&
      parsedW >= 320 &&
      parsedW <= 7680 &&
      parsedH >= 240 &&
      parsedH <= 4320
    ) {
      windowWidth.set(parsedW);
      windowHeight.set(parsedH);
      commitEnvPatch({
        useGlobalWindow: false,
        windowWidth: parsedW,
        windowHeight: parsedH,
      });
    }
  };

  const setWindowCustomResolution = (widthStr: string, heightStr: string) => {
    customWidthText.set(widthStr);
    customHeightText.set(heightStr);
    const w = Number.parseInt(widthStr.trim(), 10);
    const h = Number.parseInt(heightStr.trim(), 10);
    if (
      !Number.isFinite(w) ||
      !Number.isFinite(h) ||
      w < 320 ||
      w > 7680 ||
      h < 240 ||
      h > 4320
    ) {
      windowDimError.set(t("instanceDetail.state.invalid_resolution"));
      return;
    }
    windowDimError.set(null);
    windowWidth.set(w);
    windowHeight.set(h);
    commitEnvPatch({ useGlobalWindow: false, windowWidth: w, windowHeight: h });
  };

  const handleNameChange = (value: string) => {
    draftName.set(value);
    const trimmed = value.trim();
    if (trimmed.length === 0) {
      nameError.set(t("createInstance.validation.name_empty"));
      return;
    }
    try {
      const updated = props.onUpdate({ id: props.instance().id, name: trimmed });
      nameError.set(null);
      syncHeader(updated.name);
    } catch (err) {
      nameError.set(err instanceof Error ? err.message : String(err));
    }
  };

  const closeIntegrityCheck = () => {
    integritySeq += 1;
    clearIntegrityTimer();
    integrityDialogOpen.set(false);
  };

  const openIntegrityCheck = () => {
    const inst = props.instance();
    if (inst.status === "installing") {
      props.onOpenTaskDrawer();
      return;
    }
    const seq = ++integritySeq;
    clearIntegrityTimer();
    readiness.set(null);
    integrityError.set(null);
    integrityActiveStep.set(0);
    integrityPhase.set("checking");
    integrityDialogOpen.set(true);

    const totalSteps = inst.edition === "bedrock" ? 4 : 5;
    let resolvedReport: InstanceReadinessDto | null = null;
    let resolvedErr: string | null = null;
    let completedSweep = false;

    const finalizeIfReady = () => {
      if (seq !== integritySeq || !completedSweep) return;
      if (resolvedErr !== null) {
        integrityError.set(resolvedErr);
        integrityPhase.set("error");
      } else if (resolvedReport !== null) {
        readiness.set(resolvedReport);
        props.onRefreshInstances();
        integrityPhase.set("done");
      }
    };

    integrityStepTimer = setInterval(() => {
      if (seq !== integritySeq) {
        clearIntegrityTimer();
        return;
      }
      const nextStep = integrityActiveStep() + 1;
      if (nextStep >= totalSteps) {
        clearIntegrityTimer();
        completedSweep = true;
        finalizeIfReady();
      } else {
        integrityActiveStep.set(nextStep);
      }
    }, 65);

    void instancesBridge.verify(inst.id)
      .then((rep) => {
        if (seq !== integritySeq) return;
        resolvedReport = rep;
        finalizeIfReady();
      })
      .catch((err) => {
        if (seq !== integritySeq) return;
        resolvedErr = err instanceof Error ? err.message : String(err);
        finalizeIfReady();
      });
  };

  const triggerRepairFromIntegrity = () => {
    const inst = props.instance();
    closeIntegrityCheck();
    props.onDeploy(inst.id);
    showLaunchToast(
      "info",
      inst.status === "draft"
        ? t("instanceDetail.state.repair_deploy_title", { name: inst.name })
        : t("instanceDetail.state.repair_title", { name: inst.name }),
      t("instanceDetail.state.repair_desc", { version: inst.gameVersion }),
    );
  };

  const handleOpenInstanceDir = () => {
    const inst = props.instance();
    void instancesBridge.openDir(inst.id)
      .then((openedPath) => {
        deployFeedback.set(
          t("instanceDetail.state.dir_opened", { path: openedPath }),
        );
      })
      .catch((err) => {
        deployFeedback.set(
          t("instanceDetail.state.dir_open_failed", { error: String(err) }),
        );
      });
  };

  const handleLaunchInstance = () => {
    const inst = props.instance();
    if (inst.status === "installing") {
      props.onOpenTaskDrawer();
      return;
    }
    if (inst.status === "running") {
      props.onStop(inst.id);
      showLaunchToast(
        "warning",
        t("home.toast.stopping_title", { name: inst.name }),
        t("home.toast.stopping_desc"),
      );
      return;
    }
    if (inst.status === "broken") {
      props.onDeploy(inst.id);
      showLaunchToast(
        "info",
        t("instanceDetail.state.repair_title", { name: inst.name }),
        t("instanceDetail.state.repair_desc", { version: inst.gameVersion }),
      );
      return;
    }
    if (inst.status === "draft") {
      props.onDeploy(inst.id);
      showLaunchToast(
        "info",
        t("home.toast.deploying_title", { name: inst.name }),
        t("instanceDetail.state.deploy_desc", {
          version: inst.gameVersion,
          loader: formatLoaderLabel(inst.loaderKind, inst.loaderVersion),
        }),
      );
      return;
    }
    if (props.activeAccount() === null) {
      props.onRequireLogin();
      showLaunchToast(
        "info",
        t("home.toast.login_required_title"),
        t("home.toast.login_required_desc"),
      );
      return;
    }
    if (launching()) return;
    launching.set(true);
    void props
      .onLaunch(inst.id)
      .then((res) => {
        const pidLabel =
          res.pid != null ? t("home.toast.launched_desc_pid", { pid: res.pid }) : "";
        showLaunchToast(
          "success",
          t("home.toast.launched_title", { name: inst.name }),
          t("home.toast.launched_desc", {
            username: res.username,
            java: res.javaVersion,
            pid: pidLabel,
          }),
        );
        refreshPlaySessions();
        activeSection.set("logs");
      })
      .catch((err) => {
        showLaunchToast(
          "danger",
          t("home.toast.launch_failed_title", { name: inst.name }),
          err instanceof Error ? err.message : String(err),
        );
      })
      .finally(() => {
        launching.set(false);
      });
  };

  const currentCover = () => {
    const cover = resolveInstanceCover(
      props.instance().gameVersion,
      props.versionGroups,
      props.artworkUris(),
    );
    props.onEnsureArtwork(cover.groupId);
    return cover;
  };

  return {
    instance: props.instance,
    settings: props.settings,
    onDeploy: props.onDeploy,
    onDelete: props.onDelete,
    onStop: props.onStop,
    onOpenTaskDrawer: props.onOpenTaskDrawer,
    onDownloadStarted: notifyAddFlowDownloadStarted,
    onHeaderChange: props.onHeaderChange,
    activeSection,
    effectiveSection,
    supportsMods,
    hasEnabledShaderMod,
    supportsShaders,
    visibleNavItems,
    playSessions,
    refreshPlaySessions,
    addingContentKind,
    syncAddContentHeader,
    openAddContent,
    closeAddContent,
    getLogsStore,
    getModsStore,
    getPacksStore,
    getScreenshotsStore,
    draftName,
    nameError,
    confirmDelete,
    hostMemory,
    useGlobalMemory,
    customMemoryMb,
    useGlobalJavaEnv,
    javaPath,
    extraJvmArgs,
    wrapperCommand,
    useGlobalWindow,
    fullscreen,
    windowWidth,
    windowHeight,
    resolutionPreset,
    customWidthText,
    customHeightText,
    windowDimError,
    envError,
    contentNotice,
    readiness,
    integrityDialogOpen,
    integrityPhase,
    integrityActiveStep,
    integrityError,
    launching,
    deployFeedback,
    launchToastOpen,
    launchToastTone,
    launchToastTitle,
    launchToastDesc,
    dismissLaunchToast,
    showLaunchToast,
    switchSection,
    commitEnvPatch,
    setWindowResolutionPreset,
    setWindowCustomResolution,
    handleNameChange,
    openIntegrityCheck,
    closeIntegrityCheck,
    triggerRepairFromIntegrity,
    handleOpenInstanceDir,
    handleLaunchInstance,
    currentCover,
  };
}

export type InstanceDetailStore = ReturnType<typeof createInstanceDetailStore>;
