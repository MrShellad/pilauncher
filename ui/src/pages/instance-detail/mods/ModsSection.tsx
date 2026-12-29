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
          title="当前为官方原版实例，不会加载外部模组"
          description="如需安装与管理 Mod，请在实例列表新建 NeoForge、Fabric、Quilt 或 Forge 引导器实例。"
        />
        <EmptyState
          title="暂无已安装的模组"
          description={`原版实例无需模组目录（instances/${inst().slug}/mods/）；创建模组加载器实例后即可导入、启停与排查前置依赖。`}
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
        { action: "confirm", label: "确认" },
        { action: "back", label: "取消删除" },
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
                添加模组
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
                导入本地 .jar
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
                打开目录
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
                检查更新
              </Button>
            </View>
          </View>

          <View class="flex-row items-center shrink-0">
            <IconButton
              {...modsRefreshFocus}
              variant="neutral"
              size="md"
              accessibilityLabel="刷新模组列表"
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
            placeholder="搜索已安装模组名称、Mod ID、作者或文件名..."
            clearable={true}
            accessibilityLabel="搜索已安装模组"
            onChange={({ value }) => modsStore.searchQuery.set(value)}
          />

          <FocusableSegmentedControl
            scopeId="instance_detail"
            groupId="instance_detail.mods.filter"
            value={modsStore.filterTab}
            accessibilityLabel="筛选模组状态"
            options={() => [
              { value: "all", label: `全部 (${counts().all})` },
              { value: "enabled", label: `已启用 (${counts().enabled})` },
              { value: "disabled", label: `已禁用 (${counts().disabled})` },
              { value: "updates", label: `可更新 (${counts().updates})` },
              { value: "issues", label: `缺失前置 (${counts().issues})` },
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
                  {`发现 ${counts().updates} 个模组有可用更新`}
                </Text>
                <Text style={TYPO.caption}>
                  已按当前实例的 Minecraft 版本与加载器筛选兼容更新，更新过程自动校验哈希并保留禁用状态。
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
                  {`全部更新 (${counts().updates})`}
                </Button>
              </View>
            </View>
          ) : null}

          {counts().issues > 0 ? (
            <CalloutBanner
              tone="warning"
              title={`检测到 ${counts().issues} 个已启用模组缺少必需前置依赖`}
              description="缺少必需前置依赖可能导致游戏启动崩溃，请补充安装对应前置模组或先关闭受影响的模组开关。"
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
              <Text style={TYPO.meta}>正在扫描并解析本地模组元数据...</Text>
            </View>
          ) : modsStore.mods().length === 0 ? (
            <EmptyState
              title="暂无已安装的模组"
              description={`当前目录 instances/${inst().slug}/mods/ 为空。点击上方「导入本地 .jar」或「添加模组」即可开始管理。`}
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
                    导入本地 .jar
                  </Button>
                </View>
              }
            />
          ) : visibleMods().length === 0 ? (
            <EmptyState
              title="没有符合筛选条件的模组"
              description="当前搜索关键词或状态筛选下暂无匹配项，可清除条件查看全部已安装模组。"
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
                      清除筛选条件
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
        title="确认删除模组"
        description={
          pendingDelete()
            ? `将从磁盘永久删除「${pendingDelete()!.name}」（${pendingDelete()!.fileName}），此操作无法撤销。`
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
              确认永久删除
            </Button>
            <Button
              {...cancelDeleteModFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              isDisabled={modsStore.deleting()}
              onPress={() => modsStore.pendingDeleteMod.set(null)}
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
