import { Text, View, signal } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import {
  Button,
  CalloutBanner,
  EmptyState,
  IconButton,
  ScrollArea,
  Tag,
  Toast,
} from "nsh-oreui";
import type { InstanceDto, MarketProjectSummaryDto } from "ore/launcher";
import { OreIcon, type OreIconName } from "../components/OreIcon";
import { formatLoaderLabel } from "../data/gameVersions";
import {
  FocusableSegmentedControl,
  FocusableSelect,
  focusNodeById,
  useFocusScope,
  useFocusable,
} from "../focus";
import { t } from "../i18n";
import type { SubpageHeaderConfig } from "../layout/AppShell";
import { TYPO } from "../layout/typography";
import { resolveChromeInsets } from "../layout/windowChrome";
import { MarketDetailPage } from "./downloads/MarketDetailPage";
import {
  MarketActiveFilterStrip,
  MarketFilterDrawer,
  buildActiveMarketFilterChips,
  countActiveDrawerFilters,
  marketLoaderOptionIcon,
} from "./downloads/MarketFilterDrawer";
import { MarketInstallDrawer } from "./downloads/MarketInstallDrawer";
import { MarketListRow } from "./downloads/MarketListRow";
import { MarketListSkeleton } from "./downloads/MarketListSkeleton";
import { MarketSearchDialog } from "./downloads/MarketOverlays";
import {
  MARKET_CONTENT_TABS,
  categoryIconName,
  formatProviderLabel,
  searchCategoryPlaceholder,
  type MarketContentKind,
} from "./downloads/marketplaceData";
import {
  MARKET_LOADER_SELECT_OPTIONS,
  MARKET_SORT_SELECT_OPTIONS,
  createMarketplaceStore,
  marketLoaderFromLabel,
  marketLoaderLabel,
  marketSortFromLabel,
  marketSortLabel,
} from "./downloads/marketplaceState";

export interface DownloadsPageProps {
  instances: () => InstanceDto[];
  uiScale: () => number;
  locale?: () => string;
  initialCategory?: MarketContentKind;
  /** When set, reuses this page in Instance-Scoped mode: hides category tabs, locks MC version
   *  & loader automatically, marks already-installed items, and installs directly without drawer. */
  targetInstance?: InstanceDto;
  /** Called when pressing Back (`Esc`/`B`) at the top list level in Instance-Scoped mode. */
  onBack?: () => void;
  onRestoreParentHeader?: () => void;
  onSubpageHeaderChange: (header: SubpageHeaderConfig | null) => void;
  onDownloadStarted?: () => void;
  onOpenTaskDrawer?: () => void;
  onNavigateInstances?: () => void;
}

function FocusableMarketActionButton(props: {
  scopeId: string;
  focusId: string;
  variant: "primary" | "secondary" | "neutral";
  size: "sm" | "md";
  fullWidth?: boolean;
  isLoading?: boolean;
  onPress: () => void;
  children: unknown;
}) {
  const btnFocus = useFocusable(props.scopeId, props.focusId, {
    isDisabled: () => Boolean(props.isLoading),
    onActivate: props.onPress,
  });
  return (
    <Button
      {...btnFocus}
      variant={props.variant}
      size={props.size}
      fullWidth={props.fullWidth}
      isLoading={props.isLoading}
      onPress={props.onPress}
    >
      {props.children}
    </Button>
  );
}

function detailHeaderTitleForKind(kind: string): string {
  switch (kind) {
    case "shader":
      return t("market.detail_header.shader");
    case "resourcepack":
      return t("market.detail_header.resourcepack");
    case "modpack":
      return t("market.detail_header.modpack");
    case "mod":
    default:
      return t("market.detail_header.mod");
  }
}

/**
 * Live Modrinth v2 Resource Marketplace (`资源下载 / 模组市场`).
 *
 * - Main view: Top-left `SegmentedControl` (`模组 / 光影包 / 材质包` — modpacks live under
 *   `新建实例 -> 整合包`), top-right exposed `Select` filters (live Modrinth facets +
 *   searchable real MC releases + dynamic localized categories), and paginated `MarketListRow` list;
 * - Detail view: Full Bedrock subpage (`MarketDetailPage`) with right-docked
 *   `MarketInstallDrawer` auto-filtering instances by compatible loader and enqueuing
 *   real verified downloads into `TaskService`.
 */
export function DownloadsPage(props: DownloadsPageProps) {
  const targetInst = props.targetInstance;
  const activeLocale = () => props.locale?.() || "system";
  const isMobile = () => !isDesktopAvailable;
  const chrome = () => resolveChromeInsets(false);
  const filterDrawerOpen = signal(false);
  const store = createMarketplaceStore({
    locale: activeLocale,
    initialCategory: props.initialCategory,
    targetInstance: targetInst,
    onDownloadStarted: props.onDownloadStarted,
  });

  const scale = () => {
    const raw = props.uiScale();
    if (!Number.isFinite(raw) || raw <= 0) return 1;
    return Math.max(0.75, Math.min(2.0, raw));
  };

  const closeDetail = () => {
    store.closeDetail();
    if (props.onRestoreParentHeader) {
      props.onRestoreParentHeader();
    } else {
      props.onSubpageHeaderChange(null);
    }
  };

  const openDetail = (item: MarketProjectSummaryDto) => {
    filterDrawerOpen.set(false);
    store.openDetail(item);
    props.onSubpageHeaderChange({
      title: detailHeaderTitleForKind(item.kind),
      backLabel: targetInst
        ? t("market.back_to_list")
        : t("market.back_to_market"),
      onBack: closeDetail,
      action: null,
      flushEdgeToEdge: true,
    });
  };

  const cycleProvider = () => {
    const providers = store.availableProviders();
    if (providers.length <= 1) return;
    const idx = providers.indexOf(store.providerId());
    const next = providers[(idx + 1) % providers.length];
    if (next) store.setProviderId(next);
  };

  const activeFilterCount = () =>
    countActiveDrawerFilters(store, activeLocale(), Boolean(targetInst));
  const activeFilterChips = () =>
    buildActiveMarketFilterChips(store, activeLocale(), Boolean(targetInst));

  const LIST_SCOPE_ID = targetInst ? "downloads.scoped" : "downloads";
  const DETAIL_SCOPE_ID = targetInst ? "downloads.scoped.detail" : "downloads.detail";
  const FILTER_DRAWER_SCOPE_ID = targetInst
    ? "drawer.downloads_scoped_filter"
    : "drawer.downloads_filter";

  const jumpListBy = (delta: number) => {
    const list = store.items();
    if (list.length === 0) return;
    const curId = store.focusedProjectId();
    const curIdx = curId ? list.findIndex((item) => item.id === curId) : 0;
    const baseIdx = curIdx >= 0 ? curIdx : 0;
    const nextIdx = Math.max(0, Math.min(list.length - 1, baseIdx + delta));
    const target = list[nextIdx];
    if (target) {
      store.setFocusedProjectId(target.id);
      focusNodeById(LIST_SCOPE_ID, `${LIST_SCOPE_ID}.row.${target.id}`);
    }
  };

  useFocusScope({
    id: LIST_SCOPE_ID,
    get defaultFocusId() {
      if (!targetInst) {
        return `${LIST_SCOPE_ID}.tab.${store.activeCategory()}`;
      }
      const first = store.items()[0];
      if (first) return `${LIST_SCOPE_ID}.row.${first.id}`;
      return isMobile()
        ? `${LIST_SCOPE_ID}.filter.drawer`
        : `${LIST_SCOPE_ID}.filter.sort`;
    },
    onBack: () => {
      if (filterDrawerOpen()) {
        filterDrawerOpen.set(false);
      } else if (store.installDrawerOpen()) {
        store.closeInstallDrawer();
      } else if (store.searchDialogOpen()) {
        store.setSearchDialogOpen(false);
      } else if (store.detailSummary()) {
        closeDetail();
      } else {
        props.onBack?.();
      }
    },
    onContextAction: () => {
      if (!store.detailSummary()) {
        store.setSearchDialogOpen(true);
      }
    },
    onScroll: (dir) => {
      if (!store.detailSummary()) {
        jumpListBy(dir === "down" ? 4 : -4);
      }
    },
    legend: () => {
      const hints = [
        { action: "confirm" as const, label: t("legend.confirm") },
        { action: "context_action" as const, label: t("market.legend.search") },
      ];
      if (targetInst) {
        hints.push({
          action: "back" as const,
          label: t("market.legend.back_to_instance"),
        });
      } else {
        hints.push({ action: "tab_next" as const, label: t("legend.switch_page") });
      }
      return hints;
    },
  });

  const providerQuickFocus = useFocusable(
    LIST_SCOPE_ID,
    `${LIST_SCOPE_ID}.filter.provider_quick`,
    {
      onActivate: cycleProvider,
    },
  );
  const filterDrawerBtnFocus = useFocusable(
    LIST_SCOPE_ID,
    `${LIST_SCOPE_ID}.filter.drawer`,
    {
      onActivate: () => filterDrawerOpen.set(true),
    },
  );
  const searchBtnFocus = useFocusable(LIST_SCOPE_ID, `${LIST_SCOPE_ID}.filter.search`, {
    onActivate: () => store.setSearchDialogOpen(true),
  });

  const mobileLeftPad = () =>
    targetInst ? Math.max(10, chrome().left + 8) : 10;
  const mobileRightPad = () => Math.max(10, chrome().right + 8);
  const mobileToolbarTopPad = () =>
    targetInst ? 6 : Math.max(6, chrome().top);

  return (
    <View
      class="flex-1 flex-col w-full min-h-0"
      style={{ position: "relative" }}
    >
      {store.detailSummary() ? (
        <MarketDetailPage
          scopeId={DETAIL_SCOPE_ID}
          summary={store.detailSummary()!}
          store={store}
          scale={scale()}
          locale={activeLocale()}
          backLabel={
            targetInst ? t("market.back_to_list") : t("market.back_to_market")
          }
          onBack={closeDetail}
        />
      ) : (
        <View
          class={
            isMobile()
              ? "flex-1 flex-col w-full min-h-0"
              : "flex-1 flex-col w-full min-h-0 gap-4"
          }
          style={isMobile() ? { backgroundColor: "#242425" } : undefined}
        >
          {/* Row 1:
              - Mobile Landscape (Scheme A): Pinned single-row `#313233` toolbar
                ([Category Tabs | Instance Pill] + [Quick Provider] + [Filter Drawer (N)] + [Search])
                plus conditional active-filter chips strip (0pt height when default).
              - Desktop / Steam Deck: Full exposed 5-select filter bar (zero regression). */}
          {isMobile() ? (
            <View
              accessibilityLabel={t("market.mobile_toolbar_a11y")}
              style={{
                width: "100%",
                flexShrink: 0,
                backgroundColor: "#313233",
                borderBottomWidth: 2,
                borderColor: "#1E1E1F",
                paddingTop: mobileToolbarTopPad(),
                paddingBottom: 6,
                paddingLeft: mobileLeftPad(),
                paddingRight: mobileRightPad(),
                flexDirection: "column",
                gap: 6,
              }}
            >
              <View
                style={{
                  width: "100%",
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 8,
                  flexWrap: "nowrap",
                }}
              >
                {targetInst ? (
                  <View
                    style={{
                      flexDirection: "row",
                      alignItems: "center",
                      gap: 6,
                      flex: 1,
                      minWidth: 0,
                      backgroundColor: "#242425",
                      borderWidth: 2,
                      borderColor: "#1E1E1F",
                      paddingHorizontal: 10,
                      paddingVertical: 5,
                    }}
                  >
                    <OreIcon
                      name={
                        targetInst.loaderKind === "fabric" ||
                        targetInst.loaderKind === "neoforge" ||
                        targetInst.loaderKind === "forge" ||
                        targetInst.loaderKind === "quilt" ||
                        targetInst.loaderKind === "vanilla"
                          ? (targetInst.loaderKind as OreIconName)
                          : "layers"
                      }
                      size={14}
                      color="#FFFFFF"
                    />
                    <Text class="truncate" style={TYPO.meta}>
                      {`${targetInst.name} · MC ${targetInst.gameVersion}`}
                    </Text>
                    {store.installedCount() > 0 ? (
                      <Tag
                        tone="primary"
                        label={t("market.installed_short", {
                          count: store.installedCount(),
                        })}
                      />
                    ) : null}
                  </View>
                ) : (
                  <View
                    style={{
                      width: Math.round(216 * Math.min(1.2, scale())),
                      minWidth: 184,
                      flexShrink: 1,
                    }}
                  >
                    <FocusableSegmentedControl
                      scopeId={LIST_SCOPE_ID}
                      groupId={`${LIST_SCOPE_ID}.tab`}
                      size="sm"
                      value={store.activeCategory}
                      accessibilityLabel={t("market.content_tabs_a11y")}
                      options={() =>
                        MARKET_CONTENT_TABS.map((tab) => ({
                          value: tab.id,
                          label: tab.label,
                          autoFocus: tab.id === store.activeCategory(),
                        }))
                      }
                      onChange={(value) => {
                        if (
                          value === "mod" ||
                          value === "shader" ||
                          value === "resourcepack"
                        ) {
                          store.setActiveCategory(value as MarketContentKind);
                        }
                      }}
                    />
                  </View>
                )}

                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 6,
                    flexShrink: 0,
                  }}
                >
                  {store.availableProviders().length > 1 ? (
                    <Button
                      {...providerQuickFocus}
                      variant="secondary"
                      size="sm"
                      accessibilityLabel={t("market.switch_provider_a11y")}
                      onPress={cycleProvider}
                    >
                      {formatProviderLabel(store.providerId())}
                    </Button>
                  ) : null}

                  <Button
                    {...filterDrawerBtnFocus}
                    variant={activeFilterCount() > 0 ? "primary" : "neutral"}
                    size="sm"
                    prefix={<OreIcon name="sliders" size={14} color="#FFFFFF" />}
                    accessibilityLabel={t("market.open_filter_a11y")}
                    onPress={() => filterDrawerOpen.set(true)}
                  >
                    {activeFilterCount() > 0
                      ? t("market.filter_count", { count: activeFilterCount() })
                      : t("market.filter")}
                  </Button>

                  <IconButton
                    {...searchBtnFocus}
                    variant={
                      store.searchQuery().trim().length > 0 ? "primary" : "neutral"
                    }
                    size="sm"
                    accessibilityLabel={t("market.search_a11y")}
                    onPress={() => store.setSearchDialogOpen(true)}
                  >
                    <OreIcon name="search" size={16} color="#FFFFFF" />
                  </IconButton>
                </View>
              </View>

              {activeFilterChips().length > 0 ? (
                <MarketActiveFilterStrip
                  scopeId={LIST_SCOPE_ID}
                  chips={activeFilterChips}
                  onResetAll={() => store.resetFilters()}
                />
              ) : null}
            </View>
          ) : (
            <View
              style={{
                width: "100%",
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 12,
                flexWrap: "wrap",
                flexShrink: 0,
              }}
            >
              {targetInst ? (
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 8,
                    flexShrink: 1,
                    minWidth: 0,
                    backgroundColor: "#313233",
                    borderWidth: 2,
                    borderColor: "#1E1E1F",
                    paddingHorizontal: 12,
                    paddingVertical: 6,
                  }}
                >
                  <OreIcon
                    name={
                      targetInst.loaderKind === "fabric" ||
                      targetInst.loaderKind === "neoforge" ||
                      targetInst.loaderKind === "forge" ||
                      targetInst.loaderKind === "quilt" ||
                      targetInst.loaderKind === "vanilla"
                        ? (targetInst.loaderKind as OreIconName)
                        : "layers"
                    }
                    size={16}
                    color="#FFFFFF"
                  />
                  <Text class="truncate" style={TYPO.meta}>
                    {`${targetInst.name} · MC ${targetInst.gameVersion}`}
                  </Text>
                  {targetInst.loaderKind !== "vanilla" ? (
                    <Tag
                      tone="info"
                      label={formatLoaderLabel(
                        targetInst.loaderKind,
                        targetInst.loaderVersion,
                      )}
                    />
                  ) : null}
                  {store.installedCount() > 0 ? (
                    <Tag
                      tone="primary"
                      label={t("market.installed_count", {
                        count: store.installedCount(),
                      })}
                    />
                  ) : null}
                </View>
              ) : (
                <View
                  style={{
                    flex: 1,
                    minWidth: 270,
                    maxWidth: Math.round(375 * scale()),
                  }}
                >
                  <FocusableSegmentedControl
                    scopeId={LIST_SCOPE_ID}
                    groupId={`${LIST_SCOPE_ID}.tab`}
                    size="sm"
                    value={store.activeCategory}
                    accessibilityLabel={t("market.content_tabs_a11y")}
                    options={() =>
                      MARKET_CONTENT_TABS.map((tab) => ({
                        value: tab.id,
                        label: tab.label,
                        autoFocus: tab.id === store.activeCategory(),
                      }))
                    }
                    onChange={(value) => {
                      if (
                        value === "mod" ||
                        value === "shader" ||
                        value === "resourcepack"
                      ) {
                        store.setActiveCategory(value as MarketContentKind);
                      }
                    }}
                  />
                </View>
              )}

              <View class="flex-row items-center gap-2 shrink-0 flex-wrap">
                {store.availableProviders().length > 1 ? (
                  <View style={{ width: Math.round(138 * scale()) }}>
                    <FocusableSelect
                      scopeId={LIST_SCOPE_ID}
                      focusId={`${LIST_SCOPE_ID}.filter.provider`}
                      size="sm"
                      value={() => formatProviderLabel(store.providerId())}
                      options={() =>
                        store.availableProviders().map((pid) => ({
                          value: formatProviderLabel(pid),
                        }))
                      }
                      accessibilityLabel={t("market.provider_a11y")}
                      onChange={(label) => {
                        const matched = store
                          .availableProviders()
                          .find((pid) => formatProviderLabel(pid) === label);
                        if (matched) store.setProviderId(matched);
                      }}
                    />
                  </View>
                ) : null}

                <View style={{ width: Math.round(148 * scale()) }}>
                  <FocusableSelect
                    scopeId={LIST_SCOPE_ID}
                    focusId={`${LIST_SCOPE_ID}.filter.sort`}
                    size="sm"
                    value={() => marketSortLabel(store.sortBy())}
                    options={() =>
                      MARKET_SORT_SELECT_OPTIONS.map((opt) => ({
                        value: marketSortLabel(opt),
                      }))
                    }
                    accessibilityLabel={t("market.sort_a11y")}
                    onChange={(label) => store.setSortBy(marketSortFromLabel(label))}
                  />
                </View>

                {!targetInst ? (
                  <View style={{ width: Math.round(156 * scale()) }}>
                    <FocusableSelect
                      scopeId={LIST_SCOPE_ID}
                      focusId={`${LIST_SCOPE_ID}.filter.loader`}
                      size="sm"
                      value={() => marketLoaderLabel(store.loaderFilter())}
                      options={() =>
                        MARKET_LOADER_SELECT_OPTIONS.map((opt) => {
                          const label = marketLoaderLabel(opt);
                          return {
                            value: label,
                            render: () => (
                              <View class="flex-row items-center gap-2">
                                <OreIcon
                                  name={marketLoaderOptionIcon(opt)}
                                  size={14}
                                  color="#FFFFFF"
                                />
                                <Text
                                  style={{
                                    fontSize: Math.round(14 * scale()),
                                    lineHeight: Math.round(18 * scale()),
                                    fontWeight: "400",
                                    color: "#FFFFFF",
                                  }}
                                >
                                  {label}
                                </Text>
                              </View>
                            ),
                          };
                        })
                      }
                      accessibilityLabel={t("market.loader_a11y")}
                      onChange={(label) =>
                        store.setLoaderFilter(marketLoaderFromLabel(label))
                      }
                    />
                  </View>
                ) : null}

                {!targetInst ? (
                  <View style={{ width: Math.round(148 * scale()) }}>
                    <FocusableSelect
                      scopeId={LIST_SCOPE_ID}
                      focusId={`${LIST_SCOPE_ID}.filter.version`}
                      size="sm"
                      searchable={true}
                      searchPlaceholder={t("market.search_version_placeholder")}
                      maxDropdownHeight={288}
                      value={() => store.selectedVersionLabel()}
                      options={() =>
                        store.releaseVersionOptions().map((ver) => ({ value: ver }))
                      }
                      accessibilityLabel={t("market.version_a11y")}
                      onChange={(value) => store.selectVersionByLabel(value)}
                    />
                  </View>
                ) : null}

                <View style={{ width: Math.round(156 * scale()) }}>
                  <FocusableSelect
                    scopeId={LIST_SCOPE_ID}
                    focusId={`${LIST_SCOPE_ID}.filter.category`}
                    size="sm"
                    searchable={true}
                    searchPlaceholder={searchCategoryPlaceholder(activeLocale())}
                    maxDropdownHeight={288}
                    value={() => store.selectedCategoryLabel()}
                    options={() =>
                      store.categorySelectOptions().map((opt) => ({
                        value: opt.label,
                        render: () => (
                          <View class="flex-row items-center gap-2 min-w-0 flex-1">
                            <OreIcon
                              name={categoryIconName(opt.canonicalKey)}
                              size={14}
                              color="#FFFFFF"
                            />
                            <Text
                              class="truncate"
                              style={{
                                fontSize: Math.round(14 * scale()),
                                lineHeight: Math.round(18 * scale()),
                                fontWeight: "400",
                                color: "#FFFFFF",
                              }}
                            >
                              {opt.label}
                            </Text>
                          </View>
                        ),
                      }))
                    }
                    accessibilityLabel={t("market.category_a11y")}
                    onChange={(value) => store.selectCategoryByLabel(value)}
                  />
                </View>

                <IconButton
                  {...searchBtnFocus}
                  variant={
                    store.searchQuery().trim().length > 0 ? "primary" : "neutral"
                  }
                  size="sm"
                  accessibilityLabel={t("market.search_a11y")}
                  onPress={() => store.setSearchDialogOpen(true)}
                >
                  <OreIcon name="search" size={16} color="#FFFFFF" />
                </IconButton>
              </View>
            </View>
          )}

          {store.listError() ? (
            <View
              style={{
                width: "100%",
                flexShrink: 0,
                paddingLeft: isMobile() ? mobileLeftPad() : 0,
                paddingRight: isMobile() ? mobileRightPad() : 0,
                paddingTop: isMobile() ? 6 : 0,
              }}
            >
              <CalloutBanner
                tone="danger"
                title={t("market.connect_error_title", {
                  provider: formatProviderLabel(store.providerId()),
                })}
                description={store.listError() ?? ""}
                action={
                  <FocusableMarketActionButton
                    scopeId={LIST_SCOPE_ID}
                    focusId={`${LIST_SCOPE_ID}.error.retry`}
                    variant="secondary"
                    size="sm"
                    onPress={() => store.refreshList()}
                  >
                    {t("common.retry")}
                  </FocusableMarketActionButton>
                }
              />
            </View>
          ) : null}

          {/* Row 2: Live Horizontal List Rows */}
          <ScrollArea
            accessibilityLabel={t("market.list_a11y")}
            scrollY={store.listScrollY()}
            scrollSeq={store.listScrollSeq()}
            onScroll={(e) => store.recordListScrollY(e.offsetY)}
          >
            <View
              style={{
                width: "100%",
                flexDirection: "column",
                gap: isMobile() ? Math.round(6 * scale()) : Math.round(10 * scale()),
                paddingLeft: isMobile() ? mobileLeftPad() : 0,
                paddingRight: isMobile() ? mobileRightPad() : 0,
                paddingTop: isMobile() ? 6 : Math.max(2, Math.round(2 * scale())),
                paddingBottom: isMobile() ? chrome().bottom + 12 : 16,
              }}
            >
              {store.loadingList() ? (
                <MarketListSkeleton
                  count={5}
                  scale={scale()}
                  compact={isMobile()}
                  showQuickInstall={Boolean(targetInst)}
                />
              ) : store.items().length === 0 ? (
                <EmptyState
                  title={t("market.empty_title")}
                  description={t("market.empty_desc", {
                    provider: formatProviderLabel(store.providerId()),
                  })}
                  bordered={true}
                  action={
                    <View style={{ width: "70%", maxWidth: 320 }}>
                      <FocusableMarketActionButton
                        scopeId={LIST_SCOPE_ID}
                        focusId={`${LIST_SCOPE_ID}.empty.reset`}
                        variant="primary"
                        size="md"
                        fullWidth={true}
                        onPress={() => store.resetFilters()}
                      >
                        {t("market.reset_filters")}
                      </FocusableMarketActionButton>
                    </View>
                  }
                />
              ) : (
                <View
                  style={{
                    width: "100%",
                    flexDirection: "column",
                    gap: isMobile()
                      ? Math.round(6 * scale())
                      : Math.round(10 * scale()),
                  }}
                >
                  {store.items().map((item, idx) => (
                    <MarketListRow
                      scopeId={LIST_SCOPE_ID}
                      focusId={`${LIST_SCOPE_ID}.row.${item.id}`}
                      autoFocus={Boolean(targetInst) && idx === 0}
                      item={item}
                      scale={scale()}
                      locale={activeLocale()}
                      compact={isMobile()}
                      isInstalled={store.isProjectInstalled(item)}
                      isInstalling={store.installingProjectId() === item.id}
                      onFocusChange={(focused) => {
                        if (focused) store.setFocusedProjectId(item.id);
                      }}
                      onPress={() => openDetail(item)}
                      onQuickInstall={
                        targetInst
                          ? () => store.quickInstallToTarget(item)
                          : undefined
                      }
                    />
                  ))}

                  {store.hasMore() || store.loadingMore() ? (
                    <View
                      style={{
                        width: "100%",
                        paddingTop: 6,
                        alignItems: "center",
                      }}
                    >
                      <View style={{ width: "100%", maxWidth: 320 }}>
                        <FocusableMarketActionButton
                          scopeId={LIST_SCOPE_ID}
                          focusId={`${LIST_SCOPE_ID}.load_more`}
                          variant="neutral"
                          size="md"
                          fullWidth={true}
                          isLoading={store.loadingMore()}
                          onPress={() => store.loadMore()}
                        >
                          {t("market.load_more", {
                            loaded: store.items().length,
                            total: store.totalHits(),
                          })}
                        </FocusableMarketActionButton>
                      </View>
                    </View>
                  ) : null}
                </View>
              )}
            </View>
          </ScrollArea>
        </View>
      )}

      {/* Bottom-floating Toast notification (never pushes page layout down) */}
      {store.toastMessage() ? (
        <View
          style={{
            position: "absolute",
            left: isMobile() ? mobileLeftPad() : 16,
            right: isMobile() ? mobileRightPad() : 16,
            bottom: isMobile() ? chrome().bottom + 10 : 16,
            alignItems: "center",
            pointerEvents: "none",
            zIndex: 60,
          }}
        >
          <View
            style={{
              width: "100%",
              maxWidth: 640,
              pointerEvents: "auto",
            }}
          >
            <Toast
              open={true}
              tone={store.toastTone()}
              title={store.toastMessage() ?? ""}
              action={
                store.toastTone() === "success" && props.onOpenTaskDrawer ? (
                  <Button
                    variant="secondary"
                    size="sm"
                    onPress={() => {
                      store.dismissToast();
                      props.onOpenTaskDrawer?.();
                    }}
                  >
                    {t("market.view_tasks")}
                  </Button>
                ) : undefined
              }
              onDismiss={() => store.dismissToast()}
            />
          </View>
        </View>
      ) : null}

      {/* Mobile Filter Drawer, Search Dialog & Target Instance Install Drawer */}
      {isMobile() ? (
        <MarketFilterDrawer
          open={() => filterDrawerOpen()}
          store={store}
          scale={scale}
          locale={activeLocale}
          scopeId={FILTER_DRAWER_SCOPE_ID}
          hideLoaderAndVersion={Boolean(targetInst)}
          onClose={() => filterDrawerOpen.set(false)}
        />
      ) : null}
      <MarketSearchDialog store={store} />
      {!targetInst ? (
        <MarketInstallDrawer
          open={() => store.installDrawerOpen()}
          summary={() => store.detailSummary()}
          detail={() => store.detailData()}
          explicitVersionId={() => store.installVersionId()}
          preferredGameVersion={() => store.installPreferredGameVersion()}
          instances={props.instances}
          onClose={() => store.closeInstallDrawer()}
          onSelectInstance={(projectId, inst, verId, prefMc) =>
            void store.installForInstance(projectId, inst, verId, prefMc)
          }
          onNavigateInstances={() => {
            closeDetail();
            props.onNavigateInstances?.();
          }}
        />
      ) : null}
    </View>
  );
}
