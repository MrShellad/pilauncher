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
import { t } from "../../../i18n";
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
      title={t("instanceDetail.mods.drawer_title")}
      accessibilityLabel={t("instanceDetail.mods.drawer_a11y")}
      scrollLabel={t("instanceDetail.mods.drawer_scroll_a11y")}
      onClose={() => store.selectedModFile.set(null)}
      topStrip={
        activeMod() ? (
          <DrawerStatusStrip
            label={t("instanceDetail.mods.enable_mod")}
            sublabel={
              activeMod()?.enabled
                ? t("instanceDetail.mods.enabled_sublabel")
                : t("instanceDetail.mods.disabled_sublabel")
            }
            trailing={
              <Switch
                {...toggleFocus}
                checked={activeMod()?.enabled ?? false}
                isDisabled={
                  store.isFileBusy(activeMod()?.fileName ?? "") ||
                  store.isFileUpdating(activeMod()?.fileName ?? "")
                }
                accessibilityLabel={t("instanceDetail.mods.drawer_toggle_a11y", {
                  name: activeMod()?.name ?? "",
                })}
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
              {t("instanceDetail.mods.open_dir")}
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
              {t("instanceDetail.mods.delete_mod")}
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
                    accessibilityLabel={t("instanceDetail.mods.detail_icon_a11y", {
                      name: activeMod()?.name ?? "",
                    })}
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
                  {`${
                    (activeMod()?.version ?? "").trim().toLowerCase() === "unknown"
                      ? t("instanceDetail.mods.unknown_version")
                      : `v${activeMod()?.version ?? ""}`
                  } · ${metadataKindLabel(activeMod()?.metadataKind ?? "unknown")}`}
                </Text>
              </View>

              <Tag
                tone={activeMod()?.enabled ? "primary" : "neutral"}
                label={activeMod()?.enabled ? t("common.enabled") : t("common.disabled")}
              />
            </View>
          </DrawerSectionCard>

          {/* Update available card */}
          {activeMod()?.updateVersionId ? (
            <DrawerSectionCard tone="recessed">
              <View class="flex-col gap-2 w-full">
                <View class="flex-row items-center justify-between gap-2 w-full">
                  <Text style={TYPO.bodyActive}>{t("instanceDetail.mods.update_card_title")}</Text>
                  <Tag
                    tone="primary"
                    label={`v${activeMod()?.updateVersionNumber ?? ""}`}
                  />
                </View>
                <Text style={TYPO.caption}>
                  {t("instanceDetail.mods.update_card_desc", {
                    current:
                      (activeMod()?.version ?? "").trim().toLowerCase() === "unknown"
                        ? t("instanceDetail.mods.unknown_version")
                        : activeMod()?.version ?? "",
                    latest: activeMod()?.updateVersionNumber ?? "",
                  })}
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
                  {t("instanceDetail.mods.update_to_ver", {
                    version: activeMod()?.updateVersionNumber ?? "",
                  })}
                </Button>
              </View>
            </DrawerSectionCard>
          ) : null}

          {/* Description */}
          {activeMod()?.description ? (
            <DrawerSectionCard>
              <Text style={TYPO.caption}>{t("instanceDetail.mods.section_desc")}</Text>
              <Text style={{ ...TYPO.meta, lineHeight: 20 }}>
                {activeMod()?.description ?? ""}
              </Text>
            </DrawerSectionCard>
          ) : null}

          {/* Required dependencies */}
          <DrawerSectionCard>
            <Text style={TYPO.caption}>{t("instanceDetail.mods.section_deps")}</Text>
            {(activeMod()?.requiredDeps.length ?? 0) === 0 ? (
              <Text style={TYPO.meta}>{t("instanceDetail.mods.no_deps")}</Text>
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
                          !enabled
                            ? t("instanceDetail.mods.dep_unchecked")
                            : isMissing
                              ? t("instanceDetail.mods.dep_missing")
                              : t("instanceDetail.mods.dep_satisfied")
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
            <DrawerMetaField
              label={t("instanceDetail.mods.meta_version")}
              value={
                (activeMod()?.version ?? "").trim().toLowerCase() === "unknown"
                  ? t("instanceDetail.mods.unknown_version")
                  : activeMod()?.version ?? ""
              }
            />
            <DrawerMetaField
              label={t("instanceDetail.mods.meta_authors")}
              value={
                (activeMod()?.authors.length ?? 0) > 0
                  ? (activeMod()?.authors ?? []).join(t("instanceDetail.mods.authors_sep"))
                  : t("instanceDetail.mods.authors_unknown")
              }
            />
            <DrawerMetaField
              label={t("instanceDetail.mods.meta_file_size")}
              value={formatModFileSize(activeMod()?.sizeBytes ?? 0)}
            />
            <DrawerMetaField
              label={t("instanceDetail.mods.meta_file_name")}
              value={activeMod()?.fileName ?? ""}
              stacked={true}
            />
            <DrawerMetaField
              label={t("instanceDetail.mods.meta_sha1")}
              value={activeMod()?.sha1 ?? ""}
              stacked={true}
            />
          </DrawerSectionCard>
        </View>
      ) : null}
    </BedrockSideDrawer>
  );
}
