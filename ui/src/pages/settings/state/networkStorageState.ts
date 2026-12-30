import { signal } from "nsh";
import {
  downloadsBridge,
  settingsBridge,
  storageBridge,
  type ConnectivityProbeDto,
  type SettingsDto,
  type StorageStatsDto,
  type StorageSummaryDto,
  type UpdateDownloadSettingsInputDto,
} from "../../../bridge";
import { t } from "../../../i18n";
import {
  formatErrorMessage,
  formatStorageBytes,
  type ConnectivityFilterTab,
  type SettingsSliceContext,
} from "./types";

export function createNetworkStorageSlice(ctx: SettingsSliceContext) {
  const {
    init,
    initialSettings: s,
    isAndroid,
    showToast,
    clearCacheDialogOpen,
  } = ctx;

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
      const updated = settingsBridge.updateDownloadSettings(patch);
      hasProxyPassword.set(Boolean(updated.hasProxyPassword));
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast(
        t("settings.state.save_download_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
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
      showToast(
        t("settings.state.proxy_password_cleared_title"),
        t("settings.state.proxy_password_cleared_desc"),
        "info",
        3000,
      );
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
      const report = await downloadsBridge.probeConnectivity(scope, targetId);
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
        const singleEntry =
          targetId !== null && report.entries.length === 1
            ? (report.entries[0] as (typeof report.entries)[0] & {
                labelI18n?: LocalizedTextLike | null;
                errorI18n?: LocalizedTextLike | null;
              })
            : null;
        const singleLabel = singleEntry
          ? resolveLocalizedText(singleEntry.labelI18n, singleEntry.label)
          : "";
        const singleError = singleEntry
          ? resolveLocalizedText(singleEntry.errorI18n, singleEntry.error)
          : "";
        connectivityReport.set({
          ...prev,
          mirrorMode: report.mirrorMode,
          proxyMode: report.proxyMode,
          testedScope: report.testedScope,
          totalDurationMs: report.totalDurationMs,
          recommendedMirror: report.recommendedMirror ?? prev.recommendedMirror,
          recommendationReason: singleEntry
            ? singleEntry.reachable
              ? t("settings.state.probe_node_reachable", {
                  label: singleLabel,
                  ms: singleEntry.latencyMs,
                })
              : t("settings.state.probe_node_unreachable", {
                  label: singleLabel,
                  error: singleError || t("settings.state.probe_unreachable_fallback"),
                })
            : report.recommendationReason,
          ...(singleEntry
            ? { recommendationReasonI18n: null }
            : {
                recommendationReasonI18n:
                  (
                    report as ConnectivityProbeDto & {
                      recommendationReasonI18n?: LocalizedTextLike | null;
                    }
                  ).recommendationReasonI18n ?? null,
              }),
          entries: merged,
        } as ConnectivityProbeDto);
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
    showToast(
      t("settings.state.mirror_switched_title"),
      t("settings.state.mirror_switched_desc"),
      "success",
      3000,
    );
    void probeDownloadConnectivity("all", null);
  };

  // 7. Storage & Data (real backend-wired stats, data root override, OS folder opening, cache purge)
  let initialStorageSummary: StorageSummaryDto | null = null;
  try {
    initialStorageSummary = storageBridge.summary();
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
      const pending = t("settings.state.storage_pending");
      return {
        loaded: false,
        total: pending,
        instances: pending,
        sharedPools: pending,
        managedJava: pending,
        cache: pending,
        logs: pending,
      };
    }
    const metaSuffix =
      raw.metaCacheEntries > 0
        ? t("settings.state.storage_meta_suffix", { count: raw.metaCacheEntries })
        : "";
    return {
      loaded: true,
      total: formatStorageBytes(raw.totalBytes),
      instances: t("settings.state.storage_instances_value", {
        count: raw.instancesCount,
        size: formatStorageBytes(raw.instancesBytes),
      }),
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
      const fresh = await storageBridge.stats();
      applyStorageStats(fresh);
      if (notify) {
        showToast(
          t("settings.state.storage_stats_title"),
          t("settings.state.storage_stats_desc", {
            total: formatStorageBytes(fresh.totalBytes),
            count: fresh.instancesCount,
            cache: formatStorageBytes(fresh.cacheBytes),
          }),
          "info",
          3000,
        );
      }
    } catch (err) {
      if (notify) {
        showToast(
          t("settings.state.storage_stats_title"),
          t("settings.state.storage_stats_failed", {
            error: formatErrorMessage(err),
          }),
          "danger",
          4000,
        );
      }
    } finally {
      isLoadingStorageStats.set(false);
    }
  };

  const pickDataRoot = async () => {
    if (isChangingDataRoot()) return;
    isChangingDataRoot.set(true);
    try {
      const updated = await storageBridge.pickDataRoot();
      if (!updated) return;
      applyStorageStats(updated);
      if (updated.restartRequired && updated.configuredRoot) {
        showToast(
          t("settings.state.data_root_updated_title"),
          t("settings.state.data_root_updated_restart", {
            path: updated.configuredRoot,
          }),
          "success",
          4500,
        );
      } else {
        showToast(
          t("settings.state.data_root_unchanged_title"),
          t("settings.state.data_root_unchanged_desc"),
          "info",
          3000,
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.data_root_change_failed"),
        formatErrorMessage(err),
        "danger",
        4500,
      );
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
      const updated = await storageBridge.setDataRoot(trimmed.length > 0 ? trimmed : null);
      applyStorageStats(updated);
      if (updated.restartRequired) {
        const target = updated.configuredRoot ?? updated.defaultRoot;
        showToast(
          t("settings.state.data_root_updated_title"),
          t("settings.state.data_root_effective_restart", { path: target }),
          "success",
          4500,
        );
      } else {
        showToast(
          t("settings.state.data_root_kept_current_title"),
          t("settings.state.data_root_kept_current_desc"),
          "info",
          3000,
        );
      }
    } catch (err) {
      dataRootPath.set(configuredDataRootPath() ?? activeDataRootPath());
      showToast(
        t("settings.state.data_root_set_failed"),
        formatErrorMessage(err),
        "danger",
        4500,
      );
    } finally {
      isChangingDataRoot.set(false);
    }
  };

  const resetDataRootToDefault = async () => {
    if (isChangingDataRoot()) return;
    isChangingDataRoot.set(true);
    try {
      const updated = await storageBridge.setDataRoot(null);
      applyStorageStats(updated);
      showToast(
        t("settings.state.data_root_reset_title"),
        updated.restartRequired
          ? t("settings.state.data_root_reset_restart", {
              path: updated.defaultRoot,
            })
          : t("settings.state.data_root_reset_active", {
              path: updated.defaultRoot,
            }),
        "success",
        4000,
      );
    } catch (err) {
      showToast(
        t("settings.state.data_root_reset_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isChangingDataRoot.set(false);
    }
  };

  const copyDataRootPath = async () => {
    const target = dataRootPath();
    try {
      const copied = await storageBridge.copyPath(target);
      showToast(
        copied
          ? t("settings.state.data_root_copied_title")
          : t("settings.state.data_root_path_title"),
        target,
        copied ? "success" : "info",
        3000,
      );
    } catch (err) {
      showToast(
        t("settings.state.copy_path_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const openStorageDir = async (
    kind: "root" | "instances" | "shared_pools" | "logs",
    label: string,
  ) => {
    if (openingStorageDir() !== null) return;
    openingStorageDir.set(kind);
    try {
      const opened = await storageBridge.openDir(kind);
      showToast(t("settings.state.storage_dir_opened", { label }), opened, "info", 3000);
    } catch (err) {
      showToast(
        t("settings.state.storage_dir_open_failed", { label }),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      openingStorageDir.set(null);
    }
  };

  const clearDownloadTempCache = async () => {
    if (isClearingCache()) return;
    isClearingCache.set(true);
    clearCacheDialogOpen.set(false);
    try {
      const result = await storageBridge.clearCache();
      applyStorageStats(result.stats);
      const freedText = formatStorageBytes(result.freedBytes);
      const summary =
        result.freedBytes > 0 || result.clearedMetaEntries > 0
          ? t("settings.state.cache_cleared_summary", {
              freed: freedText,
              files: result.removedFiles,
              meta: result.clearedMetaEntries,
            })
          : t("settings.state.cache_cleared_empty");
      showToast(t("settings.state.cache_cleared_title"), summary, "success", 3500);
    } catch (err) {
      showToast(
        t("settings.state.cache_clear_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isClearingCache.set(false);
    }
  };

  const applyDefaults = (defaults: SettingsDto) => {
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
  };

  return {
    // 6. Download & Network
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

    // 7. Storage & Data
    dataRootPath,
    activeDataRootPath,
    defaultDataRootPath,
    configuredDataRootPath,
    dataRootRestartRequired,
    storageStatsRaw,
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

    applyDefaults,
  };
}
