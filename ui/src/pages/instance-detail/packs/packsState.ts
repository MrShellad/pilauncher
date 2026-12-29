import { signal } from "nsh";
import {
  LauncherPacks,
  type InstalledPackDto,
  type InstanceDto,
} from "ore/launcher";
import type { OreIconName } from "../../../components/OreIcon";
import { formatModFileSize } from "../mods/modsState";

export type ContentPackKind = "resourcepack" | "shader";
export type PackFilterTab = "all" | "enabled" | "disabled";

export interface PackFilterCounts {
  all: number;
  enabled: number;
  disabled: number;
}

export interface PackKindCopy {
  singular: string;
  dirName: string;
  addButtonLabel: string;
  importButtonLabel: string;
  searchPlaceholder: string;
  emptyTitle: string;
  drawerTitle: string;
  deleteButtonLabel: string;
  deleteDialogTitle: string;
  fallbackIcon: OreIconName;
  fallbackIconColor: string;
}

export function packKindCopy(kind: ContentPackKind): PackKindCopy {
  if (kind === "resourcepack") {
    return {
      singular: "资源包",
      dirName: "resourcepacks",
      addButtonLabel: "添加资源包",
      importButtonLabel: "导入本地 .zip",
      searchPlaceholder: "搜索已安装资源包名称、简介或文件名...",
      emptyTitle: "暂无已安装的资源包",
      drawerTitle: "资源包详情",
      deleteButtonLabel: "删除资源包",
      deleteDialogTitle: "确认删除资源包",
      fallbackIcon: "layers",
      fallbackIconColor: "#C4B5FD",
    };
  }
  return {
    singular: "光影包",
    dirName: "shaderpacks",
    addButtonLabel: "添加光影包",
    importButtonLabel: "导入本地 .zip",
    searchPlaceholder: "搜索已安装光影包名称、简介或文件名...",
    emptyTitle: "暂无已安装的光影包",
    drawerTitle: "光影包详情",
    deleteButtonLabel: "删除光影包",
    deleteDialogTitle: "确认删除光影包",
    fallbackIcon: "sparkles",
    fallbackIconColor: "#FFE066",
  };
}

export { formatModFileSize as formatPackFileSize };

/**
 * Isolated reactive store shared by Resource Packs (`resourcepacks/`) and Shader Packs
 * (`shaderpacks/`) sections of `InstanceDetailPage`.
 */
export type PackToastNotify = (
  tone: "info" | "success" | "warning" | "danger",
  title: string,
  description?: string,
) => void;

export function createPacksStore(
  instance: () => InstanceDto,
  kind: ContentPackKind,
  onNotify?: PackToastNotify,
) {
  const copy = packKindCopy(kind);
  const packs = signal<InstalledPackDto[]>([]);
  const loading = signal(false);
  const error = signal<string | null>(null);
  const notice = signal<string | null>(null);
  const searchQuery = signal("");
  const filterTab = signal<PackFilterTab>("all");
  const selectedPackFile = signal<string | null>(null);
  const pendingDeletePack = signal<InstalledPackDto | null>(null);
  const togglingFile = signal<string | null>(null);
  const importing = signal(false);
  const deleting = signal(false);

  let loadSeq = 0;

  const refresh = async (): Promise<void> => {
    const inst = instance();
    const seq = ++loadSeq;
    loading.set(true);
    error.set(null);
    try {
      const list = await LauncherPacks.list(inst.id, kind);
      if (seq !== loadSeq) return;
      packs.set(list);
      const currentSelected = selectedPackFile();
      if (
        currentSelected !== null &&
        !list.some((p) => p.fileName === currentSelected)
      ) {
        selectedPackFile.set(null);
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

  const counts = (): PackFilterCounts => {
    const list = packs();
    let enabled = 0;
    let disabled = 0;
    for (const item of list) {
      if (item.enabled) {
        enabled += 1;
      } else {
        disabled += 1;
      }
    }
    return { all: list.length, enabled, disabled };
  };

  const filteredPacks = (): InstalledPackDto[] => {
    const list = packs();
    const tab = filterTab();
    const query = searchQuery().trim().toLowerCase();

    return list.filter((item) => {
      if (tab === "enabled" && !item.enabled) return false;
      if (tab === "disabled" && item.enabled) return false;
      if (query.length === 0) return true;
      const haystack = [
        item.name,
        item.fileName,
        item.version ?? "",
        item.description ?? "",
      ]
        .join(" ")
        .toLowerCase();
      return haystack.includes(query);
    });
  };

  const selectedPack = (): InstalledPackDto | null => {
    const targetFile = selectedPackFile();
    if (!targetFile) return null;
    return packs().find((p) => p.fileName === targetFile) ?? null;
  };

  const togglePack = async (
    pack: InstalledPackDto,
    nextEnabled: boolean,
  ): Promise<void> => {
    if (togglingFile() !== null) return;
    const inst = instance();
    togglingFile.set(pack.fileName);
    error.set(null);
    notice.set(null);
    try {
      const updated = await LauncherPacks.setEnabled(
        inst.id,
        kind,
        pack.fileName,
        nextEnabled,
      );
      if (selectedPackFile() === pack.fileName) {
        selectedPackFile.set(updated.fileName);
      }
      await refresh();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      error.set(msg);
      onNotify?.("danger", `切换${copy.singular}状态失败`, msg);
    } finally {
      togglingFile.set(null);
    }
  };

  const importLocalZip = async (): Promise<void> => {
    if (importing()) return;
    const inst = instance();
    importing.set(true);
    error.set(null);
    notice.set(null);
    try {
      const imported = await LauncherPacks.pickAndImport(inst.id, kind);
      if (imported.length > 0) {
        const first = imported[0];
        const msg =
          imported.length === 1
            ? `已导入${copy.singular}「${first.name}」（${first.fileName}）。`
            : `已导入 ${imported.length} 个本地${copy.singular}文件。`;
        notice.set(msg);
        onNotify?.("success", msg);
        await refresh();
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      error.set(msg);
      onNotify?.("danger", `导入${copy.singular}失败`, msg);
    } finally {
      importing.set(false);
    }
  };

  const openPacksDir = async (): Promise<void> => {
    const inst = instance();
    error.set(null);
    try {
      const opened = await LauncherPacks.openDir(inst.id, kind);
      notice.set(`已打开${copy.singular}目录：${opened}`);
      onNotify?.("info", `已打开${copy.singular}目录`, opened);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      error.set(msg);
      onNotify?.("danger", `打开${copy.singular}目录失败`, msg);
    }
  };

  const confirmDeletePack = async (): Promise<void> => {
    const target = pendingDeletePack();
    if (!target || deleting()) return;
    const inst = instance();
    deleting.set(true);
    error.set(null);
    try {
      await LauncherPacks.deletePack(inst.id, kind, target.fileName);
      if (selectedPackFile() === target.fileName) {
        selectedPackFile.set(null);
      }
      pendingDeletePack.set(null);
      const msg = `已删除${copy.singular}「${target.name}」。`;
      notice.set(msg);
      onNotify?.("info", msg);
      await refresh();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      error.set(msg);
      onNotify?.("danger", `删除${copy.singular}失败`, msg);
    } finally {
      deleting.set(false);
    }
  };

  const resetFilters = () => {
    searchQuery.set("");
    filterTab.set("all");
  };

  void refresh();

  return {
    kind,
    copy,
    packs,
    loading,
    error,
    notice,
    searchQuery,
    filterTab,
    selectedPackFile,
    selectedPack,
    pendingDeletePack,
    togglingFile,
    importing,
    deleting,
    counts,
    filteredPacks,
    refresh,
    togglePack,
    importLocalZip,
    openPacksDir,
    confirmDeletePack,
    resetFilters,
  };
}

export type PacksStore = ReturnType<typeof createPacksStore>;
