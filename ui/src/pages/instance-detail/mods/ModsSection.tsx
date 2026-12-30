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
import { ModDetailDrawer } from "./ModDetailDrawer";
import { ModListRow } from "./ModListRow";
import type { ModFilterTab } from "./modsState";

/**
 * 4. 模组管理（Mod Management）
 *
 * Implements the approved OreUI Bedrock layout:
 * - Vanilla instances display a clear guard banner + empty state without misleading actions;
 * - Modded instances render a unified `#48494A` sheet containing:
 *   1. Top Action Bar (`+ 添加模组`, `导入本地 .jar`, `打开目录`, total count & refresh);
 *   2. Search & Segmented Status Filter (`全部`, `已启用`, `已禁用`, `缺失前置`);
 *   3. Conditional Missing-Dependency CalloutBanner;
 *   4. Flat `2px` `#1E1E1F` black-outlined mod rows with non-nested Switch & Delete buttons;
 *   5. Right-docked `ModDetailDrawer` + destructive delete `alertDialog`.
 */
export function ModsSection(props: { store: InstanceDetailStore }) {
  const { store } = props;
  const inst = () => store.instance();

  if (inst().loaderKind === "vanilla") {
    return (
      <View class="flex-col gap-4 w-full">
        <CalloutBanner
          tone="info"
          title={t("instanceDetail.mods.vanilla_banner_title")}
          description={t("instanceDetail.mods.vanilla_banner_desc")}
        />
        <EmptyState
          title={t("instanceDetail.mods.empty_title")}
          description={t("instanceDetail.mods.vanilla_empty_desc", { slug: inst().slug })}
          bordered={true}
        />
      </View>
    );
  }

  const modsStore = store.getModsStore();
  const DELETE_MOD_SCOPE_ID = "dialog.delete_mod";

  useFocusScope(
    {
      id: DELETE_MOD_SCOPE_ID,
      trap: true,
      defaultFocusId: "delete_mod.cancel",
      onBack: () => {
        if (!modsStore.deleting()) modsStore.pendingDeleteMod.set(null);
      },
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("instanceDetail.mods.legend_cancel_delete") },
      ],
    },
    () => modsStore.pendingDeleteMod() !== null,
  );

  const confirmDeleteModFocus = useFocusable(
    DELETE_MOD_SCOPE_ID,
    "delete_mod.confirm",
    {
      isDisabled: () => modsStore.deleting(),
      onActivate: () => void modsStore.confirmDeleteMod(),
    },
  );
  const cancelDeleteModFocus = useFocusable(
    DELETE_MOD_SCOPE_ID,
    "delete_mod.cancel",
    {
      autoFocus: true,
      isDisabled: () => modsStore.deleting(),
      onActivate: () => modsStore.pendingDeleteMod.set(null),
    },
  );

  const modsAddFocus = useFocusable("instance_detail", "instance_detail.mods.add", {
    onActivate: () => store.openAddContent("mod"),
  });
  const modsImportFocus = useFocusable("instance_detail", "instance_detail.mods.import", {
    isDisabled: () => modsStore.importing(),
    onActivate: () => void modsStore.importLocalJar(),
  });
  const modsOpenDirFocus = useFocusable("instance_detail", "instance_detail.mods.open_dir", {
    onActivate: () => void modsStore.openModsDir(),
  });
  const modsCheckUpdatesFocus = useFocusable(
    "instance_detail",
    "instance_detail.mods.check_updates",
    {
      isDisabled: () =>
        modsStore.mods().length === 0 ||
        modsStore.updatingAll() ||
        modsStore.checkingUpdates(),
      onActivate: () => void modsStore.checkUpdates(true),
    },
  );
  const modsRefreshFocus = useFocusable("instance_detail", "instance_detail.mods.refresh", {
    onActivate: () => void modsStore.refresh(),
  });
  const modsUpdateAllFocus = useFocusable(
    "instance_detail",
    "instance_detail.mods.update_all",
    {
      isDisabled: () =>
        modsStore.counts().updates === 0 ||
        modsStore.checkingUpdates() ||
        modsStore.updatingAll(),
      onActivate: () => void modsStore.updateAllMods(),
    },
  );
  const modsEmptyImportFocus = useFocusable(
    "instance_detail",
    "instance_detail.mods.empty_import",
    {
      isDisabled: () => modsStore.mods().length > 0 || modsStore.importing(),
      onActivate: () => void modsStore.importLocalJar(),
    },
  );
  const modsResetFilterFocus = useFocusable(
    "instance_detail",
    "instance_detail.mods.reset_filters",
    {
      isDisabled: () => !hasActiveFilter() || visibleMods().length > 0,
      onActivate: modsStore.resetFilters,
    },
  );
  const modsSearchFocus = useTextFieldFocus("instance_detail", "instance_detail.mods.search");
  const counts = () => modsStore.counts();
  const visibleMods = () => modsStore.filteredMods();
  const hasActiveFilter = () =>
    modsStore.filterTab() !== "all" || modsStore.searchQuery().trim().length > 0;
  const pendingDelete = () => modsStore.pendingDeleteMod();
  const actionBtnWidth = () => Math.round(176 * (store.settings().uiScale || 1));

  return (
    <View class="flex-col gap-3 w-full">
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
                {...modsAddFocus}
                variant="primary"
                size="md"
                fullWidth={true}
                prefix={<OreIcon name="plus" size={16} color="#FFFFFF" />}
                onPress={() => store.openAddContent("mod")}
              >
                {t("instanceDetail.mods.add_mod")}
              </Button>
            </View>

            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...modsImportFocus}
                variant="secondary"
                size="md"
                fullWidth={true}
                isLoading={modsStore.importing()}
                prefix={<OreIcon name="folder-input" size={16} color="#1E1E1F" />}
                onPress={() => void modsStore.importLocalJar()}
              >
                {t("instanceDetail.mods.import_local_jar")}
              </Button>
            </View>

            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...modsOpenDirFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                prefix={<OreIcon name="package-open" size={16} color="#FFFFFF" />}
                onPress={() => void modsStore.openModsDir()}
              >
                {t("instanceDetail.mods.open_dir")}
              </Button>
            </View>

            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...modsCheckUpdatesFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                isLoading={modsStore.checkingUpdates()}
                isDisabled={modsStore.mods().length === 0 || modsStore.updatingAll()}
                prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
                onPress={() => void modsStore.checkUpdates(true)}
              >
                {t("instanceDetail.mods.check_updates")}
              </Button>
            </View>
          </View>

          <View class="flex-row items-center shrink-0">
            <IconButton
              {...modsRefreshFocus}
              variant="neutral"
              size="md"
              accessibilityLabel={t("instanceDetail.mods.refresh_a11y")}
              onPress={() => void modsStore.refresh()}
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
            {...modsSearchFocus}
            value={modsStore.searchQuery()}
            placeholder={t("instanceDetail.mods.search_placeholder")}
            clearable={true}
            accessibilityLabel={t("instanceDetail.mods.search_a11y")}
            onChange={({ value }) => modsStore.searchQuery.set(value)}
          />

          <FocusableSegmentedControl
            scopeId="instance_detail"
            groupId="instance_detail.mods.filter"
            value={modsStore.filterTab}
            accessibilityLabel={t("instanceDetail.mods.filter_a11y")}
            options={() => [
              { value: "all", label: t("instanceDetail.mods.filter_all", { count: counts().all }) },
              { value: "enabled", label: t("instanceDetail.mods.filter_enabled", { count: counts().enabled }) },
              { value: "disabled", label: t("instanceDetail.mods.filter_disabled", { count: counts().disabled }) },
              { value: "updates", label: t("instanceDetail.mods.filter_updates", { count: counts().updates }) },
              { value: "issues", label: t("instanceDetail.mods.filter_issues", { count: counts().issues }) },
            ]}
            onChange={(value) => modsStore.filterTab.set(value as ModFilterTab)}
          />
        </View>

        <SettingsDivider level={0} />

        {/* Zone 3: Update banner + Missing-dependency warning + Mod List */}
        <View
          style={{
            width: "100%",
            padding: 16,
            flexDirection: "column",
            gap: 10,
          }}
        >
          {counts().updates > 0 ? (
            <View
              style={{
                width: "100%",
                backgroundColor: "#1E3A23",
                borderWidth: 2,
                borderColor: "#3C8527",
                paddingHorizontal: 14,
                paddingVertical: 12,
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 12,
                flexWrap: "wrap",
              }}
            >
              <View class="flex-col gap-0.5 flex-1 min-w-0">
                <Text style={TYPO.bodyActive}>
                  {t("instanceDetail.mods.updates_banner_title", { count: counts().updates })}
                </Text>
                <Text style={TYPO.caption}>
                  {t("instanceDetail.mods.updates_banner_desc")}
                </Text>
              </View>
              <View style={{ width: Math.round(168 * (store.settings().uiScale || 1)), flexShrink: 0 }}>
                <Button
                  {...modsUpdateAllFocus}
                  variant="primary"
                  size="md"
                  fullWidth={true}
                  isLoading={modsStore.updatingAll()}
                  isDisabled={modsStore.checkingUpdates()}
                  prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
                  onPress={() => void modsStore.updateAllMods()}
                >
                  {t("instanceDetail.mods.update_all", { count: counts().updates })}
                </Button>
              </View>
            </View>
          ) : null}

          {counts().issues > 0 ? (
            <CalloutBanner
              tone="warning"
              title={t("instanceDetail.mods.missing_deps_banner_title", { count: counts().issues })}
              description={t("instanceDetail.mods.missing_deps_banner_desc")}
            />
          ) : null}

          {modsStore.loading() && modsStore.mods().length === 0 ? (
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
              <Text style={TYPO.meta}>{t("instanceDetail.mods.scanning")}</Text>
            </View>
          ) : modsStore.mods().length === 0 ? (
            <EmptyState
              title={t("instanceDetail.mods.empty_title")}
              description={t("instanceDetail.mods.empty_desc", { slug: inst().slug })}
              bordered={true}
              action={
                <View style={{ width: "70%", maxWidth: 320 }}>
                  <Button
                    {...modsEmptyImportFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    onPress={() => void modsStore.importLocalJar()}
                  >
                    {t("instanceDetail.mods.import_local_jar")}
                  </Button>
                </View>
              }
            />
          ) : visibleMods().length === 0 ? (
            <EmptyState
              title={t("instanceDetail.mods.no_match_title")}
              description={t("instanceDetail.mods.no_match_desc")}
              bordered={true}
              action={
                hasActiveFilter() ? (
                  <View style={{ width: "70%", maxWidth: 320 }}>
                    <Button
                      {...modsResetFilterFocus}
                      variant="secondary"
                      size="md"
                      fullWidth={true}
                      onPress={modsStore.resetFilters}
                    >
                      {t("instanceDetail.mods.clear_filters")}
                    </Button>
                  </View>
                ) : undefined
              }
            />
          ) : (
            <View style={{ width: "100%", flexDirection: "column", gap: 8 }}>
              {visibleMods().map((mod) => (
                <ModListRow
                  scopeId="instance_detail"
                  mod={mod}
                  missingDeps={modsStore.missingDepsFor(mod)}
                  busy={modsStore.isFileBusy(mod.fileName)}
                  updating={modsStore.isFileUpdating(mod.fileName)}
                  onInspect={() => modsStore.selectedModFile.set(mod.fileName)}
                  onToggle={(checked) => void modsStore.toggleMod(mod, checked)}
                  onUpdate={() => void modsStore.updateMod(mod)}
                />
              ))}
            </View>
          )}
        </View>
      </BedrockSettingsSheet>

      <ModDetailDrawer store={modsStore} />

      <Dialog
        open={pendingDelete() !== null}
        role="alertDialog"
        size="sm"
        footerLayout="stacked"
        title={t("instanceDetail.mods.delete_dialog_title")}
        description={
          pendingDelete()
            ? t("instanceDetail.mods.delete_dialog_desc", {
                name: pendingDelete()!.name,
                fileName: pendingDelete()!.fileName,
              })
            : undefined
        }
        onOpenChange={({ open }) => {
          if (!open) modsStore.pendingDeleteMod.set(null);
        }}
        footer={
          <View class="flex-col gap-2 w-full">
            <Button
              {...confirmDeleteModFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              isLoading={modsStore.deleting()}
              onPress={() => void modsStore.confirmDeleteMod()}
            >
              {t("instanceDetail.mods.confirm_delete")}
            </Button>
            <Button
              {...cancelDeleteModFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              isDisabled={modsStore.deleting()}
              onPress={() => modsStore.pendingDeleteMod.set(null)}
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
