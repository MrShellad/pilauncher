import { Text, View, signal } from "nsh";
import {
  Button,
  CalloutBanner,
  Checkbox,
  EmptyState,
  ListItem,
  ScrollArea,
  Spinner,
} from "nsh-oreui";
import type { ExternalContentItemDto, ExternalInstanceSummaryDto } from "../../bridge";
import { formatLoaderLabel } from "../../data/gameVersions";
import { useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import { pxBorder, rem, scaled } from "../../layout/uiScale";
import {
  IMPORT_SCOPE_ID,
  formatBytes,
  formatLauncherKindLabel,
  loaderBadgeMeta,
} from "./importHelpers";

export interface ExternalInstancesPaneProps {
  launcherKind: () => string | null;
  rootPath: () => string;
  instances: () => ExternalInstanceSummaryDto[];
  selectedIds: () => string[];
  onToggleSelection: (sourceId: string) => void;
  onSetSelectedIds: (ids: string[]) => void;
  selectedPathsByInstance: () => Record<string, string[]>;
  onToggleContentPath: (sourceId: string, relativePath: string, checked: boolean) => void;
  onSetInstanceContentPaths: (sourceId: string, paths: string[]) => void;
  expandedIds: () => string[];
  onToggleExpanded: (sourceId: string) => void;
  scanning: () => boolean;
  scanError: () => string | null;
  importing: () => boolean;
  onPickFolder: () => void;
  onImportSelected: () => void;
}

type InstanceFilter = "all" | "isolated" | "modded";

const CONTENT_CATEGORY_ORDER: readonly { kind: string; labelKey: string }[] = [
  { kind: "mods", labelKey: "import.external.cat_mods" },
  { kind: "saves", labelKey: "import.external.cat_saves" },
  { kind: "resource_packs", labelKey: "import.external.cat_resource_packs" },
  { kind: "shader_packs", labelKey: "import.external.cat_shader_packs" },
  { kind: "config", labelKey: "import.external.cat_config" },
  { kind: "screenshots", labelKey: "import.external.cat_screenshots" },
  { kind: "other", labelKey: "import.external.cat_other" },
];

/** Quiet, dark-tinted OreUI pill so badges never overpower the green primary CTA. */
function QuietBadge(props: { tone: "green" | "amber" | "neutral"; label: string }) {
  const palette =
    props.tone === "green"
      ? { bg: "#1F3325", border: "#2E5938", fg: "#8CE370" }
      : props.tone === "amber"
        ? { bg: "#362A1A", border: "#755526", fg: "#F2C36B" }
        : { bg: "#262729", border: "#1E1E1F", fg: "#B1B2B5" };
  return (
    <View
      style={{
        paddingHorizontal: scaled(7),
        paddingVertical: scaled(2),
        backgroundColor: palette.bg,
        borderWidth: pxBorder(2),
        borderColor: palette.border,
        flexShrink: 0,
      }}
    >
      <Text style={{ ...TYPO.caption, color: palette.fg }}>{props.label}</Text>
    </View>
  );
}

/**
 * Official Bedrock 1.27 7-block pixel-art Accordion chevron (`14 × 8pt` = `7u × 4u`, matching
 * `nsh-oreui`'s native `Accordion` component 1:1): `∧` when expanded, `∨` when collapsed.
 */
function PixelAccordionChevron(props: { expanded: () => boolean }) {
  const u = pxBorder(2);
  const cols = [0, 1, 2, 3, 4, 5, 6];
  return (
    <View
      style={{
        position: "relative",
        width: u * 7,
        height: u * 4,
        flexShrink: 0,
      }}
    >
      {cols.map((col) => {
        const dist = Math.abs(col - 3);
        return (
          <View
            style={{
              position: "absolute",
              left: col * u,
              top: (props.expanded() ? dist : 3 - dist) * u,
              width: u,
              height: u,
              backgroundColor: "#FFFFFF",
            }}
          />
        );
      })}
    </View>
  );
}

function ContentItemRow(props: {
  item: ExternalContentItemDto;
  instanceGameVersion: string;
  checked: () => boolean;
  focusKey: string;
  onToggle: (checked: boolean) => void;
}) {
  const item = props.item;
  const checkFocus = useFocusable(IMPORT_SCOPE_ID, props.focusKey, {
    onActivate: () => props.onToggle(!props.checked()),
  });
  const versionMatches =
    Boolean(item.versionHint) &&
    item.versionHint!.trim().toLowerCase() === props.instanceGameVersion.trim().toLowerCase();

  const displayLabel =
    item.relativePath === "__modded_bundle__"
      ? t("import.external.modded_bundle_label")
      : item.label;

  return (
    <View
      style={{
        width: "100%",
        paddingHorizontal: rem(1.2),
        paddingVertical: rem(0.7),
        backgroundColor: "#2E2F31",
        borderWidth: pxBorder(2),
        borderColor: "#1E1E1F",
        flexDirection: "row",
        flexWrap: "wrap",
        alignItems: "center",
        justifyContent: "space-between",
        gap: scaled(10),
      }}
    >
      <View
        style={{
          flex: 1,
          minWidth: scaled(200),
          flexDirection: "column",
          gap: scaled(4),
        }}
      >
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            gap: scaled(8),
          }}
        >
          <Checkbox
            {...checkFocus}
            checked={props.checked()}
            onChange={({ checked }) => props.onToggle(checked)}
          >
            {displayLabel}
          </Checkbox>

          {item.versionHint ? (
            <QuietBadge
              tone={versionMatches ? "green" : "amber"}
              label={t("import.external.world_version_tag", { version: item.versionHint })}
            />
          ) : null}
        </View>

        {item.detailHint ? (
          <Text style={{ ...TYPO.caption, color: "#9A9C9F", paddingLeft: scaled(30) }}>
            {item.detailHint}
          </Text>
        ) : null}
      </View>

      <Text style={{ ...TYPO.caption, color: "#C5C7CA", flexShrink: 0 }}>
        {t("import.external.item_meta_files_size", {
          count: item.fileCount,
          size: formatBytes(item.sizeBytes),
        })}
      </Text>
    </View>
  );
}

/**
 * Refined Bedrock 1.27 Instance Accordion:
 * - Outer left `#52C41A` selection accent spans the entire header edge (no awkward double middle seam).
 * - Left `<Checkbox>` toggles instance selection; clicking the header bar folds/unfolds with the
 *   official 7-block pixel-art `∧ / ∨` chevron.
 * - Expanded disclosure body includes an inline isolation/shared notice + grouped worlds, complete
 *   mod+config bundle, resourcepacks, shaderpacks, configs, and screenshots with exact folder sizes.
 */
function ExternalInstanceAccordion(props: {
  instance: ExternalInstanceSummaryDto;
  index: number;
  isPicked: () => boolean;
  isExpanded: () => boolean;
  selectedPaths: () => string[];
  onTogglePick: () => void;
  onToggleExpand: () => void;
  onToggleContentPath: (relativePath: string, checked: boolean) => void;
  onSetContentPaths: (paths: string[]) => void;
}) {
  const inst = props.instance;
  const badge = loaderBadgeMeta(inst.loaderKind);

  const pickCheckFocus = useFocusable(IMPORT_SCOPE_ID, `import.external.pick.${props.index}`, {
    onActivate: props.onTogglePick,
  });
  const headerFoldFocus = useFocusable(IMPORT_SCOPE_ID, `import.external.fold.${props.index}`, {
    onActivate: props.onToggleExpand,
  });
  const selectAllItemsFocus = useFocusable(
    IMPORT_SCOPE_ID,
    `import.external.items_all.${props.index}`,
    {
      onActivate: () => props.onSetContentPaths(inst.contentItems.map((it) => it.relativePath)),
    },
  );
  const clearItemsFocus = useFocusable(
    IMPORT_SCOPE_ID,
    `import.external.items_clear.${props.index}`,
    {
      onActivate: () => props.onSetContentPaths([]),
    },
  );

  const isPathChecked = (relPath: string): boolean => props.selectedPaths().includes(relPath);

  const selectedSummary = () => {
    const picked = new Set(props.selectedPaths());
    let count = 0;
    let bytes = 0;
    for (const it of inst.contentItems) {
      if (picked.has(it.relativePath)) {
        count += 1;
        bytes += it.sizeBytes || 0;
      }
    }
    return { count, bytes };
  };

  /**
   * Tri-state parent checkbox model:
   * - `"unchecked"`: instance is not selected for import
   * - `"all"`: instance is selected AND every associated content item is selected (✓)
   * - `"partial"`: instance is selected AND user manually customized a subset of items (solid dot ●)
   */
  const parentCheckState = (): "unchecked" | "all" | "partial" => {
    if (!props.isPicked()) return "unchecked";
    if (inst.contentItems.length === 0) return "all";
    return selectedSummary().count === inst.contentItems.length ? "all" : "partial";
  };

  const descriptionText = () => {
    const base = `Minecraft ${inst.gameVersion} · ${formatLoaderLabel(inst.loaderKind, inst.loaderVersion)}`;
    if (inst.contentItems.length === 0) return base;
    const { count } = selectedSummary();
    return `${base} · ${t("import.external.accordion_items_summary", {
      selected: count,
      total: inst.contentItems.length,
    })}`;
  };

  const dataLabelText = () => {
    const { bytes } = selectedSummary();
    return bytes > 0 ? formatBytes(bytes) : t("import.external.config_only_badge");
  };

  return (
    <View
      style={{
        width: "100%",
        flexDirection: "column",
        marginTop: props.index === 0 ? 0 : scaled(6),
      }}
    >
      {/* Unified Accordion Header Bar */}
      <View
        style={{
          width: "100%",
          flexDirection: "row",
          alignItems: "stretch",
          position: "relative",
        }}
      >
        {/* Flush Left Tri-State Checkbox Cell: ✓ (all) / ● (partial custom) / ☐ (unchecked) */}
        <View
          style={{
            flexShrink: 0,
            paddingLeft: rem(1.2),
            paddingRight: rem(1.0),
            backgroundColor: "#48494A",
            borderWidth: pxBorder(2),
            borderRightWidth: 0,
            borderColor: "#1E1E1F",
            borderLeftColor: props.isPicked() ? "#52C41A" : "#1E1E1F",
            borderLeftWidth: props.isPicked() ? pxBorder(4) : pxBorder(2),
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <View
            style={{
              position: "relative",
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <Checkbox
              {...pickCheckFocus}
              checked={parentCheckState() === "all"}
              indeterminate={parentCheckState() === "partial"}
              accessibilityLabel={inst.name}
              onChange={() => props.onTogglePick()}
            />
            {parentCheckState() === "partial" ? (
              <View
                style={{
                  position: "absolute",
                  top: 0,
                  left: 0,
                  right: 0,
                  bottom: 0,
                  alignItems: "center",
                  justifyContent: "center",
                  pointerEvents: "none",
                }}
              >
                <View
                  style={{
                    width: scaled(12),
                    height: scaled(12),
                    marginBottom: pxBorder(1),
                    backgroundColor: "#3C8527",
                    alignItems: "center",
                    justifyContent: "center",
                  }}
                >
                  <View
                    style={{
                      width: scaled(7),
                      height: scaled(7),
                      borderRadius: scaled(4),
                      backgroundColor: "#FFFFFF",
                    }}
                  />
                </View>
              </View>
            ) : null}
          </View>
        </View>

        <View class="flex-1 min-w-0">
          <ListItem
            {...headerFoldFocus}
            title={inst.name}
            description={descriptionText()}
            isSelected={false}
            onPress={props.onToggleExpand}
            leading={
              <View
                style={{
                  width: scaled(32),
                  height: scaled(32),
                  borderWidth: pxBorder(2),
                  borderColor: badge.border,
                  backgroundColor: badge.bg,
                  alignItems: "center",
                  justifyContent: "center",
                  flexShrink: 0,
                }}
              >
                <Text style={{ ...TYPO.caption, color: badge.fg }}>{badge.short}</Text>
              </View>
            }
            trailing={
              <View
                style={{
                  flexDirection: "row",
                  alignItems: "center",
                  gap: scaled(12),
                  flexShrink: 0,
                }}
              >
                <QuietBadge
                  tone={inst.isVersionIsolated ? "green" : "amber"}
                  label={
                    inst.isVersionIsolated
                      ? t("import.external.isolated_dir_badge")
                      : t("import.external.shared_dir_badge")
                  }
                />

                <Text
                  style={{
                    ...TYPO.caption,
                    color: selectedSummary().bytes > 0 ? "#FFFFFF" : "#9A9C9F",
                    minWidth: scaled(68),
                    textAlign: "right",
                  }}
                >
                  {dataLabelText()}
                </Text>

                {/* Official Bedrock 1.27 7-block pixel-art fold chevron (∧ / ∨) */}
                <View style={{ paddingLeft: scaled(2) }}>
                  <PixelAccordionChevron expanded={props.isExpanded} />
                </View>
              </View>
            }
          />
        </View>
      </View>

      {/* Accordion Collapsible Body */}
      {props.isExpanded() ? (
        <View
          style={{
            width: "100%",
            marginTop: -pxBorder(2),
            padding: rem(1.2),
            backgroundColor: "#262729",
            borderWidth: pxBorder(2),
            borderColor: "#1E1E1F",
            flexDirection: "column",
            gap: rem(0.9),
          }}
        >
          {inst.contentItems.length === 0 ? (
            <Text style={TYPO.meta}>{t("import.external.accordion_empty_items")}</Text>
          ) : (
            <View style={{ width: "100%", flexDirection: "column", gap: rem(0.9) }}>
              {/* Sleek inline status + quick actions */}
              <View
                style={{
                  width: "100%",
                  paddingBottom: rem(0.7),
                  borderBottomWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  flexDirection: "row",
                  flexWrap: "wrap",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: scaled(8),
                }}
              >
                <Text
                  style={{
                    ...TYPO.caption,
                    color: inst.isVersionIsolated ? "#9A9C9F" : "#F2C36B",
                    flex: 1,
                    minWidth: scaled(200),
                  }}
                >
                  {inst.isVersionIsolated
                    ? t("import.external.accordion_isolated_hint")
                    : t("import.external.accordion_shared_hint", { version: inst.gameVersion })}
                </Text>
                <View style={{ flexDirection: "row", alignItems: "center", gap: scaled(6) }}>
                  <Button
                    {...selectAllItemsFocus}
                    variant="neutral"
                    size="sm"
                    onPress={() =>
                      props.onSetContentPaths(inst.contentItems.map((it) => it.relativePath))
                    }
                  >
                    {t("import.external.accordion_select_all_items")}
                  </Button>
                  <Button
                    {...clearItemsFocus}
                    variant="neutral"
                    size="sm"
                    onPress={() => props.onSetContentPaths([])}
                  >
                    {t("import.external.accordion_clear_items")}
                  </Button>
                </View>
              </View>

              {/* Grouped categories */}
              {CONTENT_CATEGORY_ORDER.map((cat) => {
                const groupItems = inst.contentItems.filter((it) => it.kind === cat.kind);
                if (groupItems.length === 0) return null;
                const groupTotalBytes = groupItems.reduce((acc, it) => acc + it.sizeBytes, 0);
                return (
                  <View
                    style={{
                      width: "100%",
                      flexDirection: "column",
                      gap: scaled(6),
                    }}
                  >
                    <View
                      style={{
                        width: "100%",
                        flexDirection: "row",
                        alignItems: "center",
                        justifyContent: "space-between",
                        paddingHorizontal: scaled(2),
                      }}
                    >
                      <Text style={{ ...TYPO.caption, color: "#9A9C9F" }}>{t(cat.labelKey)}</Text>
                      <Text style={{ ...TYPO.caption, color: "#8C8D90" }}>
                        {formatBytes(groupTotalBytes)}
                      </Text>
                    </View>

                    <View style={{ width: "100%", flexDirection: "column", gap: scaled(4) }}>
                      {groupItems.map((item, itemIdx) => (
                        <ContentItemRow
                          item={item}
                          instanceGameVersion={inst.gameVersion}
                          checked={() => isPathChecked(item.relativePath)}
                          focusKey={`import.external.item.${props.index}.${cat.kind}.${itemIdx}`}
                          onToggle={(checked) =>
                            props.onToggleContentPath(item.relativePath, checked)
                          }
                        />
                      ))}
                    </View>
                  </View>
                );
              })}
            </View>
          )}
        </View>
      ) : null}
    </View>
  );
}

/**
 * Refined three-section external launcher migration pane:
 * 1. Sleek Top Bar: real launcher title + muted count badge + conditional dark filter pills (hidden when <= 1 instance).
 * 2. Middle Independent `ScrollArea`: per-instance Accordions with complete mod+config bundle, per-world `level.dat`
 *    version badges, resourcepacks/shaderpacks/screenshots, and exact folder sizes.
 * 3. Ultra-Sleek Single-Row Sticky Footer: live totals + read-only reassurance + green primary CTA.
 */
export function ExternalInstancesPane(props: ExternalInstancesPaneProps) {
  const filter = signal<InstanceFilter>("all");

  const filteredInstances = (): ExternalInstanceSummaryDto[] => {
    const mode = filter();
    return props.instances().filter((inst) => {
      if (mode === "isolated") return inst.isVersionIsolated;
      if (mode === "modded") return inst.loaderKind.toLowerCase() !== "vanilla";
      return true;
    });
  };

  const isolatedCount = () => props.instances().filter((i) => i.isVersionIsolated).length;
  const moddedCount = () =>
    props.instances().filter((i) => i.loaderKind.toLowerCase() !== "vanilla").length;

  const selectedItems = () => {
    const ids = props.selectedIds();
    return props.instances().filter((i) => ids.includes(i.sourceId));
  };

  const selectedTotals = () => {
    const pathMap = props.selectedPathsByInstance();
    let totalBytes = 0;
    let totalContentCount = 0;
    for (const inst of selectedItems()) {
      const picked = new Set(pathMap[inst.sourceId] ?? []);
      for (const item of inst.contentItems) {
        if (picked.has(item.relativePath)) {
          totalBytes += item.sizeBytes || 0;
          totalContentCount += 1;
        }
      }
    }
    return { totalBytes, totalContentCount };
  };

  const allFilteredSelected = () => {
    const list = filteredInstances();
    const ids = props.selectedIds();
    return list.length > 0 && list.every((i) => ids.includes(i.sourceId));
  };

  const handleToggleSelectAll = () => {
    const list = filteredInstances();
    const cur = props.selectedIds();
    if (allFilteredSelected()) {
      const visibleIds = new Set(list.map((i) => i.sourceId));
      props.onSetSelectedIds(cur.filter((id) => !visibleIds.has(id)));
    } else {
      const next = new Set(cur);
      for (const item of list) next.add(item.sourceId);
      props.onSetSelectedIds(Array.from(next));
    }
  };

  const toggleAllFocus = useFocusable(IMPORT_SCOPE_ID, "import.external.toggle_all_btn", {
    isDisabled: () => filteredInstances().length === 0,
    onActivate: handleToggleSelectAll,
  });
  const filterAllFocus = useFocusable(IMPORT_SCOPE_ID, "import.external.filter.all", {
    onActivate: () => filter.set("all"),
  });
  const filterIsoFocus = useFocusable(IMPORT_SCOPE_ID, "import.external.filter.isolated", {
    isDisabled: () => isolatedCount() === 0,
    onActivate: () => filter.set("isolated"),
  });
  const filterModFocus = useFocusable(IMPORT_SCOPE_ID, "import.external.filter.modded", {
    isDisabled: () => moddedCount() === 0,
    onActivate: () => filter.set("modded"),
  });
  const confirmBtnFocus = useFocusable(IMPORT_SCOPE_ID, "import.external.confirm_btn", {
    isDisabled: () => props.importing() || props.selectedIds().length === 0,
    onActivate: props.onImportSelected,
  });
  const emptyPickFocus = useFocusable(IMPORT_SCOPE_ID, "import.external.empty_pick_btn", {
    onActivate: props.onPickFolder,
  });
  const filterResetFocus = useFocusable(IMPORT_SCOPE_ID, "import.external.filter_reset_btn", {
    onActivate: () => filter.set("all"),
  });

  const headerTitle = () => {
    const launcherLabel = formatLauncherKindLabel(props.launcherKind());
    return launcherLabel
      ? t("import.external.pane_title_named", { launcher: launcherLabel })
      : t("import.external.pane_title");
  };

  return (
    <View class="flex-1 min-h-0 flex-col gap-3 w-full">
      {/* 1. Sleek Top Bar (hides filter row & select-all when <= 1 instance) */}
      <View
        style={{
          flexShrink: 0,
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          paddingHorizontal: rem(1.5),
          paddingVertical: rem(1.1),
          flexDirection: "column",
          gap: rem(0.9),
        }}
      >
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: scaled(10),
          }}
        >
          <View class="flex-1 min-w-0 flex-col" style={{ gap: scaled(4) }}>
            <View
              style={{
                flexDirection: "row",
                flexWrap: "wrap",
                alignItems: "center",
                gap: scaled(8),
              }}
            >
              <Text style={TYPO.heading}>{headerTitle()}</Text>
              {props.instances().length > 0 ? (
                <QuietBadge
                  tone="neutral"
                  label={t("import.external.scanned_count_badge", {
                    count: props.instances().length,
                  })}
                />
              ) : null}
            </View>
            {props.rootPath() ? (
              <Text class="truncate" style={TYPO.caption}>
                {props.rootPath()}
              </Text>
            ) : null}
          </View>

          {props.instances().length > 1 ? (
            <View style={{ flexDirection: "row", alignItems: "center", gap: scaled(8) }}>
              <Button
                {...toggleAllFocus}
                variant="neutral"
                size="sm"
                isDisabled={filteredInstances().length === 0}
                onPress={handleToggleSelectAll}
              >
                {allFilteredSelected()
                  ? t("import.external.deselect_all_cta")
                  : t("import.external.select_all_cta")}
              </Button>
            </View>
          ) : null}
        </View>

        {props.instances().length > 1 ? (
          <View
            style={{
              flexDirection: "row",
              flexWrap: "wrap",
              alignItems: "center",
              gap: scaled(8),
            }}
          >
            <Button
              {...filterAllFocus}
              variant={filter() === "all" ? "primary" : "neutral"}
              size="sm"
              onPress={() => filter.set("all")}
            >
              {t("import.external.filter_all", { count: props.instances().length })}
            </Button>
            <Button
              {...filterIsoFocus}
              variant={filter() === "isolated" ? "primary" : "neutral"}
              size="sm"
              isDisabled={isolatedCount() === 0}
              onPress={() => filter.set("isolated")}
            >
              {t("import.external.filter_isolated", { count: isolatedCount() })}
            </Button>
            <Button
              {...filterModFocus}
              variant={filter() === "modded" ? "primary" : "neutral"}
              size="sm"
              isDisabled={moddedCount() === 0}
              onPress={() => filter.set("modded")}
            >
              {t("import.external.filter_modded", { count: moddedCount() })}
            </Button>
          </View>
        ) : null}
      </View>

      {/* 2. Middle Independent ScrollArea with Per-Instance Accordions */}
      <View class="flex-1 min-h-0 w-full">
        <ScrollArea accessibilityLabel={t("import.content_a11y")}>
          <View class="flex-col gap-2 w-full pb-2">
            {props.scanError() ? (
              <CalloutBanner
                tone="danger"
                title={t("import.error_title")}
                description={props.scanError() ?? ""}
              />
            ) : null}

            {props.instances().length === 0 ? (
              props.scanning() ? (
                <View
                  style={{
                    width: "100%",
                    paddingHorizontal: rem(2.0),
                    paddingVertical: rem(3.0),
                    backgroundColor: "#313233",
                    borderWidth: pxBorder(2),
                    borderColor: "#1E1E1F",
                    flexDirection: "column",
                    alignItems: "center",
                    gap: rem(1.0),
                  }}
                >
                  <Spinner size={28} accessibilityLabel={t("import.external.scanning_title")} />
                  <Text style={TYPO.bodyActive}>{t("import.external.scanning_title")}</Text>
                  <Text style={TYPO.caption}>{t("import.external.scanning_desc")}</Text>
                </View>
              ) : (
                <EmptyState
                  title={t("import.external.empty_title")}
                  description={t("import.external.empty_desc")}
                  bordered={true}
                  action={
                    <View style={{ width: "100%", maxWidth: scaled(340) }}>
                      <Button
                        {...emptyPickFocus}
                        variant="primary"
                        size="md"
                        fullWidth={true}
                        onPress={props.onPickFolder}
                      >
                        {t("import.external.pick_folder_cta")}
                      </Button>
                    </View>
                  }
                />
              )
            ) : filteredInstances().length === 0 ? (
              <EmptyState
                title={t("import.external.filter_empty_title")}
                description={t("import.external.filter_empty_desc")}
                bordered={true}
                action={
                  <View style={{ width: "100%", maxWidth: scaled(260) }}>
                    <Button
                      {...filterResetFocus}
                      variant="secondary"
                      size="sm"
                      fullWidth={true}
                      onPress={() => filter.set("all")}
                    >
                      {t("import.external.filter_all", { count: props.instances().length })}
                    </Button>
                  </View>
                }
              />
            ) : (
              <View class="flex-col w-full">
                {filteredInstances().map((inst, idx) => (
                  <ExternalInstanceAccordion
                    instance={inst}
                    index={idx}
                    isPicked={() => props.selectedIds().includes(inst.sourceId)}
                    isExpanded={() => props.expandedIds().includes(inst.sourceId)}
                    selectedPaths={() => props.selectedPathsByInstance()[inst.sourceId] ?? []}
                    onTogglePick={() => props.onToggleSelection(inst.sourceId)}
                    onToggleExpand={() => props.onToggleExpanded(inst.sourceId)}
                    onToggleContentPath={(relPath, checked) =>
                      props.onToggleContentPath(inst.sourceId, relPath, checked)
                    }
                    onSetContentPaths={(paths) =>
                      props.onSetInstanceContentPaths(inst.sourceId, paths)
                    }
                  />
                ))}
              </View>
            )}
          </View>
        </ScrollArea>
      </View>

      {/* 3. Ultra-Sleek Single-Row Sticky Footer Dock */}
      {props.instances().length > 0 ? (
        <View
          style={{
            flexShrink: 0,
            backgroundColor: "#2A2B2D",
            borderWidth: pxBorder(2),
            borderColor: "#1E1E1F",
            paddingHorizontal: rem(1.4),
            paddingVertical: rem(1.0),
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: scaled(12),
          }}
        >
          {(() => {
            const { totalBytes, totalContentCount } = selectedTotals();
            return (
              <View class="flex-1 min-w-0 flex-col" style={{ gap: scaled(2) }}>
                <Text style={TYPO.meta}>
                  {totalBytes > 0
                    ? t("import.external.footer_summary_items_bytes", {
                        count: selectedItems().length,
                        items: totalContentCount,
                        size: formatBytes(totalBytes),
                      })
                    : t("import.external.footer_summary_config", {
                        count: selectedItems().length,
                      })}
                </Text>
                <Text style={{ ...TYPO.caption, color: "#8C8D90" }}>
                  {t("import.external.footer_readonly_reassurance")}
                </Text>
              </View>
            );
          })()}

          <View style={{ minWidth: scaled(210) }}>
            <Button
              {...confirmBtnFocus}
              variant="primary"
              size="md"
              fullWidth={true}
              isLoading={props.importing()}
              isDisabled={selectedItems().length === 0}
              onPress={props.onImportSelected}
            >
              {t("import.external.confirm_import_cta", {
                count: selectedItems().length,
              })}
            </Button>
          </View>
        </View>
      ) : null}
    </View>
  );
}
