import { Image, Text, View } from "nsh";
import { Button, Switch, Tag } from "nsh-oreui";
import type { InstalledModDto } from "ore/launcher";
import {
  BedrockSideDrawer,
  DrawerMetaField,
  DrawerSectionCard,
  DrawerStatusStrip,
} from "../../../components/BedrockSideDrawer";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusable, useSwitchFocus } from "../../../focus";
import { TYPO } from "../../../layout/typography";
import {
  formatModFileSize,
  metadataKindLabel,
  type ModsStore,
} from "./modsState";

/**
 * Right-docked detail inspector drawer for a selected local mod (`ModListRow` press).
 *
 * Reuses the shared `BedrockSideDrawer` + `DrawerStatusStrip` shell extracted from
 * Resource Downloads (`MarketInstallDrawer`), docking cleanly below the desktop titlebar
 * while retaining the last mod snapshot across exit animations.
 */
export function ModDetailDrawer(props: { store: ModsStore }) {
  const { store } = props;
  let lastMod: InstalledModDto | null = null;

  const activeMod = (): InstalledModDto | null => {
    const live = store.selectedMod();
    if (live !== null) {
      lastMod = live;
    }
    return lastMod;
  };

  const isOpen = () => store.selectedMod() !== null;
  const DRAWER_SCOPE_ID = "drawer.mod_detail";

  const toggleFocus = useSwitchFocus(DRAWER_SCOPE_ID, "mod_detail.toggle", {
    autoFocus: true,
    isDisabled: () => {
      const target = store.selectedMod();
      if (!target) return true;
      return store.isFileBusy(target.fileName) || store.isFileUpdating(target.fileName);
    },
    onToggle: () => {
      const target = store.selectedMod();
      if (target) void store.toggleMod(target, !target.enabled);
    },
  });
  const updateFocus = useFocusable(DRAWER_SCOPE_ID, "mod_detail.update", {
    isDisabled: () => {
      const target = store.selectedMod();
      return !target?.updateVersionId || store.isFileUpdating(target.fileName);
    },
    onActivate: () => {
      const target = store.selectedMod();
      if (target) void store.updateMod(target);
    },
  });
  const openDirFocus = useFocusable(DRAWER_SCOPE_ID, "mod_detail.open_dir", {
    onActivate: () => void store.openModsDir(),
  });
  const deleteFocus = useFocusable(DRAWER_SCOPE_ID, "mod_detail.delete", {
    onActivate: () => {
      const target = store.selectedMod();
      if (target) store.pendingDeleteMod.set(target);
    },
  });

  const missingSet = (): Set<string> => {
    const current = activeMod();
    if (!current) return new Set();
    return new Set(
      store
        .missingDepsFor(current)
        .map((dep) => dep.projectId.trim().toLowerCase()),
    );
  };

  return (
    <BedrockSideDrawer
      open={isOpen()}
      scopeId={DRAWER_SCOPE_ID}
      defaultFocusId="mod_detail.toggle"
      title="模组详情"
      accessibilityLabel="模组详情抽屉"
      scrollLabel="模组详情内容"
      onClose={() => store.selectedModFile.set(null)}
      topStrip={
        activeMod() ? (
          <DrawerStatusStrip
            label="启用此模组"
            sublabel={
              activeMod()?.enabled
                ? "当前以 .jar 参与游戏加载"
                : "当前已重命名为 .jar.disabled，启动时跳过"
            }
            trailing={
              <Switch
                {...toggleFocus}
                checked={activeMod()?.enabled ?? false}
                isDisabled={
                  store.isFileBusy(activeMod()?.fileName ?? "") ||
                  store.isFileUpdating(activeMod()?.fileName ?? "")
                }
                accessibilityLabel={`详情抽屉切换模组 ${activeMod()?.name ?? ""}`}
                onChange={({ checked }) => {
                  const target = store.selectedMod();
                  if (target) void store.toggleMod(target, checked);
                }}
              />
            }
          />
        ) : undefined
      }
      footer={
        <View class="flex-row items-center gap-3 w-full">
          <View style={{ flex: 1, minWidth: 0 }}>
            <Button
              {...openDirFocus}
              variant="neutral"
              size="md"
              fullWidth={true}
              prefix={<OreIcon name="package-open" size={16} color="#FFFFFF" />}
              onPress={() => void store.openModsDir()}
            >
              打开目录
            </Button>
          </View>
          <View style={{ flex: 1, minWidth: 0 }}>
            <Button
              {...deleteFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              prefix={<OreIcon name="trash" size={16} color="#FFFFFF" />}
              onPress={() => {
                const target = store.selectedMod();
                if (target) store.pendingDeleteMod.set(target);
              }}
            >
              删除模组
            </Button>
          </View>
        </View>
      }
    >
      {activeMod() ? (
        <View style={{ width: "100%", flexDirection: "column", gap: 10 }}>
          {/* Hero identity card */}
          <DrawerSectionCard tone="recessed">
            <View class="flex-row items-center gap-3 w-full">
              <View
                style={{
                  width: 52,
                  height: 52,
                  flexShrink: 0,
                  backgroundColor: "#313233",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  alignItems: "center",
                  justifyContent: "center",
                  overflow: "hidden",
                }}
              >
                {activeMod()?.iconUri ? (
                  <Image
                    src={activeMod()?.iconUri ?? ""}
                    style={{ width: 48, height: 48, objectFit: "contain" }}
                    accessibilityLabel={`${activeMod()?.name ?? ""} 详情图标`}
                  />
                ) : (
                  <OreIcon name="package" size={24} color="#FFA94D" />
                )}
              </View>

              <View class="flex-1 min-w-0 flex-col gap-1">
                <Text class="truncate" style={TYPO.heading}>
                  {activeMod()?.name ?? ""}
                </Text>
                <Text class="truncate" style={TYPO.caption}>
                  {`v${activeMod()?.version ?? ""} · ${metadataKindLabel(activeMod()?.metadataKind ?? "unknown")}`}
                </Text>
              </View>

              <Tag
                tone={activeMod()?.enabled ? "primary" : "neutral"}
                label={activeMod()?.enabled ? "已启用" : "已禁用"}
              />
            </View>
          </DrawerSectionCard>

          {/* Update available card */}
          {activeMod()?.updateVersionId ? (
            <DrawerSectionCard tone="recessed">
              <View class="flex-col gap-2 w-full">
                <View class="flex-row items-center justify-between gap-2 w-full">
                  <Text style={TYPO.bodyActive}>发现可用更新</Text>
                  <Tag
                    tone="primary"
                    label={`v${activeMod()?.updateVersionNumber ?? ""}`}
                  />
                </View>
                <Text style={TYPO.caption}>
                  {`当前版本 v${activeMod()?.version ?? ""} → 最新兼容版本 v${activeMod()?.updateVersionNumber ?? ""}`}
                </Text>
                <Button
                  {...updateFocus}
                  variant="primary"
                  size="md"
                  fullWidth={true}
                  isLoading={store.isFileUpdating(activeMod()?.fileName ?? "")}
                  prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
                  onPress={() => {
                    const target = store.selectedMod();
                    if (target) void store.updateMod(target);
                  }}
                >
                  {`更新至 v${activeMod()?.updateVersionNumber ?? ""}`}
                </Button>
              </View>
            </DrawerSectionCard>
          ) : null}

          {/* Description */}
          {activeMod()?.description ? (
            <DrawerSectionCard>
              <Text style={TYPO.caption}>模组简介</Text>
              <Text style={{ ...TYPO.meta, lineHeight: 20 }}>
                {activeMod()?.description ?? ""}
              </Text>
            </DrawerSectionCard>
          ) : null}

          {/* Required dependencies */}
          <DrawerSectionCard>
            <Text style={TYPO.caption}>必需前置依赖</Text>
            {(activeMod()?.requiredDeps.length ?? 0) === 0 ? (
              <Text style={TYPO.meta}>无外部必需前置依赖</Text>
            ) : (
              <View class="flex-col gap-2 w-full">
                {(activeMod()?.requiredDeps ?? []).map((dep) => {
                  const isMissing = missingSet().has(
                    dep.projectId.trim().toLowerCase(),
                  );
                  const enabled = activeMod()?.enabled ?? false;
                  return (
                    <View
                      style={{
                        backgroundColor: "#242526",
                        borderWidth: 2,
                        borderColor: "#1E1E1F",
                        paddingHorizontal: 10,
                        paddingVertical: 8,
                        flexDirection: "row",
                        alignItems: "center",
                        justifyContent: "space-between",
                        gap: 8,
                        width: "100%",
                      }}
                    >
                      <Text class="truncate" style={TYPO.meta}>
                        {dep.title}
                      </Text>
                      <Tag
                        tone={
                          !enabled
                            ? "neutral"
                            : isMissing
                              ? "warning"
                              : "primary"
                        }
                        label={
                          !enabled ? "未校验" : isMissing ? "缺失" : "已满足"
                        }
                      />
                    </View>
                  );
                })}
              </View>
            )}
          </DrawerSectionCard>

          {/* File & technical details */}
          <DrawerSectionCard>
            <DrawerMetaField label="Mod ID" value={activeMod()?.modId ?? ""} />
            <DrawerMetaField label="版本" value={activeMod()?.version ?? ""} />
            <DrawerMetaField
              label="作者"
              value={
                (activeMod()?.authors.length ?? 0) > 0
                  ? (activeMod()?.authors ?? []).join("、")
                  : "未标注"
              }
            />
            <DrawerMetaField
              label="文件大小"
              value={formatModFileSize(activeMod()?.sizeBytes ?? 0)}
            />
            <DrawerMetaField
              label="文件名"
              value={activeMod()?.fileName ?? ""}
              stacked={true}
            />
            <DrawerMetaField
              label="SHA-1 校验值"
              value={activeMod()?.sha1 ?? ""}
              stacked={true}
            />
          </DrawerSectionCard>
        </View>
      ) : null}
    </BedrockSideDrawer>
  );
}
