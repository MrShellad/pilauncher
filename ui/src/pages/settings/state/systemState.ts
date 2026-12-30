import { signal } from "nsh";
import {
  diagnosticsBridge,
  settingsBridge,
  type SettingsDto,
  type UpdateDiagnosticsSettingsInputDto,
} from "../../../bridge";
import { t } from "../../../i18n";
import { formatErrorMessage, type SettingsSliceContext } from "./types";

export function createSystemSettingsSlice(ctx: SettingsSliceContext) {
  const {
    init,
    initialSettings: s,
    showToast,
    noticesDialogOpen,
    legalDialogOpen,
  } = ctx;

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
      thirdPartyNoticesText.set(diagnosticsBridge.thirdPartyNotices());
    } catch (err) {
      thirdPartyNoticesText.set(
        t("settings.state.notices_read_failed", { error: formatErrorMessage(err) }),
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
      const updated = settingsBridge.updateDiagnostics(patch);
      logLevel.set(updated.logLevel || "info");
      logRetentionDays.set(String(updated.logRetentionDays || 7));
      developerMode.set(Boolean(updated.developerMode));
      init.onSettingsChange?.(updated);
      return updated;
    } catch (err) {
      showToast(
        t("settings.state.save_diagnostics_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
      return null;
    }
  };

  const setDiagnosticsLogLevel = (next: string) => {
    const updated = commitDiagnostics({ logLevel: next });
    if (updated) {
      showToast(
        t("settings.state.log_level_switched_title"),
        updated.logLevel === "debug"
          ? t("settings.state.log_level_switched_debug")
          : t("settings.state.log_level_switched_info"),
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
        t("settings.state.log_retention_updated_title"),
        t("settings.state.log_retention_updated_desc", {
          days: updated.logRetentionDays,
        }),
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
      showToast(
        t("settings.state.diag_generate_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const copyDiagnosticReport = async () => {
    const content = reportPreview();
    if (!content) return;
    try {
      const ok = await diagnosticsBridge.copyReport(content);
      if (ok) {
        showToast(
          t("settings.state.diag_copied_title"),
          t("settings.state.diag_copied_desc"),
          "success",
        );
      } else {
        showToast(
          t("settings.state.diag_copy_unavailable_title"),
          t("settings.state.diag_copy_unavailable_desc"),
          "warning",
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.diag_copy_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const exportDiagnosticReport = async () => {
    if (isExportingReport()) return;
    isExportingReport.set(true);
    try {
      const result = await diagnosticsBridge.exportReport(null);
      showToast(
        t("settings.state.diag_exported_title"),
        t("settings.state.diag_exported_desc", { fileName: result.fileName }),
        "success",
        4000,
      );
    } catch (err) {
      showToast(
        t("settings.state.diag_export_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isExportingReport.set(false);
    }
  };


  const applyDefaults = (defaults: SettingsDto) => {
    logLevel.set(defaults.logLevel || "info");
    logRetentionDays.set(String(defaults.logRetentionDays || 7));
    developerMode.set(Boolean(defaults.developerMode));
    reportPreview.set("");
  };

  return {
    // 8. Account & Security
    accounts: init.accounts,
    onSelectAccount: init.onSelectAccount,
    onLogoutAccount: init.onLogoutAccount,
    autoRefreshToken,

    // 9. Diagnostics & About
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

    applyDefaults,
  };
}
