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
        { action: "confirm", label: "确认" },
        { action: "back", label: "取消删除" },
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
          title="未检测到已启用的光影引擎模组（如 Iris / Oculus）"
          description="已显示当前目录中的光影包便于整理或删除；如需在游戏中启用光影，请在「模组管理」安装并启用 Iris、Oculus 或 OptiFine。"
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
                打开目录
              </Button>
            </View>
          </View>

          <View class="flex-row items-center shrink-0">
            <IconButton
              {...packsRefreshFocus}
              variant="neutral"
              size="md"
              accessibilityLabel={`刷新${copy.singular}列表`}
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
            accessibilityLabel={`搜索已安装${copy.singular}`}
            onChange={({ value }) => packsStore.searchQuery.set(value)}
          />

          <FocusableSegmentedControl
            scopeId="instance_detail"
            groupId={`instance_detail.packs.${kind}.filter`}
            value={packsStore.filterTab}
            accessibilityLabel={`筛选${copy.singular}状态`}
            options={() => [
              { value: "all", label: `全部 (${counts().all})` },
              { value: "enabled", label: `已启用 (${counts().enabled})` },
              { value: "disabled", label: `已禁用 (${counts().disabled})` },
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
              <Text style={TYPO.meta}>{`正在扫描并解析本地${copy.singular}...`}</Text>
            </View>
          ) : packsStore.packs().length === 0 ? (
            <EmptyState
              title={copy.emptyTitle}
              description={`当前目录 instances/${inst().slug}/${copy.dirName}/ 为空。点击上方「${copy.importButtonLabel}」或「${copy.addButtonLabel}」即可开始管理。`}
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
              title={`没有符合筛选条件的${copy.singular}`}
              description={`当前搜索关键词或状态筛选下暂无匹配项，可清除条件查看全部已安装${copy.singular}。`}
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
                      清除筛选条件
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
            ? `将从磁盘永久删除「${pendingDelete()!.name}」（${pendingDelete()!.fileName}），此操作无法撤销。`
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
              确认永久删除
            </Button>
            <Button
              {...cancelDeletePackFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              isDisabled={packsStore.deleting()}
              onPress={() => packsStore.pendingDeletePack.set(null)}
            >
              取消
            </Button>
          </View>
        }
      >
        <View />
      </Dialog>
    </View>
  );
}
