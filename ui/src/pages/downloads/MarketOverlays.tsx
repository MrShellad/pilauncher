import { Text, View } from "nsh";
import { Button, Dialog, TextField } from "nsh-oreui";
import {
  AdaptiveDialogActions,
  type AdaptiveDialogAction,
  adaptiveDialogFooterLayout,
  adaptiveDialogMaxWidth,
} from "../../components/AdaptiveDialogFooter";
import {
  useFocusScope,
  useFocusable,
  useTextFieldFocus,
} from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import {
  MARKET_QUICK_SEARCH_CHIPS,
  MODPACK_QUICK_SEARCH_CHIPS,
} from "./marketplaceData";
import type { MarketplaceStore } from "./marketplaceState";

const SEARCH_SCOPE_ID = "dialog.market_search";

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
        { action: "confirm", label: t("common.search") },
        { action: "back", label: t("common.close") },
      ],
    },
    () => store.searchDialogOpen(),
  );

  const clearSearch = () => {
    store.setSearchQuery("");
    store.setSearchDialogOpen(false);
    store.submitSearch();
  };

  const inputFocus = useTextFieldFocus(SEARCH_SCOPE_ID, "market_search.input", {
    autoFocus: true,
  });
  const submitFocus = useFocusable(SEARCH_SCOPE_ID, "market_search.submit", {
    onActivate: confirmSearch,
  });
  const clearFocus = useFocusable(SEARCH_SCOPE_ID, "market_search.clear", {
    isDisabled: () => store.searchQuery().trim().length === 0,
    onActivate: clearSearch,
  });
  const closeFocus = useFocusable(SEARCH_SCOPE_ID, "market_search.close", {
    onActivate: () => store.setSearchDialogOpen(false),
  });

  const searchActions = (): AdaptiveDialogAction[] => {
    const list: AdaptiveDialogAction[] = [
      {
        focusProps: submitFocus,
        variant: "primary",
        label: t("market.search_dialog.submit"),
        mobileFlex: 1.3,
        mobileMinWidth: 112,
        onPress: confirmSearch,
      },
    ];
    if (store.searchQuery().trim().length > 0) {
      list.push({
        focusProps: clearFocus,
        variant: "neutral",
        label: t("market.search_dialog.clear_query"),
        mobileFlex: 1.1,
        mobileMinWidth: 108,
        onPress: clearSearch,
      });
    }
    list.push({
      focusProps: closeFocus,
      variant: "secondary",
      label: t("common.close"),
      mobileFlex: 0.9,
      mobileMinWidth: 84,
      onPress: () => store.setSearchDialogOpen(false),
    });
    return list;
  };

  return (
    <Dialog
      open={store.searchDialogOpen()}
      title={
        isModpack()
          ? t("market.search_dialog.title_modpack")
          : t("market.search_dialog.title_default")
      }
      description={
        isModpack()
          ? t("market.search_dialog.desc_modpack")
          : t("market.search_dialog.desc_default")
      }
      footerLayout={adaptiveDialogFooterLayout()}
      maxWidth={adaptiveDialogMaxWidth(520, 620)}
      onOpenChange={({ open }) => store.setSearchDialogOpen(open)}
      footer={<AdaptiveDialogActions actions={searchActions} />}
    >
      <View class="flex-col gap-3 w-full">
        <TextField
          {...inputFocus}
          label={t("market.search_dialog.keyword_label")}
          placeholder={
            isModpack()
              ? t("market.search_dialog.placeholder_modpack")
              : t("market.search_dialog.placeholder_default")
          }
          value={store.searchQuery()}
          clearable={true}
          accessibilityLabel={
            isModpack()
              ? t("market.search_dialog.input_a11y_modpack")
              : t("market.search_dialog.input_a11y_default")
          }
          onChange={({ value }) => store.setSearchQuery(value)}
          onSubmit={confirmSearch}
        />
        <View class="flex-col gap-2 w-full">
          <Text style={TYPO.caption}>{t("market.search_dialog.quick_chips")}</Text>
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
