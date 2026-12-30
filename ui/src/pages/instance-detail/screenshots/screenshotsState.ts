import { signal } from "nsh";
import {
  screenshotsBridge,
  type BackdropStateDto,
  type InstanceDto,
  type InstanceScreenshotDto,
} from "../../../bridge";
import { t } from "../../../i18n";

export type ScreenshotFilterTab = "all" | "today" | "week" | "month";
export type ScreenshotSortMode = "newest" | "oldest" | "largest";

export const SCREENSHOT_SORT_OPTIONS: readonly {
  mode: ScreenshotSortMode;
  readonly label: string;
}[] = [
  {
    mode: "newest",
    get label() {
      return t("instanceDetail.screenshots.sort_newest");
    },
  },
  {
    mode: "oldest",
    get label() {
      return t("instanceDetail.screenshots.sort_oldest");
    },
  },
  {
    mode: "largest",
    get label() {
      return t("instanceDetail.screenshots.sort_largest");
    },
  },
];

export function screenshotSortToLabel(mode: ScreenshotSortMode): string {
  return (
    SCREENSHOT_SORT_OPTIONS.find((item) => item.mode === mode)?.label ??
    t("instanceDetail.screenshots.sort_newest")
  );
}

export function labelToScreenshotSort(label: string): ScreenshotSortMode {
  return (
    SCREENSHOT_SORT_OPTIONS.find((item) => item.label === label)?.mode ??
    "newest"
  );
}

export function formatScreenshotFileSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(kb >= 100 ? 0 : 1)} KB`;
  const mb = kb / 1024;
  return `${mb.toFixed(mb >= 100 ? 0 : 2)} MB`;
}

export function formatScreenshotDateTime(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) {
    return t("instanceDetail.screenshots.unknown_time");
  }
  const d = new Date(ms);
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const ss = String(d.getSeconds()).padStart(2, "0");
  return `${y}-${m}-${day} ${hh}:${mm}:${ss}`;
}

export function formatRelativeCaptureTime(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) {
    return t("instanceDetail.screenshots.unknown_time");
  }
  const d = new Date(ms);
  const now = new Date();
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const timeStr = `${hh}:${mm}`;
  const sameDay =
    d.getFullYear() === now.getFullYear() &&
    d.getMonth() === now.getMonth() &&
    d.getDate() === now.getDate();
  if (sameDay) {
    return t("instanceDetail.screenshots.today_time", { time: timeStr });
  }

  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  const isYesterday =
    d.getFullYear() === yesterday.getFullYear() &&
    d.getMonth() === yesterday.getMonth() &&
    d.getDate() === yesterday.getDate();
  if (isYesterday) {
    return t("instanceDetail.screenshots.yesterday_time", { time: timeStr });
  }

  const month = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  if (d.getFullYear() === now.getFullYear()) {
    return `${month}-${day} ${hh}:${mm}`;
  }
  return `${d.getFullYear()}-${month}-${day}`;
}

export function formatResolutionLabel(width: number, height: number): string {
  if (width <= 0 || height <= 0) return "";
  return `${width}×${height}`;
}

function startOfLocalDayMs(now: Date): number {
  return new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
}

function startOfLocalMonthMs(now: Date): number {
  return new Date(now.getFullYear(), now.getMonth(), 1).getTime();
}

function matchesTimeTab(ms: number, tab: ScreenshotFilterTab, now: Date): boolean {
  if (tab === "all") return true;
  if (!Number.isFinite(ms) || ms <= 0) return false;
  if (tab === "today") {
    return ms >= startOfLocalDayMs(now);
  }
  if (tab === "week") {
    const sevenDaysAgo = startOfLocalDayMs(now) - 6 * 86_400_000;
    return ms >= sevenDaysAgo;
  }
  return ms >= startOfLocalMonthMs(now);
}

/**
 * Isolated reactive state store for Instance Detail -> `截图管理` (pure filesystem-backed).
 */
export function createScreenshotsStore(
  instance: () => InstanceDto,
  onNotify?: (
    tone: "info" | "success" | "warning" | "danger",
    title: string,
    desc?: string,
  ) => void,
  onBackdropChange?: (next: BackdropStateDto) => void,
) {
  const screenshots = signal<InstanceScreenshotDto[]>([]);
  const loading = signal(false);
  const searchQuery = signal("");
  const filterTab = signal<ScreenshotFilterTab>("all");
  const sortMode = signal<ScreenshotSortMode>("newest");

  const selectionMode = signal(false);
  const selectedFiles = signal<string[]>([]);
  const activeFileName = signal<string | null>(null);
  const pendingDeleteFiles = signal<string[]>([]);
  const deleting = signal(false);
  const exporting = signal(false);
  const copying = signal(false);
  const settingWallpaper = signal(false);

  let loadSeq = 0;

  const refresh = async (): Promise<void> => {
    const seq = ++loadSeq;
    const instId = instance().id;
    loading.set(true);
    try {
      const items = await screenshotsBridge.list(instId);
      if (seq !== loadSeq) return;
      screenshots.set(items);
      const validNames = new Set(items.map((item) => item.fileName));
      const curSelected = selectedFiles();
      if (curSelected.length > 0) {
        selectedFiles.set(curSelected.filter((name) => validNames.has(name)));
      }
      const active = activeFileName();
      if (active !== null && !validNames.has(active)) {
        activeFileName.set(null);
      }
    } catch (err) {
      if (seq !== loadSeq) return;
      onNotify?.(
        "danger",
        t("instanceDetail.screenshots.read_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      if (seq === loadSeq) {
        loading.set(false);
      }
    }
  };

  void refresh();

  const counts = () => {
    const all = screenshots();
    const now = new Date();
    let today = 0;
    let week = 0;
    let month = 0;
    for (const item of all) {
      if (matchesTimeTab(item.capturedAtMs, "today", now)) today += 1;
      if (matchesTimeTab(item.capturedAtMs, "week", now)) week += 1;
      if (matchesTimeTab(item.capturedAtMs, "month", now)) month += 1;
    }
    return { all: all.length, today, week, month };
  };

  const filteredScreenshots = (): InstanceScreenshotDto[] => {
    const tab = filterTab();
    const q = searchQuery().trim().toLowerCase();
    const mode = sortMode();
    const now = new Date();

    const filtered = screenshots().filter((item) => {
      if (!matchesTimeTab(item.capturedAtMs, tab, now)) return false;
      if (q.length === 0) return true;
      const dateStr = formatScreenshotDateTime(item.capturedAtMs).toLowerCase();
      return (
        item.fileName.toLowerCase().includes(q) ||
        item.displayName.toLowerCase().includes(q) ||
        dateStr.includes(q)
      );
    });

    filtered.sort((a, b) => {
      if (mode === "oldest") {
        const diff = a.capturedAtMs - b.capturedAtMs;
        return diff !== 0 ? diff : a.fileName.localeCompare(b.fileName);
      }
      if (mode === "largest") {
        const diff = b.sizeBytes - a.sizeBytes;
        return diff !== 0 ? diff : b.capturedAtMs - a.capturedAtMs;
      }
      const diff = b.capturedAtMs - a.capturedAtMs;
      return diff !== 0 ? diff : b.fileName.localeCompare(a.fileName);
    });

    return filtered;
  };

  const activeScreenshot = (): InstanceScreenshotDto | null => {
    const name = activeFileName();
    if (!name) return null;
    return screenshots().find((item) => item.fileName === name) ?? null;
  };

  const activeIndexInVisible = (): number => {
    const name = activeFileName();
    if (!name) return -1;
    return filteredScreenshots().findIndex((item) => item.fileName === name);
  };

  const resetFilters = () => {
    searchQuery.set("");
    filterTab.set("all");
  };

  const isSelected = (fileName: string): boolean =>
    selectedFiles().includes(fileName);

  const toggleSelectionMode = () => {
    const next = !selectionMode();
    selectionMode.set(next);
    if (!next) {
      selectedFiles.set([]);
    }
  };

  const toggleSelected = (fileName: string) => {
    const cur = selectedFiles();
    if (cur.includes(fileName)) {
      selectedFiles.set(cur.filter((name) => name !== fileName));
    } else {
      selectedFiles.set([...cur, fileName]);
    }
  };

  const toggleSelectAllVisible = () => {
    const visible = filteredScreenshots().map((item) => item.fileName);
    if (visible.length === 0) return;
    const curSet = new Set(selectedFiles());
    const allChosen = visible.every((name) => curSet.has(name));
    if (allChosen) {
      selectedFiles.set(selectedFiles().filter((name) => !visible.includes(name)));
    } else {
      const merged = new Set([...selectedFiles(), ...visible]);
      selectedFiles.set(Array.from(merged));
    }
  };

  const openLightbox = (fileName: string) => {
    activeFileName.set(fileName);
  };

  const closeLightbox = () => {
    activeFileName.set(null);
  };

  const stepLightbox = (delta: -1 | 1) => {
    const list = filteredScreenshots();
    if (list.length <= 1) return;
    const curIdx = activeIndexInVisible();
    if (curIdx < 0) {
      activeFileName.set(list[0]!.fileName);
      return;
    }
    const nextIdx = (curIdx + delta + list.length) % list.length;
    activeFileName.set(list[nextIdx]!.fileName);
  };

  const openScreenshotsDir = async () => {
    try {
      const dir = await screenshotsBridge.openDir(instance().id);
      onNotify?.("info", t("instanceDetail.screenshots.dir_opened"), dir);
    } catch (err) {
      onNotify?.(
        "danger",
        t("instanceDetail.screenshots.dir_open_failed"),
        err instanceof Error ? err.message : String(err),
      );
    }
  };

  const revealScreenshot = async (fileName: string) => {
    try {
      const path = await screenshotsBridge.revealFile(instance().id, fileName);
      onNotify?.("info", t("instanceDetail.screenshots.revealed"), path);
    } catch (err) {
      onNotify?.(
        "danger",
        t("instanceDetail.screenshots.reveal_failed"),
        err instanceof Error ? err.message : String(err),
      );
    }
  };

  const copyScreenshot = async (shot: InstanceScreenshotDto) => {
    if (copying()) return;
    copying.set(true);
    try {
      await screenshotsBridge.copyToClipboard(instance().id, shot.fileName);
      onNotify?.("success", t("instanceDetail.screenshots.copied"), shot.fileName);
    } catch (err) {
      onNotify?.(
        "danger",
        t("instanceDetail.screenshots.copy_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      copying.set(false);
    }
  };

  const exportScreenshots = async (fileNames: readonly string[]) => {
    if (exporting() || fileNames.length === 0) return;
    exporting.set(true);
    try {
      const res = await screenshotsBridge.exportToDesktop(
        instance().id,
        [...fileNames],
      );
      onNotify?.(
        "success",
        res.exportedCount === 1
          ? t("instanceDetail.screenshots.exported_one")
          : t("instanceDetail.screenshots.exported_many", {
              count: res.exportedCount,
            }),
        res.targetDir,
      );
    } catch (err) {
      onNotify?.(
        "danger",
        t("instanceDetail.screenshots.export_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      exporting.set(false);
    }
  };

  const setAsWallpaper = async (shot: InstanceScreenshotDto) => {
    if (settingWallpaper()) return;
    settingWallpaper.set(true);
    try {
      const updatedBackdrop = await screenshotsBridge.setAsWallpaper(
        instance().id,
        shot.fileName,
        instance().id,
      );
      onBackdropChange?.(updatedBackdrop);
      onNotify?.(
        "success",
        t("instanceDetail.screenshots.wallpaper_set_title"),
        t("instanceDetail.screenshots.wallpaper_set_desc", {
          fileName: shot.fileName,
        }),
      );
    } catch (err) {
      onNotify?.(
        "danger",
        t("instanceDetail.screenshots.wallpaper_set_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      settingWallpaper.set(false);
    }
  };

  const requestDelete = (fileNames: readonly string[]) => {
    if (fileNames.length === 0) return;
    pendingDeleteFiles.set([...fileNames]);
  };

  const confirmDelete = async () => {
    const targets = pendingDeleteFiles();
    if (targets.length === 0 || deleting()) return;
    deleting.set(true);
    try {
      const visibleBefore = filteredScreenshots();
      const activeBefore = activeFileName();
      const activeIdxBefore =
        activeBefore !== null
          ? visibleBefore.findIndex((item) => item.fileName === activeBefore)
          : -1;

      const res = await screenshotsBridge.deleteMany(instance().id, targets);
      const removed = new Set(res.deletedFiles);
      screenshots.set(
        screenshots().filter((item) => !removed.has(item.fileName)),
      );
      selectedFiles.set(
        selectedFiles().filter((name) => !removed.has(name)),
      );
      pendingDeleteFiles.set([]);

      if (activeBefore !== null && removed.has(activeBefore)) {
        const remaining = filteredScreenshots();
        if (remaining.length === 0) {
          activeFileName.set(null);
        } else {
          const nextIdx = Math.min(
            Math.max(0, activeIdxBefore),
            remaining.length - 1,
          );
          activeFileName.set(remaining[nextIdx]!.fileName);
        }
      }

      if (screenshots().length === 0 && selectionMode()) {
        selectionMode.set(false);
      }

      onNotify?.(
        "info",
        res.deletedCount === 1
          ? t("instanceDetail.screenshots.deleted_one")
          : t("instanceDetail.screenshots.deleted_many", {
              count: res.deletedCount,
            }),
        targets.length === 1 ? targets[0] : "",
      );
    } catch (err) {
      onNotify?.(
        "danger",
        t("instanceDetail.screenshots.delete_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      deleting.set(false);
    }
  };

  return {
    instance,
    screenshots,
    loading,
    searchQuery,
    filterTab,
    sortMode,
    selectionMode,
    selectedFiles,
    activeFileName,
    activeScreenshot,
    activeIndexInVisible,
    pendingDeleteFiles,
    deleting,
    exporting,
    copying,
    settingWallpaper,
    counts,
    filteredScreenshots,
    refresh,
    resetFilters,
    isSelected,
    toggleSelectionMode,
    toggleSelected,
    toggleSelectAllVisible,
    openLightbox,
    closeLightbox,
    stepLightbox,
    openScreenshotsDir,
    revealScreenshot,
    copyScreenshot,
    exportScreenshots,
    setAsWallpaper,
    requestDelete,
    confirmDelete,
  };
}

export type ScreenshotsStore = ReturnType<typeof createScreenshotsStore>;
