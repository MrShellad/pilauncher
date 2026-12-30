import { signal } from "nsh";
import {
  modsBridge,
  type InstalledModDto,
  type InstanceDto,
  type ModDependencyDto,
} from "../../../bridge";
import { t } from "../../../i18n";

export type ModFilterTab = "all" | "enabled" | "disabled" | "updates" | "issues";

export interface ModFilterCounts {
  all: number;
  enabled: number;
  disabled: number;
  updates: number;
  issues: number;
}

/** Formats archive byte sizes into concise human-readable strings. */
export function formatModFileSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

/** Maps backend metadata descriptor kinds to concise Chinese/English labels. */
export function metadataKindLabel(kind: string): string {
  switch (kind) {
    case "neoforge":
      return "NeoForge";
    case "forge":
      return "Forge";
    case "fabric":
      return "Fabric";
    case "quilt":
      return "Quilt";
    default:
      return t("instanceDetail.mods.metadata_local_jar");
  }
}

function normalizeMatchKey(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[\s_-]+/g, "");
}

function sortModEntries(list: readonly InstalledModDto[]): InstalledModDto[] {
  const copy = [...list];
  copy.sort((a, b) => {
    if (a.enabled !== b.enabled) return a.enabled ? -1 : 1;
    const nameDiff = a.name.toLowerCase().localeCompare(b.name.toLowerCase());
    return nameDiff !== 0 ? nameDiff : a.fileName.localeCompare(b.fileName);
  });
  return copy;
}

/**
 * Computes missing required platform dependencies for an enabled mod against the set
 * of currently enabled mods in the same instance (matching by platform `projectId` first,
 * then normalized `slug`/`title`).
 */
export function computeMissingDeps(
  mod: InstalledModDto,
  allMods: readonly InstalledModDto[],
): ModDependencyDto[] {
  if (!mod.enabled || mod.requiredDeps.length === 0) {
    return [];
  }
  const activeProjectIds = new Set<string>();
  const activeKeys = new Set<string>();
  for (const item of allMods) {
    if (!item.enabled) continue;
    if (item.projectId && item.projectId.trim().length > 0) {
      activeProjectIds.add(item.projectId.trim().toLowerCase());
    }
    const modKey = normalizeMatchKey(item.modId);
    if (modKey.length > 0) activeKeys.add(modKey);
    const nameKey = normalizeMatchKey(item.name);
    if (nameKey.length > 0) activeKeys.add(nameKey);
  }
  return mod.requiredDeps.filter((dep) => {
    if (activeProjectIds.has(dep.projectId.trim().toLowerCase())) {
      return false;
    }
    if (dep.slug && activeKeys.has(normalizeMatchKey(dep.slug))) {
      return false;
    }
    if (activeKeys.has(normalizeMatchKey(dep.title))) {
      return false;
    }
    return true;
  });
}

/**
 * Isolated reactive store for the `模组管理` tab of `InstanceDetailPage`.
 *
 * Modrinth-inspired state flow:
 * - Cached backend stat scanning (`modsBridge.list`) eliminates repeat JAR hashing;
 * - Optimistic in-place toggling (`toggleMod`) & in-place deletion/import eliminate
 *   full-directory rescans and preserve zero-flicker responsiveness;
 * - Batch Modrinth update detection (`checkUpdates`) + single/bulk update (`updateMod` / `updateAllMods`).
 */
export type ModToastNotify = (
  tone: "info" | "success" | "warning" | "danger",
  title: string,
  description?: string,
) => void;

export function createModsStore(
  instance: () => InstanceDto,
  onNotify?: ModToastNotify,
) {
  const mods = signal<InstalledModDto[]>([]);
  const loading = signal(false);
  const error = signal<string | null>(null);
  const notice = signal<string | null>(null);
  const searchQuery = signal("");
  const filterTab = signal<ModFilterTab>("all");
  const selectedModFile = signal<string | null>(null);
  const pendingDeleteMod = signal<InstalledModDto | null>(null);
  const busyFiles = signal<Record<string, true>>({});
  const updatingFiles = signal<Record<string, true>>({});
  const checkingUpdates = signal(false);
  const updatingAll = signal(false);
  const importing = signal(false);
  const deleting = signal(false);

  let loadSeq = 0;

  const setFileBusy = (fileName: string, busy: boolean) => {
    const next = { ...busyFiles() };
    if (busy) next[fileName] = true;
    else delete next[fileName];
    busyFiles.set(next);
  };

  const setFileUpdating = (fileName: string, updating: boolean) => {
    const next = { ...updatingFiles() };
    if (updating) next[fileName] = true;
    else delete next[fileName];
    updatingFiles.set(next);
  };

  const emitNotice = (
    tone: "info" | "success" | "warning" | "danger",
    title: string,
    description = "",
  ) => {
    if (tone === "danger") {
      error.set(title);
      notice.set(null);
    } else {
      notice.set(title);
      error.set(null);
    }
    onNotify?.(tone, title, description);
  };

  const isFileBusy = (fileName: string): boolean => Boolean(busyFiles()[fileName]);
  const isFileUpdating = (fileName: string): boolean =>
    Boolean(updatingFiles()[fileName]);

  const refresh = async (): Promise<void> => {
    const inst = instance();
    if (inst.loaderKind === "vanilla") {
      mods.set([]);
      loading.set(false);
      return;
    }
    const seq = ++loadSeq;
    loading.set(true);
    error.set(null);
    try {
      const list = await modsBridge.list(inst.id);
      if (seq !== loadSeq) return;
      mods.set(list);
      const currentSelected = selectedModFile();
      if (
        currentSelected !== null &&
        !list.some((m) => m.fileName === currentSelected)
      ) {
        selectedModFile.set(null);
      }
    } catch (err) {
      if (seq !== loadSeq) return;
      error.set(err instanceof Error ? err.message : String(err));
    } finally {
      if (seq === loadSeq) {
        loading.set(false);
      }
    }
  };

  const missingDepsFor = (mod: InstalledModDto): ModDependencyDto[] =>
    computeMissingDeps(mod, mods());

  const counts = (): ModFilterCounts => {
    const list = mods();
    let enabled = 0;
    let disabled = 0;
    let updates = 0;
    let issues = 0;
    for (const item of list) {
      if (item.enabled) {
        enabled += 1;
        if (computeMissingDeps(item, list).length > 0) {
          issues += 1;
        }
      } else {
        disabled += 1;
      }
      if (item.updateVersionId) {
        updates += 1;
      }
    }
    return { all: list.length, enabled, disabled, updates, issues };
  };

  const filteredMods = (): InstalledModDto[] => {
    const list = mods();
    const tab = filterTab();
    const query = searchQuery().trim().toLowerCase();

    return list.filter((item) => {
      if (tab === "enabled" && !item.enabled) return false;
      if (tab === "disabled" && item.enabled) return false;
      if (tab === "updates" && !item.updateVersionId) return false;
      if (tab === "issues" && computeMissingDeps(item, list).length === 0) {
        return false;
      }
      if (query.length === 0) return true;
      const haystack = [
        item.name,
        item.modId,
        item.fileName,
        item.version,
        item.authors.join(" "),
      ]
        .join(" ")
        .toLowerCase();
      return haystack.includes(query);
    });
  };

  const selectedMod = (): InstalledModDto | null => {
    const targetFile = selectedModFile();
    if (!targetFile) return null;
    return mods().find((m) => m.fileName === targetFile) ?? null;
  };

  /**
   * Optimistic in-place enable/disable toggle (zero full-directory rescan):
   * immediately updates the target item in the reactive list and rolls back on failure.
   */
  const toggleMod = async (
    mod: InstalledModDto,
    nextEnabled: boolean,
  ): Promise<void> => {
    const originalFile = mod.fileName;
    if (isFileBusy(originalFile) || isFileUpdating(originalFile)) return;
    const inst = instance();
    const optimisticEntry: InstalledModDto = {
      ...mod,
      enabled: nextEnabled,
    };

    setFileBusy(originalFile, true);
    error.set(null);
    notice.set(null);

    // Apply optimistic state immediately so Switch, filter counts, and Shader tab react in 0ms;
    // the authoritative renamed fileName is supplied by the backend DTO upon completion.
    mods.set(
      sortModEntries(
        mods().map((item) =>
          item.fileName === originalFile ? optimisticEntry : item,
        ),
      ),
    );

    try {
      const authoritative = await modsBridge.setEnabled(
        inst.id,
        originalFile,
        nextEnabled,
      );
      mods.set(
        sortModEntries(
          mods().map((item) =>
            item.fileName === originalFile ? authoritative : item,
          ),
        ),
      );
      if (selectedModFile() === originalFile) {
        selectedModFile.set(authoritative.fileName);
      }
    } catch (err) {
      // Roll back cleanly to prior state on disk or permission error.
      mods.set(
        sortModEntries(
          mods().map((item) =>
            item.fileName === originalFile ? mod : item,
          ),
        ),
      );
      emitNotice("danger", err instanceof Error ? err.message : String(err));
    } finally {
      setFileBusy(originalFile, false);
    }
  };

  const checkUpdates = async (forceRefresh = true): Promise<void> => {
    if (checkingUpdates() || updatingAll()) return;
    const inst = instance();
    if (inst.loaderKind === "vanilla") return;
    checkingUpdates.set(true);
    error.set(null);
    notice.set(null);
    try {
      const res = await modsBridge.checkUpdates(inst.id, forceRefresh);
      mods.set(res.mods);
      if (res.checkedCount === 0) {
        emitNotice("info", t("instanceDetail.mods.check_empty"));
      } else if (res.updatableCount > 0) {
        emitNotice(
          "info",
          t("instanceDetail.mods.check_found_updates", {
            checked: res.checkedCount,
            updatable: res.updatableCount,
          }),
        );
      } else {
        emitNotice(
          "success",
          t("instanceDetail.mods.check_all_latest", {
            checked: res.checkedCount,
          }),
        );
      }
    } catch (err) {
      emitNotice(
        "danger",
        t("instanceDetail.mods.check_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      checkingUpdates.set(false);
    }
  };

  const updateMod = async (mod: InstalledModDto): Promise<void> => {
    const oldFile = mod.fileName;
    if (isFileUpdating(oldFile) || isFileBusy(oldFile) || updatingAll()) return;
    const inst = instance();
    setFileUpdating(oldFile, true);
    error.set(null);
    notice.set(null);
    try {
      const upgraded = await modsBridge.updateMod(inst.id, oldFile);
      mods.set(
        sortModEntries(
          mods().map((item) => (item.fileName === oldFile ? upgraded : item)),
        ),
      );
      if (selectedModFile() === oldFile) {
        selectedModFile.set(upgraded.fileName);
      }
      emitNotice(
        "success",
        t("instanceDetail.mods.updated_one", {
          name: upgraded.name,
          version: upgraded.version,
        }),
      );
    } catch (err) {
      emitNotice(
        "danger",
        t("instanceDetail.mods.update_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      setFileUpdating(oldFile, false);
    }
  };

  const updateAllMods = async (): Promise<void> => {
    if (updatingAll() || checkingUpdates()) return;
    const inst = instance();
    if (inst.loaderKind === "vanilla") return;
    updatingAll.set(true);
    error.set(null);
    notice.set(null);
    try {
      const res = await modsBridge.updateAll(inst.id);
      const refreshed = await modsBridge.list(inst.id);
      mods.set(refreshed);
      const curSel = selectedModFile();
      if (curSel !== null && !refreshed.some((m) => m.fileName === curSel)) {
        selectedModFile.set(null);
      }
      if (res.failedCount > 0) {
        emitNotice(
          "danger",
          t("instanceDetail.mods.update_all_partial", {
            updated: res.updatedCount,
            failed: res.failedCount,
          }),
          res.errors.join(t("instanceDetail.mods.update_all_error_sep")),
        );
      } else if (res.updatedCount > 0) {
        emitNotice(
          "success",
          t("instanceDetail.mods.update_all_success", { updated: res.updatedCount }),
        );
      } else {
        emitNotice("info", t("instanceDetail.mods.update_all_none"));
      }
    } catch (err) {
      emitNotice(
        "danger",
        t("instanceDetail.mods.update_all_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      updatingAll.set(false);
    }
  };

  const importLocalJar = async (): Promise<void> => {
    if (importing()) return;
    const inst = instance();
    importing.set(true);
    error.set(null);
    notice.set(null);
    try {
      const imported = await modsBridge.pickAndImport(inst.id);
      if (imported.length > 0) {
        const importedNames = new Set(imported.map((m) => m.fileName));
        const merged = [
          ...mods().filter((m) => !importedNames.has(m.fileName)),
          ...imported,
        ];
        mods.set(sortModEntries(merged));
        const first = imported[0];
        emitNotice(
          "success",
          imported.length === 1
            ? t("instanceDetail.mods.imported_one", {
                name: first.name,
                fileName: first.fileName,
              })
            : t("instanceDetail.mods.imported_many", { count: imported.length }),
        );
      }
    } catch (err) {
      emitNotice(
        "danger",
        t("instanceDetail.mods.import_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      importing.set(false);
    }
  };

  const openModsDir = async (): Promise<void> => {
    const inst = instance();
    error.set(null);
    try {
      const opened = await modsBridge.openDir(inst.id);
      emitNotice("info", t("instanceDetail.mods.dir_opened"), opened);
    } catch (err) {
      emitNotice(
        "danger",
        t("instanceDetail.mods.dir_open_failed"),
        err instanceof Error ? err.message : String(err),
      );
    }
  };

  const confirmDeleteMod = async (): Promise<void> => {
    const target = pendingDeleteMod();
    if (!target || deleting()) return;
    const inst = instance();
    deleting.set(true);
    error.set(null);
    try {
      await modsBridge.deleteMod(inst.id, target.fileName);
      mods.set(mods().filter((m) => m.fileName !== target.fileName));
      if (selectedModFile() === target.fileName) {
        selectedModFile.set(null);
      }
      pendingDeleteMod.set(null);
      emitNotice("info", t("instanceDetail.mods.deleted_one", { name: target.name }));
    } catch (err) {
      emitNotice(
        "danger",
        t("instanceDetail.mods.delete_failed"),
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      deleting.set(false);
    }
  };

  const resetFilters = () => {
    searchQuery.set("");
    filterTab.set("all");
  };

  if (instance().loaderKind !== "vanilla") {
    void refresh();
  }

  return {
    mods,
    loading,
    error,
    notice,
    searchQuery,
    filterTab,
    selectedModFile,
    selectedMod,
    pendingDeleteMod,
    isFileBusy,
    isFileUpdating,
    checkingUpdates,
    updatingAll,
    importing,
    deleting,
    counts,
    filteredMods,
    missingDepsFor,
    refresh,
    toggleMod,
    checkUpdates,
    updateMod,
    updateAllMods,
    importLocalJar,
    openModsDir,
    confirmDeleteMod,
    resetFilters,
  };
}

export type ModsStore = ReturnType<typeof createModsStore>;
