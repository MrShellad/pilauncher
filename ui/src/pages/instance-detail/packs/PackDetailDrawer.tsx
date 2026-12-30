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
import { t } from "../../../i18n";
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
      accessibilityLabel={copy.drawerA11y}
      scrollLabel={copy.drawerScrollA11y}
      onClose={() => store.selectedPackFile.set(null)}
      topStrip={
        activePack() ? (
          <DrawerStatusStrip
            label={copy.enableLabel}
            sublabel={
              activePack()?.enabled
                ? t("instanceDetail.packs.enabled_sublabel", { dir: copy.dirName })
                : t("instanceDetail.packs.disabled_sublabel")
            }
            trailing={
              <Switch
                {...toggleFocus}
                checked={activePack()?.enabled ?? false}
                isDisabled={
                  store.togglingFile() === (activePack()?.fileName ?? "")
                }
                accessibilityLabel={copy.drawerToggleA11y(activePack()?.name ?? "")}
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
              {t("instanceDetail.packs.open_dir")}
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
                    accessibilityLabel={t("instanceDetail.packs.detail_icon_a11y", {
                      name: activePack()?.name ?? "",
                    })}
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
                      ? t("instanceDetail.packs.local_folder")
                      : t("instanceDetail.packs.local_zip")}
                </Text>
              </View>

              <Tag
                tone={activePack()?.enabled ? "primary" : "neutral"}
                label={activePack()?.enabled ? t("common.enabled") : t("common.disabled")}
              />
            </View>
          </DrawerSectionCard>

          {/* Description */}
          {activePack()?.description ? (
            <DrawerSectionCard>
              <Text style={TYPO.caption}>{copy.sectionDesc}</Text>
              <Text style={{ ...TYPO.meta, lineHeight: 20 }}>
                {activePack()?.description ?? ""}
              </Text>
            </DrawerSectionCard>
          ) : null}

          {/* Technical details */}
          <DrawerSectionCard>
            {activePack()?.version ? (
              <DrawerMetaField
                label={t("instanceDetail.packs.meta_version")}
                value={activePack()!.version!}
              />
            ) : null}
            {activePack()?.packFormat != null ? (
              <DrawerMetaField
                label={t("instanceDetail.packs.meta_pack_format")}
                value={`pack_format ${activePack()!.packFormat}`}
              />
            ) : null}
            <DrawerMetaField
              label={t("instanceDetail.packs.meta_storage_kind")}
              value={
                activePack()?.isDirectory
                  ? t("instanceDetail.packs.storage_folder")
                  : t("instanceDetail.packs.storage_zip")
              }
            />
            <DrawerMetaField
              label={t("instanceDetail.packs.meta_file_size")}
              value={formatPackFileSize(activePack()?.sizeBytes ?? 0)}
            />
            <DrawerMetaField
              label={t("instanceDetail.packs.meta_file_name")}
              value={activePack()?.fileName ?? ""}
              stacked={true}
            />
            {activePack()?.sha1 ? (
              <DrawerMetaField
                label={t("instanceDetail.packs.meta_sha1")}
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
