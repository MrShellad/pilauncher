import { Text, View, signal, windowSize } from "nsh";
import { Button } from "nsh-oreui";
import {
  BedrockSideDrawer,
  DrawerSectionCard,
} from "../../components/BedrockSideDrawer";
import { OreIcon, type OreIconName } from "../../components/OreIcon";
import { FocusableSelect, effectiveInputMode, useFocusable } from "../../focus";
import { TYPO } from "../../layout/typography";
import {
  allCategoriesLabel,
  categoryIconName,
  formatProviderLabel,
  searchCategoryPlaceholder,
} from "./marketplaceData";
import {
  MARKET_LOADER_SELECT_OPTIONS,
  MARKET_SORT_SELECT_OPTIONS,
  type MarketLoaderOption,
  type MarketSortOption,
  type MarketplaceStore,
} from "./marketplaceState";

export interface MarketActiveFilterChip {
  key: "sort" | "loader" | "version" | "category" | "query";
  label: string;
  onClear: () => void;
}

export function marketLoaderOptionIcon(opt: MarketLoaderOption): OreIconName {
  switch (opt) {
    case "Fabric":
      return "fabric";
    case "NeoForge":
      return "neoforge";
    case "Forge":
      return "forge";
    case "Quilt":
      return "quilt";
    default:
      return "layers";
  }
}

/**
 * Computes active non-default filter chips for the compact mobile toolbar strip.
 * Excludes locked loader/version when browsing in Instance-Scoped mode.
 */
export function buildActiveMarketFilterChips(
  store: MarketplaceStore,
  locale: string,
  hideLoaderAndVersion: boolean,
): MarketActiveFilterChip[] {
  const chips: MarketActiveFilterChip[] = [];
  if (store.sortBy() !== "下载量优先") {
    chips.push({
      key: "sort",
      label: store.sortBy(),
      onClear: () => store.setSortBy("下载量优先"),
    });
  }
  if (!hideLoaderAndVersion && store.loaderFilter() !== "全部加载器") {
    chips.push({
      key: "loader",
      label: store.loaderFilter(),
      onClear: () => store.setLoaderFilter("全部加载器"),
    });
  }
  if (!hideLoaderAndVersion && store.versionFilter() !== "全部版本") {
    chips.push({
      key: "version",
      label: `MC ${store.versionFilter()}`,
      onClear: () => store.setVersionFilter("全部版本"),
    });
  }
  const allCat = allCategoriesLabel(locale);
  const selectedCat = store.selectedCategoryLabel();
  if (selectedCat !== allCat) {
    chips.push({
      key: "category",
      label: selectedCat,
      onClear: () => store.selectCategoryByLabel(allCat),
    });
  }
  const q = store.searchQuery().trim();
  if (q.length > 0) {
    chips.push({
      key: "query",
      label: `“${q}”`,
      onClear: () => {
        store.setSearchQuery("");
        store.submitSearch();
      },
    });
  }
  return chips;
}

/** Counts active drawer filters (excludes search query, which highlights the search icon). */
export function countActiveDrawerFilters(
  store: MarketplaceStore,
  locale: string,
  hideLoaderAndVersion: boolean,
): number {
  let count = 0;
  if (store.sortBy() !== "下载量优先") count += 1;
  if (!hideLoaderAndVersion && store.loaderFilter() !== "全部加载器") count += 1;
  if (!hideLoaderAndVersion && store.versionFilter() !== "全部版本") count += 1;
  if (store.selectedCategoryLabel() !== allCategoriesLabel(locale)) count += 1;
  return count;
}

function DrawerChoiceButton(props: {
  scopeId: string;
  focusId: string;
  label: string;
  selected: boolean;
  icon?: OreIconName;
  onPress: () => void;
}) {
  const btnFocus = useFocusable(props.scopeId, props.focusId, {
    onActivate: props.onPress,
  });
  return (
    <Button
      {...btnFocus}
      variant={props.selected ? "primary" : "neutral"}
      size="sm"
      prefix={
        props.icon ? (
          <OreIcon name={props.icon} size={13} color="#FFFFFF" />
        ) : undefined
      }
      onPress={props.onPress}
    >
      {props.label}
    </Button>
  );
}

/**
 * Shared mobile right-docked Filter & Sort Drawer (`筛选与排序`) reused by
 * `DownloadsPage` (standalone & instance-scoped) and `ModpackCreateView`.
 *
 * Keeps the mobile landscape toolbar down to 1 compact row while exposing all
 * multi-platform marketplace filters with 1-tap choice chips and searchable selects,
 * full keyboard/gamepad focus trapping (`BedrockSideDrawer`), and safe-area avoidance.
 */
export function MarketFilterDrawer(props: {
  open: () => boolean;
  store: MarketplaceStore;
  scale: () => number;
  locale: () => string;
  scopeId?: string;
  hideLoaderAndVersion?: boolean;
  onClose: () => void;
}) {
  const scopeId = props.scopeId ?? "drawer.market_filter";
  const hideLocked = () => Boolean(props.hideLoaderAndVersion);
  const drawerWidth = () =>
    Math.min(368, Math.max(300, Math.round(windowSize().width * 0.46)));

  const resetFocus = useFocusable(scopeId, `${scopeId}.reset`, {
    onActivate: () => props.store.resetFilters(),
  });
  const applyFocus = useFocusable(scopeId, `${scopeId}.apply`, {
    onActivate: props.onClose,
  });

  const defaultFocusId = () =>
    props.store.availableProviders().length > 1
      ? `${scopeId}.provider.0`
      : `${scopeId}.sort.0`;

  return (
    <BedrockSideDrawer
      open={props.open()}
      scopeId={scopeId}
      defaultFocusId={defaultFocusId()}
      title="筛选与排序"
      accessibilityLabel="资源筛选抽屉"
      scrollLabel="资源筛选条件列表"
      width={drawerWidth()}
      onClose={props.onClose}
      footer={
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
          }}
        >
          <View style={{ flex: 1 }}>
            <Button
              {...resetFocus}
              variant="neutral"
              size="sm"
              fullWidth={true}
              onPress={() => props.store.resetFilters()}
            >
              重置全部
            </Button>
          </View>
          <View style={{ flex: 1 }}>
            <Button
              {...applyFocus}
              variant="primary"
              size="sm"
              fullWidth={true}
              onPress={props.onClose}
            >
              应用筛选
            </Button>
          </View>
        </View>
      }
    >
      {/* Provider switcher when multiple catalogs (Modrinth / CurseForge) are registered */}
      {props.store.availableProviders().length > 1 ? (
        <DrawerSectionCard>
          <Text style={TYPO.caption}>来源平台</Text>
          <View class="flex-row items-center gap-1.5 flex-wrap">
            {props.store.availableProviders().map((pid, idx) => (
              <DrawerChoiceButton
                scopeId={scopeId}
                focusId={`${scopeId}.provider.${idx}`}
                label={formatProviderLabel(pid)}
                selected={props.store.providerId() === pid}
                onPress={() => props.store.setProviderId(pid)}
              />
            ))}
          </View>
        </DrawerSectionCard>
      ) : null}

      {/* Sort options (1-tap chips) */}
      <DrawerSectionCard>
        <Text style={TYPO.caption}>排序方式</Text>
        <View class="flex-row items-center gap-1.5 flex-wrap">
          {MARKET_SORT_SELECT_OPTIONS.map((opt, idx) => (
            <DrawerChoiceButton
              scopeId={scopeId}
              focusId={`${scopeId}.sort.${idx}`}
              label={opt}
              selected={props.store.sortBy() === opt}
              onPress={() => props.store.setSortBy(opt as MarketSortOption)}
            />
          ))}
        </View>
      </DrawerSectionCard>

      {/* Mod loader options (1-tap chips with loader icons; hidden in instance-scoped mode) */}
      {!hideLocked() ? (
        <DrawerSectionCard>
          <Text style={TYPO.caption}>模组加载器</Text>
          <View class="flex-row items-center gap-1.5 flex-wrap">
            {MARKET_LOADER_SELECT_OPTIONS.map((opt, idx) => (
              <DrawerChoiceButton
                scopeId={scopeId}
                focusId={`${scopeId}.loader.${idx}`}
                label={opt}
                icon={marketLoaderOptionIcon(opt)}
                selected={props.store.loaderFilter() === opt}
                onPress={() => props.store.setLoaderFilter(opt as MarketLoaderOption)}
              />
            ))}
          </View>
        </DrawerSectionCard>
      ) : null}

      {/* Game version selector (searchable across all Mojang release versions) */}
      {!hideLocked() ? (
        <DrawerSectionCard>
          <Text style={TYPO.caption}>游戏版本（仅正式版）</Text>
          <FocusableSelect
            scopeId={scopeId}
            focusId={`${scopeId}.version`}
            size="sm"
            searchable={true}
            searchPlaceholder="搜索版本..."
            maxDropdownHeight={200}
            value={() => props.store.versionFilter()}
            options={() =>
              props.store.releaseVersionOptions().map((ver) => ({ value: ver }))
            }
            accessibilityLabel="筛选游戏版本"
            onChange={(value) => props.store.setVersionFilter(value)}
          />
        </DrawerSectionCard>
      ) : null}

      {/* Dynamic localized category selector */}
      <DrawerSectionCard>
        <Text style={TYPO.caption}>内容分类</Text>
        <FocusableSelect
          scopeId={scopeId}
          focusId={`${scopeId}.category`}
          size="sm"
          searchable={true}
          searchPlaceholder={searchCategoryPlaceholder(props.locale())}
          maxDropdownHeight={200}
          value={() => props.store.selectedCategoryLabel()}
          options={() =>
            props.store.categorySelectOptions().map((opt) => ({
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
                      fontSize: Math.round(14 * props.scale()),
                      lineHeight: Math.round(18 * props.scale()),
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
          accessibilityLabel="筛选内容分类"
          onChange={(value) => props.store.selectCategoryByLabel(value)}
        />
      </DrawerSectionCard>
    </BedrockSideDrawer>
  );
}

function ActiveFilterChipPill(props: {
  scopeId: string;
  focusId: string;
  label: string;
  onPress: () => void;
}) {
  const focused = signal(false);
  const chipFocus = useFocusable(props.scopeId, props.focusId, {
    onActivate: props.onPress,
    onFocusChange: (isFocused) => focused.set(isFocused),
  });
  const showRing = () =>
    focused() &&
    (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad");

  return (
    <View
      {...chipFocus}
      focusable={true}
      accessibilityLabel={`清除筛选 ${props.label}`}
      onPress={props.onPress}
      style={{
        height: 24,
        paddingHorizontal: 8,
        backgroundColor: "#254E1C",
        borderWidth: 2,
        borderColor: showRing() ? "#FFFFFF" : "#3C8527",
        flexDirection: "row",
        alignItems: "center",
        gap: 4,
        flexShrink: 0,
      }}
    >
      <Text
        style={{
          fontSize: 12,
          lineHeight: 16,
          fontWeight: "400",
          color: "#C8F7B4",
        }}
      >
        {props.label}
      </Text>
      <OreIcon name="x" size={11} color="#C8F7B4" />
    </View>
  );
}

function ClearAllFiltersLink(props: {
  scopeId: string;
  focusId: string;
  onPress: () => void;
}) {
  const focused = signal(false);
  const clearFocus = useFocusable(props.scopeId, props.focusId, {
    onActivate: props.onPress,
    onFocusChange: (isFocused) => focused.set(isFocused),
  });
  const showRing = () =>
    focused() &&
    (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad");

  return (
    <View
      {...clearFocus}
      focusable={true}
      accessibilityLabel="清空全部筛选条件"
      onPress={props.onPress}
      style={{
        height: 24,
        paddingHorizontal: 8,
        backgroundColor: "#242425",
        borderWidth: 2,
        borderColor: showRing() ? "#FFFFFF" : "#1E1E1F",
        flexDirection: "row",
        alignItems: "center",
        flexShrink: 0,
      }}
    >
      <Text
        style={{
          fontSize: 12,
          lineHeight: 16,
          fontWeight: "400",
          color: "#D0D1D4",
        }}
      >
        清空
      </Text>
    </View>
  );
}

/**
 * Compact removable active-filter chip strip shown beneath the mobile single-row toolbar
 * ONLY when one or more non-default filters or search queries are active (0pt height otherwise).
 */
export function MarketActiveFilterStrip(props: {
  scopeId: string;
  chips: () => MarketActiveFilterChip[];
  onResetAll: () => void;
}) {
  return (
    <View
      accessibilityLabel="已激活筛选条件栏"
      style={{
        width: "100%",
        flexDirection: "row",
        alignItems: "center",
        flexWrap: "wrap",
        gap: 6,
        paddingTop: 2,
      }}
    >
      {props.chips().map((chip) => (
        <ActiveFilterChipPill
          scopeId={props.scopeId}
          focusId={`${props.scopeId}.filter.chip.${chip.key}`}
          label={chip.label}
          onPress={chip.onClear}
        />
      ))}
      <ClearAllFiltersLink
        scopeId={props.scopeId}
        focusId={`${props.scopeId}.filter.chip.clear`}
        onPress={props.onResetAll}
      />
    </View>
  );
}
