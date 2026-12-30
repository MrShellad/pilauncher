import { Text, View } from "nsh";
import { Button, Dialog, TextField } from "nsh-oreui";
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
      {t("market.search_dialog.clear_query")}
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
        { action: "confirm", label: t("common.search") },
        { action: "back", label: t("common.close") },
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
            {t("market.search_dialog.submit")}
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
            {t("common.close")}
          </Button>
        </View>
      }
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
