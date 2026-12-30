import { signal } from "nsh";
import {
  javaBridge,
  settingsBridge,
  type AndroidRendererDto,
  type HostMemoryBudgetDto,
  type JavaRuntimeDto,
  type SettingsDto,
  type UpdateGameDefaultsInputDto,
} from "../../../bridge";
import { t } from "../../../i18n";
import { readHostMemoryBudget } from "../../../utils/memoryBudget";
import {
  formatErrorMessage,
  parseJavaMajorOption,
  parseJavaProviderKey,
  type JavaMajorSlot,
  type SettingsSliceContext,
} from "./types";

export function createGameSettingsSlice(ctx: SettingsSliceContext) {
  const {
    init,
    initialSettings: s,
    showToast,
    javaPickerMajor,
    javaPickerSource,
  } = ctx;

  // 4. Java Runtime (real backend-wired state)
  const downloadJavaVersion = signal("Java 21 (LTS)");
  const downloadJavaProvider = signal(
    ctx.isAndroid ? "Android OpenJDK (ARM64)" : "Adoptium (Temurin)",
  );
  const javaPath8 = signal(s.javaPath8 ?? "");
  const javaPath17 = signal(s.javaPath17 ?? "");
  const javaPath21 = signal(s.javaPath21 ?? "");
  const javaPath25 = signal(s.javaPath25 ?? "");

  let initialJavas: JavaRuntimeDto[] = [];
  try {
    initialJavas = javaBridge.list();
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
      const updated = javaBridge.setMajorPath(major, trimmed.length > 0 ? trimmed : null);
      init.onSettingsChange?.(updated);
    } catch (err) {
      showToast(
        t("settings.state.java_save_path_failed", { major }),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const refreshCachedJavas = () => {
    try {
      detectedJavas.set(javaBridge.list());
    } catch {
      // Keep last known list if cache read fails.
    }
  };

  const scanJavaRuntimes = async () => {
    if (isScanningJava()) return;
    isScanningJava.set(true);
    try {
      const found = await javaBridge.scan();
      detectedJavas.set(found);
      const sysCount = found.filter((r) => !r.isManaged).length;
      const managedCount = found.filter((r) => r.isManaged).length;
      showToast(
        t("settings.state.java_scan_title"),
        t("settings.state.java_scan_desc", {
          total: found.length,
          system: sysCount,
          managed: managedCount,
        }),
        found.length > 0 ? "success" : "info",
      );
    } catch (err) {
      showToast(
        t("settings.state.java_scan_failed"),
        formatErrorMessage(err),
        "danger",
        4500,
      );
    } finally {
      isScanningJava.set(false);
    }
  };

  const autoMatchJavaRuntimes = async () => {
    if (isScanningJava()) return;
    isScanningJava.set(true);
    try {
      const result = await javaBridge.autoMatch();
      detectedJavas.set(result.runtimes);
      applySettingsJavaSlots(result.settings);
      if (result.matchedMajors.length > 0) {
        const matchedText = result.matchedMajors
          .map((m) => `Java ${m}`)
          .join(t("settings.state.java_automatch_sep"));
        showToast(
          t("settings.state.java_automatch_title"),
          t("settings.state.java_automatch_filled", {
            majors: matchedText,
            total: result.runtimes.length,
          }),
          "success",
          3500,
        );
      } else {
        showToast(
          t("settings.state.java_automatch_title"),
          t("settings.state.java_automatch_none", {
            total: result.runtimes.length,
          }),
          "info",
          3500,
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.java_automatch_failed"),
        formatErrorMessage(err),
        "danger",
        4500,
      );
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
        t("settings.state.java_slot_matched_title", { major }),
        `${best.vendor} ${best.fullVersion} · ${best.arch}`,
        "success",
      );
    } else {
      commitJavaSlotPath(major, "");
      showToast(
        `Java ${major}`,
        t("settings.state.java_slot_not_found_desc"),
        "info",
      );
    }
  };

  const testJavaSlot = async (major: JavaMajorSlot) => {
    if (testingJavaMajor() !== null) return;
    testingJavaMajor.set(major);
    try {
      const explicit = getJavaSlotPath(major).trim();
      const result = await javaBridge.inspectSlot(major, explicit.length > 0 ? explicit : null);
      refreshCachedJavas();
      if (explicit.length === 0 && result.majorMatches) {
        commitJavaSlotPath(major, result.runtime.path);
      }
      if (result.majorMatches) {
        showToast(
          t("settings.state.java_test_passed_title", {
            major: result.runtime.majorVersion,
          }),
          `${result.runtime.vendor} ${result.runtime.fullVersion} · ${result.runtime.arch}`,
          "success",
          3500,
        );
      } else {
        showToast(
          t("settings.state.java_test_mismatch_title", {
            detected: result.runtime.majorVersion,
          }),
          t("settings.state.java_test_mismatch_desc", {
            expected: result.expectedMajor,
            vendor: result.runtime.vendor,
            version: result.runtime.fullVersion,
          }),
          "warning",
          4500,
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.java_test_failed_title", { major }),
        formatErrorMessage(err),
        "danger",
        4500,
      );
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
      t("settings.state.java_downloading_title", { major }),
      t("settings.state.java_downloading_desc", {
        provider: providerLabel,
        arch: init.platformInfo.arch,
      }),
      "info",
      4000,
    );
    try {
      const rt = await javaBridge.downloadManaged(major, providerKey);
      refreshCachedJavas();
      if (autoBindOnComplete) {
        commitJavaSlotPath(major, rt.path);
      }
      showToast(
        t("settings.state.java_downloaded_title", { major: rt.majorVersion }),
        `${rt.vendor} ${rt.fullVersion} · ${rt.arch}`,
        "success",
        4000,
      );
    } catch (err) {
      showToast(
        t("settings.state.java_download_failed_title", { major }),
        formatErrorMessage(err),
        "danger",
        5000,
      );
    } finally {
      isDownloadingJava.set(false);
    }
  };

  const browseLocalJavaForSlot = async (major: JavaMajorSlot): Promise<boolean> => {
    try {
      const picked = await javaBridge.pickBinaryFile();
      if (!picked || picked.trim().length === 0) {
        return false;
      }
      const res = await javaBridge.inspectSlot(major, picked);
      refreshCachedJavas();
      commitJavaSlotPath(major, res.runtime.path);
      if (res.majorMatches) {
        showToast(
          t("settings.state.java_bound_title", {
            major: res.runtime.majorVersion,
          }),
          `${res.runtime.vendor} ${res.runtime.fullVersion} · ${res.runtime.arch}`,
          "success",
        );
      } else {
        showToast(
          t("settings.state.java_bound_mismatch_title", {
            detected: res.runtime.majorVersion,
          }),
          t("settings.state.java_bound_mismatch_desc", {
            expected: major,
            version: res.runtime.fullVersion,
          }),
          "warning",
          4500,
        );
      }
      return true;
    } catch (err) {
      showToast(
        t("settings.state.java_pick_failed_title", { major }),
        formatErrorMessage(err),
        "danger",
        4500,
      );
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
  const androidRendererId = signal(s.androidRendererId || "mobileglues");
  const androidRenderers = signal<AndroidRendererDto[]>([
    {
      id: "mobileglues",
      displayName: "MobileGlues (GLES 3.2)",
      isBuiltin: true,
      minGlesMajor: 3,
      notes: "Recommended for Minecraft 1.17–1.21+",
    },
    {
      id: "gl4es",
      displayName: "GL4ES (Legacy OpenGL)",
      isBuiltin: true,
      minGlesMajor: 2,
      notes: "Compatibility fallback for Minecraft 1.7.10–1.16.5",
    },
  ]);
  if (ctx.isAndroid && typeof settingsBridge.listAndroidRenderers === "function") {
    void settingsBridge
      .listAndroidRenderers()
      .then((list) => {
        if (Array.isArray(list) && list.length > 0) {
          androidRenderers.set(list);
        }
      })
      .catch(() => {
        // Keep built-in defaults if bridge query is unavailable in headless preview.
      });
  }
  const androidResolutionScalePct = signal(s.androidResolutionScalePct || 100);
  const androidResolutionScalePreviewPct = signal<number | null>(null);
  const androidTouchControlMode = signal(s.androidTouchControlMode || "auto");
  const androidGamepadInGameMode = signal(s.androidGamepadInGameMode || "auto");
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
    androidRendererId.set(next.androidRendererId || "mobileglues");
    androidResolutionScalePct.set(next.androidResolutionScalePct || 100);
    androidResolutionScalePreviewPct.set(null);
    androidTouchControlMode.set(next.androidTouchControlMode || "auto");
    androidGamepadInGameMode.set(next.androidGamepadInGameMode || "auto");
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
      const updated = settingsBridge.updateGameDefaults(patch);
      memoryMinMb.set(updated.defaultMemoryMinMb);
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast(
        t("settings.state.save_game_defaults_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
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
      windowDimError.set(t("settings.state.invalid_window_dimensions"));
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

  const setAndroidRendererId = (rendererId: string) => {
    androidRendererId.set(rendererId);
    commitGameDefaults({ androidRendererId: rendererId });
  };

  const setAndroidResolutionScalePreviewPct = (pct: number) => {
    const clamped = Math.max(50, Math.min(100, Math.round(pct)));
    androidResolutionScalePreviewPct.set(clamped);
  };

  const setAndroidResolutionScalePct = (pct: number) => {
    const clamped = Math.max(50, Math.min(100, Math.round(pct)));
    androidResolutionScalePreviewPct.set(null);
    androidResolutionScalePct.set(clamped);
    commitGameDefaults({ androidResolutionScalePct: clamped });
  };

  const setAndroidTouchControlMode = (mode: string) => {
    androidTouchControlMode.set(mode);
    commitGameDefaults({ androidTouchControlMode: mode });
  };

  const setAndroidGamepadInGameMode = (mode: string) => {
    androidGamepadInGameMode.set(mode);
    commitGameDefaults({ androidGamepadInGameMode: mode });
  };

  const resetGameDefaults = () => {
    try {
      const reset = settingsBridge.resetGameDefaults();
      applyGameDefaultsFromSettings(reset);
      showToast(
        t("settings.state.reset_game_defaults_title"),
        t("settings.state.reset_game_defaults_desc"),
        "success",
      );
    } catch (err) {
      showToast(
        t("settings.state.reset_game_defaults_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const applyDefaults = (defaults: SettingsDto) => {
    memoryMaxPreviewMb.set(null);
    memoryMinMb.set(defaults.defaultMemoryMinMb);
    resolutionPreset.set("default");
    gcPreset.set(defaults.defaultGcPreset || "default");
    androidRendererId.set(defaults.androidRendererId || "mobileglues");
    androidResolutionScalePct.set(defaults.androidResolutionScalePct || 100);
    androidResolutionScalePreviewPct.set(null);
    androidTouchControlMode.set(defaults.androidTouchControlMode || "auto");
    androidGamepadInGameMode.set(defaults.androidGamepadInGameMode || "auto");
  };

  return {
    // 4. Java Runtime
    openJavaPicker,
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

    // 5. Game Defaults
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
    androidRendererId,
    androidRenderers,
    androidResolutionScalePct,
    androidResolutionScalePreviewPct,
    androidTouchControlMode,
    androidGamepadInGameMode,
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
    setAndroidRendererId,
    setAndroidResolutionScalePreviewPct,
    setAndroidResolutionScalePct,
    setAndroidTouchControlMode,
    setAndroidGamepadInGameMode,
    resetGameDefaults,

    applyDefaults,
  };
}
