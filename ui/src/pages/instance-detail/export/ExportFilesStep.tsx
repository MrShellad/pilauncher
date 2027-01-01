import { Text, View } from "nsh";
import { Button, Checkbox } from "nsh-oreui";
import type { ExportExtraDirPreviewDto, ExportFileNodeDto } from "../../../bridge";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusable } from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem, scaled } from "../../../layout/uiScale";
import { EXPORT_SCOPE_ID, formatBytes } from "./exportConstants";

export interface ExportFilesStepProps {
  entries: () => ExportFileNodeDto[];
  selectedPaths: () => string[];
  extraDirs: () => ExportExtraDirPreviewDto[];
  pickingExtraDir: () => boolean;
  onTogglePath: (relativePath: string, checked: boolean) => void;
  onSetPaths: (paths: string[]) => void;
  onAddExtraDir: () => void;
  onRemoveExtraDir: (sourceDir: string) => void;
}

function describeExportEntry(entry: ExportFileNodeDto): string {
  const key = entry.relativePath.replace(/\/+$/, "").toLowerCase();
  if (key === "mods") return t("export.files_desc_mods");
  if (key === "config" || key === "configs") return t("export.files_desc_config");
  if (key === "defaultconfigs") return t("export.files_desc_defaultconfigs");
  if (key === "resourcepacks") return t("export.files_desc_resourcepacks");
  if (key === "shaderpacks") return t("export.files_desc_shaderpacks");
  if (key === "kubejs") return t("export.files_desc_kubejs");
  if (key === "scripts") return t("export.files_desc_scripts");
  if (key === "datapacks" || key === "global_packs" || key === "openloader") {
    return t("export.files_desc_datapacks");
  }
  if (key === "saves") return t("export.files_desc_saves");
  if (key === "screenshots") return t("export.files_desc_screenshots");
  if (key === "options.txt" || key === "optionsof.txt" || key === "optionsshaders.txt") {
    return t("export.files_desc_options");
  }
  if (key === "servers.dat" || key === "servers.dat_old") return t("export.files_desc_servers");
  if (key === "patchouli_books" || key === "fancymenu_data" || key === "ftbquests") {
    return t("export.files_desc_guidebook");
  }
  if (key === "journeymap" || key === "xaero" || key === "voxelmap") {
    return t("export.files_desc_minimap");
  }
  if (key === "schematics" || key === "litematics") {
    return t("export.files_desc_schematics");
  }
  return entry.isDir ? t("export.files_desc_custom_dir") : t("export.files_desc_custom_file");
}

function ExportFileCard(props: {
  entry: ExportFileNodeDto;
  checked: () => boolean;
  focusKey: string;
  onToggle: (checked: boolean) => void;
}) {
  const focus = useFocusable(EXPORT_SCOPE_ID, props.focusKey, {
    onActivate: () => props.onToggle(!props.checked()),
  });

  // Exact Bedrock Checkbox label X offset: 24pt box + 2*unit focus border + 8pt inner gap.
  const checkboxLabelIndent = scaled(32) + pxBorder(2) * 2;

  return (
    <View
      style={{
        width: "100%",
        height: "100%",
        minWidth: 0,
        paddingHorizontal: rem(0.95),
        paddingVertical: rem(0.75),
        backgroundColor: props.checked() ? "#252D26" : "#262729",
        borderWidth: pxBorder(2),
        borderColor: props.checked() ? "#3C8527" : "#1E1E1F",
        flexDirection: "column",
        justifyContent: "flex-start",
        gap: scaled(6),
      }}
    >
      <View
        style={{
          width: "100%",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: scaled(8),
        }}
      >
        <View style={{ flex: 1, minWidth: 0 }}>
          <Checkbox
            {...focus}
            checked={props.checked()}
            onChange={({ checked }) => props.onToggle(checked)}
          >
            {`${props.entry.label}${props.entry.isDir ? "/" : ""}`}
          </Checkbox>
        </View>

        <Text style={{ ...TYPO.caption, color: "#C5C7CA", flexShrink: 0 }}>
          {t("export.files_item_meta", {
            count: props.entry.fileCount,
            size: formatBytes(props.entry.sizeBytes),
          })}
        </Text>
      </View>

      <View style={{ width: "100%", paddingLeft: checkboxLabelIndent }}>
        <Text style={{ ...TYPO.caption, color: "#A4A7AC" }}>
          {describeExportEntry(props.entry)}
        </Text>
      </View>
    </View>
  );
}

function ExportExtraDirCard(props: {
  dir: ExportExtraDirPreviewDto;
  focusKey: string;
  onRemove: () => void;
}) {
  const removeFocus = useFocusable(EXPORT_SCOPE_ID, props.focusKey, {
    onActivate: props.onRemove,
  });

  return (
    <View
      style={{
        width: "100%",
        height: "100%",
        minWidth: 0,
        paddingHorizontal: rem(0.95),
        paddingVertical: rem(0.75),
        backgroundColor: "#252D26",
        borderWidth: pxBorder(2),
        borderColor: "#3C8527",
        flexDirection: "column",
        justifyContent: "flex-start",
        gap: scaled(6),
      }}
    >
      <View
        style={{
          width: "100%",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: scaled(8),
        }}
      >
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "row",
            alignItems: "center",
            gap: scaled(6),
          }}
        >
          <OreIcon name="folder-input" size={14} color="#8CE370" />
          <Text class="truncate" style={TYPO.bodyActive}>
            {`${props.dir.targetRelativeDir}/`}
          </Text>
        </View>

        <View style={{ flexDirection: "row", alignItems: "center", gap: scaled(8), flexShrink: 0 }}>
          <Text style={{ ...TYPO.caption, color: "#C5C7CA" }}>
            {t("export.files_item_meta", {
              count: props.dir.fileCount,
              size: formatBytes(props.dir.sizeBytes),
            })}
          </Text>
          <Button {...removeFocus} variant="neutral" size="sm" onPress={props.onRemove}>
            {t("export.files_remove_extra_dir")}
          </Button>
        </View>
      </View>

      <View
        style={{
          width: "100%",
          paddingLeft: scaled(20),
          flexDirection: "column",
          gap: scaled(3),
        }}
      >
        <Text style={{ ...TYPO.caption, color: "#A4A7AC" }}>
          {t("export.files_desc_extra_dir", { target: props.dir.targetRelativeDir })}
        </Text>

        <Text class="truncate" style={{ ...TYPO.caption, color: "#7E8186" }}>
          {props.dir.sourceDir}
        </Text>
      </View>
    </View>
  );
}

function FileGroupHeader(props: { label: string; color: string }) {
  return (
    <View
      style={{
        width: "100%",
        flexDirection: "row",
        alignItems: "center",
        flexShrink: 0,
        paddingTop: scaled(4),
      }}
    >
      <Text style={{ ...TYPO.groupLabel, color: props.color }}>{props.label}</Text>
    </View>
  );
}

/**
 * Step 2 (Secondary): Strict 2-column CSS Grid privacy-grouped selectable file cards with
 * clear directory descriptions, 1-click quick presets, and custom extra directory picker.
 */
export function ExportFilesStep(props: ExportFilesStepProps) {
  const selectRecommended = () =>
    props.onSetPaths(
      props
        .entries()
        .filter((e) => e.defaultSelected)
        .map((e) => e.relativePath),
    );

  const selectAll = () => props.onSetPaths(props.entries().map((e) => e.relativePath));

  const selectConfigsOnly = () =>
    props.onSetPaths(
      props
        .entries()
        .filter((e) => {
          const lower = e.relativePath.toLowerCase();
          return (
            lower === "config" ||
            lower === "defaultconfigs" ||
            lower === "options.txt" ||
            lower === "optionsof.txt" ||
            lower === "optionsshaders.txt"
          );
        })
        .map((e) => e.relativePath),
    );

  const presetRecFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.preset_rec", {
    onActivate: selectRecommended,
  });
  const presetAllFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.preset_all", {
    onActivate: selectAll,
  });
  const presetConfigFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.preset_cfg", {
    onActivate: selectConfigsOnly,
  });
  const addExtraDirFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.add_extra_dir", {
    isDisabled: () => props.pickingExtraDir(),
    onActivate: props.onAddExtraDir,
  });

  const recommendedEntries = () => props.entries().filter((e) => e.defaultSelected);
  const privacyEntries = () => props.entries().filter((e) => !e.defaultSelected);
  const hasAnyItem = () => props.entries().length > 0 || props.extraDirs().length > 0;

  return (
    <View
      style={{
        width: "100%",
        padding: rem(1.35),
        backgroundColor: "#313233",
        borderWidth: pxBorder(2),
        borderColor: "#1E1E1F",
        flexDirection: "column",
        gap: rem(1.0),
      }}
    >
      {/* Header block + toolbar */}
      <View
        style={{
          width: "100%",
          flexDirection: "column",
          gap: scaled(10),
          paddingBottom: scaled(8),
          borderBottomWidth: pxBorder(2),
          borderColor: "#262729",
          flexShrink: 0,
        }}
      >
        <View style={{ width: "100%", flexDirection: "column", gap: scaled(3) }}>
          <Text style={TYPO.bodyActive}>{t("export.files_section_title")}</Text>
          <Text style={{ ...TYPO.caption, color: "#B8BBC0" }}>
            {t("export.files_privacy_hint")}
          </Text>
        </View>

        <View
          style={{
            width: "100%",
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: scaled(8),
          }}
        >
          <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: scaled(6) }}>
            <Button {...presetRecFocus} variant="neutral" size="sm" onPress={selectRecommended}>
              {t("export.files_preset_recommended")}
            </Button>
            <Button {...presetAllFocus} variant="neutral" size="sm" onPress={selectAll}>
              {t("export.files_preset_all")}
            </Button>
            <Button {...presetConfigFocus} variant="neutral" size="sm" onPress={selectConfigsOnly}>
              {t("export.files_preset_config")}
            </Button>
          </View>

          <Button
            {...addExtraDirFocus}
            variant="neutral"
            size="sm"
            isLoading={props.pickingExtraDir()}
            prefix={<OreIcon name="plus" size={14} color="#8CE370" />}
            onPress={props.onAddExtraDir}
          >
            {t("export.files_add_extra_dir")}
          </Button>
        </View>
      </View>

      {!hasAnyItem() ? (
        <View
          style={{
            width: "100%",
            padding: rem(1.2),
            backgroundColor: "#262729",
            borderWidth: pxBorder(2),
            borderColor: "#1E1E1F",
          }}
        >
          <Text style={TYPO.meta}>{t("export.files_empty")}</Text>
        </View>
      ) : (
        <View style={{ width: "100%", flexDirection: "column", gap: rem(1.1) }}>
          {/* Group 1: Recommended strict 2-column CSS Grid */}
          {recommendedEntries().length > 0 ? (
            <View style={{ width: "100%", flexDirection: "column", gap: scaled(8) }}>
              <FileGroupHeader label={t("export.files_group_recommended")} color="#8CE370" />
              <View
                style={{
                  width: "100%",
                  display: "grid",
                  gridTemplateColumns: "repeat(2, minmax(0, 1fr))",
                  gap: scaled(8),
                }}
              >
                {recommendedEntries().map((entry, idx) => (
                  <ExportFileCard
                    entry={entry}
                    checked={() => props.selectedPaths().includes(entry.relativePath)}
                    focusKey={`instance_detail.export.file.rec.${idx}`}
                    onToggle={(checked) => props.onTogglePath(entry.relativePath, checked)}
                  />
                ))}
              </View>
            </View>
          ) : null}

          {/* Group 2: User-added extra directories strict 2-column CSS Grid */}
          {props.extraDirs().length > 0 ? (
            <View style={{ width: "100%", flexDirection: "column", gap: scaled(8) }}>
              <FileGroupHeader label={t("export.files_group_extra")} color="#7CC6FF" />
              <View
                style={{
                  width: "100%",
                  display: "grid",
                  gridTemplateColumns: "repeat(2, minmax(0, 1fr))",
                  gap: scaled(8),
                }}
              >
                {props.extraDirs().map((dir, idx) => (
                  <ExportExtraDirCard
                    dir={dir}
                    focusKey={`instance_detail.export.extra_dir.${idx}`}
                    onRemove={() => props.onRemoveExtraDir(dir.sourceDir)}
                  />
                ))}
              </View>
            </View>
          ) : null}

          {/* Group 3: Personal / privacy data strict 2-column CSS Grid */}
          {privacyEntries().length > 0 ? (
            <View style={{ width: "100%", flexDirection: "column", gap: scaled(8) }}>
              <FileGroupHeader label={t("export.files_group_privacy")} color="#F2C36B" />
              <View
                style={{
                  width: "100%",
                  display: "grid",
                  gridTemplateColumns: "repeat(2, minmax(0, 1fr))",
                  gap: scaled(8),
                }}
              >
                {privacyEntries().map((entry, idx) => (
                  <ExportFileCard
                    entry={entry}
                    checked={() => props.selectedPaths().includes(entry.relativePath)}
                    focusKey={`instance_detail.export.file.priv.${idx}`}
                    onToggle={(checked) => props.onTogglePath(entry.relativePath, checked)}
                  />
                ))}
              </View>
            </View>
          ) : null}
        </View>
      )}
    </View>
  );
}
