import { Text, View } from "nsh";
import {
  Button,
  CalloutBanner,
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
  useFocusScope,
  useFocusable,
  useTextFieldFocus,
} from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import type { InstanceDetailStore } from "../instanceDetailState";
import { PackDetailDrawer } from "./PackDetailDrawer";
import { PackListRow } from "./PackListRow";
import type { ContentPackKind, PackFilterTab } from "./packsState";

/**
 * Shared Resource Packs (`resourcepacks/`) & Shader Packs (`shaderpacks/`) management panel.
 *
 * Aligns 1:1 with `ModsSection`:
 * - Unified `#48494A` `BedrockSettingsSheet` container;
 * - Equal-width top action buttons (`+ 添加资源包/光影包`, `导入本地 .zip`, `打开目录`) + right refresh button;
 * - Search box + 3-state `SegmentedControl` (`全部` / `已启用` / `已禁用`);
 * - Pixel-aligned `68px` `PackListRow` entries (platform-first cached icons, no inline delete button);
 * - Shared `BedrockSideDrawer` inspector (`PackDetailDrawer`) + destructive `alertDialog` confirmation.
 */
export function PacksSection(props: {
  store: InstanceDetailStore;
  kind: ContentPackKind;
}) {
  const { store, kind } = props;
  const inst = () => store.instance();
  const packsStore = store.getPacksStore(kind);
  const { copy } = packsStore;
  const DELETE_PACK_SCOPE_ID = `dialog.delete_pack.${kind}`;

  useFocusScope(
    {
      id: DELETE_PACK_SCOPE_ID,
      trap: true,
      defaultFocusId: "delete_pack.cancel",
      onBack: () => {
        if (!packsStore.deleting()) packsStore.pendingDeletePack.set(null);
      },
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("instanceDetail.packs.legend_cancel_delete") },
      ],
    },
    () => packsStore.pendingDeletePack() !== null,
  );

  const confirmDeletePackFocus = useFocusable(
    DELETE_PACK_SCOPE_ID,
    "delete_pack.confirm",
    {
      isDisabled: () => packsStore.deleting(),
      onActivate: () => void packsStore.confirmDeletePack(),
    },
  );
  const cancelDeletePackFocus = useFocusable(
    DELETE_PACK_SCOPE_ID,
    "delete_pack.cancel",
    {
      autoFocus: true,
      isDisabled: () => packsStore.deleting(),
      onActivate: () => packsStore.pendingDeletePack.set(null),
    },
  );

  const packsAddFocus = useFocusable(
    "instance_detail",
    `instance_detail.packs.${kind}.add`,
    {
      onActivate: () => store.openAddContent(kind),
    },
  );
  const packsImportFocus = useFocusable(
    "instance_detail",
    `instance_detail.packs.${kind}.import`,
    {
      isDisabled: () => packsStore.importing(),
      onActivate: () => void packsStore.importLocalZip(),
    },
  );
  const packsOpenDirFocus = useFocusable(
    "instance_detail",
    `instance_detail.packs.${kind}.open_dir`,
    {
      onActivate: () => void packsStore.openPacksDir(),
    },
  );
  const packsRefreshFocus = useFocusable(
    "instance_detail",
    `instance_detail.packs.${kind}.refresh`,
    {
      onActivate: () => void packsStore.refresh(),
    },
  );
  const packsEmptyImportFocus = useFocusable(
    "instance_detail",
    `instance_detail.packs.${kind}.empty_import`,
    {
      isDisabled: () => packsStore.packs().length > 0 || packsStore.importing(),
      onActivate: () => void packsStore.importLocalZip(),
    },
  );
  const packsResetFilterFocus = useFocusable(
    "instance_detail",
    `instance_detail.packs.${kind}.reset_filters`,
    {
      isDisabled: () => !hasActiveFilter() || visiblePacks().length > 0,
      onActivate: packsStore.resetFilters,
    },
  );
  const packsSearchFocus = useTextFieldFocus(
    "instance_detail",
    `instance_detail.packs.${kind}.search`,
  );
  const counts = () => packsStore.counts();
  const visiblePacks = () => packsStore.filteredPacks();
  const hasActiveFilter = () =>
    packsStore.filterTab() !== "all" ||
    packsStore.searchQuery().trim().length > 0;
  const pendingDelete = () => packsStore.pendingDeletePack();
  const actionBtnWidth = () =>
    Math.round(176 * (store.settings().uiScale || 1));

  return (
    <View class="flex-col gap-3 w-full">
      {kind === "shader" && !store.hasEnabledShaderMod() ? (
        <CalloutBanner
          tone="info"
          title={t("instanceDetail.packs.shader_engine_missing_title")}
          description={t("instanceDetail.packs.shader_engine_missing_desc")}
        />
      ) : null}

      <BedrockSettingsSheet>
        {/* Zone 1: Top Action Bar */}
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
          <View class="flex-row items-center gap-2 flex-wrap">
            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...packsAddFocus}
                variant="primary"
                size="md"
                fullWidth={true}
                prefix={<OreIcon name="plus" size={16} color="#FFFFFF" />}
                onPress={() => store.openAddContent(kind)}
              >
                {copy.addButtonLabel}
              </Button>
            </View>

            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...packsImportFocus}
                variant="secondary"
                size="md"
                fullWidth={true}
                isLoading={packsStore.importing()}
                prefix={<OreIcon name="folder-input" size={16} color="#1E1E1F" />}
                onPress={() => void packsStore.importLocalZip()}
              >
                {copy.importButtonLabel}
              </Button>
            </View>

            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...packsOpenDirFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                prefix={<OreIcon name="package-open" size={16} color="#FFFFFF" />}
                onPress={() => void packsStore.openPacksDir()}
              >
                {t("instanceDetail.packs.open_dir")}
              </Button>
            </View>
          </View>

          <View class="flex-row items-center shrink-0">
            <IconButton
              {...packsRefreshFocus}
              variant="neutral"
              size="md"
              accessibilityLabel={copy.refreshA11y}
              onPress={() => void packsStore.refresh()}
            >
              <OreIcon name="refresh-cw" size={16} color="#FFFFFF" />
            </IconButton>
          </View>
        </View>

        <SettingsDivider level={0} />

        {/* Zone 2: Search & Segmented Status Filter */}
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
            {...packsSearchFocus}
            value={packsStore.searchQuery()}
            placeholder={copy.searchPlaceholder}
            clearable={true}
            accessibilityLabel={copy.searchA11y}
            onChange={({ value }) => packsStore.searchQuery.set(value)}
          />

          <FocusableSegmentedControl
            scopeId="instance_detail"
            groupId={`instance_detail.packs.${kind}.filter`}
            value={packsStore.filterTab}
            accessibilityLabel={copy.filterA11y}
            options={() => [
              { value: "all", label: t("instanceDetail.packs.filter_all", { count: counts().all }) },
              { value: "enabled", label: t("instanceDetail.packs.filter_enabled", { count: counts().enabled }) },
              { value: "disabled", label: t("instanceDetail.packs.filter_disabled", { count: counts().disabled }) },
            ]}
            onChange={(value) => packsStore.filterTab.set(value as PackFilterTab)}
          />
        </View>

        <SettingsDivider level={0} />

        {/* Zone 3: Pack List */}
        <View
          style={{
            width: "100%",
            padding: 16,
            flexDirection: "column",
            gap: 10,
          }}
        >
          {packsStore.loading() && packsStore.packs().length === 0 ? (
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
              <Text style={TYPO.meta}>{copy.scanningLabel}</Text>
            </View>
          ) : packsStore.packs().length === 0 ? (
            <EmptyState
              title={copy.emptyTitle}
              description={copy.emptyDesc(inst().slug)}
              bordered={true}
              action={
                <View style={{ width: "70%", maxWidth: 320 }}>
                  <Button
                    {...packsEmptyImportFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    onPress={() => void packsStore.importLocalZip()}
                  >
                    {copy.importButtonLabel}
                  </Button>
                </View>
              }
            />
          ) : visiblePacks().length === 0 ? (
            <EmptyState
              title={copy.noMatchTitle}
              description={copy.noMatchDesc}
              bordered={true}
              action={
                hasActiveFilter() ? (
                  <View style={{ width: "70%", maxWidth: 320 }}>
                    <Button
                      {...packsResetFilterFocus}
                      variant="secondary"
                      size="md"
                      fullWidth={true}
                      onPress={packsStore.resetFilters}
                    >
                      {t("instanceDetail.packs.clear_filters")}
                    </Button>
                  </View>
                ) : undefined
              }
            />
          ) : (
            <View style={{ width: "100%", flexDirection: "column", gap: 8 }}>
              {visiblePacks().map((pack) => (
                <PackListRow
                  scopeId="instance_detail"
                  kind={kind}
                  pack={pack}
                  copy={copy}
                  busy={packsStore.togglingFile() === pack.fileName}
                  onInspect={() =>
                    packsStore.selectedPackFile.set(pack.fileName)
                  }
                  onToggle={(checked) =>
                    void packsStore.togglePack(pack, checked)
                  }
                />
              ))}
            </View>
          )}
        </View>
      </BedrockSettingsSheet>

      <PackDetailDrawer store={packsStore} />

      <Dialog
        open={pendingDelete() !== null}
        role="alertDialog"
        size="sm"
        footerLayout="stacked"
        title={copy.deleteDialogTitle}
        description={
          pendingDelete()
            ? t("instanceDetail.packs.delete_dialog_desc", {
                name: pendingDelete()!.name,
                fileName: pendingDelete()!.fileName,
              })
            : undefined
        }
        onOpenChange={({ open }) => {
          if (!open) packsStore.pendingDeletePack.set(null);
        }}
        footer={
          <View class="flex-col gap-2 w-full">
            <Button
              {...confirmDeletePackFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              isLoading={packsStore.deleting()}
              onPress={() => void packsStore.confirmDeletePack()}
            >
              {t("instanceDetail.packs.confirm_delete")}
            </Button>
            <Button
              {...cancelDeletePackFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              isDisabled={packsStore.deleting()}
              onPress={() => packsStore.pendingDeletePack.set(null)}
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
