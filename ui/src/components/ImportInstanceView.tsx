import { Text, View, signal } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import { Button, SideMenu, SideMenuItem } from "nsh-oreui";
import {
  packTransferBridge,
  type DetectedLauncherInstallDto,
  type ExternalInstanceSummaryDto,
  type ImportInstanceResultDto,
  type LocalPackPreviewDto,
} from "../bridge";
import {
  focusFirstMatchingNode,
  focusNodeById,
  getScopeFocusedId,
  useFocusScope,
  useFocusable,
} from "../focus";
import { t } from "../i18n";
import { TYPO } from "../layout/typography";
import { pxBorder, rem, scaled } from "../layout/uiScale";
import {
  SideMenuIconBox,
  SideMenuSectionLabel,
  computeBedrockSideWidth,
} from "./BedrockTwoColumnLayout";
import { ExternalGuidePane } from "./import/ExternalGuidePane";
import { ExternalInstancesPane } from "./import/ExternalInstancesPane";
import { LocalPackPane } from "./import/LocalPackPane";
import {
  IMPORT_SCOPE_ID,
  folderBasename,
  formatLauncherKindLabel,
} from "./import/importHelpers";

export interface ImportInstanceViewProps {
  uiScale: () => number;
  onBackToChoose: () => void;
  onImported: (result: ImportInstanceResultDto) => void;
}

type ImportModeKey = "local_pack" | "external_guide" | string;

function normalizeRootKey(path: string): string {
  return path.replace(/[\\/]+$/, "").toLowerCase();
}

function instancesFingerprint(list: ExternalInstanceSummaryDto[]): string {
  return list
    .map(
      (i) =>
        `${i.sourceId}|${i.launcherKind}|${i.name}|${i.gameVersion}|${i.loaderKind}|${i.isVersionIsolated ? 1 : 0}|${i.estimatedBytes}|${i.contentItems
          .map((c) => `${c.relativePath}:${c.fileCount}:${c.sizeBytes}`)
          .join(",")}`,
    )
    .join(";");
}

/**
 * Dedicated child component for dynamic scanned-directory sidebar items so `useFocusable`
 * registers and unregisters cleanly within its own lifecycle (preventing stale focus rects).
 */
function ImportSidebarSourceItem(props: {
  focusId: string;
  label: string;
  count: number;
  isSelected: () => boolean;
  accent: "custom" | "detected";
  onSelect: () => void;
}) {
  const itemFocus = useFocusable(IMPORT_SCOPE_ID, props.focusId, {
    onActivate: props.onSelect,
  });
  return (
    <SideMenuItem
      {...itemFocus}
      label={props.label}
      isSelected={props.isSelected()}
      leading={
        props.accent === "custom" ? (
          <SideMenuIconBox
            icon="folder-input"
            accentBg="#24352B"
            accentBorder="#4B8B5A"
            iconColor="#7EE05A"
          />
        ) : (
          <SideMenuIconBox
            icon="box-import"
            accentBg="#3A2D1C"
            accentBorder="#8F672D"
            iconColor="#F5C056"
          />
        )
      }
      trailing={<Text style={TYPO.caption}>{String(props.count)}</Text>}
      onPress={props.onSelect}
    />
  );
}

/**
 * Redesigned Bedrock 1.27 Import Center inside `CreateInstanceFlow`:
 * - Silent background prewarm + per-directory scan cache & selection memory so clicking
 *   discovered directories switches instantaneously (0ms, zero flicker, zero spinner flash on
 *   the sidebar footer button, and preserved checkbox/accordion state across tab switches).
 */
export function ImportInstanceView(props: ImportInstanceViewProps) {
  const isDesktop = isDesktopAvailable;
  const activeKey = signal<ImportModeKey>("local_pack");

  // Local modpack state
  const localPreview = signal<LocalPackPreviewDto | null>(null);
  const localName = signal("");
  const includePipackTheme = signal(true);
  const localBusy = signal(false);
  const localError = signal<string | null>(null);

  // External launcher sources & per-directory cache/memory (desktop only)
  const detectedLaunchers = signal<DetectedLauncherInstallDto[]>([]);
  const customSources = signal<DetectedLauncherInstallDto[]>([]);
  const detectingLaunchers = signal(false);

  const activeRootPath = signal<string>("");
  const scanCacheByRoot = signal<Record<string, ExternalInstanceSummaryDto[]>>({});
  const kindByRoot = signal<Record<string, string | null>>({});
  const selectedIdsByRoot = signal<Record<string, string[]>>({});
  const selectedPathsByRoot = signal<Record<string, Record<string, string[]>>>({});
  const expandedIdsByRoot = signal<Record<string, string[]>>({});
  const errorByRoot = signal<Record<string, string | null>>({});

  // Decoupled loading states:
  // - `scanningRootKey`: only set for an uncached first-time scan (never flashes sidebar button)
  // - `pickingFolder`: only true while the OS folder dialog is open
  const scanningRootKey = signal<string | null>(null);
  const pickingFolder = signal(false);
  const importingExternal = signal(false);
  const inFlightRoots = new Set<string>();

  const activeRootKey = () => normalizeRootKey(activeRootPath());
  const activeInstances = () => scanCacheByRoot()[activeRootKey()] ?? [];
  const activeKind = () => kindByRoot()[activeRootKey()] ?? null;
  const activeSelectedIds = () => selectedIdsByRoot()[activeRootKey()] ?? [];
  const activeSelectedPathsMap = () => selectedPathsByRoot()[activeRootKey()] ?? {};
  const activeExpandedIds = () => expandedIdsByRoot()[activeRootKey()] ?? [];
  const activeScanError = () => errorByRoot()[activeRootKey()] ?? null;
  const isActiveRootScanning = () => {
    const rk = activeRootKey();
    return Boolean(rk) && scanningRootKey() === rk;
  };

  /**
   * Scans `rootPath` into `scanCacheByRoot`.
   * - When `silent` is true (background prewarm or cache-hit refresh), never flashes spinners
   *   and skips all state writes if the scanned result fingerprint is unchanged.
   */
  const scanDirectoryIntoCache = (
    kind: string | null,
    rootPath: string,
    opts: { silent: boolean; recordCustomEntry: boolean },
  ) => {
    const trimmed = rootPath.trim();
    if (!trimmed) return;
    const rk = normalizeRootKey(trimmed);
    if (inFlightRoots.has(rk)) return;
    inFlightRoots.add(rk);

    const hasCache = scanCacheByRoot()[rk] !== undefined;
    if (!opts.silent && !hasCache) {
      scanningRootKey.set(rk);
    }
    if (!opts.silent) {
      errorByRoot.set({ ...errorByRoot(), [rk]: null });
    }

    void packTransferBridge
      .scanExternalLauncher(kind, trimmed)
      .then((list) => {
        const prevList = scanCacheByRoot()[rk];
        const unchanged =
          prevList !== undefined && instancesFingerprint(prevList) === instancesFingerprint(list);

        const resolvedKind = kind ?? list[0]?.launcherKind ?? kindByRoot()[rk] ?? null;

        if (!unchanged) {
          // Initialize or merge per-instance selected paths while preserving user edits on existing items.
          const prevPathsMap = selectedPathsByRoot()[rk] ?? {};
          const nextPathsMap: Record<string, string[]> = {};
          for (const inst of list) {
            if (prevPathsMap[inst.sourceId] !== undefined) {
              const validKeys = new Set(inst.contentItems.map((it) => it.relativePath));
              nextPathsMap[inst.sourceId] = prevPathsMap[inst.sourceId]!.filter((k) =>
                validKeys.has(k),
              );
            } else {
              nextPathsMap[inst.sourceId] = inst.contentItems
                .filter((it) => it.defaultSelected)
                .map((it) => it.relativePath);
            }
          }
          selectedPathsByRoot.set({ ...selectedPathsByRoot(), [rk]: nextPathsMap });

          if (selectedIdsByRoot()[rk] === undefined) {
            if (list.length > 0) {
              const primary = list.find((it) => it.isVersionIsolated) ?? list[0]!;
              selectedIdsByRoot.set({ ...selectedIdsByRoot(), [rk]: [primary.sourceId] });
              if (primary.contentItems.length > 0) {
                expandedIdsByRoot.set({ ...expandedIdsByRoot(), [rk]: [primary.sourceId] });
              }
            } else {
              selectedIdsByRoot.set({ ...selectedIdsByRoot(), [rk]: [] });
            }
          }

          kindByRoot.set({ ...kindByRoot(), [rk]: resolvedKind });
          scanCacheByRoot.set({ ...scanCacheByRoot(), [rk]: list });
        }

        if (errorByRoot()[rk]) {
          errorByRoot.set({ ...errorByRoot(), [rk]: null });
        }

        // Sync discovered count badge on sidebar entries without recreating unchanged lists.
        const curDetected = detectedLaunchers();
        if (
          curDetected.some(
            (d) => normalizeRootKey(d.rootPath) === rk && d.instanceCount !== list.length,
          )
        ) {
          detectedLaunchers.set(
            curDetected.map((d) =>
              normalizeRootKey(d.rootPath) === rk ? { ...d, instanceCount: list.length } : d,
            ),
          );
        }

        if (opts.recordCustomEntry && list.length > 0) {
          const kindLabel = formatLauncherKindLabel(resolvedKind);
          const base = folderBasename(trimmed);
          const displayLabel = kindLabel ? `${kindLabel} · ${base}` : base;
          const entry: DetectedLauncherInstallDto = {
            kind: resolvedKind ?? "official_minecraft",
            displayLabel,
            rootPath: trimmed,
            instanceCount: list.length,
            isFlatpak: false,
          };
          const prevCustom = customSources().filter((s) => normalizeRootKey(s.rootPath) !== rk);
          customSources.set([...prevCustom, entry]);
          activeKey.set(`custom:${trimmed}`);
        }
      })
      .catch((err) => {
        if (!opts.silent) {
          const msg = err instanceof Error ? err.message : String(err);
          errorByRoot.set({ ...errorByRoot(), [rk]: msg });
          if (scanCacheByRoot()[rk] === undefined) {
            scanCacheByRoot.set({ ...scanCacheByRoot(), [rk]: [] });
          }
        }
      })
      .finally(() => {
        inFlightRoots.delete(rk);
        if (scanningRootKey() === rk) {
          scanningRootKey.set(null);
        }
      });
  };

  const refreshDetectedLaunchers = () => {
    if (!isDesktop || detectingLaunchers()) return;
    detectingLaunchers.set(true);
    void packTransferBridge
      .detectExternalLaunchers()
      .then((list) => {
        detectedLaunchers.set(list);
        // Silently prewarm all auto-detected launchers in background so clicking them is 0ms instant!
        for (const inst of list) {
          scanDirectoryIntoCache(inst.kind, inst.rootPath, {
            silent: true,
            recordCustomEntry: false,
          });
        }
      })
      .catch(() => {
        detectedLaunchers.set([]);
      })
      .finally(() => {
        detectingLaunchers.set(false);
      });
  };
  refreshDetectedLaunchers();

  const openScannedDirectory = (
    key: string,
    kind: string | null,
    rootPath: string,
    recordCustomEntry: boolean,
  ) => {
    // Clicking the already-active directory is a clean no-op (prevents redundant flicker).
    if (activeKey() === key) return;
    const rk = normalizeRootKey(rootPath);
    if (kind !== null && kindByRoot()[rk] === undefined) {
      kindByRoot.set({ ...kindByRoot(), [rk]: kind });
    }
    activeRootPath.set(rootPath);
    activeKey.set(key);

    const hasCache = scanCacheByRoot()[rk] !== undefined;
    scanDirectoryIntoCache(kind, rootPath, {
      silent: hasCache,
      recordCustomEntry,
    });
  };

  const handlePickLocalPack = () => {
    if (localBusy()) return;
    localBusy.set(true);
    localError.set(null);
    void packTransferBridge
      .pickLocalModpackFile()
      .then((preview) => {
        if (preview) {
          localPreview.set(preview);
          localName.set(preview.name || `Minecraft ${preview.gameVersion}`);
          includePipackTheme.set(Boolean(preview.pipackTheme));
        }
      })
      .catch((err) => {
        localError.set(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        localBusy.set(false);
      });
  };

  const handleImportLocalPack = () => {
    const prev = localPreview();
    if (!prev || localBusy()) return;
    localBusy.set(true);
    localError.set(null);
    void packTransferBridge
      .importLocalModpack({
        archivePath: prev.archivePath,
        instanceName: localName().trim() || prev.name,
        includePipackTheme: includePipackTheme(),
      })
      .then((res) => {
        props.onImported(res);
      })
      .catch((err) => {
        localError.set(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        localBusy.set(false);
      });
  };

  const handlePickExternalFolder = () => {
    if (!isDesktop || pickingFolder()) return;
    pickingFolder.set(true);
    void packTransferBridge
      .pickExternalLauncherFolder()
      .then((picked) => {
        if (picked) {
          const rk = normalizeRootKey(picked);
          activeRootPath.set(picked);
          activeKey.set(`custom:${picked}`);
          scanDirectoryIntoCache(null, picked, {
            silent: scanCacheByRoot()[rk] !== undefined,
            recordCustomEntry: true,
          });
        }
      })
      .catch((err) => {
        const rk = activeRootKey();
        if (rk) {
          errorByRoot.set({
            ...errorByRoot(),
            [rk]: err instanceof Error ? err.message : String(err),
          });
        }
      })
      .finally(() => {
        pickingFolder.set(false);
      });
  };

  const toggleExternalSelection = (sourceId: string) => {
    const rk = activeRootKey();
    if (!rk) return;
    const curIds = selectedIdsByRoot()[rk] ?? [];
    const rootPaths = selectedPathsByRoot()[rk] ?? {};
    const inst = activeInstances().find((it) => it.sourceId === sourceId);
    const allKeys = inst ? inst.contentItems.map((it) => it.relativePath) : [];
    const curPaths = rootPaths[sourceId] ?? [];
    const isPicked = curIds.includes(sourceId);
    const isFullyChecked = isPicked && allKeys.every((k) => curPaths.includes(k));

    if (isFullyChecked) {
      // Full checked (✓) -> Unchecked (☐): unselect instance AND uncheck all its child items.
      selectedIdsByRoot.set({
        ...selectedIdsByRoot(),
        [rk]: curIds.filter((id) => id !== sourceId),
      });
      selectedPathsByRoot.set({
        ...selectedPathsByRoot(),
        [rk]: { ...rootPaths, [sourceId]: [] },
      });
    } else {
      // Unchecked (☐) or Partial (●) -> Full checked (✓): select instance AND check ALL child items.
      const nextIds = isPicked ? curIds : [...curIds, sourceId];
      selectedIdsByRoot.set({ ...selectedIdsByRoot(), [rk]: nextIds });
      selectedPathsByRoot.set({
        ...selectedPathsByRoot(),
        [rk]: { ...rootPaths, [sourceId]: allKeys },
      });
    }
  };

  const setExternalSelectedIds = (ids: string[]) => {
    const rk = activeRootKey();
    if (!rk) return;
    const prevIds = new Set(selectedIdsByRoot()[rk] ?? []);
    const nextIdsSet = new Set(ids);
    const rootPaths = { ...(selectedPathsByRoot()[rk] ?? {}) };
    for (const inst of activeInstances()) {
      const wasIn = prevIds.has(inst.sourceId);
      const nowIn = nextIdsSet.has(inst.sourceId);
      if (!wasIn && nowIn) {
        rootPaths[inst.sourceId] = inst.contentItems.map((it) => it.relativePath);
      } else if (wasIn && !nowIn) {
        rootPaths[inst.sourceId] = [];
      }
    }
    selectedPathsByRoot.set({ ...selectedPathsByRoot(), [rk]: rootPaths });
    selectedIdsByRoot.set({ ...selectedIdsByRoot(), [rk]: ids });
  };

  const toggleExternalExpanded = (sourceId: string) => {
    const rk = activeRootKey();
    if (!rk) return;
    const cur = expandedIdsByRoot()[rk] ?? [];
    const next = cur.includes(sourceId)
      ? cur.filter((id) => id !== sourceId)
      : [...cur, sourceId];
    expandedIdsByRoot.set({ ...expandedIdsByRoot(), [rk]: next });
  };

  const handleToggleContentPath = (
    sourceId: string,
    relativePath: string,
    checked: boolean,
  ) => {
    const rk = activeRootKey();
    if (!rk) return;
    const rootMap = selectedPathsByRoot()[rk] ?? {};
    const cur = rootMap[sourceId] ?? [];
    const next = checked
      ? Array.from(new Set([...cur, relativePath]))
      : cur.filter((p) => p !== relativePath);
    selectedPathsByRoot.set({
      ...selectedPathsByRoot(),
      [rk]: { ...rootMap, [sourceId]: next },
    });
    if (checked && !(selectedIdsByRoot()[rk] ?? []).includes(sourceId)) {
      selectedIdsByRoot.set({
        ...selectedIdsByRoot(),
        [rk]: [...(selectedIdsByRoot()[rk] ?? []), sourceId],
      });
    }
  };

  const handleSetInstanceContentPaths = (sourceId: string, paths: string[]) => {
    const rk = activeRootKey();
    if (!rk) return;
    const rootMap = selectedPathsByRoot()[rk] ?? {};
    selectedPathsByRoot.set({
      ...selectedPathsByRoot(),
      [rk]: { ...rootMap, [sourceId]: paths },
    });
    if (!(selectedIdsByRoot()[rk] ?? []).includes(sourceId)) {
      selectedIdsByRoot.set({
        ...selectedIdsByRoot(),
        [rk]: [...(selectedIdsByRoot()[rk] ?? []), sourceId],
      });
    }
  };

  const handleImportSelectedExternal = async () => {
    const rk = activeRootKey();
    const ids = activeSelectedIds();
    const list = activeInstances();
    const rootPath = activeRootPath();
    const pathMap = activeSelectedPathsMap();
    if (!rk || ids.length === 0 || !rootPath || importingExternal()) return;
    importingExternal.set(true);
    errorByRoot.set({ ...errorByRoot(), [rk]: null });
    try {
      let lastOutcome: ImportInstanceResultDto | null = null;
      for (const sid of ids) {
        const item = list.find((it) => it.sourceId === sid);
        if (!item) continue;
        const pickedKeys = new Set(pathMap[item.sourceId] ?? []);
        const concretePaths: string[] = [];
        for (const content of item.contentItems) {
          if (!pickedKeys.has(content.relativePath)) continue;
          const paths =
            content.copyPaths && content.copyPaths.length > 0
              ? content.copyPaths
              : [content.relativePath];
          for (const p of paths) {
            if (!concretePaths.includes(p)) concretePaths.push(p);
          }
        }
        lastOutcome = await packTransferBridge.importExternalInstance({
          launcherKind: item.launcherKind,
          rootPath,
          sourceId: item.sourceId,
          instanceName: item.name,
          selectedPaths: concretePaths,
        });
      }
      if (lastOutcome) {
        props.onImported(lastOutcome);
      }
    } catch (err) {
      errorByRoot.set({
        ...errorByRoot(),
        [rk]: err instanceof Error ? err.message : String(err),
      });
    } finally {
      importingExternal.set(false);
    }
  };

  const isSidebarNode = (nodeId: string) => nodeId.startsWith("import.side.");

  const activeSidebarFocusId = (): string => {
    const key = activeKey();
    if (key === "local_pack") return "import.side.local_pack";
    if (key === "external_guide") return "import.side.external_guide";
    if (key.startsWith("custom:")) {
      return `import.side.custom.${normalizeRootKey(key.slice("custom:".length))}`;
    }
    if (key.startsWith("detected:")) {
      const idx = detectedLaunchers().findIndex(
        (d, i) => `detected:${i}:${d.rootPath}` === key,
      );
      if (idx >= 0) {
        return `import.side.ext.${normalizeRootKey(detectedLaunchers()[idx]!.rootPath)}`;
      }
    }
    return "import.side.local_pack";
  };

  useFocusScope({
    id: IMPORT_SCOPE_ID,
    navigationMode: "vertical_rows",
    autoFocusDefault: true,
    get defaultFocusId() {
      return activeSidebarFocusId();
    },
    verticalGroup: (nodeId) => (isSidebarNode(nodeId) ? "sidebar" : "content"),
    onDirectionOverride: (direction, currentId) => {
      if (direction === "right" && (currentId === null || isSidebarNode(currentId))) {
        return focusFirstMatchingNode(IMPORT_SCOPE_ID, (id) => !isSidebarNode(id));
      }
      return false;
    },
    onPaneBoundary: (direction, currentId) => {
      if (direction === "left" && !isSidebarNode(currentId)) {
        return focusNodeById(IMPORT_SCOPE_ID, activeSidebarFocusId());
      }
      return false;
    },
    onBack: () => {
      const currentFocus = getScopeFocusedId(IMPORT_SCOPE_ID);
      if (currentFocus && !isSidebarNode(currentFocus)) {
        if (!focusNodeById(IMPORT_SCOPE_ID, activeSidebarFocusId())) {
          focusNodeById(IMPORT_SCOPE_ID, "import.side.local_pack");
        }
        return;
      }
      props.onBackToChoose();
    },
    onContextAction: () => {
      if (activeKey() === "local_pack") {
        handlePickLocalPack();
      } else {
        handlePickExternalFolder();
      }
    },
    legend: () => {
      const currentFocus = getScopeFocusedId(IMPORT_SCOPE_ID);
      const inRightPane = Boolean(currentFocus && !isSidebarNode(currentFocus));
      return [
        { action: "confirm", label: t("common.confirm") },
        {
          action: "context_action",
          label:
            activeKey() === "local_pack"
              ? t("import.local.pick_file_cta")
              : t("import.external.pick_folder_cta"),
        },
        {
          action: "back",
          label: inRightPane
            ? t("instanceDetail.legend_back_nav")
            : t("createInstance.header.back_to_source"),
        },
      ];
    },
  });

  const sideLocalFocus = useFocusable(IMPORT_SCOPE_ID, "import.side.local_pack", {
    autoFocus: true,
    onActivate: () => activeKey.set("local_pack"),
  });
  const sideGuideFocus = useFocusable(IMPORT_SCOPE_ID, "import.side.external_guide", {
    onActivate: () => activeKey.set("external_guide"),
  });
  const sideAddDirFooterFocus = useFocusable(IMPORT_SCOPE_ID, "import.side.add_dir_footer", {
    isDisabled: () => pickingFolder(),
    onActivate: handlePickExternalFolder,
  });

  const hasAnyScannedSources = () =>
    detectedLaunchers().length > 0 || customSources().length > 0;

  return (
    <View class="flex-1 flex-row gap-4 w-full min-h-0">
      {/* Left SideMenu Column (footer CTA decoupled from directory switching so it never flashes) */}
      <View
        style={{
          width: computeBedrockSideWidth(),
          height: "100%",
          flexShrink: 0,
          minHeight: 0,
        }}
      >
        <SideMenu
          accessibilityLabel={t("import.sidebar_a11y")}
          footer={
            isDesktop ? (
              <View
                style={{
                  width: "100%",
                  paddingTop: rem(0.8),
                  paddingBottom: rem(0.4),
                  borderTopWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  flexDirection: "column",
                  gap: scaled(6),
                }}
              >
                <Button
                  {...sideAddDirFooterFocus}
                  variant="neutral"
                  size="sm"
                  fullWidth={true}
                  isDisabled={pickingFolder()}
                  onPress={handlePickExternalFolder}
                >
                  {`＋ ${t("import.external.sidebar_add_cta")}`}
                </Button>
                <Text style={{ ...TYPO.caption, textAlign: "center" }}>
                  {t("import.external.sidebar_add_hint")}
                </Text>
              </View>
            ) : undefined
          }
        >
          <View style={{ width: "100%", flexDirection: "column" }}>
            <SideMenuSectionLabel label={t("import.section_local")} first={true} />
            <SideMenuItem
              {...sideLocalFocus}
              label={t("import.local.nav_label")}
              isSelected={activeKey() === "local_pack"}
              leading={
                <SideMenuIconBox
                  icon="package-open"
                  accentBg="#1E3B2B"
                  accentBorder="#3C8527"
                  iconColor="#7EE05A"
                />
              }
              onPress={() => activeKey.set("local_pack")}
            />

            {isDesktop ? (
              <SideMenuItem
                {...sideGuideFocus}
                label={t("import.external.nav_guide_label")}
                isSelected={activeKey() === "external_guide"}
                leading={
                  <SideMenuIconBox
                    icon="folder-input"
                    accentBg="#242C3A"
                    accentBorder="#4F6B94"
                    iconColor="#74C0FC"
                  />
                }
                onPress={() => activeKey.set("external_guide")}
              />
            ) : null}

            {isDesktop ? (
              <View style={{ width: "100%", flexDirection: "column" }}>
                <SideMenuSectionLabel label={t("import.section_external")} divider={true} />

                {!hasAnyScannedSources() ? (
                  <View
                    style={{
                      paddingHorizontal: rem(1.6),
                      paddingVertical: rem(0.8),
                    }}
                  >
                    <Text style={TYPO.caption}>{t("import.external.sidebar_empty_hint")}</Text>
                  </View>
                ) : null}

                {customSources().map((inst) => {
                  const key = `custom:${inst.rootPath}`;
                  return (
                    <ImportSidebarSourceItem
                      focusId={`import.side.custom.${normalizeRootKey(inst.rootPath)}`}
                      label={inst.displayLabel}
                      count={inst.instanceCount}
                      isSelected={() => activeKey() === key}
                      accent="custom"
                      onSelect={() => openScannedDirectory(key, null, inst.rootPath, true)}
                    />
                  );
                })}

                {detectedLaunchers().map((inst, idx) => {
                  const key = `detected:${idx}:${inst.rootPath}`;
                  return (
                    <ImportSidebarSourceItem
                      focusId={`import.side.ext.${normalizeRootKey(inst.rootPath)}`}
                      label={inst.displayLabel}
                      count={inst.instanceCount}
                      isSelected={() => activeKey() === key}
                      accent="detected"
                      onSelect={() => openScannedDirectory(key, inst.kind, inst.rootPath, false)}
                    />
                  );
                })}
              </View>
            ) : null}
          </View>
        </SideMenu>
      </View>

      {/* Right Pane Column */}
      <View class="flex-1 min-w-0 h-full min-h-0 flex-col">
        {activeKey() === "local_pack" ? (
          <LocalPackPane
            preview={() => localPreview()}
            instanceName={() => localName()}
            onInstanceNameChange={(val) => localName.set(val)}
            includePipackTheme={() => includePipackTheme()}
            onIncludePipackThemeChange={(checked) => includePipackTheme.set(checked)}
            busy={() => localBusy()}
            error={() => localError()}
            onPickFile={handlePickLocalPack}
            onConfirmImport={handleImportLocalPack}
          />
        ) : activeKey() === "external_guide" ? (
          <ExternalGuidePane
            scanning={() => pickingFolder()}
            error={() => activeScanError()}
            onPickFolder={handlePickExternalFolder}
          />
        ) : (
          <ExternalInstancesPane
            launcherKind={activeKind}
            rootPath={() => activeRootPath()}
            instances={activeInstances}
            selectedIds={activeSelectedIds}
            onToggleSelection={toggleExternalSelection}
            onSetSelectedIds={setExternalSelectedIds}
            selectedPathsByInstance={activeSelectedPathsMap}
            onToggleContentPath={handleToggleContentPath}
            onSetInstanceContentPaths={handleSetInstanceContentPaths}
            expandedIds={activeExpandedIds}
            onToggleExpanded={toggleExternalExpanded}
            scanning={isActiveRootScanning}
            scanError={activeScanError}
            importing={() => importingExternal()}
            onPickFolder={handlePickExternalFolder}
            onImportSelected={() => void handleImportSelectedExternal()}
          />
        )}
      </View>
    </View>
  );
}
