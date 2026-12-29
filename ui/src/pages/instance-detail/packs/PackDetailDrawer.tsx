import { Image, Text, View } from "nsh";
import { Button, Switch, Tag } from "nsh-oreui";
import type { InstalledPackDto } from "ore/launcher";
import {
  BedrockSideDrawer,
  DrawerMetaField,
  DrawerSectionCard,
  DrawerStatusStrip,
} from "../../../components/BedrockSideDrawer";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusable, useSwitchFocus } from "../../../focus";
import { TYPO } from "../../../layout/typography";
import { formatPackFileSize, type PacksStore } from "./packsState";

/**
 * Right-docked detail inspector drawer shared by Resource Packs & Shader Packs.
 *
 * Reuses `BedrockSideDrawer` + `DrawerStatusStrip` + `DrawerSectionCard` + `DrawerMetaField`
 * for 1:1 visual consistency with `ModDetailDrawer` and `MarketInstallDrawer`.
 */
export function PackDetailDrawer(props: { store: PacksStore }) {
  const { store } = props;
  const { copy } = store;
  let lastPack: InstalledPackDto | null = null;

  const activePack = (): InstalledPackDto | null => {
    const live = store.selectedPack();
    if (live !== null) {
      lastPack = live;
    }
    return lastPack;
  };

  const isOpen = () => store.selectedPack() !== null;
  const DRAWER_SCOPE_ID = `drawer.pack_detail.${store.kind}`;

  const toggleFocus = useSwitchFocus(DRAWER_SCOPE_ID, "pack_detail.toggle", {
    autoFocus: true,
    isDisabled: () => {
      const target = store.selectedPack();
      return !target || store.togglingFile() === target.fileName;
    },
    onToggle: () => {
      const target = store.selectedPack();
      if (target) void store.togglePack(target, !target.enabled);
    },
  });
  const openDirFocus = useFocusable(DRAWER_SCOPE_ID, "pack_detail.open_dir", {
    onActivate: () => void store.openPacksDir(),
  });
  const deleteFocus = useFocusable(DRAWER_SCOPE_ID, "pack_detail.delete", {
    onActivate: () => {
      const target = store.selectedPack();
      if (target) store.pendingDeletePack.set(target);
    },
  });

  return (
    <BedrockSideDrawer
      open={isOpen()}
      scopeId={DRAWER_SCOPE_ID}
      defaultFocusId="pack_detail.toggle"
      title={copy.drawerTitle}
      accessibilityLabel={`${copy.singular}详情抽屉`}
      scrollLabel={`${copy.singular}详情内容`}
      onClose={() => store.selectedPackFile.set(null)}
      topStrip={
        activePack() ? (
          <DrawerStatusStrip
            label={`启用此${copy.singular}`}
            sublabel={
              activePack()?.enabled
                ? `位于 ${copy.dirName}/，游戏内可直接选用`
                : "当前已附加 .disabled 后缀，启动时隐藏"
            }
            trailing={
              <Switch
                {...toggleFocus}
                checked={activePack()?.enabled ?? false}
                isDisabled={
                  store.togglingFile() === (activePack()?.fileName ?? "")
                }
                accessibilityLabel={`详情抽屉切换${copy.singular} ${activePack()?.name ?? ""}`}
                onChange={({ checked }) => {
                  const target = store.selectedPack();
                  if (target) void store.togglePack(target, checked);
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
              onPress={() => void store.openPacksDir()}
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
                const target = store.selectedPack();
                if (target) store.pendingDeletePack.set(target);
              }}
            >
              {copy.deleteButtonLabel}
            </Button>
          </View>
        </View>
      }
    >
      {activePack() ? (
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
                {activePack()?.iconUri ? (
                  <Image
                    src={activePack()?.iconUri ?? ""}
                    style={{ width: 48, height: 48, objectFit: "contain" }}
                    accessibilityLabel={`${activePack()?.name ?? ""} 详情图标`}
                  />
                ) : (
                  <OreIcon
                    name={copy.fallbackIcon}
                    size={24}
                    color={copy.fallbackIconColor}
                  />
                )}
              </View>

              <View class="flex-1 min-w-0 flex-col gap-1">
                <Text class="truncate" style={TYPO.heading}>
                  {activePack()?.name ?? ""}
                </Text>
                <Text class="truncate" style={TYPO.caption}>
                  {activePack()?.version
                    ? `v${activePack()!.version}`
                    : activePack()?.isDirectory
                      ? "本地文件夹"
                      : "本地 .zip 压缩包"}
                </Text>
              </View>

              <Tag
                tone={activePack()?.enabled ? "primary" : "neutral"}
                label={activePack()?.enabled ? "已启用" : "已禁用"}
              />
            </View>
          </DrawerSectionCard>

          {/* Description */}
          {activePack()?.description ? (
            <DrawerSectionCard>
              <Text style={TYPO.caption}>{`${copy.singular}简介`}</Text>
              <Text style={{ ...TYPO.meta, lineHeight: 20 }}>
                {activePack()?.description ?? ""}
              </Text>
            </DrawerSectionCard>
          ) : null}

          {/* Technical details */}
          <DrawerSectionCard>
            {activePack()?.version ? (
              <DrawerMetaField label="版本" value={activePack()!.version!} />
            ) : null}
            {activePack()?.packFormat != null ? (
              <DrawerMetaField
                label="资源格式版本"
                value={`pack_format ${activePack()!.packFormat}`}
              />
            ) : null}
            <DrawerMetaField
              label="存储形态"
              value={activePack()?.isDirectory ? "解压文件夹" : "ZIP 压缩包"}
            />
            <DrawerMetaField
              label="文件大小"
              value={formatPackFileSize(activePack()?.sizeBytes ?? 0)}
            />
            <DrawerMetaField
              label="文件名"
              value={activePack()?.fileName ?? ""}
              stacked={true}
            />
            {activePack()?.sha1 ? (
              <DrawerMetaField
                label="SHA-1 校验值"
                value={activePack()!.sha1}
                stacked={true}
              />
            ) : null}
          </DrawerSectionCard>
        </View>
      ) : null}
    </BedrockSideDrawer>
  );
}
