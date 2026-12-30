import { signal } from "nsh";
import {
  packsBridge,
  type InstalledPackDto,
  type InstanceDto,
} from "../../../bridge";
import type { OreIconName } from "../../../components/OreIcon";
import { t } from "../../../i18n";
import { formatModFileSize } from "../mods/modsState";

export type ContentPackKind = "resourcepack" | "shader";
export type PackFilterTab = "all" | "enabled" | "disabled";

export interface PackFilterCounts {
  all: number;
  enabled: number;
  disabled: number;
}

export interface PackKindCopy {
  readonly singular: string;
  readonly dirName: string;
  readonly addButtonLabel: string;
  readonly importButtonLabel: string;
  readonly searchPlaceholder: string;
  readonly searchA11y: string;
  readonly filterA11y: string;
  readonly refreshA11y: string;
  readonly scanningLabel: string;
  readonly emptyTitle: string;
  readonly emptyDesc: (slug: string) => string;
  readonly noMatchTitle: string;
  readonly noMatchDesc: string;
  readonly inspectA11y: (name: string) => string;
  readonly toggleA11y: (name: string) => string;
  readonly drawerTitle: string;
  readonly drawerA11y: string;
  readonly drawerScrollA11y: string;
  readonly enableLabel: string;
  readonly drawerToggleA11y: (name: string) => string;
  readonly sectionDesc: string;
  readonly deleteButtonLabel: string;
  readonly deleteDialogTitle: string;
  readonly fallbackIcon: OreIconName;
  readonly fallbackIconColor: string;
}

export function packKindCopy(kind: ContentPackKind): PackKindCopy {
  const prefix = `instanceDetail.packs.${kind}`;
  const isResource = kind === "resourcepack";
  return {
    get singular() {
      return t(`${prefix}.singular`);
    },
    dirName: isResource ? "resourcepacks" : "shaderpacks",
    get addButtonLabel() {
      return t(`${prefix}.add_button`);
    },
    get importButtonLabel() {
      return t(`${prefix}.import_button`);
    },
    get searchPlaceholder() {
      return t(`${prefix}.search_placeholder`);
    },
    get searchA11y() {
      return t(`${prefix}.search_a11y`);
    },
    get filterA11y() {
      return t(`${prefix}.filter_a11y`);
    },
    get refreshA11y() {
      return t(`${prefix}.refresh_a11y`);
    },
    get scanningLabel() {
      return t(`${prefix}.scanning`);
    },
    get emptyTitle() {
      return t(`${prefix}.empty_title`);
    },
    emptyDesc: (slug: string) => t(`${prefix}.empty_desc`, { slug }),
    get noMatchTitle() {
      return t(`${prefix}.no_match_title`);
    },
    get noMatchDesc() {
      return t(`${prefix}.no_match_desc`);
    },
    inspectA11y: (name: string) => t(`${prefix}.inspect_a11y`, { name }),
    toggleA11y: (name: string) => t(`${prefix}.toggle_a11y`, { name }),
    get drawerTitle() {
      return t(`${prefix}.drawer_title`);
    },
    get drawerA11y() {
      return t(`${prefix}.drawer_a11y`);
    },
    get drawerScrollA11y() {
      return t(`${prefix}.drawer_scroll_a11y`);
    },
    get enableLabel() {
      return t(`${prefix}.enable_label`);
    },
    drawerToggleA11y: (name: string) => t(`${prefix}.drawer_toggle_a11y`, { name }),
    get sectionDesc() {
      return t(`${prefix}.section_desc`);
    },
    get deleteButtonLabel() {
      return t(`${prefix}.delete_button`);
    },
    get deleteDialogTitle() {
      return t(`${prefix}.delete_dialog_title`);
    },
    fallbackIcon: isResource ? "layers" : "sparkles",
    fallbackIconColor: isResource ? "#C4B5FD" : "#FFE066",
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
      const list = await packsBridge.list(inst.id, kind);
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
      const updated = await packsBridge.setEnabled(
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
      onNotify?.("danger", t(`instanceDetail.packs.${kind}.toggle_failed`), msg);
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
      const imported = await packsBridge.pickAndImport(inst.id, kind);
      if (imported.length > 0) {
        const first = imported[0];
        const msg =
          imported.length === 1
            ? t(`instanceDetail.packs.${kind}.imported_one`, {
                name: first.name,
                fileName: first.fileName,
              })
            : t(`instanceDetail.packs.${kind}.imported_many`, {
                count: imported.length,
              });
        notice.set(msg);
        onNotify?.("success", msg);
        await refresh();
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      error.set(msg);
      onNotify?.("danger", t(`instanceDetail.packs.${kind}.import_failed`), msg);
    } finally {
      importing.set(false);
    }
  };

  const openPacksDir = async (): Promise<void> => {
    const inst = instance();
    error.set(null);
    try {
      const opened = await packsBridge.openDir(inst.id, kind);
      notice.set(t(`instanceDetail.packs.${kind}.dir_opened_notice`, { path: opened }));
      onNotify?.("info", t(`instanceDetail.packs.${kind}.dir_opened_title`), opened);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      error.set(msg);
      onNotify?.("danger", t(`instanceDetail.packs.${kind}.dir_open_failed`), msg);
    }
  };

  const confirmDeletePack = async (): Promise<void> => {
    const target = pendingDeletePack();
    if (!target || deleting()) return;
    const inst = instance();
    deleting.set(true);
    error.set(null);
    try {
      await packsBridge.deletePack(inst.id, kind, target.fileName);
      if (selectedPackFile() === target.fileName) {
        selectedPackFile.set(null);
      }
      pendingDeletePack.set(null);
      const msg = t(`instanceDetail.packs.${kind}.deleted_one`, {
        name: target.name,
      });
      notice.set(msg);
      onNotify?.("info", msg);
      await refresh();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      error.set(msg);
      onNotify?.("danger", t(`instanceDetail.packs.${kind}.delete_failed`), msg);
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
