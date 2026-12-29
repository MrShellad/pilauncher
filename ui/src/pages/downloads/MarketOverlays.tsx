import { Text, View } from "nsh";
import { Button, Dialog, TextField } from "nsh-oreui";
import {
  useFocusScope,
  useFocusable,
  useTextFieldFocus,
} from "../../focus";
import { TYPO } from "../../layout/typography";
import {
  MARKET_QUICK_SEARCH_CHIPS,
  MODPACK_QUICK_SEARCH_CHIPS,
} from "./marketplaceData";
import type { MarketplaceStore } from "./marketplaceState";

const SEARCH_SCOPE_ID = "dialog.market_search";

function MarketSearchClearButton(props: { onPress: () => void }) {
  const clearFocus = useFocusable(SEARCH_SCOPE_ID, "market_search.clear", {
    onActivate: props.onPress,
  });
  return (
    <Button
      {...clearFocus}
      variant="neutral"
      size="md"
      fullWidth={true}
      onPress={props.onPress}
    >
      清空搜索关键字
    </Button>
  );
}

function MarketSearchChipButton(props: {
  index: number;
  chip: string;
  isSelected: () => boolean;
  onPress: () => void;
}) {
  const chipFocus = useFocusable(
    SEARCH_SCOPE_ID,
    `market_search.chip.${props.index}`,
    {
      onActivate: props.onPress,
    },
  );
  return (
    <Button
      {...chipFocus}
      variant={props.isSelected() ? "primary" : "neutral"}
      size="sm"
      onPress={props.onPress}
    >
      {props.chip}
    </Button>
  );
}

/**
 * Controller-friendly Search Dialog (`搜索`).
 * Submits real Modrinth v2 catalog searches via `store.submitSearch()`.
 */
export function MarketSearchDialog(props: { store: MarketplaceStore }) {
  const { store } = props;
  const isModpack = () => store.activeCategory() === "modpack";
  const chips = () =>
    isModpack() ? MODPACK_QUICK_SEARCH_CHIPS : MARKET_QUICK_SEARCH_CHIPS;

  const confirmSearch = () => {
    store.setSearchDialogOpen(false);
    store.submitSearch();
  };

  useFocusScope(
    {
      id: SEARCH_SCOPE_ID,
      trap: true,
      defaultFocusId: "market_search.input",
      onBack: () => store.setSearchDialogOpen(false),
      legend: () => [
        { action: "confirm", label: "搜索" },
        { action: "back", label: "关闭" },
      ],
    },
    () => store.searchDialogOpen(),
  );

  const inputFocus = useTextFieldFocus(SEARCH_SCOPE_ID, "market_search.input", {
    autoFocus: true,
  });
  const submitFocus = useFocusable(SEARCH_SCOPE_ID, "market_search.submit", {
    onActivate: confirmSearch,
  });
  const closeFocus = useFocusable(SEARCH_SCOPE_ID, "market_search.close", {
    onActivate: () => store.setSearchDialogOpen(false),
  });

  return (
    <Dialog
      open={store.searchDialogOpen()}
      title={isModpack() ? "搜索整合包" : "搜索模组与资源"}
      description={
        isModpack()
          ? "输入关键字实时搜索 Modrinth 整合包，或直接点选下方热门快捷词。"
          : "输入关键字实时搜索 Modrinth，或直接点选下方热门快捷词。"
      }
      footerLayout="stacked"
      onOpenChange={({ open }) => store.setSearchDialogOpen(open)}
      footer={
        <View class="flex-col gap-2 w-full">
          <Button
            {...submitFocus}
            variant="primary"
            size="md"
            fullWidth={true}
            onPress={confirmSearch}
          >
            立即搜索
          </Button>
          {store.searchQuery().trim().length > 0 ? (
            <MarketSearchClearButton
              onPress={() => {
                store.setSearchQuery("");
                store.setSearchDialogOpen(false);
                store.submitSearch();
              }}
            />
          ) : null}
          <Button
            {...closeFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={() => store.setSearchDialogOpen(false)}
          >
            关闭
          </Button>
        </View>
      }
    >
      <View class="flex-col gap-3 w-full">
        <TextField
          {...inputFocus}
          label="关键字"
          placeholder={
            isModpack()
              ? "例如 Fabulously Optimized、Better MC、Create..."
              : "例如 Sodium、Iris、Create、Xaero..."
          }
          value={store.searchQuery()}
          clearable={true}
          accessibilityLabel={isModpack() ? "整合包搜索输入框" : "模组市场搜索输入框"}
          onChange={({ value }) => store.setSearchQuery(value)}
          onSubmit={confirmSearch}
        />
        <View class="flex-col gap-2 w-full">
          <Text style={TYPO.caption}>热门快捷词</Text>
          <View class="flex-row items-center gap-2 flex-wrap">
            {chips().map((chip, idx) => (
              <MarketSearchChipButton
                index={idx}
                chip={chip}
                isSelected={() => store.searchQuery().trim() === chip}
                onPress={() => {
                  store.setSearchQuery(chip);
                  confirmSearch();
                }}
              />
            ))}
          </View>
        </View>
      </View>
    </Dialog>
  );
}
