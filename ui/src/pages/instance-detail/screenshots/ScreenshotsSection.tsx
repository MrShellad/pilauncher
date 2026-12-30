import { Text, View } from "nsh";
import {
  Button,
  Dialog,
  EmptyState,
  IconButton,
  Spinner,
  TextField,
} from "nsh-oreui";
import {
  BedrockSettingsSheet,
  SettingsDivider,
} from "../../../components/BedrockSettingsSheet";
import { OreIcon } from "../../../components/OreIcon";
import {
  FocusableSegmentedControl,
  FocusableSelect,
  useFocusScope,
  useFocusable,
  useTextFieldFocus,
} from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { safeViewportSize } from "../../../layout/windowChrome";
import type { InstanceDetailStore } from "../instanceDetailState";
import { ScreenshotCard } from "./ScreenshotCard";
import { ScreenshotLightbox } from "./ScreenshotLightbox";
import {
  SCREENSHOT_SORT_OPTIONS,
  labelToScreenshotSort,
  screenshotSortToLabel,
  type ScreenshotFilterTab,
} from "./screenshotsState";

function computeGalleryColumns(viewportWidth: number): number {
  if (viewportWidth >= 1560) return 4;
  if (viewportWidth >= 1060) return 3;
  return 2;
}

function chunkIntoRows<T>(items: readonly T[], cols: number): T[][] {
  const rows: T[][] = [];
  for (let i = 0; i < items.length; i += cols) {
    rows.push(items.slice(i, i + cols));
  }
  return rows;
}

/**
 * 7. 实例截图管理（Screenshots Management）
 *
 * Pure filesystem gallery over `instances/<slug>/screenshots/`:
 * - Top Action Bar: `打开目录` + `多选管理` (switches cleanly to batch export/delete bar) + Sort Select + Refresh;
 * - Search & 4-state time filter (`全部` / `今日` / `近 7 天` / `本月`);
 * - Responsive 2/3/4-column flat `2px #1E1E1F` 16:9 screenshot gallery cards (zero inline button clutter);
 * - Full-viewport OreUI Lightbox preview with clipboard copy, one-click `设为启动器壁纸`, desktop export,
 *   reveal in folder, and safe double-confirmed deletion.
 */
export function ScreenshotsSection(props: { store: InstanceDetailStore }) {
  const { store } = props;
  const inst = () => store.instance();
  const shotsStore = store.getScreenshotsStore();
  const DELETE_SHOT_SCOPE_ID = "dialog.delete_screenshot";

  useFocusScope(
    {
      id: DELETE_SHOT_SCOPE_ID,
      trap: true,
      defaultFocusId: "delete_screenshot.cancel",
      onBack: () => {
        if (!shotsStore.deleting()) shotsStore.pendingDeleteFiles.set([]);
      },
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("instanceDetail.screenshots.legend_cancel_delete") },
      ],
    },
    () => shotsStore.pendingDeleteFiles().length > 0,
  );

  const confirmDeleteFocus = useFocusable(
    DELETE_SHOT_SCOPE_ID,
    "delete_screenshot.confirm",
    {
      isDisabled: () => shotsStore.deleting(),
      onActivate: () => void shotsStore.confirmDelete(),
    },
  );
  const cancelDeleteFocus = useFocusable(
    DELETE_SHOT_SCOPE_ID,
    "delete_screenshot.cancel",
    {
      autoFocus: true,
      isDisabled: () => shotsStore.deleting(),
      onActivate: () => shotsStore.pendingDeleteFiles.set([]),
    },
  );

  const openDirFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.open_dir",
    {
      isDisabled: () => shotsStore.selectionMode(),
      onActivate: () => void shotsStore.openScreenshotsDir(),
    },
  );
  const selectModeFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.select_mode",
    {
      isDisabled: () =>
        shotsStore.selectionMode() || shotsStore.screenshots().length === 0,
      onActivate: shotsStore.toggleSelectionMode,
    },
  );
  const refreshFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.refresh",
    {
      isDisabled: () => shotsStore.selectionMode(),
      onActivate: () => void shotsStore.refresh(),
    },
  );
  const selectAllFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.select_all",
    {
      isDisabled: () => !shotsStore.selectionMode(),
      onActivate: shotsStore.toggleSelectAllVisible,
    },
  );
  const batchExportFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.batch_export",
    {
      isDisabled: () =>
        !shotsStore.selectionMode() ||
        shotsStore.selectedFiles().length === 0 ||
        shotsStore.exporting(),
      onActivate: () =>
        void shotsStore.exportScreenshots(shotsStore.selectedFiles()),
    },
  );
  const batchDeleteFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.batch_delete",
    {
      isDisabled: () =>
        !shotsStore.selectionMode() ||
        shotsStore.selectedFiles().length === 0 ||
        shotsStore.deleting(),
      onActivate: () => shotsStore.requestDelete(shotsStore.selectedFiles()),
    },
  );
  const exitSelectFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.exit_select",
    {
      isDisabled: () => !shotsStore.selectionMode(),
      onActivate: shotsStore.toggleSelectionMode,
    },
  );
  const searchFocus = useTextFieldFocus(
    "instance_detail",
    "instance_detail.screenshots.search",
  );
  const emptyOpenDirFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.empty_open_dir",
    {
      isDisabled: () => shotsStore.screenshots().length > 0,
      onActivate: () => void shotsStore.openScreenshotsDir(),
    },
  );
  const resetFilterFocus = useFocusable(
    "instance_detail",
    "instance_detail.screenshots.reset_filters",
    {
      isDisabled: () => !hasActiveFilter() || visibleShots().length > 0,
      onActivate: shotsStore.resetFilters,
    },
  );

  const counts = () => shotsStore.counts();
  const visibleShots = () => shotsStore.filteredScreenshots();
  const hasActiveFilter = () =>
    shotsStore.filterTab() !== "all" ||
    shotsStore.searchQuery().trim().length > 0;
  const uiScale = () => store.settings().uiScale || 1;
  const actionBtnWidth = () => Math.round(148 * uiScale());
  const columns = () => computeGalleryColumns(safeViewportSize().width);
  const thumbHeight = () => {
    const cols = columns();
    const safeW = safeViewportSize().width;
    const rightPaneWidth = Math.max(320, safeW - Math.min(390, Math.round(safeW * 0.36)));
    const cardW = (rightPaneWidth - 32 - (cols - 1) * 12) / cols;
    return Math.round(Math.max(96, Math.min(180, cardW * (9 / 16))));
  };
  const pendingDelete = () => shotsStore.pendingDeleteFiles();

  return (
    <View class="flex-col gap-3 w-full">
      <BedrockSettingsSheet>
        {/* Zone 1: Top Action Bar (Normal Mode vs Multi-Select Batch Mode) */}
        <View
          style={{
            width: "100%",
            paddingHorizontal: 16,
            paddingVertical: 14,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 12,
            flexWrap: "wrap",
          }}
        >
          {shotsStore.selectionMode() ? (
            <View class="flex-row items-center justify-between gap-3 w-full flex-wrap">
              <View class="flex-row items-center gap-2 flex-wrap">
                <Text style={TYPO.bodyActive}>
                  {t("instanceDetail.screenshots.selected_count", {
                    count: shotsStore.selectedFiles().length,
                  })}
                </Text>

                <View style={{ width: Math.round(112 * uiScale()) }}>
                  <Button
                    {...selectAllFocus}
                    variant="neutral"
                    size="md"
                    fullWidth={true}
                    onPress={shotsStore.toggleSelectAllVisible}
                  >
                    {t("instanceDetail.screenshots.select_all")}
                  </Button>
                </View>

                <View style={{ width: actionBtnWidth() }}>
                  <Button
                    {...batchExportFocus}
                    variant="primary"
                    size="md"
                    fullWidth={true}
                    isLoading={shotsStore.exporting()}
                    isDisabled={shotsStore.selectedFiles().length === 0}
                    prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
                    onPress={() =>
                      void shotsStore.exportScreenshots(
                        shotsStore.selectedFiles(),
                      )
                    }
                  >
                    {t("instanceDetail.screenshots.batch_export")}
                  </Button>
                </View>

                <View style={{ width: actionBtnWidth() }}>
                  <Button
                    {...batchDeleteFocus}
                    variant="danger"
                    size="md"
                    fullWidth={true}
                    isDisabled={
                      shotsStore.selectedFiles().length === 0 ||
                      shotsStore.deleting()
                    }
                    prefix={<OreIcon name="trash" size={16} color="#FFFFFF" />}
                    onPress={() =>
                      shotsStore.requestDelete(shotsStore.selectedFiles())
                    }
                  >
                    {t("instanceDetail.screenshots.batch_delete")}
                  </Button>
                </View>
              </View>

              <View style={{ width: Math.round(104 * uiScale()), flexShrink: 0 }}>
                <Button
                  {...exitSelectFocus}
                  variant="secondary"
                  size="md"
                  fullWidth={true}
                  onPress={shotsStore.toggleSelectionMode}
                >
                  {t("common.done")}
                </Button>
              </View>
            </View>
          ) : (
            <View class="flex-row items-center justify-between gap-3 w-full flex-wrap">
              <View class="flex-row items-center gap-2 flex-wrap">
                <View style={{ width: actionBtnWidth() }}>
                  <Button
                    {...openDirFocus}
                    variant="neutral"
                    size="md"
                    fullWidth={true}
                    prefix={
                      <OreIcon name="package-open" size={16} color="#FFFFFF" />
                    }
                    onPress={() => void shotsStore.openScreenshotsDir()}
                  >
                    {t("instanceDetail.screenshots.open_dir")}
                  </Button>
                </View>

                <View style={{ width: actionBtnWidth() }}>
                  <Button
                    {...selectModeFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isDisabled={shotsStore.screenshots().length === 0}
                    prefix={
                      <OreIcon name="check" size={16} color="#1E1E1F" />
                    }
                    onPress={shotsStore.toggleSelectionMode}
                  >
                    {t("instanceDetail.screenshots.select_mode")}
                  </Button>
                </View>
              </View>

              <View class="flex-row items-center gap-2 shrink-0">
                <View style={{ width: Math.round(148 * uiScale()) }}>
                  <FocusableSelect
                    scopeId="instance_detail"
                    focusId="instance_detail.screenshots.sort"
                    size="md"
                    value={() => screenshotSortToLabel(shotsStore.sortMode())}
                    options={() =>
                      SCREENSHOT_SORT_OPTIONS.map((opt) => ({
                        value: opt.label,
                      }))
                    }
                    accessibilityLabel={t("instanceDetail.screenshots.sort_a11y")}
                    onChange={(label) =>
                      shotsStore.sortMode.set(labelToScreenshotSort(label))
                    }
                  />
                </View>

                <IconButton
                  {...refreshFocus}
                  variant="neutral"
                  size="md"
                  accessibilityLabel={t("instanceDetail.screenshots.refresh_a11y")}
                  onPress={() => void shotsStore.refresh()}
                >
                  <OreIcon name="refresh-cw" size={16} color="#FFFFFF" />
                </IconButton>
              </View>
            </View>
          )}
        </View>

        <SettingsDivider level={0} />

        {/* Zone 2: Search & Time Filter */}
        <View
          style={{
            width: "100%",
            paddingHorizontal: 16,
            paddingVertical: 12,
            flexDirection: "column",
            gap: 10,
          }}
        >
          <TextField
            {...searchFocus}
            value={shotsStore.searchQuery()}
            placeholder={t("instanceDetail.screenshots.search_placeholder")}
            clearable={true}
            accessibilityLabel={t("instanceDetail.screenshots.search_a11y")}
            onChange={({ value }) => shotsStore.searchQuery.set(value)}
          />

          <FocusableSegmentedControl
            scopeId="instance_detail"
            groupId="instance_detail.screenshots.filter"
            value={shotsStore.filterTab}
            accessibilityLabel={t("instanceDetail.screenshots.filter_a11y")}
            options={() => [
              { value: "all", label: t("instanceDetail.screenshots.filter_all", { count: counts().all }) },
              { value: "today", label: t("instanceDetail.screenshots.filter_today", { count: counts().today }) },
              { value: "week", label: t("instanceDetail.screenshots.filter_week", { count: counts().week }) },
              { value: "month", label: t("instanceDetail.screenshots.filter_month", { count: counts().month }) },
            ]}
            onChange={(value) =>
              shotsStore.filterTab.set(value as ScreenshotFilterTab)
            }
          />
        </View>

        <SettingsDivider level={0} />

        {/* Zone 3: Minimal 16:9 Screenshot Gallery Grid */}
        <View
          style={{
            width: "100%",
            padding: 16,
            flexDirection: "column",
            gap: 12,
          }}
        >
          {shotsStore.loading() && shotsStore.screenshots().length === 0 ? (
            <View
              style={{
                width: "100%",
                paddingVertical: 32,
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "center",
                gap: 10,
              }}
            >
              <Spinner size={16} />
              <Text style={TYPO.meta}>{t("instanceDetail.screenshots.scanning")}</Text>
            </View>
          ) : shotsStore.screenshots().length === 0 ? (
            <EmptyState
              title={t("instanceDetail.screenshots.empty_title")}
              description={t("instanceDetail.screenshots.empty_desc", {
                slug: inst().slug,
              })}
              bordered={true}
              action={
                <View style={{ width: "70%", maxWidth: 320 }}>
                  <Button
                    {...emptyOpenDirFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    onPress={() => void shotsStore.openScreenshotsDir()}
                  >
                    {t("instanceDetail.screenshots.empty_open_dir")}
                  </Button>
                </View>
              }
            />
          ) : visibleShots().length === 0 ? (
            <EmptyState
              title={t("instanceDetail.screenshots.no_match_title")}
              description={t("instanceDetail.screenshots.no_match_desc")}
              bordered={true}
              action={
                hasActiveFilter() ? (
                  <View style={{ width: "70%", maxWidth: 320 }}>
                    <Button
                      {...resetFilterFocus}
                      variant="secondary"
                      size="md"
                      fullWidth={true}
                      onPress={shotsStore.resetFilters}
                    >
                      {t("instanceDetail.screenshots.clear_filters")}
                    </Button>
                  </View>
                ) : undefined
              }
            />
          ) : (
            <View style={{ width: "100%", flexDirection: "column", gap: 12 }}>
              {chunkIntoRows(visibleShots(), columns()).map((row) => {
                const spacers = Math.max(0, columns() - row.length);
                return (
                  <View class="flex-row items-stretch gap-3 w-full">
                    {row.map((shot) => (
                      <ScreenshotCard
                        scopeId="instance_detail"
                        screenshot={shot}
                        thumbHeight={thumbHeight}
                        selectionMode={shotsStore.selectionMode}
                        isSelected={() => shotsStore.isSelected(shot.fileName)}
                        onPress={() => {
                          if (shotsStore.selectionMode()) {
                            shotsStore.toggleSelected(shot.fileName);
                          } else {
                            shotsStore.openLightbox(shot.fileName);
                          }
                        }}
                      />
                    ))}
                    {Array.from({ length: spacers }).map(() => (
                      <View style={{ flex: 1, minWidth: 0 }} />
                    ))}
                  </View>
                );
              })}
            </View>
          )}
        </View>
      </BedrockSettingsSheet>

      <ScreenshotLightbox store={shotsStore} />

      <Dialog
        open={pendingDelete().length > 0}
        role="alertDialog"
        size="sm"
        footerLayout="stacked"
        title={
          pendingDelete().length > 1
            ? t("instanceDetail.screenshots.delete_dialog_title_many", {
                count: pendingDelete().length,
              })
            : t("instanceDetail.screenshots.delete_dialog_title_one")
        }
        description={
          pendingDelete().length === 1
            ? t("instanceDetail.screenshots.delete_dialog_desc_one", {
                fileName: pendingDelete()[0],
              })
            : pendingDelete().length > 1
              ? t("instanceDetail.screenshots.delete_dialog_desc_many", {
                  count: pendingDelete().length,
                })
              : undefined
        }
        onOpenChange={({ open }) => {
          if (!open && !shotsStore.deleting()) {
            shotsStore.pendingDeleteFiles.set([]);
          }
        }}
        footer={
          <View class="flex-col gap-2 w-full">
            <Button
              {...confirmDeleteFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              isLoading={shotsStore.deleting()}
              onPress={() => void shotsStore.confirmDelete()}
            >
              {t("instanceDetail.screenshots.confirm_delete")}
            </Button>
            <Button
              {...cancelDeleteFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              isDisabled={shotsStore.deleting()}
              onPress={() => shotsStore.pendingDeleteFiles.set([])}
            >
              {t("common.cancel")}
            </Button>
          </View>
        }
      >
        <View />
      </Dialog>
    </View>
  );
}
