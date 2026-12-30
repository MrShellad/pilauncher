import { Text, View, signal } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import {
  Button,
  CalloutBanner,
  EmptyState,
  IconButton,
  ScrollArea,
  Toast,
} from "nsh-oreui";
import type {
  MarketProjectSummaryDto,
  ModpackInstallResultDto,
} from "ore/launcher";
import type { SubpageHeaderConfig } from "../layout/AppShell";
import {
  FocusableSelect,
  focusNodeById,
  useFocusScope,
  useFocusable,
} from "../focus";
import { t } from "../i18n";
import { TYPO } from "../layout/typography";
import { resolveChromeInsets } from "../layout/windowChrome";
import { MarketDetailPage } from "../pages/downloads/MarketDetailPage";
import {
  MarketActiveFilterStrip,
  MarketFilterDrawer,
  buildActiveMarketFilterChips,
  countActiveDrawerFilters,
  marketLoaderOptionIcon,
} from "../pages/downloads/MarketFilterDrawer";
import { MarketListRow } from "../pages/downloads/MarketListRow";
import { MarketListSkeleton } from "../pages/downloads/MarketListSkeleton";
import { MarketSearchDialog } from "../pages/downloads/MarketOverlays";
import {
  categoryIconName,
  formatProviderLabel,
  searchCategoryPlaceholder,
} from "../pages/downloads/marketplaceData";
import {
  MARKET_LOADER_SELECT_OPTIONS,
  MARKET_SORT_SELECT_OPTIONS,
  createMarketplaceStore,
  marketLoaderFromLabel,
  marketLoaderLabel,
  marketSortFromLabel,
  marketSortLabel,
} from "../pages/downloads/marketplaceState";
import { ModpackInstallDrawer } from "./ModpackInstallDrawer";
import { OreIcon } from "./OreIcon";

export interface ModpackCreateViewProps {
  uiScale: () => number;
  locale: () => string;
  onBackToChoose: () => void;
  onHeaderChange?: (header: SubpageHeaderConfig | null) => void;
  onInstalled: (result: ModpackInstallResultDto) => void;
}

function FocusableModpackActionButton(props: {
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

/**
 * Live Modpack Browser & Detail subflow embedded inside `CreateInstanceFlow` (`新建实例 -> 整合包`).
 *
 * Reuses the multi-platform `MarketplaceStore`, dynamic localized categories, `MarketListRow`,
 * `MarketDetailPage`, and `MarketSearchDialog`, paired with `ModpackInstallDrawer` to create
 * brand-new isolated Minecraft instances directly from `.mrpack` archives.
 */
export function ModpackCreateView(props: ModpackCreateViewProps) {
  const activeLocale = () => props.locale() || "system";
  const isMobile = () => !isDesktopAvailable;
  const chrome = () => resolveChromeInsets(false);
  const store = createMarketplaceStore({
    locale: activeLocale,
    initialCategory: "modpack",
  });

  const drawerOpen = signal(false);
  const drawerVersionId = signal<string | null>(null);
  const filterDrawerOpen = signal(false);

  const scale = () => {
    const raw = props.uiScale();
    if (!Number.isFinite(raw) || raw <= 0) return 1;
    return Math.max(0.75, Math.min(2.0, raw));
  };

  const syncListHeader = () => {
    props.onHeaderChange?.({
      title: t("createInstance.header.modpack_title"),
      backLabel: t("createInstance.header.back_to_source"),
      onBack: props.onBackToChoose,
      steps: null,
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
    countActiveDrawerFilters(store, activeLocale(), false);
  const activeFilterChips = () =>
    buildActiveMarketFilterChips(store, activeLocale(), false);

  const openInstallDrawer = (versionId: string | null) => {
    drawerVersionId.set(versionId);
    drawerOpen.set(true);
  };

  const MODPACK_LIST_SCOPE_ID = "subpage.modpack_create";
  const MODPACK_DETAIL_SCOPE_ID = "subpage.modpack_detail";
  const MODPACK_FILTER_SCOPE_ID = "drawer.modpack_filter";

  const jumpModpackListBy = (delta: number) => {
    const list = store.items();
    if (list.length === 0) return;
    const curId = store.focusedProjectId();
    const curIdx = curId ? list.findIndex((item) => item.id === curId) : 0;
    const baseIdx = curIdx >= 0 ? curIdx : 0;
    const nextIdx = Math.max(0, Math.min(list.length - 1, baseIdx + delta));
    const target = list[nextIdx];
    if (target) {
      store.setFocusedProjectId(target.id);
      focusNodeById(
        MODPACK_LIST_SCOPE_ID,
        `${MODPACK_LIST_SCOPE_ID}.row.${target.id}`,
      );
    }
  };

  useFocusScope({
    id: MODPACK_LIST_SCOPE_ID,
    get defaultFocusId() {
      const first = store.items()[0];
      if (first) return `${MODPACK_LIST_SCOPE_ID}.row.${first.id}`;
      return isMobile()
        ? `${MODPACK_LIST_SCOPE_ID}.filter.drawer`
        : `${MODPACK_LIST_SCOPE_ID}.filter.sort`;
    },
    onBack: () => {
      if (filterDrawerOpen()) {
        filterDrawerOpen.set(false);
      } else if (drawerOpen()) {
        drawerOpen.set(false);
      } else if (store.searchDialogOpen()) {
        store.setSearchDialogOpen(false);
      } else if (store.detailSummary()) {
        closeDetail();
      } else {
        props.onBackToChoose();
      }
    },
    onContextAction: () => {
      if (!store.detailSummary()) {
        store.setSearchDialogOpen(true);
      }
    },
    onScroll: (dir) => {
      if (!store.detailSummary()) {
        jumpModpackListBy(dir === "down" ? 4 : -4);
      }
    },
    legend: () => [
      { action: "confirm", label: t("common.confirm") },
      { action: "context_action", label: t("createInstance.modpack.legend_search") },
      { action: "back", label: t("createInstance.header.back_to_source") },
    ],
  });

  const providerQuickFocus = useFocusable(
    MODPACK_LIST_SCOPE_ID,
    `${MODPACK_LIST_SCOPE_ID}.filter.provider_quick`,
    {
      onActivate: cycleProvider,
    },
  );
  const filterDrawerBtnFocus = useFocusable(
    MODPACK_LIST_SCOPE_ID,
    `${MODPACK_LIST_SCOPE_ID}.filter.drawer`,
    {
      onActivate: () => filterDrawerOpen.set(true),
    },
  );
  const searchBtnFocus = useFocusable(
    MODPACK_LIST_SCOPE_ID,
    `${MODPACK_LIST_SCOPE_ID}.filter.search`,
    {
      onActivate: () => store.setSearchDialogOpen(true),
    },
  );

  const mobileLeftPad = () => Math.max(10, chrome().left + 8);
  const mobileRightPad = () => Math.max(10, chrome().right + 8);

  const closeDetail = () => {
    drawerOpen.set(false);
    drawerVersionId.set(null);
    store.closeDetail();
    syncListHeader();
  };

  const openDetail = (item: MarketProjectSummaryDto) => {
    filterDrawerOpen.set(false);
    store.openDetail(item);
    props.onHeaderChange?.({
      title: t("createInstance.modpack.detail_title"),
      backLabel: t("createInstance.modpack.back_to_modpacks"),
      onBack: closeDetail,
      steps: null,
      flushEdgeToEdge: true,
      action: {
        label: t("createInstance.modpack.create_instance_action"),
        accent: true,
        onPress: () => openInstallDrawer(null),
      },
    });
  };

  const detailSummary = () => store.detailSummary();

  return (
    <View class="flex-1 flex-col w-full min-h-0">
      {detailSummary() !== null ? (
        <MarketDetailPage
          scopeId={MODPACK_DETAIL_SCOPE_ID}
          summary={detailSummary()!}
          store={store}
          scale={scale()}
          locale={activeLocale()}
          backLabel={t("createInstance.modpack.back_to_modpacks")}
          primaryActionLabel={t("createInstance.modpack.create_modpack_instance")}
          versionActionLabel={t("createInstance.modpack.version_create_action")}
          onBack={closeDetail}
          onRequestInstall={(verId) => openInstallDrawer(verId)}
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
          {/* Row 1: Mobile Scheme A single-row toolbar OR Desktop exposed filters */}
          {isMobile() ? (
            <View
              accessibilityLabel={t("createInstance.modpack.mobile_toolbar_a11y")}
              style={{
                width: "100%",
                flexShrink: 0,
                backgroundColor: "#313233",
                borderBottomWidth: 2,
                borderColor: "#1E1E1F",
                paddingTop: 6,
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
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 6,
                    backgroundColor: "#242425",
                    borderWidth: 2,
                    borderColor: "#1E1E1F",
                    paddingHorizontal: 10,
                    paddingVertical: 5,
                    flexShrink: 1,
                    minWidth: 0,
                  }}
                >
                  <OreIcon name="package-open" size={14} color="#74C0FC" />
                  <Text class="truncate" style={TYPO.meta}>
                    {t("createInstance.modpack.provider_modpacks", {
                      provider: formatProviderLabel(store.providerId()),
                    })}
                  </Text>
                </View>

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
                      accessibilityLabel={t("createInstance.modpack.switch_provider_a11y")}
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
                    accessibilityLabel={t("createInstance.modpack.open_filter_a11y")}
                    onPress={() => filterDrawerOpen.set(true)}
                  >
                    {activeFilterCount() > 0
                      ? t("createInstance.modpack.filter_count", {
                          count: activeFilterCount(),
                        })
                      : t("createInstance.modpack.filter")}
                  </Button>

                  <IconButton
                    {...searchBtnFocus}
                    variant={
                      store.searchQuery().trim().length > 0 ? "primary" : "neutral"
                    }
                    size="sm"
                    accessibilityLabel={t("createInstance.modpack.search_a11y")}
                    onPress={() => store.setSearchDialogOpen(true)}
                  >
                    <OreIcon name="search" size={16} color="#FFFFFF" />
                  </IconButton>
                </View>
              </View>

              {activeFilterChips().length > 0 ? (
                <MarketActiveFilterStrip
                  scopeId={MODPACK_LIST_SCOPE_ID}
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
              {store.availableProviders().length > 1 ? (
                <View style={{ width: Math.round(160 * scale()), flexShrink: 0 }}>
                  <FocusableSelect
                    scopeId={MODPACK_LIST_SCOPE_ID}
                    focusId={`${MODPACK_LIST_SCOPE_ID}.filter.provider`}
                    size="sm"
                    value={() => formatProviderLabel(store.providerId())}
                    options={() =>
                      store.availableProviders().map((pid) => ({
                        value: formatProviderLabel(pid),
                      }))
                    }
                    accessibilityLabel={t("createInstance.modpack.provider_select_a11y")}
                    onChange={(label) => {
                      const matched = store
                        .availableProviders()
                        .find((pid) => formatProviderLabel(pid) === label);
                      if (matched) store.setProviderId(matched);
                    }}
                  />
                </View>
              ) : (
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 8,
                    backgroundColor: "#313233",
                    borderWidth: 2,
                    borderColor: "#1E1E1F",
                    paddingHorizontal: 12,
                    paddingVertical: 6,
                    flexShrink: 0,
                  }}
                >
                  <OreIcon name="package-open" size={16} color="#74C0FC" />
                  <Text style={TYPO.meta}>
                    {t("createInstance.modpack.provider_modpacks", {
                      provider: formatProviderLabel(store.providerId()),
                    })}
                  </Text>
                </View>
              )}

              <View class="flex-row items-center gap-2 shrink-0 flex-wrap">
                <View style={{ width: Math.round(148 * scale()) }}>
                  <FocusableSelect
                    scopeId={MODPACK_LIST_SCOPE_ID}
                    focusId={`${MODPACK_LIST_SCOPE_ID}.filter.sort`}
                    size="sm"
                    value={() => marketSortLabel(store.sortBy())}
                    options={() =>
                      MARKET_SORT_SELECT_OPTIONS.map((opt) => ({
                        value: marketSortLabel(opt),
                      }))
                    }
                    accessibilityLabel={t("createInstance.modpack.sort_select_a11y")}
                    onChange={(label) => store.setSortBy(marketSortFromLabel(label))}
                  />
                </View>

                <View style={{ width: Math.round(156 * scale()) }}>
                  <FocusableSelect
                    scopeId={MODPACK_LIST_SCOPE_ID}
                    focusId={`${MODPACK_LIST_SCOPE_ID}.filter.loader`}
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
                    accessibilityLabel={t("createInstance.modpack.loader_select_a11y")}
                    onChange={(label) =>
                      store.setLoaderFilter(marketLoaderFromLabel(label))
                    }
                  />
                </View>

                <View style={{ width: Math.round(148 * scale()) }}>
                  <FocusableSelect
                    scopeId={MODPACK_LIST_SCOPE_ID}
                    focusId={`${MODPACK_LIST_SCOPE_ID}.filter.version`}
                    size="sm"
                    searchable={true}
                    searchPlaceholder={t(
                      "createInstance.modpack.version_search_placeholder",
                    )}
                    maxDropdownHeight={288}
                    value={() => store.selectedVersionLabel()}
                    options={() =>
                      store.releaseVersionOptions().map((ver) => ({ value: ver }))
                    }
                    accessibilityLabel={t("createInstance.modpack.version_select_a11y")}
                    onChange={(value) => store.selectVersionByLabel(value)}
                  />
                </View>

                <View style={{ width: Math.round(156 * scale()) }}>
                  <FocusableSelect
                    scopeId={MODPACK_LIST_SCOPE_ID}
                    focusId={`${MODPACK_LIST_SCOPE_ID}.filter.category`}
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
                    accessibilityLabel={t("createInstance.modpack.category_select_a11y")}
                    onChange={(value) => store.selectCategoryByLabel(value)}
                  />
                </View>

                <IconButton
                  {...searchBtnFocus}
                  variant={
                    store.searchQuery().trim().length > 0 ? "primary" : "neutral"
                  }
                  size="sm"
                  accessibilityLabel={t("createInstance.modpack.search_a11y")}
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
                title={t("createInstance.modpack.connect_error_title", {
                  provider: formatProviderLabel(store.providerId()),
                })}
                description={store.listError() ?? ""}
                action={
                  <FocusableModpackActionButton
                    scopeId={MODPACK_LIST_SCOPE_ID}
                    focusId={`${MODPACK_LIST_SCOPE_ID}.error.retry`}
                    variant="secondary"
                    size="sm"
                    onPress={() => store.refreshList()}
                  >
                    {t("common.retry")}
                  </FocusableModpackActionButton>
                }
              />
            </View>
          ) : null}

          {/* Row 2: Live Modpack List */}
          <ScrollArea
            accessibilityLabel={t("createInstance.modpack.list_a11y")}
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
                <MarketListSkeleton count={5} scale={scale()} compact={isMobile()} />
              ) : store.items().length === 0 ? (
                <EmptyState
                  title={t("createInstance.modpack.empty_title")}
                  description={t("createInstance.modpack.empty_desc")}
                  bordered={true}
                  action={
                    <View style={{ width: "70%", maxWidth: 320 }}>
                      <FocusableModpackActionButton
                        scopeId={MODPACK_LIST_SCOPE_ID}
                        focusId={`${MODPACK_LIST_SCOPE_ID}.empty.reset`}
                        variant="primary"
                        size="md"
                        fullWidth={true}
                        onPress={() => store.resetFilters()}
                      >
                        {t("createInstance.modpack.reset_filters")}
                      </FocusableModpackActionButton>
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
                      scopeId={MODPACK_LIST_SCOPE_ID}
                      focusId={`${MODPACK_LIST_SCOPE_ID}.row.${item.id}`}
                      autoFocus={idx === 0}
                      item={item}
                      scale={scale()}
                      locale={activeLocale()}
                      compact={isMobile()}
                      onFocusChange={(focused) => {
                        if (focused) store.setFocusedProjectId(item.id);
                      }}
                      onPress={() => openDetail(item)}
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
                        <FocusableModpackActionButton
                          scopeId={MODPACK_LIST_SCOPE_ID}
                          focusId={`${MODPACK_LIST_SCOPE_ID}.load_more`}
                          variant="neutral"
                          size="md"
                          fullWidth={true}
                          isLoading={store.loadingMore()}
                          onPress={() => store.loadMore()}
                        >
                          {t("createInstance.modpack.load_more", {
                            loaded: store.items().length,
                            total: store.totalHits(),
                          })}
                        </FocusableModpackActionButton>
                      </View>
                    </View>
                  ) : null}
                </View>
              )}
            </View>
          </ScrollArea>
        </View>
      )}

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
              onDismiss={() => store.dismissToast()}
            />
          </View>
        </View>
      ) : null}

      {isMobile() ? (
        <MarketFilterDrawer
          open={() => filterDrawerOpen()}
          store={store}
          scale={scale}
          locale={activeLocale}
          scopeId={MODPACK_FILTER_SCOPE_ID}
          onClose={() => filterDrawerOpen.set(false)}
        />
      ) : null}

      <MarketSearchDialog store={store} />

      <ModpackInstallDrawer
        open={() => drawerOpen()}
        providerId={() => store.providerId()}
        summary={() => store.detailSummary()}
        detail={() => store.detailData()}
        explicitVersionId={() => drawerVersionId()}
        onClose={() => {
          drawerOpen.set(false);
          drawerVersionId.set(null);
        }}
        onInstalled={props.onInstalled}
      />
    </View>
  );
}
