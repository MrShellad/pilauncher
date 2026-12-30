import { signal } from "nsh";
import {
  instancesBridge,
  type InstanceDto,
  type LaunchResultDto,
  type PlatformSummaryDto,
  type SettingsDto,
} from "../bridge";
import type { CrashDiagnosticsPayload } from "../components/CrashDiagnosticsDialog";
import type { InstanceDetailSection } from "../pages/InstanceDetailPage";

export interface HostWindowController {
  minimize: () => void;
  hide: () => void;
  show: () => void;
  restore: () => void;
  focus: () => void;
  close: () => void;
  set: (opts: unknown) => void;
}

export interface LaunchStore {
  crashDialogPayload: ReturnType<typeof signal<CrashDiagnosticsPayload | null>>;
  restoreHostWindow: () => void;
  handleExitedRunningInstances: (
    exitedFromRunning: readonly InstanceDto[],
    allInstances: readonly InstanceDto[],
  ) => void;
  handleLaunchInstance: (id: string) => Promise<LaunchResultDto>;
  handleStopInstance: (id: string) => boolean;
}

export interface LaunchStoreDeps {
  hostWindow: HostWindowController | null;
  isAndroidHost: boolean;
  platformInfo: PlatformSummaryDto;
  getSettings: () => SettingsDto;
  refreshInstances: () => void;
  refreshAccounts: () => void;
  openInstanceDetailSection: (instanceId: string, section: InstanceDetailSection) => void;
}

export function createLaunchStore(deps: LaunchStoreDeps): LaunchStore {
  const crashDialogPayload = signal<CrashDiagnosticsPayload | null>(null);
  const userStoppedIds = new Set<string>();
  let pendingWindowRestore: "minimize" | "hide_until_exit" | null = null;

  const restoreHostWindow = () => {
    if (!deps.hostWindow || deps.isAndroidHost) return;
    if (pendingWindowRestore === "hide_until_exit") {
      deps.hostWindow.show();
      deps.hostWindow.focus();
      pendingWindowRestore = null;
    } else if (pendingWindowRestore === "minimize") {
      deps.hostWindow.restore();
      deps.hostWindow.focus();
      pendingWindowRestore = null;
    }
  };

  const handleExitedRunningInstances = (
    exitedFromRunning: readonly InstanceDto[],
    allInstances: readonly InstanceDto[],
  ) => {
    if (exitedFromRunning.length === 0) return;

    const anyStillRunning = allInstances.some((inst) => inst.status === "running");
    if (!anyStillRunning && pendingWindowRestore === "hide_until_exit") {
      restoreHostWindow();
    }

    for (const exited of exitedFromRunning) {
      const wasUserStopped = userStoppedIds.delete(exited.id);
      if (wasUserStopped || !deps.getSettings().openCrashReportOnCrash) {
        continue;
      }
      try {
        const runtime = instancesBridge.runtimeState(exited.id, 12);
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
            crashSummaryI18n:
              (
                runtime as typeof runtime & {
                  lastCrashI18n?: CrashDiagnosticsPayload["crashSummaryI18n"];
                }
              ).lastCrashI18n ?? null,
            recentLogs: runtime.logs,
          });
          break;
        }
      } catch {
        // Ignore transient runtime state read error during instance cleanup.
      }
    }
  };

  const handleLaunchInstance = async (id: string): Promise<LaunchResultDto> => {
    userStoppedIds.delete(id);
    try {
      const launched = await instancesBridge.launch(id);
      deps.refreshInstances();
      deps.refreshAccounts();

      const currentSettings = deps.getSettings();
      if (currentSettings.openLogOnLaunch) {
        deps.openInstanceDetailSection(id, "logs");
      }

      if (
        !deps.isAndroidHost &&
        deps.hostWindow &&
        !deps.platformInfo.isGamescopeSession
      ) {
        if (currentSettings.afterLaunchAction === "minimize") {
          deps.hostWindow.minimize();
          pendingWindowRestore = "minimize";
        } else if (currentSettings.afterLaunchAction === "hide_until_exit") {
          deps.hostWindow.hide();
          pendingWindowRestore = "hide_until_exit";
        }
      }
      return launched;
    } catch (err) {
      deps.refreshInstances();
      throw err;
    }
  };

  const handleStopInstance = (id: string): boolean => {
    userStoppedIds.add(id);
    try {
      const stopped = instancesBridge.stop(id);
      deps.refreshInstances();
      return stopped;
    } catch {
      deps.refreshInstances();
      return false;
    }
  };

  return {
    crashDialogPayload,
    restoreHostWindow,
    handleExitedRunningInstances,
    handleLaunchInstance,
    handleStopInstance,
  };
}
