import { signal } from "nsh";
import {
  instancesBridge,
  storageBridge,
  type InstanceRuntimeStateDto,
  type LogBundleExportDto,
} from "../../../bridge";
import { t } from "../../../i18n";
import {
  formatCapturedLogs,
  formatExportBytes,
  type FormattedLogEntry,
  type LogFilterTab,
} from "./logParser";

export const MAX_LOG_BUFFER_LINES = 2000;
export const DEFAULT_RENDER_WINDOW = 120;
export const RENDER_WINDOW_STEP = 120;

export interface LogSeverityCounts {
  all: number;
  error: number;
  warn: number;
  info: number;
  launcher: number;
}

function runtimeStateFingerprint(snap: InstanceRuntimeStateDto): string {
  const len = snap.logs.length;
  const first = len > 0 ? `${snap.logs[0]!.timestamp}|${snap.logs[0]!.line}` : "";
  const last =
    len > 0 ? `${snap.logs[len - 1]!.timestamp}|${snap.logs[len - 1]!.line}` : "";
  return `${snap.status}|${snap.pid ?? ""}|${len}|${snap.lastExitCode ?? ""}|${snap.lastCrashSummary ?? ""}|${first}|${last}`;
}

function safeFetchRuntimeState(instanceId: string): InstanceRuntimeStateDto {
  try {
    return instancesBridge.runtimeState(instanceId, MAX_LOG_BUFFER_LINES);
  } catch {
    return {
      instanceId,
      status: "ready",
      pid: null,
      logs: [],
      lastExitCode: null,
      lastCrashSummary: null,
    };
  }
}

/**
 * Persistent ring-buffered store for the Instance Logs console:
 * - Decouples live polling from rendering via fingerprint diffing + pauseable pending buffer;
 * - Maintains windowed rendering (`DEFAULT_RENDER_WINDOW`, expandable in `+120` chunks) so
 *   thousands of Minecraft startup lines stay smooth;
 * - Handles Desktop redacted `.zip` log bundle export, clipboard copy, and buffer clearing.
 */
export type LogsToastNotify = (
  tone: "info" | "success" | "warning" | "danger",
  title: string,
  description?: string,
  autoDismissMs?: number,
) => void;

export function createLogsStore(
  instanceId: () => string,
  onNotify?: LogsToastNotify,
) {
  const initial = safeFetchRuntimeState(instanceId());
  const runtimeState = signal<InstanceRuntimeStateDto>(initial);
  const formattedEntries = signal<FormattedLogEntry[]>(
    formatCapturedLogs(initial.logs),
  );
  const filterTab = signal<LogFilterTab>("all");
  const searchQuery = signal("");
  const paused = signal(false);
  const pendingCount = signal(0);
  const renderLimit = signal(DEFAULT_RENDER_WINDOW);
  const exporting = signal(false);
  const exportNotice = signal<{
    tone: "success" | "danger" | "info";
    title: string;
    description: string;
  } | null>(null);

  let lastCommittedFp = runtimeStateFingerprint(initial);
  let lastSeenFp = lastCommittedFp;
  let pendingSnapshot: InstanceRuntimeStateDto | null = null;

  const commitSnapshot = (snap: InstanceRuntimeStateDto, fp: string) => {
    lastCommittedFp = fp;
    lastSeenFp = fp;
    pendingSnapshot = null;
    pendingCount.set(0);
    runtimeState.set(snap);
    formattedEntries.set(formatCapturedLogs(snap.logs));
  };

  const pollLogs = (forceCommit = false) => {
    const snap = safeFetchRuntimeState(instanceId());
    const fp = runtimeStateFingerprint(snap);
    if (!forceCommit && fp === lastSeenFp) {
      return;
    }
    lastSeenFp = fp;

    if (paused() && !forceCommit) {
      pendingSnapshot = snap;
      const diff = Math.max(0, snap.logs.length - runtimeState().logs.length);
      pendingCount.set(diff > 0 ? diff : fp !== lastCommittedFp ? 1 : 0);
      return;
    }

    commitSnapshot(snap, fp);
  };

  const togglePause = () => {
    if (paused()) {
      paused.set(false);
      if (pendingSnapshot !== null) {
        const snap = pendingSnapshot;
        commitSnapshot(snap, runtimeStateFingerprint(snap));
      } else {
        pollLogs(true);
      }
    } else {
      paused.set(true);
      pendingCount.set(0);
    }
  };

  const counts = (): LogSeverityCounts => {
    const list = formattedEntries();
    let error = 0;
    let warn = 0;
    let info = 0;
    let launcher = 0;
    for (const item of list) {
      if (item.level === "error") error += 1;
      else if (item.level === "warn") warn += 1;
      else if (item.level === "launcher") launcher += 1;
      else info += 1;
    }
    return { all: list.length, error, warn, info, launcher };
  };

  const filteredEntries = (): FormattedLogEntry[] => {
    const list = formattedEntries();
    const tab = filterTab();
    const query = searchQuery().trim().toLowerCase();

    return list.filter((item) => {
      if (tab === "error" && item.level !== "error") return false;
      if (tab === "warn" && item.level !== "warn") return false;
      if (tab === "launcher" && item.level !== "launcher") return false;
      if (tab === "info" && item.level !== "info" && item.level !== "debug") {
        return false;
      }
      if (query.length === 0) return true;
      return (
        item.message.toLowerCase().includes(query) ||
        item.thread.toLowerCase().includes(query) ||
        item.time.includes(query)
      );
    });
  };

  const windowedEntries = (): {
    items: FormattedLogEntry[];
    totalMatched: number;
    hiddenEarlier: number;
  } => {
    const matched = filteredEntries();
    const limit = renderLimit();
    if (matched.length <= limit) {
      return {
        items: matched,
        totalMatched: matched.length,
        hiddenEarlier: 0,
      };
    }
    const start = matched.length - limit;
    return {
      items: matched.slice(start),
      totalMatched: matched.length,
      hiddenEarlier: start,
    };
  };

  const loadEarlier = () => {
    renderLimit.set(
      Math.min(MAX_LOG_BUFFER_LINES, renderLimit() + RENDER_WINDOW_STEP),
    );
  };

  const collapseToLatest = () => {
    renderLimit.set(DEFAULT_RENDER_WINDOW);
  };

  const clearLogs = () => {
    try {
      instancesBridge.clearLogs(instanceId());
    } catch {
      // Fall back to clearing local view cleanly.
    }
    paused.set(false);
    renderLimit.set(DEFAULT_RENDER_WINDOW);
    pollLogs(true);
    const msg = {
      tone: "info" as const,
      title: t("instanceDetail.logs.cleared_title"),
      description: t("instanceDetail.logs.cleared_desc"),
    };
    exportNotice.set(msg);
    onNotify?.(msg.tone, msg.title, msg.description);
  };

  const exportBundleToDesktop = async (): Promise<void> => {
    if (exporting()) return;
    exporting.set(true);
    exportNotice.set(null);
    try {
      const res: LogBundleExportDto = await instancesBridge.exportLogBundle(
        instanceId(),
      );
      const okNotice = {
        tone: "success" as const,
        title: t("instanceDetail.logs.exported_title", {
          files: res.includedFiles,
          size: formatExportBytes(res.sizeBytes),
        }),
        description: res.archivePath,
      };
      exportNotice.set(okNotice);
      onNotify?.(okNotice.tone, okNotice.title, okNotice.description, 5000);
    } catch (err) {
      const desc = err instanceof Error ? err.message : String(err);
      exportNotice.set({
        tone: "danger",
        title: t("instanceDetail.logs.export_failed_title"),
        description: desc,
      });
      onNotify?.("danger", t("instanceDetail.logs.export_failed_title"), desc);
    } finally {
      exporting.set(false);
    }
  };

  const copyFilteredLogs = async (): Promise<void> => {
    const { items } = windowedEntries();
    if (items.length === 0) return;
    const text = items.map((e) => e.raw).join("\n");
    try {
      await storageBridge.copyPath(text);
      const copied = {
        tone: "info" as const,
        title: t("instanceDetail.logs.copied_title", { count: items.length }),
        description: t("instanceDetail.logs.copied_desc"),
      };
      exportNotice.set(copied);
      onNotify?.(copied.tone, copied.title, copied.description);
    } catch (err) {
      const desc = err instanceof Error ? err.message : String(err);
      exportNotice.set({
        tone: "danger",
        title: t("instanceDetail.logs.copy_failed_title"),
        description: desc,
      });
      onNotify?.("danger", t("instanceDetail.logs.copy_failed_title"), desc);
    }
  };

  const resetFilters = () => {
    searchQuery.set("");
    filterTab.set("all");
    renderLimit.set(DEFAULT_RENDER_WINDOW);
  };

  return {
    runtimeState,
    formattedEntries,
    filterTab,
    searchQuery,
    paused,
    pendingCount,
    renderLimit,
    exporting,
    exportNotice,
    counts,
    filteredEntries,
    windowedEntries,
    pollLogs,
    togglePause,
    loadEarlier,
    collapseToLatest,
    clearLogs,
    exportBundleToDesktop,
    copyFilteredLogs,
    resetFilters,
  };
}

export type LogsStore = ReturnType<typeof createLogsStore>;
